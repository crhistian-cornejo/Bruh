//! The picture handed over without copying it (Mac): drawn straight into memory a layer of the window shows, an IOSurface,
//! instead of being read back from the card and sent to it again. Colours come premultiplied, as from `render`.
use crate::{Failure, Renderer, Uniforms, renderer::{FORMAT, bytes}};
use objc2_core_foundation::{CFDictionary, CFGetRetainCount, CFRetained, CFString, CFType, kCFBooleanTrue};
use objc2_core_graphics::{CGColorSpace, kCGColorSpaceDisplayP3};
use objc2_core_video::*;
use objc2_metal::{MTLDevice, MTLPixelFormat, MTLStorageMode, MTLTextureDescriptor, MTLTextureType, MTLTextureUsage};
use std::ptr::NonNull;

pub type Buffer = CFRetained<CVPixelBuffer>;

/// The pixels of a buffer (BGRA, premultiplied), for whoever has to photograph it.
pub fn read(buffer: &Buffer) -> Option<(Vec<u8>, u32, u32)> {
    let (width, height) = (CVPixelBufferGetWidth(buffer), CVPixelBufferGetHeight(buffer));
    // SAFETY: locked for reading while its rows are copied, and unlocked right after.
    unsafe {
        if CVPixelBufferLockBaseAddress(buffer, CVPixelBufferLockFlags::ReadOnly) != kCVReturnSuccess { return None; }
        let (base, row) = (CVPixelBufferGetBaseAddress(buffer).cast::<u8>(), CVPixelBufferGetBytesPerRow(buffer));
        let all = (!base.is_null()).then(|| (0..height).flat_map(|y| std::slice::from_raw_parts(base.add(y * row), width * 4)).copied().collect());
        CVPixelBufferUnlockBaseAddress(buffer, CVPixelBufferLockFlags::ReadOnly);
        all.map(|all| (all, width as u32, height as u32))
    }
}

/// The IOSurface under a buffer, which a CoreAnimation layer takes as its contents. It lives as long as the buffer.
pub fn io_surface(buffer: &Buffer) -> Option<*const std::ffi::c_void> {
    CVPixelBufferGetIOSurface(Some(buffer)).map(|s| CFRetained::as_ptr(&s).as_ptr().cast_const().cast())
}

pub(crate) struct Shared {
    buffer: Buffer,
    view: wgpu::TextureView,
    size: (u32, u32),
}

#[derive(Default)]
pub(crate) struct Surfaces {
    pages: Vec<Shared>,
    /// Where the uniforms of the next frame are written, mapped while the card does not read it. With it a frame is one
    /// command buffer and allocates nothing, where `write_buffer` makes a buffer and a command buffer of its own each time.
    staging: Option<wgpu::Buffer>,
}

/// More than the layer and its last two frames can be holding at once.
const MOST: usize = 4;

