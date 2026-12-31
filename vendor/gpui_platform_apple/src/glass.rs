//! Bruh: frosted boxes and fading edges. GPUI has neither, so the app paints an invisible quad with a mark in its border
//! colour (app/src/frost.rs) and the renderer, on reaching it, stops the pass, copies what is drawn so far and draws it back
//! changed. Frosting is adapted from Monocode; its fade kept the whole list twice, this one only the two bands that fade.

use super::{MetalRenderer, build_pipeline_state};
use anyhow::{Context as _, Result};
use gpui::{DevicePixels, Quad, ScaledPixels, Size};
use objc2::{
    msg_send,
    rc::{Allocated, Retained},
    runtime::{AnyClass, AnyObject, ProtocolObject},
};
use objc2_metal::{
    MTLBlitCommandEncoder, MTLCommandBuffer, MTLCommandEncoder, MTLDevice, MTLLibrary,
    MTLOrigin, MTLPixelFormat, MTLPrimitiveType, MTLRenderCommandEncoder, MTLRenderPipelineState,
    MTLSize, MTLStorageMode, MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
};
use std::ptr::NonNull;

#[link(name = "MetalPerformanceShaders", kind = "framework")]
unsafe extern "C" {}

/// The marks, the same numbers as in app/src/frost.rs: the hue says which, saturation and lightness carry two lengths in
/// device pixels, over `STEP`.
const FROST: f32 = 0.707_106_77;
const FROST_END: f32 = 0.577_215_66;
const REVEAL: f32 = 0.618_034;
const FADE_BEGIN: f32 = 0.271_828;
const FADE_END: f32 = 0.314_159;
/// The same fade at the left and the right, for a row that goes on sideways.
const FADE_ASIDE: f32 = 0.291_828;
/// A wave: strength (and which way, over a half) in the saturation, where its middle is in the lightness.
const SWELL: f32 = 0.414_213_57;
/// The light of a field being written in, by day and by night, and its closing sweep. The saturation carries the corner
/// radius in whole device pixels plus an eighth of the scale; the lightness, the seconds (or how far the sweep is); the fill,
/// the colour and its strength.
const GLOW: f32 = 0.161_803;
const GLOW_DARK: f32 = 0.261_803;
const SWEEP: f32 = 0.141_421;
const SWEEP_DARK: f32 = 0.241_421;
/// The light of a message that goes up over a chat, and of an answer that comes down. The saturation carries how far it is in
/// `STRIDE` steps plus an eighth of the scale; the lightness, where its middle is; the fill, the colour and its strength.
const BEAM: f32 = 0.361_803;
const BEAM_DOWN: f32 = 0.461_803;
const STRIDE: f32 = 65536.;
/// Bruh: the water that fills a field, by day and by night. The saturation carries the corner and the scale as the glow does; the
/// lightness, how far its waves have gone; the fill, how rough it is, where the pointer pushes it and how much, and how full it is.
const WATER: f32 = 0.131_421;
const WATER_DARK: f32 = 0.231_421;
const STEP: f32 = 4096.;

#[derive(Clone, Copy)]
pub(super) enum Mark {
    /// What is behind is copied here, before the box's shadow, and drawn back inside the box at `FrostEnd`.
    /// `own`: the blur takes in nothing outside the box, and repeats its edge instead.
    FrostBegin { sigma: f32, own: bool },
    FrostEnd { radius: f32, saturation: f32 },
    /// `top` and `bottom` are the left and the right when it goes `aside`.
    FadeBegin { top: f32, bottom: f32, aside: bool },
    FadeEnd,
    /// A front that bends what is under it as it goes by. It needs no pair: it bends what is drawn so far.
    Swell { strength: f32, middle: f32 },
    /// Light inside a rounded box, blended over what is there: it copies nothing.
    Glow { radius: f32, scale: f32, time: f32, dark: bool, sweep: bool },
    /// The light of a message going over a chat, blended as the glow is.
    Beam { at: f32, scale: f32, middle: f32, down: bool },
    /// Bruh: water inside a box and a little over its top, blended as the glow is.
    Water { radius: f32, scale: f32, phase: f32, dark: bool, told: [f32; 4] },
}

