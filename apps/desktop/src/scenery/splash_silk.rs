//! GPU pipeline and uniform state for Bruh's luminous silk start splash and onboarding banner (`splash_silk.wgsl`).
//! Rendered via wgpu (Metal on macOS, Direct3D 12 on Windows) on the shared `Press` worker thread.

pub const SHADER: &str = include_str!("splash_silk.wgsl");
/// Five `vec4f` uniforms (80 bytes), 16-byte aligned for Metal and Direct3D 12.
const BYTES: u64 = 80;

/// Destination card rectangle in normalized `[0..1]` screen UV coordinates for the morph-to-card exit.
#[derive(Clone, Copy, Debug)]
pub struct CardTarget {
    pub center: (f32, f32),
    pub half: (f32, f32),
    pub radius_pt: f32,
    pub fade_y: f32,
}

/// Frame parameters fed to `splash_silk.wgsl`.
#[derive(Clone, Copy, Debug)]
pub struct SilkParams {
    pub size: (f32, f32),
    pub scale: f32,
    pub time: f32,
    pub pointer: (f32, f32),
    pub pointer_active: f32,
    pub dark: bool,
    pub reveal: f32,
    pub exit: f32,
    pub color: f32,
    pub still: bool,
    /// When `Some`, exiting contracts smoothly into this card rect over the blurred app.
    pub morph_card: Option<CardTarget>,
    /// Renders as the continuous live luminous silk banner at the top of the onboarding modal.
    pub banner: bool,
    /// Top corner radius in points for banner mode clipping (matches modal card radius).
    pub banner_radius_pt: f32,
    /// Normalized Y position inside the banner where the silk melts into the card body.
    pub banner_fade_y: f32,
}

impl SilkParams {
    pub fn bytes(&self) -> Vec<u8> {
        let (card, morph_mode, radius_pt, fade_y) = match self.morph_card {
            Some(c) => ([c.center.0, c.center.1, c.half.0.max(0.02), c.half.1.max(0.02)], 1.0, c.radius_pt, c.fade_y),
            None => ([0.5, 0.5, 0.5, 0.5], 0.0, self.banner_radius_pt, self.banner_fade_y),
        };
        let fade = if self.banner { self.banner_fade_y } else { fade_y };
        let radius = if self.banner { self.banner_radius_pt } else { radius_pt };
        let words: [[f32; 4]; 5] = [
            [self.size.0.max(1.0), self.size.1.max(1.0), self.scale.max(1.0), self.time],
            [self.pointer.0.clamp(-1.0, 1.0), self.pointer.1.clamp(-1.0, 1.0), self.pointer_active.clamp(0.0, 1.0), if self.dark { 1.0 } else { 0.0 }],
            [self.reveal.clamp(0.0, 1.0), self.exit.clamp(0.0, 1.0), if self.still { 0.0 } else { 1.0 }, self.color.clamp(0.0, 1.0)],
            card,
            [morph_mode, radius.max(0.0), if self.banner { 1.0 } else { 0.0 }, fade.clamp(0.30, 1.20)],
        ];
        words.iter().flatten().flat_map(|v| v.to_ne_bytes()).collect()
    }
}

