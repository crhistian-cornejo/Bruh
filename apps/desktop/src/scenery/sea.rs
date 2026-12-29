//! The sea at dusk behind the welcome: its wind, the rings the pointer opens in it and the pass that draws it (sea.wgsl), on the
//! thread and the card of the landscapes.
use super::beat;
use crate::feel::mix;
use bruh_figure::Palette;

pub const SHADER: &str = include_str!("sea.wgsl");
/// Where the horizon is with him over it, and with the camera looking down at the water, for the pages with words.
const HORIZON: (f32, f32) = (186.0, -60.0);
/// The lens and the height of the camera, as in the shader.
const LENS: f32 = 520.0;
fn eye(view: f32) -> f32 { mix(1.55, 2.7, view) }
const MARKS: usize = 24;
const VECTORS: usize = 3 + 7 + MARKS;
const BYTES: u64 = VECTORS as u64 * 16;

/// The water where the pointer has been, in the units of the sea: x, z, age and how wide the ring starts.
pub struct Water { marks: Vec<[f32; 4]>, wind: f32, pub goal: f32, last: Option<(f32, f32)> }
impl Default for Water { fn default() -> Water { Water { marks: Vec::new(), wind: 0.4, goal: 0.35, last: None } } }
impl Water {
    /// `at` in points of a window `wide`, with the camera at `view`: 0 at the horizon, 1 looking down.
    pub fn touch(&mut self, at: (f32, f32), wide: f32, view: f32, pressed: bool) {
        let up = (mix(HORIZON.0, HORIZON.1, view) - at.1) / LENS;
        if up > -0.03 { self.last = None; return; }
        // A new ring only once the pointer has gone somewhere: at rest the water settles.
        if self.last.is_some_and(|l| (l.0 - at.0).hypot(l.1 - at.1) < 16.0) { return; }
        self.last = Some(at);
        let far = eye(view) / -up;
        self.marks.insert(0, [(at.0 - wide / 2.0) / LENS * far, -far, 0.0, (far * 0.06).clamp(0.16, 0.9) * mix(1.0, 0.7, view) * if pressed { 1.5 } else { 1.0 }]);
        self.marks.truncate(MARKS);
    }
    /// Something the hand did is still seen in it.
    pub fn stirred(&self) -> bool { self.marks.iter().any(|m| m[2] < 2.0) }
    /// Moves on and says what the shader is told. Still for who asked for less motion.
    pub fn step(&mut self, passed: f32, size: (f32, f32), scale: f32, view: f32, dye: &Palette, still: bool) -> Vec<u8> {
        let passed = passed.min(0.1);
        self.wind += (self.goal - self.wind) * (passed * 1.5).min(1.0);
        for m in &mut self.marks { m[2] += passed; }
        self.marks.retain(|m| m[2] < 3.6);
        if still { self.marks.clear(); }
        let mut told = [[0.0f32; 4]; VECTORS];
        // The clock starts again now and then, or small numbers would lose their detail.
        told[0] = [size.0, size.1, scale, if still { 12.0 } else { (beat::clock() % 7200.0) as f32 }];
        told[1] = [mix(HORIZON.0, HORIZON.1, view), view, if still { 0.35 } else { self.wind }, self.marks.len() as f32];
        // His reflection goes away with him.
        told[2] = [size.0 / 2.0, 252.0 - 246.0 * view, 44.0, 1.0 - (view * 2.0).min(1.0)];
        for (at, c) in dye.iter().enumerate() { told[3 + at] = [c[0], c[1], c[2], 1.0]; }
        told[10..10 + self.marks.len()].copy_from_slice(&self.marks);
        told.iter().flatten().flat_map(|v| v.to_ne_bytes()).collect()
    }
}

pub struct Sea { plate: wgpu::RenderPipeline, told: wgpu::Buffer, group: wgpu::BindGroup }
impl Sea {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Sea {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("sea.wgsl"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: std::num::NonZeroU64::new(BYTES) }, count: None }] });
        let told = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: BYTES, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: told.as_entire_binding() }] });
        let whole = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let plate = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sea"), layout: Some(&whole),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("sea_vertex"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("sea_fragment"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
            multiview_mask: None, cache: None,
        });
        Sea { plate, told, group }
    }
    pub fn draw(&self, device: &wgpu::Device, queue: &wgpu::Queue, told: &[u8], onto: &wgpu::TextureView) {
        queue.write_buffer(&self.told, 0, told);
        let mut commands = device.create_command_encoder(&Default::default());
        {
            let mut pass = commands.begin_render_pass(&wgpu::RenderPassDescriptor { color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: onto, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })], ..Default::default() });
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
    #[test]
    fn the_shader_is_good_for_both_systems() {
        let module = naga::front::wgsl::parse_str(SHADER).unwrap_or_else(|e| panic!("{}", e.emit_to_string(SHADER)));
        let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).unwrap_or_else(|e| panic!("{e:?}"));
        let mut hlsl = String::new();
        let options = naga::back::hlsl::Options::default();
        naga::back::hlsl::Writer::new(&mut hlsl, &options, &Default::default()).write(&module, &info, None).unwrap();
        assert!(hlsl.len() > 1000);
    }
    #[test]
    fn the_pointer_opens_rings_only_in_the_water_and_they_go() {
        let mut water = Water::default();
        water.touch((320.0, 60.0), 640.0, 0.0, false);
        assert!(water.marks.is_empty());
        for x in [320.0, 322.0, 420.0] { water.touch((x, 380.0), 640.0, 0.0, false); }
        assert!(water.marks.len() == 2 && water.marks[0][0] > 0.0 && water.marks[1][0] == 0.0 && water.stirred());
        let told = water.step(0.1, (640.0, 440.0), 2.0, 0.0, &bruh_figure::LOOKS[0], false);
        assert_eq!((told.len() as u64, f32::from_ne_bytes(told[28..32].try_into().unwrap())), (BYTES, 2.0));
        for _ in 0..60 { water.step(0.1, (640.0, 440.0), 2.0, 0.0, &bruh_figure::LOOKS[0], false); }
        assert!(water.marks.is_empty() && (water.wind - 0.35).abs() < 0.01);
    }
}