pub(super) fn mark(quad: &Quad) -> Option<Mark> {
    let color = quad.border_color;
    // Under an element with no opacity the fill has none either, and nothing is to be done.
    if color.a != 0. || quad.background.as_solid().is_none_or(|fill| fill.a <= 0.) {
        return None;
    }
    let (a, b) = (color.s * STEP, color.l * STEP);
    match color.h {
        h if h == FROST => Some(Mark::FrostBegin { sigma: b, own: a > 0. }),
        h if h == FROST_END => Some(Mark::FrostEnd { radius: crate::corners::radius(a, quad.bounds), saturation: color.l * 16. }),
        // Negative radii select the full-window reveal. Its two slots carry progress and dimming.
        h if h == REVEAL => Some(Mark::FrostEnd { radius: -1. - color.s, saturation: color.l }),
        h if h == FADE_BEGIN || h == FADE_ASIDE => Some(Mark::FadeBegin { top: a, bottom: b, aside: h == FADE_ASIDE }),
        h if h == FADE_END => Some(Mark::FadeEnd),
        h if h == SWELL => Some(Mark::Swell { strength: if color.s >= 0.5 { -(color.s - 0.5) * STEP } else { a }, middle: color.l }),
        h if h == GLOW || h == GLOW_DARK || h == SWEEP || h == SWEEP_DARK => Some(Mark::Glow {
            radius: crate::corners::radius(color.s.floor(), quad.bounds), scale: (color.s.fract() * 8.).max(0.5), time: color.l,
            dark: h == GLOW_DARK || h == SWEEP_DARK, sweep: h == SWEEP || h == SWEEP_DARK,
        }),
        h if h == WATER || h == WATER_DARK => quad.background.as_solid().map(|f| Mark::Water {
            radius: crate::corners::radius(color.s.floor(), quad.bounds), scale: (color.s.fract() * 8.).max(0.5), phase: color.l,
            dark: h == WATER_DARK, told: [f.h, f.s, f.l, f.a],
        }),
        h if h == BEAM || h == BEAM_DOWN => Some(Mark::Beam {
            at: color.s.floor() / STRIDE, scale: (color.s.fract() * 8.).max(0.5), middle: color.l, down: h == BEAM_DOWN,
        }),
        _ => None,
    }
}

/// What the glow's shader is told: the box, where it is clipped, the viewport with radius and scale, the colour and the rest.
fn glow_params(quad: &Quad, radius: f32, scale: f32, time: f32, dark: bool, sweep: bool, viewport: [f32; 2]) -> [[f32; 4]; 5] {
    let (b, c) = (quad.bounds, quad.content_mask.bounds);
    let colour: gpui::Rgba = quad.background.as_solid().unwrap_or_default().into();
    [
        [b.origin.x.0, b.origin.y.0, b.size.width.0, b.size.height.0],
        [c.origin.x.0, c.origin.y.0, c.size.width.0, c.size.height.0],
        [viewport[0], viewport[1], radius, scale],
        [colour.r, colour.g, colour.b, colour.a],
        [time, if dark { 1. } else { 0. }, if sweep { 1. } else { 0. }, 0.],
    ]
}

/// Bruh: what the shader is told of the water: the box, where it is clipped, the viewport with radius and scale, what the fill carried and
/// how far the waves have gone.
fn water_params(quad: &Quad, radius: f32, scale: f32, phase: f32, dark: bool, told: [f32; 4], viewport: [f32; 2]) -> [[f32; 4]; 5] {
    let (b, c) = (quad.bounds, quad.content_mask.bounds);
    [
        [b.origin.x.0, b.origin.y.0, b.size.width.0, b.size.height.0],
        [c.origin.x.0, c.origin.y.0, c.size.width.0, c.size.height.0],
        [viewport[0], viewport[1], radius, scale],
        told,
        [phase, if dark { 1. } else { 0. }, 0., 2.],
    ]
}