/// Compiled wgpu render pipeline for `splash_silk.wgsl`.
pub struct Silk {
    plate: wgpu::RenderPipeline,
    told: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Silk {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Silk {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("splash_silk.wgsl"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("splash_silk"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(BYTES),
                },
                count: None,
            }],
        });
        let told = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("splash_silk_uniform"),
            size: BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("splash_silk_group"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: told.as_entire_binding() }],
        });
        let whole = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("splash_silk_layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let plate = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("splash_silk_pipeline"),
            layout: Some(&whole),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("silk_vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("silk_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        Silk { plate, told, group }
    }

    pub fn draw(&self, device: &wgpu::Device, queue: &wgpu::Queue, told: &[u8], onto: &wgpu::TextureView) {
        queue.write_buffer(&self.told, 0, told);
        let mut commands = device.create_command_encoder(&Default::default());
        {
            let mut pass = commands.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: onto,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.plate);
            pass.set_bind_group(0, &self.group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([commands.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenery::press::Press;
    use resvg::{tiny_skia, usvg};

    #[test]
    fn silk_shader_compiles_for_metal_and_directx() {
        let module = naga::front::wgsl::parse_str(SHADER).unwrap_or_else(|e| panic!("{}", e.emit_to_string(SHADER)));
        let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
            .validate(&module)
            .unwrap_or_else(|e| panic!("{e:?}"));
        let mut msl = String::new();
        naga::back::msl::Writer::new(&mut msl).write(&module, &info, &Default::default(), &Default::default()).unwrap();
        let mut hlsl = String::new();
        let options = naga::back::hlsl::Options::default();
        naga::back::hlsl::Writer::new(&mut hlsl, &options, &Default::default()).write(&module, &info, None).unwrap();
        assert!(msl.len() > 1000 && hlsl.len() > 1000);
    }

    /// What the tests read from one printed frame (BGRA, colour not multiplied by alpha).
    struct Frame {
        alpha: f32,
        center_alpha: u8,
        corner_alpha: [u8; 4],
        opaque: bool,
        luma: f32,
        range: u8,
        chroma: f32,
        top_chroma: f32,
        bottom_chroma: f32,
    }

    fn print_params(press: &mut Press, params: SilkParams, tex: (u32, u32)) -> Frame {
        let (bytes, w, h) = press.silk(tex, &params.bytes()).unwrap();
        assert_eq!(bytes.len(), (w * h * 4) as usize);
        let (w, h) = (w as usize, h as usize);
        let count = (w * h) as f32;
        let alpha_at = |x: usize, y: usize| bytes[(y * w + x) * 4 + 3];
        let luma: Vec<u8> = bytes.chunks_exact(4).map(|p| ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3) as u8).collect();
        let px_chroma = |p: &[u8]| (p[..3].iter().max().unwrap() - p[..3].iter().min().unwrap()) as f32;
        let chroma = bytes.chunks_exact(4).map(px_chroma).sum::<f32>();
        let band_rows = (h / 5).max(1);
        let top_chroma = bytes[..band_rows * w * 4].chunks_exact(4).map(px_chroma).sum::<f32>() / (band_rows * w) as f32;
        let bottom_chroma = bytes[(h - band_rows) * w * 4..].chunks_exact(4).map(px_chroma).sum::<f32>() / (band_rows * w) as f32;
        Frame {
            alpha: bytes.chunks_exact(4).map(|p| p[3] as f32).sum::<f32>() / count,
            center_alpha: alpha_at(w / 2, h / 2),
            corner_alpha: [alpha_at(0, 0), alpha_at(w - 1, 0), alpha_at(0, h - 1), alpha_at(w - 1, h - 1)],
            opaque: bytes.chunks_exact(4).all(|p| p[3] == 255),
            luma: luma.iter().map(|&v| v as f32).sum::<f32>() / count,
            range: luma.iter().max().unwrap() - luma.iter().min().unwrap(),
            chroma: chroma / count,
            top_chroma,
            bottom_chroma,
        }
    }

    fn print(press: &mut Press, dark: bool, reveal: f32, exit: f32, color: f32) -> Frame {
        print_params(press, SilkParams {
            size: (1280.0, 800.0), scale: 1.0, time: 1.8, pointer: (0.0, 0.0), pointer_active: 0.0,
            dark, reveal, exit, color, still: false, morph_card: None, banner: false, banner_radius_pt: 24.0, banner_fade_y: 0.56,
        }, (320, 200))
    }

    #[test]
    fn silk_renders_rich_light_and_dark_folds() {
        let Ok(mut press) = Press::new() else { return };
        for dark in [false, true] {
            let shut = print(&mut press, dark, 0.0, 0.0, 0.0);
            assert!(shut.alpha < 5.0, "veil visible before the reveal for dark={dark}: {}", shut.alpha);

            let half = print(&mut press, dark, 0.5, 0.0, 0.0);
            assert!(half.center_alpha > 200, "bloom must start at the logo for dark={dark}: {}", half.center_alpha);
            assert!(half.corner_alpha.iter().all(|&a| a < 60), "bloom reached the corners too soon for dark={dark}: {:?}", half.corner_alpha);

            let grey = print(&mut press, dark, 1.0, 0.0, 0.0);
            let color = print(&mut press, dark, 1.0, 0.0, 1.0);
            for (name, frame) in [("grey", &grey), ("color", &color)] {
                assert!(frame.opaque && frame.corner_alpha == [255; 4], "{name} not opaque for dark={dark}: {:?}", frame.corner_alpha);
                assert!(frame.range > 85, "flat {name} silk for dark={dark}: range={}", frame.range);
                if dark { assert!(frame.luma < 130.0, "{name} dark mode too bright: {}", frame.luma); }
                else { assert!(frame.luma > 120.0, "{name} light mode too dark: {}", frame.luma); }
            }
            assert!(grey.chroma < 20.0, "grey phase is tinted for dark={dark}: {}", grey.chroma);
            assert!(color.chroma > grey.chroma + 18.0, "colour too faint for dark={dark}: {} vs {}", color.chroma, grey.chroma);

            let gone = print(&mut press, dark, 1.0, 1.0, 1.0);
            assert!(gone.alpha < 5.0, "veil left behind after the exit for dark={dark}: {}", gone.alpha);
        }
    }

    #[test]
    fn morph_contracts_to_card_and_banner_melts_into_surface() {
        let Ok(mut press) = Press::new() else { return };
        let card = CardTarget { center: (0.5, 0.5), half: (0.22, 0.30), radius_pt: 24.0, fade_y: 0.46 };
        for dark in [false, true] {
            let mid = print_params(&mut press, SilkParams {
                size: (1280.0, 800.0), scale: 1.0, time: 4.5, pointer: (0.0, 0.0), pointer_active: 0.0,
                dark, reveal: 1.0, exit: 0.48, color: 1.0, still: false, morph_card: Some(card), banner: false, banner_radius_pt: 24.0, banner_fade_y: 0.46,
            }, (320, 200));
            assert!(mid.center_alpha > 240, "morph card center transparent for dark={dark}: {}", mid.center_alpha);
            assert!(mid.corner_alpha.iter().all(|&a| a == 0), "morph corners not cleared for dark={dark}: {:?}", mid.corner_alpha);

            let end = print_params(&mut press, SilkParams {
                size: (1280.0, 800.0), scale: 1.0, time: 5.2, pointer: (0.0, 0.0), pointer_active: 0.0,
                dark, reveal: 1.0, exit: 1.0, color: 1.0, still: false, morph_card: Some(card), banner: false, banner_radius_pt: 24.0, banner_fade_y: 0.46,
            }, (320, 200));
            assert!(end.alpha < 5.0, "morph left residual alpha for dark={dark}: {}", end.alpha);

            let banner = print_params(&mut press, SilkParams {
                size: (620.0, 260.0), scale: 1.0, time: 5.2, pointer: (0.0, 0.0), pointer_active: 0.0,
                dark, reveal: 1.0, exit: 0.0, color: 1.0, still: false, morph_card: None, banner: true, banner_radius_pt: 24.0, banner_fade_y: 0.86,
            }, (310, 130));
            // Top corners must be cleanly clipped to alpha 0 while bottom corners and center stay opaque.
            assert_eq!(banner.corner_alpha[0], 0, "banner top-left not rounded for dark={dark}");
            assert_eq!(banner.corner_alpha[1], 0, "banner top-right not rounded for dark={dark}");
            assert_eq!(banner.corner_alpha[2], 255, "banner bottom-left clipped for dark={dark}");
            assert_eq!(banner.corner_alpha[3], 255, "banner bottom-right clipped for dark={dark}");
            assert_eq!(banner.center_alpha, 255, "banner center not opaque for dark={dark}");
            assert!(banner.top_chroma > 18.0, "banner top lost colour for dark={dark}: {}", banner.top_chroma);
            assert!(banner.bottom_chroma < 12.0, "banner bottom did not melt into surface for dark={dark}: {}", banner.bottom_chroma);
        }
    }

    #[test]
    fn wordmark_svg_cuts_out_eyes_cleanly() {
        const SVG: &[u8] = include_bytes!("../../assets/brands/bruh-wordmark.svg");
        let tree = usvg::Tree::from_data(SVG, &usvg::Options::default()).unwrap();
        let (w, h) = (459u32, 170u32);
        let mut pixels = tiny_skia::Pixmap::new(w, h).unwrap();
        resvg::render(&tree, tiny_skia::Transform::identity(), &mut pixels.as_mut());
        let filled = pixels.pixels().iter().filter(|p| p.alpha() > 200).count();
        assert!(filled > 4000, "wordmark too faint: {filled}");
        let pt = |ex: f32, ey: f32| -> (u32, u32) {
            let a = (-9.0_f32).to_radians();
            let (dx, dy) = (ex - 160.0, ey - 160.0);
            let rx = 160.0 + dx * a.cos() - dy * a.sin();
            let ry = 160.0 + dx * a.sin() + dy * a.cos();
            ((29.0866 + rx * 0.365625).round() as u32, (26.5 + ry * 0.365625).round() as u32)
        };
        for (ex, ey) in [(116.0, 171.0), (219.0, 171.0)] {
            let (px_x, px_y) = pt(ex, ey);
            let alpha = pixels.pixel(px_x, px_y).unwrap().alpha();
            assert_eq!(alpha, 0, "eye at ({px_x}, {px_y}) was not cut out");
        }
        let (fx, fy) = pt(160.0, 75.0);
        assert!(pixels.pixel(fx, fy).unwrap().alpha() > 200, "mascot forehead missing at ({fx}, {fy})");
    }
}