impl Renderer {
    /// One frame into a buffer of its own, which stays untouched while anyone else holds it.
    pub fn render_surface(&mut self, uniforms: &Uniforms, width: u32, height: u32) -> Result<Buffer, Failure> {
        let limit = self.device.limits().max_texture_dimension_2d;
        let size = (width.clamp(1, limit), height.clamp(1, limit));
        self.surfaces.pages.retain(|s| s.size == size);
        let free = self.surfaces.pages.iter().position(|s| CFGetRetainCount(Some::<&CFType>(s.buffer.as_ref())) == 1);
        let at = match free {
            Some(at) => at,
            None if self.surfaces.pages.len() < MOST => {
                let made = self.share(size)?;
                self.surfaces.pages.push(made);
                self.surfaces.pages.len() - 1
            }
            None => 0,
        };
        // The one just drawn goes to the back of the line.
        let page = self.surfaces.pages.remove(at);
        let data = bytes(uniforms);
        let staging = self.surfaces.staging.take().unwrap_or_else(|| {
            self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("staging"), size: data.len() as u64, usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: true })
        });
        match staging.slice(..).get_mapped_range_mut() { Ok(mut range) => range.copy_from_slice(&data), Err(e) => return Err(Failure::Lost(e.to_string())) }
        staging.unmap();
        let mut commands = self.device.create_command_encoder(&Default::default());
        commands.copy_buffer_to_buffer(&staging, 0, &self.uniforms, 0, data.len() as u64);
        {
            let mut pass = commands.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &page.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.body);
            pass.set_bind_group(0, &self.group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([commands.finish()]);
        // Mapped again for the next frame once the card is done with it, by the same wait.
        let (mapped, ready) = std::sync::mpsc::channel();
        staging.slice(..).map_async(wgpu::MapMode::Write, move |done| { let _ = mapped.send(done.is_ok()); });
        // Drawn before it is shown, or the window could catch it half done.
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| Failure::Lost(e.to_string()))?;
        if ready.try_recv() == Ok(true) { self.surfaces.staging = Some(staging); }
        let buffer = page.buffer.clone();
        self.surfaces.pages.push(page);
        Ok(buffer)
    }

    fn share(&self, (width, height): (u32, u32)) -> Result<Shared, Failure> {
        let missing = |why: &str| Failure::Missing(why.into());
        // SAFETY: CoreVideo's constants, alive as long as the program.
        let (keys, yes, nothing) = unsafe {
            (
                [kCVPixelBufferIOSurfacePropertiesKey, kCVPixelBufferMetalCompatibilityKey],
                kCFBooleanTrue.ok_or_else(|| missing("sin CoreFoundation"))?,
                CFDictionary::<CFType, CFType>::from_slices(&[], &[]),
            )
        };
        let values: [&CFType; 2] = [(*nothing).as_ref(), yes.as_ref()];
        let attributes = CFDictionary::from_slices(&keys, &values);
        let mut buffer = std::ptr::null_mut();
        // SAFETY: the attributes are CoreVideo's keys with the values they take, and the output is writable.
        let status = unsafe {
            CVPixelBufferCreate(None, width as usize, height as usize, kCVPixelFormatType_32BGRA, Some(attributes.as_opaque()), NonNull::from(&mut buffer))
        };
        let buffer = NonNull::new(buffer).filter(|_| status == kCVReturnSuccess).ok_or_else(|| missing("sin memoria compartida"))?;
        // SAFETY: a successful create hands its reference over.
        let buffer = unsafe { CFRetained::from_raw(buffer) };
        let surface = CVPixelBufferGetIOSurface(Some(&buffer)).ok_or_else(|| missing("sin IOSurface"))?;
        // Its numbers are those of the window's layer (Display P3), for whoever shows the surface by itself.
        if let Some(space) = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceDisplayP3 })).and_then(|space| space.property_list()) {
            // SAFETY: the key IOSurface reads the colour space from, with the form CoreGraphics gives it.
            unsafe { surface.set_value(&CFString::from_static_str("IOSurfaceColorSpace"), &space) };
        }
        // SAFETY: the size was clamped to what the card holds.
        let description = unsafe {
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(MTLPixelFormat::BGRA8Unorm, width as usize, height as usize, false)
        };
        description.setUsage(MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead);
        description.setStorageMode(MTLStorageMode::Shared);
        let wanted = wgpu::TextureDescriptor {
            label: Some("shared"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        };
        // SAFETY: the texture is made on wgpu's own device with the description it is then given to wgpu with, and
        // wgpu clears it before drawing.
        let texture = unsafe {
            let card = self.device.as_hal::<wgpu::hal::api::Metal>().ok_or_else(|| missing("sin Metal"))?;
            let raw = card.raw_device().newTextureWithDescriptor_iosurface_plane(&description, &surface, 0).ok_or_else(|| missing("sin textura"))?;
            let size = wgpu::hal::CopyExtent { width, height, depth: 1 };
            let inner = wgpu::hal::metal::Device::texture_from_raw(raw, FORMAT, MTLTextureType::Type2D, 1, 1, size, None);
            self.device.create_texture_from_hal::<wgpu::hal::api::Metal>(inner, &wanted, wgpu::TextureUses::UNINITIALIZED, false)
        };
        Ok(Shared { buffer, view: texture.create_view(&Default::default()), size: (width, height) })
    }
}