/// What the shader is told of the light of a message in a chat: the chat, the middle and the half sizes of the round light, the
/// viewport with how far the veil goes above and below its brightest line, the colour with its strength, and where that line is.
fn beam_params(quad: &Quad, at: f32, scale: f32, middle: f32, down: bool, viewport: [f32; 2]) -> [[f32; 4]; 5] {
    let b = quad.bounds;
    let (x, top, w, h) = (b.origin.x.0, b.origin.y.0, b.size.width.0, b.size.height.0);
    let mix = |from: f32, to: f32| from + (to - from) * at;
    let tall = (h * 0.6).clamp(260. * scale, 620. * scale);
    let (wide, y, line, above, below, veil) = if down {
        // From behind the header, opening as it comes down, and gone before the field.
        let y = mix(-tall * 0.2, h * 0.72);
        (w * mix(0.55, 1.5), y, y + tall * 0.1, y + tall * 0.1, tall * 0.3, 0.11)
    } else {
        // From half under the field to its middle on the upper edge, with a trail behind.
        let y = mix(h + tall * 0.12, 0.);
        (w * mix(0.7, 1.7), y, y, tall * 0.3, h * 0.45 * (at * 3.).min(1.), 0.10)
    };
    let colour: gpui::Rgba = quad.background.as_solid().unwrap_or_default().into();
    [
        [x, top, w, h],
        [x + w * middle, top + y, wide / 2., tall / 2.],
        [viewport[0], viewport[1], above.max(1.), below.max(1.)],
        [colour.r, colour.g, colour.b, colour.a],
        [top + line, veil, 0., 1.],
    ]
}

/// Left, top, right, bottom, in whole device pixels.
#[derive(Clone, Copy, PartialEq)]
struct Area {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl Area {
    fn new(x0: f32, y0: f32, x1: f32, y1: f32, viewport: Size<DevicePixels>) -> Option<Self> {
        let (w, h) = (i32::from(viewport.width) as f32, i32::from(viewport.height) as f32);
        let area = Area { x0: x0.floor().max(0.), y0: y0.floor().max(0.), x1: x1.ceil().min(w), y1: y1.ceil().min(h) };
        (area.x1 - area.x0 >= 1. && area.y1 - area.y0 >= 1.).then_some(area)
    }
    fn rect(&self) -> [f32; 4] {
        [self.x0, self.y0, self.x1 - self.x0, self.y1 - self.y0]
    }
    fn size(&self) -> (usize, usize) {
        ((self.x1 - self.x0) as usize, (self.y1 - self.y0) as usize)
    }
}

type Texture = Retained<ProtocolObject<dyn MTLTexture>>;

/// A band of a fading list, as it was before the list was drawn and after.
struct Band {
    area: Area,
    before: Texture,
    after: Texture,
}

/// A mark that waits for its pair.
enum Open {
    Frost { bounds: gpui::Bounds<ScaledPixels>, area: Area, soft: Texture },
    Fade { bounds: gpui::Bounds<ScaledPixels>, edges: [f32; 4], aside: bool, bands: Vec<Band> },
}

impl Open {
    fn matches(&self, mark: Mark, of: gpui::Bounds<ScaledPixels>) -> bool {
        match self {
            Open::Frost { bounds, .. } => matches!(mark, Mark::FrostEnd { .. }) && *bounds == of,
            Open::Fade { bounds, .. } => matches!(mark, Mark::FadeEnd) && *bounds == of,
        }
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Frost,
    Fade,
    Swell,
}

/// What to draw back once the pass resumes: a rectangle, three vectors for the shader, and the two textures it mixes.
pub(super) struct Patch {
    kind: Kind,
    params: [[f32; 4]; 3],
    textures: [Texture; 2],
}

pub(super) struct Glass {
    frost: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    fade: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    swell: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    glow: Retained<ProtocolObject<dyn MTLRenderPipelineState>>,
    kernels: Vec<(f32, Retained<AnyObject>)>,
    /// Textures of the last frame with marks, and those taken in this one.
    spare: Vec<(Texture, bool)>,
    taken: Vec<(Texture, bool)>,
    open: Vec<Open>,
}

impl Glass {
    pub(super) fn new(device: &ProtocolObject<dyn MTLDevice>, library: &ProtocolObject<dyn MTLLibrary>) -> Result<Self> {
        // Blending is off: both replace what is there with a mix of it.
        let pipeline = |label, fragment| {
            build_pipeline_state(device, library, label, "glass_vertex", fragment, MTLPixelFormat::BGRA8Unorm, false)
        };
        Ok(Self {
            frost: pipeline("frost", "frost_fragment")?,
            fade: pipeline("fade", "fade_fragment")?,
            swell: pipeline("swell", "swell_fragment")?,
            glow: build_pipeline_state(device, library, "glow", "glow_vertex", "glow_fragment", MTLPixelFormat::BGRA8Unorm, true)?,
            kernels: Vec::new(),
            spare: Vec::new(),
            taken: Vec::new(),
            open: Vec::new(),
        })
    }

