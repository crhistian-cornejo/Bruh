//! Prints the landscapes with wgpu, out of sight, the way the figure is drawn: Metal on the Mac, Direct3D 12 on Windows. It has a
//! thread of its own; the window asks and only shows what comes back.
use super::place::{Landscape, PLACES};
use futures::channel::mpsc::UnboundedSender;
use gpui::RenderImage;
use std::{collections::VecDeque, sync::{Arc, LazyLock, OnceLock, mpsc::{Sender, channel}}, thread, time::Instant};

/// The shader, in the order one reads it.
pub const SHADER: &str = concat!(include_str!("scenes_tools.wgsl"), include_str!("scenes_grain.wgsl"), include_str!("scenes_high.wgsl"),
    include_str!("scenes_fields.wgsl"), include_str!("scenes_water.wgsl"), include_str!("scenes_night.wgsl"), include_str!("scenes_life.wgsl"));
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;
/// The moment at which what is alive begins, and the one of the still pictures.
pub const START: f32 = 40.0;
/// The shape of a printed sheet.
pub const RATIO: f32 = 1.6;
/// What is left over around a frame, in points, for the sheets to move: also where they do not, as in a card.
pub const SPARE: f32 = 14.0;
/// The part of a sheet that a frame of these points shows.
pub fn seen(w: f32, h: f32) -> (f32, f32) { let tall = (h + 2.0 * SPARE).max((w + 2.0 * SPARE) / RATIO); (w / (tall * RATIO), h / tall) }
/// The heights it prints at. The biggest is enough for a window that fills the screen: these are skies and distant hills.
const HEIGHTS: [u32; 5] = [160, 320, 640, 960, 1280];
pub fn height(needed: f32) -> u32 { HEIGHTS.into_iter().find(|h| *h as f32 >= needed * 0.9).unwrap_or(1280) }

/// Which place and in which light.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sight { pub kind: u32, pub dark: bool }
impl Sight {
    /// Keep the tree and the tower at four fifths of the frame, even on the narrow chat card.
    pub fn shift(self, width: f32) -> f32 {
        match PLACES[self.kind as usize] {
            Landscape::ChristmasEve | Landscape::Lighthouse | Landscape::Jacaranda => (1.0 - width) * 0.30,
            _ => 0.0,
        }
    }
}

/// What a new background is made of, for its opening. A wash is its two colours and how much of it there is, out of 255.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Whole { Place(Sight), Wash(u32, u32, u8) }

pub enum Job {
    /// The two still sheets, `height` pixels tall.
    Stills { ticket: u64, sight: Sight, height: u32 },
    /// What is alive, at this moment.
    Life { ticket: u64, sight: Sight, time: f32, size: (u32, u32), crop: (f32, f32) },
    /// One step of the opening: the whole picture seen through a circle. `from` and `reach` in pixels of `size`.
    Reveal { ticket: u64, what: Whole, size: (u32, u32), from: (f32, f32), reach: f32, inner: f32, outer: f32 },
    /// The small pictures of the settings, in the order they are seen: each one comes back as soon as it is printed.
    Cards { dark: bool, order: Vec<Landscape>, size: (u32, u32), crop: (f32, f32) },
    /// One of them.
    Card { dark: bool, place: Landscape, size: (u32, u32), crop: (f32, f32) },
    /// Prepares the ways of drawing before anybody waits for them.
    Warm,
    /// One picture with everything in it, for the preview and the card under the pointer. Still without a moment.
    Scene { ticket: u64, sight: Sight, calm: bool, time: Option<f32>, size: (u32, u32), crop: (f32, f32) },
    /// One moment of the sea of the welcome, with what the shader is told.
    Sea { ticket: u64, size: (u32, u32), told: Vec<u8> },
    /// One moment of the full-screen start splash silk shader.
    Splash { ticket: u64, size: (u32, u32), told: Vec<u8> },
    /// The welcome was closed: what it drew on is let go.
    #[allow(dead_code)]
    Leave,
    /// The start splash was closed: release its silk pipeline and buffer.
    LeaveSplash,
}
impl Job {
    fn name(&self) -> &'static str { match self { Job::Stills { .. } => "las hojas", Job::Life { .. } => "lo vivo", Job::Reveal { .. } => "la apertura", Job::Cards { .. } | Job::Card { .. } => "una tarjeta", Job::Scene { .. } => "la muestra", _ => "otro" } }
    /// What goes first: the small pictures wait for whatever is seen large.
    fn rank(&self) -> u8 { matches!(self, Job::Card { .. }) as u8 }
}
type Order = (Job, UnboundedSender<Done>, Instant);
/// Puts what was just asked in the queue. The small pictures go one by one, so that nothing waits for all of them.
fn queue(waiting: &mut VecDeque<Order>, (job, tell, since): Order) {
    match job {
        Job::Cards { dark, order, size, crop } => waiting.extend(order.into_iter().map(|place| (Job::Card { dark, place, size, crop }, tell.clone(), since))),
        job => waiting.push_back((job, tell, since)),
    }
}
fn next(waiting: &mut VecDeque<Order>) -> Option<Order> {
    let at = waiting.iter().enumerate().min_by_key(|(n, o)| (o.0.rank(), *n))?.0;
    waiting.remove(at)
}
pub enum Done {
    Stills { ticket: u64, far: Arc<RenderImage>, near: Arc<RenderImage>, mist: Mist },
    Life { ticket: u64, image: Arc<RenderImage> },
    Reveal { ticket: u64, image: Arc<RenderImage> },
    Card { dark: bool, place: Landscape, image: Arc<RenderImage> },
    Scene { ticket: u64, image: Arc<RenderImage> },
    /// The user's picture, ready to be put behind.
    Picture { ticket: u64, image: Arc<RenderImage>, mist: Arc<Mist> },
    #[allow(dead_code)]
    Sea { ticket: u64, image: Arc<RenderImage> },
    Splash { ticket: u64, image: Arc<RenderImage> },
    Failed(String),
}

