//! The picture. wgpu draws it out of sight, with Metal on the Mac and Direct3D 12 on Windows, and gives back the pixels.
use crate::{SHADER, Uniforms, V, signs};
use std::fmt;

/// A picture of only ink: one byte for each pixel, from nothing to solid. For the line of a song and for the falling characters.
#[derive(Clone, Debug)]
pub struct Sheet {
    pub width: u32,
    pub height: u32,
    pub ink: Vec<u8>,
}

/// The figure turned into characters, on its way to somewhere of a bigger panel. Sizes and places in points.
#[derive(Clone, Debug)]
pub struct Trip {
    pub panel: (f32, f32),
    pub time: f32,
    /// Left, top, width and height of the figure.
    pub body: V,
    /// Where they go, and how spread they arrive.
    pub goal: (f32, f32),
    pub spread: f32,
    pub mono: bool,
    /// The colour of each of the 32 by 28 cells, by rows.
    pub colours: Vec<V>,
}

#[derive(Clone, Debug)]
pub enum Failure {
    /// There is no graphics card that can draw him.
    Missing(String),
    /// The card went away: another driver, a remote session, sleep. Make another Renderer.
    Lost(String),
}
impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(why) => write!(f, "No hay una tarjeta gráfica que pueda dibujar a Bruh: {why}"),
            Self::Lost(why) => write!(f, "La tarjeta gráfica dejó de responder: {why}"),
        }
    }
}
impl std::error::Error for Failure {}

pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;
/// The four vectors of the trip and the colours of its 896 cells.
const TRIP: u64 = (4 + 896) * 16;
const CELLS: u32 = 896;
/// How many echoes follow each character.
const GHOSTS: u32 = 5;

struct Page {
    width: u32,
    height: u32,
    row: u32,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    copy: wgpu::Buffer,
}

pub struct Renderer {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    adapter: wgpu::AdapterInfo,
    pub(crate) body: wgpu::RenderPipeline,
    rain: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    pub(crate) uniforms: wgpu::Buffer,
    trip: wgpu::Buffer,
    trip_group: wgpu::BindGroup,
    lyric: wgpu::TextureView,
    signs: wgpu::TextureView,
    pub(crate) group: wgpu::BindGroup,
    page: Option<Page>,
    #[cfg(target_os = "macos")]
    pub(crate) surfaces: crate::surface::Surfaces,
}

impl Renderer {
    /// Takes the card that spends least. The first time it also compiles the drawing, so make it away from the screen's thread.
    pub fn new() -> Result<Self, Failure> {
        Self::with_source(SHADER)
    }