    /// Textures not asked for in the frame that just ended are let go.
    pub(super) fn end_frame(&mut self) {
        self.spare = std::mem::take(&mut self.taken);
        self.open.clear();
    }

    /// Does what `quad`'s mark asks of the target, between two passes. Returns what must be drawn in the next one.
    pub(super) fn apply(
        &mut self,
        mark: Mark,
        quad: &Quad,
        device: &ProtocolObject<dyn MTLDevice>,
        commands: &ProtocolObject<dyn MTLCommandBuffer>,
        target: &ProtocolObject<dyn MTLTexture>,
        viewport: Size<DevicePixels>,
    ) -> Result<Vec<Patch>> {
        // Both stop where the quad is clipped, so a box under a header does not frost or fade the header.
        let seen = quad.bounds.intersect(&quad.content_mask.bounds);
        let (x0, y0) = (seen.origin.x.0, seen.origin.y.0);
        let (x1, y1) = (x0 + seen.size.width.0, y0 + seen.size.height.0);
        let size = [i32::from(viewport.width) as f32, i32::from(viewport.height) as f32];
        match mark {
            Mark::FrostBegin { sigma, own } => {
                if seen.size.width.0 <= 0. || seen.size.height.0 <= 0. || sigma <= 0. {
                    return Ok(Vec::new());
                }
                // The gaussian reaches about three sigmas, so that much around the box is copied too.
                let bleed = if own { 0. } else { (sigma * 3.).ceil() + 2. };
                let Some(area) = Area::new(x0 - bleed, y0 - bleed, x1 + bleed, y1 + bleed, viewport) else {
                    return Ok(Vec::new());
                };
                let (behind, soft) = (self.texture(device, area, false)?, self.texture(device, area, true)?);
                copy(commands, target, area, &behind)?;
                let kernel = self.kernel(device, sigma)?;
                // SAFETY: an MPSUnaryImageKernel encoding between two live textures of the same size and format.
                unsafe {
                    let _: () = msg_send![&*kernel, encodeToCommandBuffer: commands, sourceTexture: &*behind, destinationTexture: &*soft];
                }
                self.open.push(Open::Frost { bounds: quad.bounds, area, soft });
                Ok(Vec::new())
            }
            Mark::FrostEnd { radius, saturation } => {
                let Some(at) = self.open.iter().rposition(|open| open.matches(mark, quad.bounds)) else {
                    return Ok(Vec::new());
                };
                let Open::Frost { area, soft, .. } = self.open.remove(at) else {
                    return Ok(Vec::new());
                };
                // With the shadow in it now: it stays outside the box, as in CSS and SwiftUI.
                let sharp = self.texture(device, area, false)?;
                copy(commands, target, area, &sharp)?;
                let rect = quad.bounds;
                Ok(vec![Patch {
                    kind: Kind::Frost,
                    params: [
                        [rect.origin.x.0, rect.origin.y.0, rect.size.width.0, rect.size.height.0],
                        area.rect(),
                        [size[0], size[1], radius, saturation],
                    ],
                    textures: [sharp, soft],
                }])
            }
            Mark::FadeBegin { top, bottom, aside } => {
                let mut bands = Vec::new();
                let (from, to) = if aside { (x0, x1) } else { (y0, y1) };
                let height = to - from;
                // The two bands never cross, however short the box.
                let fit = if top + bottom > height { height.max(0.) / (top + bottom) } else { 1. };
                let (top, bottom) = (top * fit, bottom * fit);
                for (band, a, b) in [(top, from, from + top), (bottom, to - bottom, to)] {
                    if band <= 0. {
                        continue;
                    }
                    if let Some(area) = if aside { Area::new(a, y0, b, y1, viewport) } else { Area::new(x0, a, x1, b, viewport) } {
                        let (before, after) = (self.texture(device, area, false)?, self.texture(device, area, false)?);
                        copy(commands, target, area, &before)?;
                        bands.push(Band { area, before, after });
                    }
                }
                self.open.push(Open::Fade { bounds: quad.bounds, edges: [from, to, top, bottom], aside, bands });
                Ok(Vec::new())
            }
            Mark::FadeEnd => {
                // Two lists side by side open before either closes, so the pair is found by its box.
                let Some(at) = self.open.iter().rposition(|open| open.matches(mark, quad.bounds)) else {
                    return Ok(Vec::new());
                };
                let Open::Fade { edges, aside, bands, .. } = self.open.remove(at) else {
                    return Ok(Vec::new());
                };
                bands
                    .into_iter()
                    .map(|band| {
                        copy(commands, target, band.area, &band.after)?;
                        Ok(Patch {
                            kind: Kind::Fade,
                            params: [band.area.rect(), edges, [size[0], size[1], if aside { 1. } else { 0. }, 0.]],
                            textures: [band.before, band.after],
                        })
                    })
                    .collect()
            }
            // Drawn straight into the pass, with `glow` below.
            Mark::Glow { .. } | Mark::Beam { .. } | Mark::Water { .. } => Ok(Vec::new()),
            Mark::Swell { strength, middle } => {
                let Some(area) = Area::new(x0, y0, x1, y1, viewport) else {
                    return Ok(Vec::new());
                };
                let under = self.texture(device, area, false)?;
                copy(commands, target, area, &under)?;
                let band = quad.bounds;
                Ok(vec![Patch {
                    kind: Kind::Swell,
                    params: [area.rect(), [band.origin.x.0, band.origin.y.0, band.size.width.0, band.size.height.0], [size[0], size[1], strength, middle]],
                    textures: [under.clone(), under],
                }])
            }
        }
    }