/// One thread and one card for every backdrop there is: the big window and the small card ask the same printer.
static PRINTER: LazyLock<Sender<Order>> = LazyLock::new(|| {
    let (jobs, asked) = channel::<Order>();
    let _ = thread::Builder::new().name("paisajes".into()).spawn(move || {
        let mut press: Option<Press> = None;
        let mut waiting = VecDeque::new();
        loop {
            if waiting.is_empty() { match asked.recv() { Ok(order) => queue(&mut waiting, order), Err(_) => return } }
            while let Ok(order) = asked.try_recv() { queue(&mut waiting, order); }
            let Some((job, tell, since)) = next(&mut waiting) else { continue };
            // The card can go away (a new driver, another screen): one more try with a new one.
            for again in [false, true] {
                if press.is_none() {
                    match Press::new() { Ok(p) => press = Some(p), Err(why) => { let _ = tell.unbounded_send(Done::Failed(why)); break; } }
                }
                let begun = Instant::now();
                match press.as_mut().unwrap().work(&job, &tell) {
                    Ok(()) => { if slow_told() && since.elapsed().as_millis() > 60 { eprintln!("paisajes: {} esperó {} ms y tardó {} ms", job.name(), begun.duration_since(since).as_millis(), begun.elapsed().as_millis()); } break; }
                    Err(why) => { press = None; if again { let _ = tell.unbounded_send(Done::Failed(why)); } }
                }
            }
        }
    });
    jobs
});
/// The automatic check asks to be told of the slow ones.
fn slow_told() -> bool { std::env::var_os("BRUH_TIMES").is_some() }
/// Prepares the press once, a moment after the start: the first background a user opens then only has to be printed.
pub fn warm() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| { let (reply, _) = futures::channel::mpsc::unbounded(); ask(Job::Warm, &reply); });
}
/// Asks for a picture; it comes back to whoever asked.
pub fn ask(job: Job, reply: &UnboundedSender<Done>) { let _ = PRINTER.send((job, reply.clone(), Instant::now())); }

pub fn picture(bytes: Vec<u8>, w: u32, h: u32) -> Arc<RenderImage> {
    let image = image::RgbaImage::from_raw(w, h, bytes).expect("as many bytes as pixels");
    Arc::new(RenderImage::new(vec![image::Frame::new(image)]))
}