    #[doc(hidden)]
    pub fn with_source(source: &str) -> Result<Self, Failure> {
        let missing = |e: &dyn fmt::Display| Failure::Missing(e.to_string());
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(
            instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::LowPower, ..Default::default() }),
        )
        .map_err(|e| missing(&e))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("Bruh"),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(|e| missing(&e))?;

        let module =
            device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("bruh.wgsl"), source: wgpu::ShaderSource::Wgsl(source.into()) });
        let uniform = |size: usize| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: std::num::NonZeroU64::new(size as u64),
        };
        let sheet = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let paint = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                entry(0, paint, uniform(size_of::<Uniforms>())),
                entry(1, paint, sheet),
                entry(2, paint, sheet),
                entry(3, paint, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let trip_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[entry(0, wgpu::ShaderStages::VERTEX, uniform(TRIP as usize))],
        });
        let pipeline = |vertex, fragment, groups: &[Option<&wgpu::BindGroupLayout>], topology, blend| {
            let layout =
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, immediate_size: 0 });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(&layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vertex), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: FORMAT, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let body = pipeline("vertex_main", "fragment_main", &[Some(&layout)], wgpu::PrimitiveTopology::TriangleList, None);
        let rain = pipeline(
            "rain_vertex",
            "rain_fragment",
            &[Some(&layout), Some(&trip_layout)],
            wgpu::PrimitiveTopology::TriangleStrip,
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let buffer = |size, label| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let (uniforms, trip) = (buffer(size_of::<Uniforms>() as u64, "pose"), buffer(TRIP, "trip"));
        let trip_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &trip_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: trip.as_entire_binding() }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let lyric = upload(&device, &queue, &Sheet { width: 1, height: 1, ink: vec![0] });
        let signs = upload(&device, &queue, &signs::sheet());
        let group = bind(&device, &layout, &uniforms, &lyric, &signs, &sampler);
        Ok(Self {
            adapter: adapter.get_info(),
            device,
            queue,
            body,
            rain,
            layout,
            sampler,
            uniforms,
            trip,
            trip_group,
            lyric,
            signs,
            group,
            page: None,
            #[cfg(target_os = "macos")]
            surfaces: Default::default(),
        })
    }

    /// The card and how it is spoken to, for the diagnostics of the app.
    pub fn card(&self) -> String {
        format!("{} · {:?}", self.adapter.name, self.adapter.backend)
    }

    /// The picture of a line of a song, 512 by 96. The app writes it, with whatever type it uses. Then `Motion::sing` says where it goes.
    pub fn lyric(&mut self, sheet: &Sheet) {
        self.lyric = upload(&self.device, &self.queue, sheet);
        self.rebind()
    }
    /// Other falling characters, 8 by 4 in equal cells. It already comes with its own.
    pub fn signs(&mut self, sheet: &Sheet) {
        self.signs = upload(&self.device, &self.queue, sheet);
        self.rebind()
    }
    fn rebind(&mut self) {
        self.group = bind(&self.device, &self.layout, &self.uniforms, &self.lyric, &self.signs, &self.sampler)
    }

    /// One frame: BGRA, premultiplied, from top to bottom and without gaps between rows. 160 by 168 is his proportion.
    pub fn render(&mut self, uniforms: &Uniforms, width: u32, height: u32) -> Result<Vec<u8>, Failure> {
        let mut pixels = Vec::new();
        self.render_into(uniforms, width, height, &mut pixels)?;
        Ok(pixels)
    }
    /// The same, reusing the memory of the frame before.
    pub fn render_into(&mut self, uniforms: &Uniforms, width: u32, height: u32, pixels: &mut Vec<u8>) -> Result<(), Failure> {
        self.queue.write_buffer(&self.uniforms, 0, &bytes(uniforms));
        self.draw(width, height, pixels, |me, pass| {
            pass.set_pipeline(&me.body);
            pass.set_bind_group(0, &me.group, &[]);
            pass.draw(0..3, 0..1);
        })
    }
    /// The characters on their way, over nothing. `width` and `height` are the pixels of the whole panel.
    pub fn rain(&mut self, trip: &Trip, width: u32, height: u32) -> Result<Vec<u8>, Failure> {
        let mut all = vec![
            [trip.panel.0, trip.panel.1, trip.time, 0.0],
            trip.body,
            [trip.goal.0, trip.goal.1, trip.spread, if trip.mono { 1.0 } else { 0.0 }],
            [1.0, 0.0, 0.0, 0.0],
        ];
        all.extend((0..CELLS as usize).map(|i| trip.colours.get(i).copied().unwrap_or_default()));
        self.queue.write_buffer(&self.trip, 0, &bytes(&all));
        let mut pixels = Vec::new();
        self.draw(width, height, &mut pixels, |me, pass| {
            pass.set_pipeline(&me.rain);
            pass.set_bind_group(0, &me.group, &[]);
            pass.set_bind_group(1, &me.trip_group, &[]);
            pass.draw(0..4, 0..CELLS * GHOSTS);
        })?;
        Ok(pixels)
    }

    fn draw(&mut self, width: u32, height: u32, pixels: &mut Vec<u8>, paint: impl FnOnce(&Self, &mut wgpu::RenderPass<'_>)) -> Result<(), Failure> {
        let limit = self.device.limits().max_texture_dimension_2d;
        let (width, height) = (width.clamp(1, limit), height.clamp(1, limit));
        if !self.page.as_ref().is_some_and(|p| (p.width, p.height) == (width, height)) {
            self.page = Some(self.sheet(width, height))
        }
        let page = self.page.as_ref().unwrap();
        let mut commands = self.device.create_command_encoder(&Default::default());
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
            paint(self, &mut pass);
        }
        commands.copy_texture_to_buffer(
            page.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &page.copy,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(page.row), rows_per_image: None },
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        self.queue.submit([commands.finish()]);
        let lost = |e: &dyn fmt::Display| Failure::Lost(e.to_string());
        let (tell, told) = std::sync::mpsc::channel();
        page.copy.map_async(wgpu::MapMode::Read, .., move |r| {
            let _ = tell.send(r);
        });
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| lost(&e))?;
        told.recv().map_err(|e| lost(&e))?.map_err(|e| lost(&e))?;
        {
            let view = page.copy.get_mapped_range(..).map_err(|e| lost(&e))?;
            pixels.clear();
            pixels.reserve((width * height * 4) as usize);
            for row in view.chunks_exact(page.row as usize) {
                pixels.extend_from_slice(&row[..width as usize * 4])
            }
        }
        page.copy.unmap();
        Ok(())
    }
    fn sheet(&self, width: u32, height: u32) -> Page {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("page"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        // The rows of a copy start every 256 bytes.
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let copy = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("copy"),
            size: row as u64 * height as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Page { width, height, row, view: texture.create_view(&Default::default()), texture, copy }
    }
}

pub(crate) fn bytes(vectors: &[V]) -> Vec<u8> {
    vectors.iter().flatten().flat_map(|x| x.to_ne_bytes()).collect()
}

fn upload(device: &wgpu::Device, queue: &wgpu::Queue, sheet: &Sheet) -> wgpu::TextureView {
    let (width, height) = (sheet.width.max(1), sheet.height.max(1));
    let mut ink = sheet.ink.clone();
    ink.resize((width * height) as usize, 0);
    let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ink"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        texture.as_image_copy(),
        &ink,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width), rows_per_image: None },
        size,
    );
    texture.create_view(&Default::default())
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniforms: &wgpu::Buffer,
    lyric: &wgpu::TextureView,
    signs: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            entry(0, uniforms.as_entire_binding()),
            entry(1, wgpu::BindingResource::TextureView(lyric)),
            entry(2, wgpu::BindingResource::TextureView(signs)),
            entry(3, wgpu::BindingResource::Sampler(sampler)),
        ],
    })
}