    /// Draws a glow where the pass is: nothing is copied and no encoder is ended.
    pub(super) fn glow(&self, mark: Mark, quad: &Quad, viewport: Size<DevicePixels>, encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>) {
        let size = [i32::from(viewport.width) as f32, i32::from(viewport.height) as f32];
        let params = match mark {
            Mark::Glow { radius, scale, time, dark, sweep } => glow_params(quad, radius, scale, time, dark, sweep, size),
            Mark::Beam { at, scale, middle, down } => beam_params(quad, at, scale, middle, down, size),
            Mark::Water { radius, scale, phase, dark, told } => water_params(quad, radius, scale, phase, dark, told, size),
            _ => return,
        };
        encoder.setRenderPipelineState(&self.glow);
        let bytes = NonNull::from(&params).cast();
        let len = std::mem::size_of_val(&params);
        // SAFETY: Metal copies the five vectors, which match the shaders' `constant float4 *` argument.
        unsafe {
            encoder.setVertexBytes_length_atIndex(bytes, len, 0);
            encoder.setFragmentBytes_length_atIndex(bytes, len, 0);
            encoder.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::TriangleStrip, 0, 4);
        }
    }

    pub(super) fn draw(&self, patch: &Patch, encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>) {
        encoder.setRenderPipelineState(match patch.kind { Kind::Frost => &self.frost, Kind::Fade => &self.fade, Kind::Swell => &self.swell });
        let bytes = NonNull::from(&patch.params).cast();
        let len = std::mem::size_of_val(&patch.params);
        // SAFETY: Metal copies the three vectors, which match the shaders' `constant float4 *` argument.
        unsafe {
            encoder.setVertexBytes_length_atIndex(bytes, len, 0);
            encoder.setFragmentBytes_length_atIndex(bytes, len, 0);
            encoder.setFragmentTexture_atIndex(Some(&patch.textures[0]), 0);
            encoder.setFragmentTexture_atIndex(Some(&patch.textures[1]), 1);
            encoder.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::TriangleStrip, 0, 4);
        }
    }