/// How tall the print out of focus is: there is nothing fine left in it, so it is small and costs nothing to make.
const MIST: u32 = 160;
/// A background out of focus, for behind the words: strokes are not lost among branches, and towards the corners it is still sharp.
pub struct Mist(image::RgbaImage);
impl Mist {
    pub fn of(small: image::RgbaImage) -> Mist { Mist(small) }
    /// Of a picture that is already there, as the sample of the settings.
    pub fn seen(image: &RenderImage) -> Option<Mist> {
        let size = image.size(0);
        let whole = image::RgbaImage::from_raw(size.width.0 as u32, size.height.0 as u32, image.as_bytes(0)?.to_vec())?;
        Some(Mist::of(image::imageops::thumbnail(&whole, 256, (256 * whole.height() / whole.width().max(1)).max(1))))
    }
    pub fn shape(&self) -> f32 { self.0.width() as f32 / self.0.height().max(1) as f32 }
    /// The colour at a point, from 0 to 1 across and down.
    fn at(&self, u: f32, v: f32) -> [f32; 3] {
        let (w, h) = self.0.dimensions();
        let (x, y) = ((u * w as f32 - 0.5).clamp(0.0, w as f32 - 1.0), (v * h as f32 - 0.5).clamp(0.0, h as f32 - 1.0));
        let (x0, y0) = (x as u32, y as u32);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (fx, fy) = (x.fract(), y.fract());
        [0, 1, 2].map(|k| {
            let p = |x, y| self.0.get_pixel(x, y)[k] as f32;
            (p(x0, y0) * (1.0 - fx) + p(x1, y0) * fx) * (1.0 - fy) + (p(x0, y1) * (1.0 - fx) + p(x1, y1) * fx) * fy
        })
    }
    /// It cut for a window of `inside`, whose words are around `middle`. `sheet` is the size of the print and
    /// how far it is moved, and `spare` what it goes past the edge.
    pub fn spread(&self, inside: (f32, f32), middle: f32, sheet: (f32, f32), shift: f32, spare: f32, amount: u8) -> Arc<RenderImage> {
        const STEP: f32 = 6.0;
        // Blur only the small print. The first part of the dial blends in its fine detail
        // gradually, before widening the radius far enough to soften a whole gradient.
        let strength = amount as f32 / 100.0;
        let radius = self.0.width() as f32 * (0.003 + 0.080 * strength * strength);
        let blurred = Mist(image::imageops::fast_blur(&self.0, radius));
        let opacity = 1.0 - (1.0 - strength).powi(3);
        let room = (inside.0 + spare * 2.0, inside.1 + spare * 2.0);
        let (w, h) = ((room.0 / STEP).ceil().max(2.0) as u32, (room.1 / STEP).ceil().max(2.0) as u32);
        let out = image::RgbaImage::from_fn(w, h, |x, y| {
            let at = ((x as f32 + 0.5) / w as f32 * room.0 - spare, (y as f32 + 0.5) / h as f32 * room.1 - spare);
            let c = blurred.at(0.5 + (at.0 - inside.0 / 2.0 + shift) / sheet.0, 0.5 + (at.1 - inside.1 / 2.0) / sheet.1);
            image::Rgba([c[0].round() as u8, c[1].round() as u8, c[2].round() as u8, (opacity * misty(inside, middle, at) * 255.0).round() as u8])
        });
        Arc::new(RenderImage::new(vec![image::Frame::new(out)]))
    }
}
/// How much out of focus a point of the window is: all of it around the words, and less and less towards the corners, with no edge
/// that can be seen. The bar at the side has its words too, so nothing is ever left whole.
fn misty(inside: (f32, f32), middle: f32, at: (f32, f32)) -> f32 {
    let wide = middle.min(inside.0 - middle).clamp(260.0, 680.0);
    let far = (((at.0 - middle) / wide).abs().powf(2.4) + ((at.1 - inside.1 / 2.0) / (inside.1 / 2.0)).abs().powf(2.4)).powf(1.0 / 2.4);
    let t = ((far - 0.62) / 0.78).clamp(0.0, 1.0);
    1.0 - 0.65 * t * t * (3.0 - 2.0 * t)
}

/// What the shader is told. The same order as `Look` in WGSL.
#[derive(Clone, Copy)]
struct Told { size: (u32, u32), sight: Sight, front: bool, time: f32, crop: (f32, f32), straight: bool, /** Behind words. */ calm: bool }
impl Told {
    fn bytes(&self, bare: bool) -> [u8; 48] {
        let paper = if self.calm { 2 } else if bare { 3 } else { 0 };
        let words: [u32; 12] = [(self.size.0 as f32).to_bits(), (self.size.1 as f32).to_bits(), self.sight.kind, self.sight.dark as u32, self.front as u32, self.time.to_bits(), self.crop.0.to_bits(), self.crop.1.to_bits(), self.straight as u32, self.sight.shift(self.crop.0).to_bits(), paper, PLACES[self.sight.kind as usize].haze(self.sight.dark)];
        let mut out = [0; 48];
        for (at, word) in out.chunks_exact_mut(4).zip(words) { at.copy_from_slice(&word.to_ne_bytes()); }
        out
    }
}

struct Page { size: (u32, u32), row: u32, texture: wgpu::Texture, view: wgpu::TextureView, copy: wgpu::Buffer }

/// The ways of drawing: a sheet, one over what is there, what is alive alone or over, and the circle that opens.
#[derive(Clone, Copy)]
enum Plate { Scene, Over, Life, Lit, Reveal }
/// Each way of drawing is prepared the first time it is needed, by whoever needs it: it takes up to half a second the first time in a
/// computer, so another thread goes ahead of the one that prints (`Press::warm`).
struct Plates { device: wgpu::Device, module: OnceLock<wgpu::ShaderModule>, all: [OnceLock<wgpu::RenderPipeline>; 5], layout: wgpu::BindGroupLayout, seen_layout: wgpu::BindGroupLayout }

pub struct Press {
    device: wgpu::Device, queue: wgpu::Queue,
    plates: Arc<Plates>,
    /// The still part of the last picture with everything, so that only what moves is drawn again.
    bases: Vec<((Sight, bool, (u32, u32), (u32, u32)), Page)>,
    look: wgpu::Buffer, group: wgpu::BindGroup, circle: wgpu::Buffer,
    /// The colours of the gallery without their grain: whoever asks puts the paper on it afterwards.
    pub bare: bool,
    /// The page of the living layer is kept; the rest are made and let go.
    live: Option<Page>,
    splash_page: Option<Page>,
    sea: Option<crate::scenery::sea::Sea>,
    splash: Option<crate::scenery::splash_silk::Silk>,
    /// The whole picture of the opening under way.
    whole: Option<(Whole, (u32, u32), wgpu::BindGroup)>,
}

impl Plates {
    fn get(&self, plate: Plate) -> &wgpu::RenderPipeline {
        self.all[plate as usize].get_or_init(|| {
            let module = self.module.get_or_init(|| self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("scenes.wgsl"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) }));
            let blend = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
            let (fragment, blend) = match plate { Plate::Scene => ("scene_fragment", None), Plate::Over => ("scene_fragment", blend), Plate::Life => ("life_fragment", None), Plate::Lit => ("life_fragment", blend), Plate::Reveal => ("reveal_fragment", None) };
            let groups: &[Option<&wgpu::BindGroupLayout>] = if let Plate::Reveal = plate { &[Some(&self.layout), Some(&self.seen_layout)] } else { &[Some(&self.layout)] };
            let layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, immediate_size: 0 });
            self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment), layout: Some(&layout),
                vertex: wgpu::VertexState { module, entry_point: Some("scene_vertex"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
                fragment: Some(wgpu::FragmentState { module, entry_point: Some(fragment), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: FORMAT, blend, write_mask: wgpu::ColorWrites::ALL })] }),
                multiview_mask: None, cache: None,
            })
        })
    }
}

impl Press {
    pub fn new() -> Result<Press, String> {
        let no = |e: &dyn std::fmt::Display| format!("No hay una tarjeta gráfica que dibuje los paisajes: {e}");
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::LowPower, ..Default::default() })).map_err(|e| no(&e))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { label: Some("Paisajes"), memory_hints: wgpu::MemoryHints::MemoryUsage, ..Default::default() })).map_err(|e| no(&e))?;
        let uniform = |binding, size: u64| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: std::num::NonZeroU64::new(size) }, count: None };
        let sheet = |binding| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[uniform(0, 48), wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None }] });
        let seen_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[uniform(0, 32), sheet(1)] });
        let buffer = |size| device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let (look, circle) = (buffer(48), buffer(32));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &layout, entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: look.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
        ] });
        Ok(Press { plates: Arc::new(Plates { device: device.clone(), module: OnceLock::new(), all: Default::default(), layout, seen_layout }), device, queue, bases: Vec::new(), sea: None, splash: None, look, group, circle, live: None, splash_page: None, whole: None, bare: false })
    }

    fn plate(&self, plate: Plate) -> &wgpu::RenderPipeline { self.plates.get(plate) }
    /// Prepares what is missing in a thread of its own, one after another: what is asked meanwhile goes on being printed.
    fn warm(&self) {
        let plates = self.plates.clone();
        let _ = thread::Builder::new().name("planchas".into()).spawn(move || for plate in [Plate::Scene, Plate::Over, Plate::Reveal, Plate::Life, Plate::Lit] { plates.get(plate); });
    }

    fn work(&mut self, job: &Job, tell: &UnboundedSender<Done>) -> Result<(), String> {
        let done = match *job {
            Job::Stills { ticket, sight, height } => {
                let (far, near, w, h) = self.stills(sight, height)?;
                Done::Stills { ticket, far: picture(far, w, h), near: picture(near, w, h), mist: self.mist(sight)? }
            }
            Job::Life { ticket, sight, time, size, crop } => { let (bytes, w, h) = self.alive(sight, time, size, crop)?; Done::Life { ticket, image: picture(bytes, w, h) } }
            Job::Reveal { ticket, what, size, from, reach, inner, outer } => { let (bytes, w, h) = self.opening(what, size, from, reach, inner, outer)?; Done::Reveal { ticket, image: picture(bytes, w, h) } }
            Job::Scene { ticket, sight, calm, time, size, crop } => { let (bytes, w, h) = self.whole_scene(sight, calm, time, size, crop)?; Done::Scene { ticket, image: picture(bytes, w, h) } }
            Job::Card { dark, place, size, crop } => { let (bytes, w, h) = self.card(Sight { kind: place.kind(), dark }, size, crop)?; Done::Card { dark, place, image: picture(bytes, w, h) } }
            // They come one by one, from the queue.
            Job::Cards { .. } => return Ok(()),
            Job::Warm => { self.warm(); return Ok(()); }
            Job::Sea { ticket, size, ref told } => {
                let (bytes, w, h) = self.wave(size, told)?;
                Done::Sea { ticket, image: picture(bytes, w, h) }
            }
            Job::Splash { ticket, size, ref told } => {
                let (bytes, w, h) = self.silk(size, told)?;
                Done::Splash { ticket, image: picture(bytes, w, h) }
            }
            Job::Leave => { (self.sea, self.live) = (None, None); return Ok(()); }
            Job::LeaveSplash => { (self.splash, self.splash_page) = (None, None); return Ok(()); }
        };
        let _ = tell.unbounded_send(done);
        Ok(())
    }

    /// One moment of the sea.
    pub fn wave(&mut self, size: (u32, u32), told: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
        let size = self.fits(size);
        let page = match self.live.take() { Some(p) if p.size == size => p, _ => self.page(size, wgpu::TextureUsages::empty()) };
        self.sea.get_or_insert_with(|| crate::scenery::sea::Sea::new(&self.device, FORMAT)).draw(&self.device, &self.queue, told, &page.view);
        let bytes = self.read(&page);
        self.live = Some(page);
        Ok((bytes?, size.0, size.1))
    }

    /// One moment of the start splash silk folds.
    pub fn silk(&mut self, size: (u32, u32), told: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
        let size = self.fits(size);
        let page = match self.splash_page.take() { Some(p) if p.size == size => p, _ => self.page(size, wgpu::TextureUsages::empty()) };
        self.splash.get_or_insert_with(|| crate::scenery::splash_silk::Silk::new(&self.device, FORMAT)).draw(&self.device, &self.queue, told, &page.view);
        let bytes = self.read(&page);
        self.splash_page = Some(page);
        Ok((bytes?, size.0, size.1))
    }

    /// The far sheet and the near one, with its holes and its colour not multiplied.
    pub fn stills(&mut self, sight: Sight, height: u32) -> Result<(Vec<u8>, Vec<u8>, u32, u32), String> {
        let size = self.fits(((height as f32 * RATIO).round() as u32, height));
        let page = self.page(size, wgpu::TextureUsages::empty());
        let mut both = Vec::new();
        for front in [false, true] {
            let told = Told { size, sight, front, time: START, crop: (1.0, 1.0), straight: front, calm: true };
            self.paint(&page.view, self.plate(Plate::Scene), told, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
            both.push(self.read(&page)?);
        }
        let near = both.pop().unwrap_or_default();
        Ok((both.pop().unwrap_or_default(), near, size.0, size.1))
    }
    /// The whole of it at rest, small and out of focus.
    fn mist(&mut self, sight: Sight) -> Result<Mist, String> {
        let size = ((MIST as f32 * RATIO) as u32, MIST);
        let page = self.page(size, wgpu::TextureUsages::empty());
        self.compose(sight, (1.0, 1.0), true, &page);
        Ok(Mist::of(image::RgbaImage::from_raw(size.0, size.1, self.read(&page)?).expect("as many bytes as pixels")))
    }
    pub fn alive(&mut self, sight: Sight, time: f32, size: (u32, u32), crop: (f32, f32)) -> Result<(Vec<u8>, u32, u32), String> {
        let size = self.fits(size);
        let page = match self.live.take() { Some(p) if p.size == size => p, _ => self.page(size, wgpu::TextureUsages::empty()) };
        self.paint(&page.view, self.plate(Plate::Life), Told { size, sight, front: true, time, crop, straight: true, calm: true }, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
        let bytes = self.read(&page);
        self.live = Some(page);
        Ok((bytes?, size.0, size.1))
    }
    /// Far and near together, as they are seen at rest.
    fn compose(&mut self, sight: Sight, crop: (f32, f32), calm: bool, page: &Page) {
        let told = Told { size: page.size, sight, front: false, time: START, crop, straight: false, calm };
        self.paint(&page.view, self.plate(Plate::Scene), told, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
        self.paint(&page.view, self.plate(Plate::Over), Told { front: true, ..told }, wgpu::LoadOp::Load);
    }
    pub fn card(&mut self, sight: Sight, size: (u32, u32), crop: (f32, f32)) -> Result<(Vec<u8>, u32, u32), String> {
        let size = self.fits(size);
        let page = self.page(size, wgpu::TextureUsages::empty());
        self.compose(sight, crop, false, &page);
        Ok((self.read(&page)?, size.0, size.1))
    }
    pub fn whole_scene(&mut self, sight: Sight, calm: bool, time: Option<f32>, size: (u32, u32), crop: (f32, f32)) -> Result<(Vec<u8>, u32, u32), String> {
        let size = self.fits(size);
        let key = (sight, calm, size, (crop.0.to_bits(), crop.1.to_bits()));
        // Two are kept: the preview of the settings and the card under the pointer live at once.
        let base = match self.bases.iter().position(|(k, _)| *k == key) {
            Some(at) => self.bases.remove(at).1,
            None => { let page = self.page(size, wgpu::TextureUsages::empty()); self.compose(sight, crop, calm, &page); page }
        };
        let page = self.page(size, wgpu::TextureUsages::COPY_DST);
        let mut commands = self.device.create_command_encoder(&Default::default());
        commands.copy_texture_to_texture(base.texture.as_image_copy(), page.texture.as_image_copy(), wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 });
        self.queue.submit([commands.finish()]);
        if let Some(time) = time { self.paint(&page.view, self.plate(Plate::Lit), Told { size, sight, front: true, time, crop, straight: false, calm }, wgpu::LoadOp::Load); }
        let bytes = self.read(&page);
        self.bases.insert(0, (key, base));
        self.bases.truncate(2);
        Ok((bytes?, size.0, size.1))
    }
    pub fn opening(&mut self, what: Whole, size: (u32, u32), from: (f32, f32), reach: f32, inner: f32, outer: f32) -> Result<(Vec<u8>, u32, u32), String> {
        let size = self.fits(size);
        if !self.whole.as_ref().is_some_and(|(w, s, _)| *w == what && *s == size) {
            let view = match what {
                Whole::Place(sight) => { let page = self.page(size, wgpu::TextureUsages::TEXTURE_BINDING); self.compose(sight, (1.0, 1.0), true, &page); page.view }
                Whole::Wash(top, foot, alpha) => wash(&self.device, &self.queue, top, foot, alpha),
            };
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.plates.seen_layout, entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.circle.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
            ] });
            self.whole = Some((what, size, group));
        }
        let words: [f32; 8] = [from.0, from.1, reach.max(1.0), inner, outer, 0.0, 0.0, 0.0];
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_ne_bytes()).collect();
        self.queue.write_buffer(&self.circle, 0, &bytes);
        let page = self.page(size, wgpu::TextureUsages::empty());
        let mut commands = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = begin(&mut commands, &page.view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
            pass.set_pipeline(self.plate(Plate::Reveal));
            pass.set_bind_group(0, &self.group, &[]);
            pass.set_bind_group(1, &self.whole.as_ref().unwrap().2, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([commands.finish()]);
        let bytes = self.read(&page)?;
        // Once it is fully open the big copy is not needed any more.
        if inner >= 0.79 { self.whole = None; }
        Ok((bytes, size.0, size.1))
    }

    fn fits(&self, size: (u32, u32)) -> (u32, u32) {
        let most = self.device.limits().max_texture_dimension_2d;
        (size.0.clamp(1, most), size.1.clamp(1, most))
    }
    /// Each pass is sent on its own: what the shader is told is the same buffer for all.
    fn paint(&self, view: &wgpu::TextureView, pipeline: &wgpu::RenderPipeline, told: Told, load: wgpu::LoadOp<wgpu::Color>) {
        self.queue.write_buffer(&self.look, 0, &told.bytes(self.bare));
        let mut commands = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = begin(&mut commands, view, load);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([commands.finish()]);
    }
    fn page(&self, size: (u32, u32), more: wgpu::TextureUsages) -> Page {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sheet"), size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2, format: FORMAT, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | more, view_formats: &[], texture_binding_view_dimension: None,
        });
        let row = (size.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let copy = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: row as u64 * size.1 as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        Page { size, row, view: texture.create_view(&Default::default()), texture, copy }
    }
    fn read(&self, page: &Page) -> Result<Vec<u8>, String> {
        let lost = |e: &dyn std::fmt::Display| format!("La tarjeta gráfica dejó de responder: {e}");
        let mut commands = self.device.create_command_encoder(&Default::default());
        commands.copy_texture_to_buffer(page.texture.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &page.copy, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(page.row), rows_per_image: None } }, wgpu::Extent3d { width: page.size.0, height: page.size.1, depth_or_array_layers: 1 });
        self.queue.submit([commands.finish()]);
        let (tell, told) = channel();
        page.copy.map_async(wgpu::MapMode::Read, .., move |r| { let _ = tell.send(r); });
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| lost(&e))?;
        told.recv().map_err(|e| lost(&e))?.map_err(|e| lost(&e))?;
        let mut pixels = Vec::with_capacity(page.size.0 as usize * page.size.1 as usize * 4);
        {
            let view = page.copy.get_mapped_range(..).map_err(|e| lost(&e))?;
            for row in view.chunks_exact(page.row as usize) { pixels.extend_from_slice(&row[..page.size.0 as usize * 4]); }
        }
        page.copy.unmap();
        Ok(pixels)
    }
}