    fn texture(&mut self, device: &ProtocolObject<dyn MTLDevice>, area: Area, written: bool) -> Result<Texture> {
        let (width, height) = area.size();
        let at = self.spare.iter().position(|(t, w)| *w == written && t.width() == width && t.height() == height);
        let texture = match at {
            Some(at) => self.spare.swap_remove(at).0,
            None => {
                let descriptor = MTLTextureDescriptor::new();
                // SAFETY: no larger than the drawable, which the device supports.
                unsafe {
                    descriptor.setWidth(width);
                    descriptor.setHeight(height);
                }
                descriptor.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
                descriptor.setUsage(if written { MTLTextureUsage::ShaderRead | MTLTextureUsage::ShaderWrite } else { MTLTextureUsage::ShaderRead });
                descriptor.setStorageMode(MTLStorageMode::Private);
                device.newTextureWithDescriptor(&descriptor).context("allocating a glass texture")?
            }
        };
        self.taken.push((texture.clone(), written));
        Ok(texture)
    }

    /// `MPSImageGaussianBlur` for `sigma` device pixels, kept for the next frames.
    fn kernel(&mut self, device: &ProtocolObject<dyn MTLDevice>, sigma: f32) -> Result<Retained<AnyObject>> {
        if let Some((_, kernel)) = self.kernels.iter().find(|(s, _)| *s == sigma) {
            return Ok(kernel.clone());
        }
        let class = AnyClass::get(c"MPSImageGaussianBlur").context("no MPSImageGaussianBlur")?;
        // SAFETY: the class's designated initializer; the edge mode is the NSUInteger MPSImageEdgeModeClamp, so the
        // blur near the window's edge does not take in black.
        let kernel = unsafe {
            let new: Allocated<AnyObject> = msg_send![class, alloc];
            let kernel: Option<Retained<AnyObject>> = msg_send![new, initWithDevice: device, sigma: sigma];
            let kernel = kernel.context("creating the blur")?;
            let _: () = msg_send![&*kernel, setEdgeMode: 1usize];
            kernel
        };
        if self.kernels.len() >= 4 {
            self.kernels.remove(0);
        }
        self.kernels.push((sigma, kernel.clone()));
        Ok(kernel)
    }
}

fn copy(
    commands: &ProtocolObject<dyn MTLCommandBuffer>,
    from: &ProtocolObject<dyn MTLTexture>,
    area: Area,
    to: &ProtocolObject<dyn MTLTexture>,
) -> Result<()> {
    let blit = commands.blitCommandEncoder().context("creating blit encoder")?;
    let (width, height) = area.size();
    // SAFETY: the area was clipped to the viewport, which is the target's size, and `to` has the area's size.
    unsafe {
        blit.copyFromTexture_sourceSlice_sourceLevel_sourceOrigin_sourceSize_toTexture_destinationSlice_destinationLevel_destinationOrigin(
            from,
            0,
            0,
            MTLOrigin { x: area.x0 as usize, y: area.y0 as usize, z: 0 },
            MTLSize { width, height, depth: 1 },
            to,
            0,
            0,
            MTLOrigin { x: 0, y: 0, z: 0 },
        );
    }
    blit.endEncoding();
    Ok(())
}

impl MetalRenderer {
    /// Bruh: the layer's drawable must be readable where something is to be copied from it. Left unreadable, which is
    /// cheaper to present, in windows that never frost or fade.
    pub(super) fn readable_if_marked(&self, scene: &gpui::Scene) {
        if let Some(layer) = &self.layer
            && layer.framebufferOnly()
            && scene.quads.iter().any(|quad| mark(quad).is_some_and(|m| !matches!(m, Mark::Glow { .. } | Mark::Beam { .. } | Mark::Water { .. })))
        {
            layer.setFramebufferOnly(false);
        }
    }
}