fn begin<'a>(commands: &'a mut wgpu::CommandEncoder, view: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>) -> wgpu::RenderPass<'a> {
    commands.begin_render_pass(&wgpu::RenderPassDescriptor { color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })], ..Default::default() })
}

/// A colour from top to bottom, as a texture one pixel wide.
fn wash(device: &wgpu::Device, queue: &wgpu::Queue, top: u32, foot: u32, alpha: u8) -> wgpu::TextureView {
    let size = wgpu::Extent3d { width: 1, height: 256, depth_or_array_layers: 1 };
    let texture = device.create_texture(&wgpu::TextureDescriptor { label: Some("wash"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: FORMAT, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[], texture_binding_view_dimension: None });
    let pixels: Vec<u8> = (0..256).flat_map(|y| { let c = super::place::mix(top, foot, y as f64 / 255.0); [c as u8, (c >> 8) as u8, (c >> 16) as u8, alpha] }).collect();
    queue.write_texture(texture.as_image_copy(), &pixels, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: None }, size);
    texture.create_view(&Default::default())
}

#[cfg(test)]
mod tests {
    use super::{Press, SHADER, Sight, Whole, height, PLACES};
    #[test]
    fn sheets_of_the_swift_app() {
        assert_eq!([100.0, 300.0, 700.0, 1000.0, 1616.0, 5000.0].map(height), [160, 320, 640, 960, 1280, 1280]);
    }
    /// The same source on Metal and on DirectX: it parses, it is valid and it can be written for both.
    #[test]
    fn the_shader_is_good_for_both_systems() {
        let module = naga::front::wgsl::parse_str(SHADER).unwrap_or_else(|e| panic!("{}", e.emit_to_string(SHADER)));
        let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).unwrap_or_else(|e| panic!("{e:?}"));
        let mut msl = String::new();
        naga::back::msl::Writer::new(&mut msl).write(&module, &info, &Default::default(), &Default::default()).unwrap();
        let mut hlsl = String::new();
        let options = naga::back::hlsl::Options::default();
        naga::back::hlsl::Writer::new(&mut hlsl, &options, &Default::default()).write(&module, &info, None).unwrap();
        assert!(msl.len() > 1000 && hlsl.len() > 1000);
    }
    /// Whoever chose a background does not wait for the small ones, and these come in the order they are seen.
    #[test]
    fn the_large_one_goes_before_the_small_ones() {
        use super::{Job, next, queue};
        let (tell, _told) = futures::channel::mpsc::unbounded();
        let mut waiting = std::collections::VecDeque::new();
        let mut asks = |job| queue(&mut waiting, (job, tell.clone(), std::time::Instant::now()));
        asks(Job::Cards { dark: true, order: vec![PLACES[3], PLACES[1]], size: (8, 8), crop: (1.0, 1.0) });
        asks(Job::Stills { ticket: 1, sight: Sight { kind: 0, dark: true }, height: 160 });
        asks(Job::Leave);
        let order: Vec<String> = std::iter::from_fn(|| next(&mut waiting)).map(|o| match o.0 { Job::Card { place, .. } => place.name().to_owned(), job => job.name().to_owned() }).collect();
        assert_eq!(order, ["las hojas", "otro", PLACES[3].name(), PLACES[1].name()]);
    }
    /// Where the time goes, with a real card. To be read, not to pass: `cargo test times_of -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn times_of_the_press() {
        let t = std::time::Instant::now;
        let at = t(); let Ok(mut press) = Press::new() else { return }; println!("abrir la tarjeta {:?}", at.elapsed());
        for (name, plate) in [("Scene", super::Plate::Scene), ("Over", super::Plate::Over), ("Life", super::Plate::Life), ("Lit", super::Plate::Lit), ("Reveal", super::Plate::Reveal)] { let at = t(); press.plate(plate); println!("preparar {name} {:?}", at.elapsed()); }
        for round in 0..2 { let all = t(); for place in PLACES {
            let at = t(); press.card(Sight { kind: place.kind(), dark: true }, (480, 300), (1.0, 1.0)).unwrap(); println!("{round} tarjeta {} {:?}", place.name(), at.elapsed());
        } println!("{round} todas {:?}", all.elapsed()); }
        let sight = Sight { kind: 0, dark: true };
        for h in [320, 960, 1280] { let at = t(); press.stills(sight, h).unwrap(); println!("hojas de {h} {:?}", at.elapsed()); }
        for _ in 0..3 { let at = t(); press.whole_scene(sight, true, Some(41.0), (1700, 340), (1.0, 0.5)).unwrap(); println!("muestra {:?}", at.elapsed()); }
    }
    /// With a real card: every one prints something; a scene has something alive, and a gradient nothing. Skipped where there is no card.
    #[test]
    fn every_place_prints() {
        let Ok(mut press) = Press::new() else { return };
        for place in PLACES {
            let kind = place.kind();
            for dark in [true, false] {
                let sight = Sight { kind, dark };
                let (bytes, w, h) = press.card(sight, (96, 60), (1.0, 1.0)).unwrap();
                assert_eq!(bytes.len(), (w * h * 4) as usize);
                assert!(bytes.chunks(4).any(|p| p[..3] != bytes[..3]), "{kind} {dark}");
                let (life, ..) = press.alive(sight, 47.3, (320, 200), (1.0, 1.0)).unwrap();
                assert_eq!(life.chunks(4).any(|p| p[3] > 0), !place.gradient(), "what is alive in {kind} {dark}");
            }
        }
        // The circle reaches a third past the farthest corner, as the window asks for it.
        for what in [Whole::Place(Sight { kind: 0, dark: true }), Whole::Wash(0xFF0000, 0x0000FF, 255)] {
            let (shut, ..) = press.opening(what, (64, 40), (32.0, 20.0), 49.0, 0.0, 0.06).unwrap();
            let (open, ..) = press.opening(what, (64, 40), (32.0, 20.0), 49.0, 0.8, 1.0).unwrap();
            assert!(shut[3] == 0 && open[3] == 255, "{what:?}");
        }
        // Red at the top, blue at the foot, in the order GPUI wants them.
        let (all, ..) = press.opening(Whole::Wash(0xFF0000, 0x0000FF, 255), (64, 40), (32.0, 20.0), 49.0, 0.8, 1.0).unwrap();
        assert!(all[2] > 230 && all[0] < 25 && all[all.len() - 4] > 230);
    }
    /// What is behind the words of a place before the veil, with what moves in it at three moments. What a letter covers is averaged:
    /// the grain is finer than its strokes.
    fn behind_words(press: &mut Press, place: super::super::place::Landscape, dark: bool) -> Vec<u32> {
        const W: u32 = 360;
        const H: u32 = 224;
        const SIDE: usize = 4;
        let sight = Sight { kind: place.kind(), dark };
        let page = press.page((W, H), wgpu::TextureUsages::empty());
        press.compose(sight, (1.0, 1.0), true, &page);
        let still = press.read(&page).unwrap();
        let mut all = vec![];
        for time in [41.0, 53.7, 88.2] {
            let (life, ..) = press.alive(sight, time, (W, H), (1.0, 1.0)).unwrap();
            for y in (0..H as usize).step_by(SIDE) { for x in (0..W as usize).step_by(SIDE) {
                let mut sum = [0.0f64; 3];
                for (dx, dy) in (0..SIDE * SIDE).map(|n| (n % SIDE, n / SIDE)) {
                    let at = ((y + dy) * W as usize + x + dx) * 4;
                    let a = life[at + 3] as f64 / 255.0;
                    for c in 0..3 { sum[c] += still[at + c] as f64 * (1.0 - a) + life[at + c] as f64 * a; }
                }
                let [b, g, r] = sum.map(|v| (v / (SIDE * SIDE) as f64).round() as u32);
                all.push(r << 16 | g << 8 | b);
            } }
        }
        all
    }
    /// Whatever is chosen, and with the backdrop at its strongest, the words of the chat, its greys and its links stand out from it.
    #[test]
    fn words_can_be_read_over_every_place() {
        use super::super::place::{contrast, light, mix};
        let Ok(mut press) = Press::new() else { return };
        let mut poor = vec![];
        for place in PLACES { for dark in [true, false] {
            let behind = behind_words(&mut press, place, dark);
            let ink = if dark { 0xECECEC } else { 0x1B1B1B };
            for reading in [0.0, 1.0] {
                let over = place.focus(dark, 0.0, reading).a as f64;
                let under: Vec<u32> = behind.iter().map(|b| mix(*b, place.haze(dark), over)).collect();
                let worst = |strength: f64| under.iter().map(|u| contrast(mix(*u, ink, strength), *u)).fold(f64::MAX, f64::min);
                let (whole, faint) = (worst(1.0), worst(super::super::GREYS.1 as f64));
                if whole < 6.0 || faint < 4.5 { poor.push(format!("{place:?} {dark} {reading}: {whole:.1} {faint:.1}")); }
                let far = under.iter().map(|u| light(*u)).fold(if dark { 0.0 } else { 1.0 }, if dark { f64::max } else { f64::min });
                let reach = light(place.reach(dark));
                let outside = if dark { far > reach } else { far < reach };
                if outside { poor.push(format!("{place:?} {dark} {reading}: {far:.3} is past its reach, {reach:.3}")); }
            }
        } }
        assert!(poor.is_empty(), "{}", poor.join("\n"));
    }
    #[test]
    fn stronger_blur_spreads_an_edge_further() {
        let mist = super::Mist::of(image::RgbaImage::from_fn(256, 160, |x, _| {
            let v = if x < 128 { 0 } else { 255 };
            image::Rgba([v, v, v, 255])
        }));
        let edge = |amount| {
            let size = (1536.0, 960.0);
            let image = mist.spread(size, 768.0, size, 0.0, 0.0, amount);
            let i = (80 * 256 + 118) * 4;
            let bytes = image.as_bytes(0).unwrap();
            (bytes[i], bytes[i + 3])
        };
        let (low, mid, high) = (edge(10), edge(50), edge(100));
        assert!(low.0 < mid.0 && mid.0 < high.0, "{low:?} {mid:?} {high:?}");
        assert!(low.1 < mid.1 && mid.1 < high.1 && high.1 == 255);
    }
    #[test]
    fn it_is_out_of_focus_where_the_words_are() {
        for (inside, middle) in [((1180.0, 760.0), 711.0), ((640.0, 720.0), 440.0), ((2200.0, 1300.0), 1220.0)] {
            let at = |x: f32, y: f32| super::misty(inside, middle, (x, y));
            assert!(at(middle, inside.1 / 2.0) == 1.0 && at(middle + 120.0, inside.1 * 0.3) > 0.9);
            assert!(at(inside.0, 0.0) < 0.6 && at(0.0, inside.1) >= 0.34);
        }
    }
    /// Hovering the same place must not give the sample behind text the unfiltered card from the cache.
    #[test]
    fn preview_keeps_its_contrast_after_hover() {
        use super::super::place::{light, mix};
        let Ok(mut press) = Press::new() else { return };
        let size = (208, 72);
        let crop = super::seen(size.0 as f32, size.1 as f32);
        for place in PLACES { for dark in [true, false] {
            let sight = Sight { kind: place.kind(), dark };
            let time = (!place.gradient()).then_some(53.7);
            press.whole_scene(sight, false, time, size, crop).unwrap();
            let (image, ..) = press.whole_scene(sight, true, time, size, crop).unwrap();
            let veil = place.focus(dark, 0.0, 1.0).a as f64;
            let limit = light(place.reach(dark));
            for pixel in image.chunks_exact(4) {
                let rgb = u32::from_le_bytes([pixel[0], pixel[1], pixel[2], 0]);
                let value = light(mix(rgb, place.haze(dark), veil));
                assert!(if dark { value <= limit } else { value >= limit }, "{place:?} {dark}: {value:.3}");
            }
        } }
    }
}
