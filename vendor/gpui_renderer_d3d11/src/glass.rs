//! Bruh: frosted boxes and fading edges, as in the Metal renderer (gpui_platform_apple/src/glass.rs). The app paints an
//! invisible quad with a mark in its border colour (app/src/frost.rs); on reaching it, what is drawn so far is copied and
//! drawn back changed. Metal has a gaussian of its own; here it is two passes of a shader, adapted from Monocode.

use anyhow::{Context as _, Result};
use gpui::{Bounds, Quad, ScaledPixels};
use windows::Win32::Graphics::{
    Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
    Direct3D11::{
        D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BOX, D3D11_DEPTH_STENCIL_DESC,
        D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_FLOAT32_MAX, D3D11_SAMPLER_DESC, D3D11_TEXTURE_ADDRESS_CLAMP,
        D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_VIEWPORT, ID3D11BlendState, ID3D11Buffer,
        ID3D11DepthStencilState, ID3D11DepthStencilView, ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader,
        ID3D11RenderTargetView, ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
    },
    Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC},
};

use super::shader_resources::{ShaderModule, ShaderStage, shader_bytes};
use super::{create_blend_state, create_constant_buffer, create_fragment_shader, create_opaque_blend_state, create_vertex_shader, update_buffer};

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
/// A wide blur is done on a copy shrunk by up to this much, which bounds the shaders' loops.
const SHRINK: f32 = 8.;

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

/// Left, top, right, bottom, in whole pixels of the target.
#[derive(Clone, Copy)]
struct Area {
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
}

impl Area {
    fn new(x0: f32, y0: f32, x1: f32, y1: f32, target: &D3D11_VIEWPORT) -> Option<Self> {
        let area = Area {
            x0: x0.floor().max(0.) as u32,
            y0: y0.floor().max(0.) as u32,
            x1: x1.ceil().min(target.Width).max(0.) as u32,
            y1: y1.ceil().min(target.Height).max(0.) as u32,
        };
        (area.x1 > area.x0 && area.y1 > area.y0).then_some(area)
    }
    fn size(&self) -> (u32, u32) {
        (self.x1 - self.x0, self.y1 - self.y0)
    }
    fn rect(&self) -> [f32; 4] {
        let (width, height) = self.size();
        [self.x0 as f32, self.y0 as f32, width as f32, height as f32]
    }
}

#[derive(Clone)]
struct Scratch {
    texture: ID3D11Texture2D,
    view: Option<ID3D11ShaderResourceView>,
    target: Option<ID3D11RenderTargetView>,
    size: (u32, u32),
}

struct Band {
    area: Area,
    before: Scratch,
    after: Scratch,
}

/// A mark that waits for its pair.
enum Open {
    /// `across` is the copy, shrunk by `by` and blurred across.
    Frost { bounds: Bounds<ScaledPixels>, area: Area, across: Scratch, sigma: f32, by: f32 },
    Fade { bounds: Bounds<ScaledPixels>, edges: [f32; 4], aside: bool, bands: Vec<Band> },
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GlassParams {
    rect: [f32; 4],
    area: [f32; 4],
    target: [f32; 4],
    /// Frost: saturation, how much the copy was shrunk, and the shrunk size.
    more: [f32; 4],
    /// Glow: the time or how far the sweep is, whether it is dark, and which.
    extra: [f32; 4],
}

/// What is being drawn into.
pub(super) struct Canvas<'a> {
    pub(super) device: &'a ID3D11Device,
    pub(super) context: &'a ID3D11DeviceContext,
    pub(super) texture: &'a ID3D11Texture2D,
    pub(super) view: &'a Option<ID3D11RenderTargetView>,
    pub(super) depth: &'a Option<ID3D11DepthStencilView>,
    pub(super) viewport: D3D11_VIEWPORT,
}

struct Shaders {
    vertex: ID3D11VertexShader,
    fragment: ID3D11PixelShader,
}

pub(super) struct Glass {
    shrink: Shaders,
    blur: Shaders,
    frost: Shaders,
    fade: Shaders,
    swell: Shaders,
    glow: Shaders,
    /// Source over, for what is added to the picture instead of replacing it.
    over: ID3D11BlendState,
    params: Option<ID3D11Buffer>,
    sampler: Option<ID3D11SamplerState>,
    overwrite: ID3D11BlendState,
    no_depth: ID3D11DepthStencilState,
    /// Textures of the last frame with marks, and those taken in this one.
    spare: Vec<Scratch>,
    taken: Vec<Scratch>,
    open: Vec<Open>,
}

impl Glass {
    pub(super) fn new(device: &ID3D11Device) -> Result<Self> {
        let shaders = |module| -> Result<Shaders> {
            Ok(Shaders {
                vertex: create_vertex_shader(device, shader_bytes(module, ShaderStage::Vertex)?)?,
                fragment: create_fragment_shader(device, shader_bytes(module, ShaderStage::Fragment)?)?,
            })
        };
        let mut sampler = None;
        let mut no_depth = None;
        // SAFETY: plain descriptions and writable out parameters.
        unsafe {
            device.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    MaxLOD: D3D11_FLOAT32_MAX,
                    ..Default::default()
                },
                Some(&mut sampler),
            )?;
            device.CreateDepthStencilState(&D3D11_DEPTH_STENCIL_DESC::default(), Some(&mut no_depth))?;
        }
        Ok(Self {
            shrink: shaders(ShaderModule::GlassShrink)?,
            blur: shaders(ShaderModule::GlassBlur)?,
            frost: shaders(ShaderModule::GlassFrost)?,
            fade: shaders(ShaderModule::GlassFade)?,
            swell: shaders(ShaderModule::GlassSwell)?,
            glow: shaders(ShaderModule::GlassGlow)?,
            over: create_blend_state(device)?,
            params: create_constant_buffer::<GlassParams>(device)?,
            sampler,
            overwrite: create_opaque_blend_state(device)?,
            no_depth: no_depth.context("creating a depth state")?,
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

    /// Does what `quad`'s mark asks of the target. Leaves the target bound as it found it.
    pub(super) fn apply(&mut self, mark: Mark, quad: &Quad, canvas: &Canvas) -> Result<()> {
        // Both stop where the quad is clipped, so a box under a header does not frost or fade the header.
        let seen = quad.bounds.intersect(&quad.content_mask.bounds);
        let (x0, y0) = (seen.origin.x.0, seen.origin.y.0);
        let (x1, y1) = (x0 + seen.size.width.0, y0 + seen.size.height.0);
        let full = [canvas.viewport.Width, canvas.viewport.Height];
        match mark {
            Mark::FrostBegin { sigma, own } => {
                if seen.size.width.0 <= 0. || seen.size.height.0 <= 0. || sigma <= 0. {
                    return Ok(());
                }
                let bleed = if own { 0. } else { (sigma * 3.).ceil() + 2. };
                let Some(area) = Area::new(x0 - bleed, y0 - bleed, x1 + bleed, y1 + bleed, &canvas.viewport) else {
                    return Ok(());
                };
                let by = (sigma / 12.).floor().clamp(1., SHRINK);
                let small = ((area.size().0 as f32 / by).ceil() as u32, (area.size().1 as f32 / by).ceil() as u32);
                let sharp = self.scratch(canvas.device, area.size())?;
                copy(canvas, area, &sharp);
                let (shrunk, across) = (self.scratch(canvas.device, small)?, self.scratch(canvas.device, small)?);
                let (width, height) = (area.size().0 as f32, area.size().1 as f32);
                let (w, h) = (small.0 as f32, small.1 as f32);
                let mut params = GlassParams { rect: [0., 0., w, h], area: [0., 0., width, height], target: [w, h, 0., 0.], more: [0., by, w, h], extra: [0.; 4] };
                // Shrink, then across into another texture; down is done while it is written back inside the box.
                self.pass(canvas.context, &shrunk, &self.shrink, params, sharp.view.clone())?;
                params = GlassParams { area: [0., 0., w, h], target: [w, h, 0., sigma / by], ..params };
                self.pass(canvas.context, &across, &self.blur, params, shrunk.view.clone())?;
                // SAFETY: the target and viewport this pass started with.
                unsafe {
                    canvas.context.OMSetRenderTargets(Some(std::slice::from_ref(canvas.view)), canvas.depth.as_ref());
                    canvas.context.RSSetViewports(Some(&[canvas.viewport]));
                }
                self.open.push(Open::Frost { bounds: quad.bounds, area, across, sigma: sigma / by, by });
                Ok(())
            }
            Mark::FrostEnd { radius, saturation } => {
                let Some(at) = self.open.iter().rposition(|open| matches!(open, Open::Frost { bounds, .. } if *bounds == quad.bounds)) else {
                    return Ok(());
                };
                let Open::Frost { area, across, sigma, by, .. } = self.open.remove(at) else {
                    return Ok(());
                };
                // With the shadow in it now: it stays outside the box.
                let sharp = self.scratch(canvas.device, area.size())?;
                copy(canvas, area, &sharp);
                let rect = quad.bounds;
                let params = GlassParams {
                    rect: [rect.origin.x.0, rect.origin.y.0, rect.size.width.0, rect.size.height.0],
                    area: area.rect(),
                    target: [full[0], full[1], radius, sigma],
                    more: [saturation, by, across.size.0 as f32, across.size.1 as f32],
                    extra: [0.; 4],
                };
                self.draw(canvas.context, &self.frost, params, [sharp.view.clone(), across.view.clone()])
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
                    if let Some(area) = if aside { Area::new(a, y0, b, y1, &canvas.viewport) } else { Area::new(x0, a, x1, b, &canvas.viewport) } {
                        let (before, after) = (self.scratch(canvas.device, area.size())?, self.scratch(canvas.device, area.size())?);
                        copy(canvas, area, &before);
                        bands.push(Band { area, before, after });
                    }
                }
                self.open.push(Open::Fade { bounds: quad.bounds, edges: [from, to, top, bottom], aside, bands });
                Ok(())
            }
            Mark::FadeEnd => {
                // Two lists side by side open before either closes, so the pair is found by its box.
                let Some(at) = self.open.iter().rposition(|open| matches!(open, Open::Fade { bounds, .. } if *bounds == quad.bounds)) else {
                    return Ok(());
                };
                let Open::Fade { edges, aside, bands, .. } = self.open.remove(at) else {
                    return Ok(());
                };
                for band in bands {
                    copy(canvas, band.area, &band.after);
                    let params = GlassParams { rect: band.area.rect(), area: edges, target: [full[0], full[1], if aside { 1. } else { 0. }, 0.], more: [0.; 4], extra: [0.; 4] };
                    self.draw(canvas.context, &self.fade, params, [band.before.view.clone(), band.after.view.clone()])?;
                }
                Ok(())
            }
            Mark::Glow { radius, scale, time, dark, sweep } => {
                let [rect, area, target, more, extra] = glow_params(quad, radius, scale, time, dark, sweep, [canvas.viewport.Width, canvas.viewport.Height]);
                let params = GlassParams { rect, area, target, more, extra };
                self.paint(canvas.context, &self.glow, &self.over, params, [None, None])
            }
            Mark::Beam { at, scale, middle, down } => {
                let [rect, area, target, more, extra] = beam_params(quad, at, scale, middle, down, [canvas.viewport.Width, canvas.viewport.Height]);
                let params = GlassParams { rect, area, target, more, extra };
                self.paint(canvas.context, &self.glow, &self.over, params, [None, None])
            }
            Mark::Water { radius, scale, phase, dark, told } => {
                let [rect, area, target, more, extra] = water_params(quad, radius, scale, phase, dark, told, [canvas.viewport.Width, canvas.viewport.Height]);
                let params = GlassParams { rect, area, target, more, extra };
                self.paint(canvas.context, &self.glow, &self.over, params, [None, None])
            }
            Mark::Swell { strength, middle } => {
                let Some(area) = Area::new(x0, y0, x1, y1, &canvas.viewport) else {
                    return Ok(());
                };
                let under = self.scratch(canvas.device, area.size())?;
                copy(canvas, area, &under);
                let band = quad.bounds;
                let params = GlassParams {
                    rect: area.rect(),
                    area: [band.origin.x.0, band.origin.y.0, band.size.width.0, band.size.height.0],
                    target: [full[0], full[1], strength, middle],
                    more: [0.; 4],
                    extra: [0.; 4],
                };
                self.draw(canvas.context, &self.swell, params, [under.view.clone(), None])
            }
        }
    }

    /// A pass over the whole of `to`.
    fn pass(&self, context: &ID3D11DeviceContext, to: &Scratch, shaders: &Shaders, params: GlassParams, from: Option<ID3D11ShaderResourceView>) -> Result<()> {
        let viewport = D3D11_VIEWPORT { TopLeftX: 0., TopLeftY: 0., Width: to.size.0 as f32, Height: to.size.1 as f32, MinDepth: 0., MaxDepth: 1. };
        // SAFETY: a render target of the viewport's size, bound alone.
        unsafe {
            context.OMSetRenderTargets(Some(std::slice::from_ref(&to.target)), None);
            context.RSSetViewports(Some(&[viewport]));
        }
        self.draw(context, shaders, params, [from, None])
    }

    fn draw(&self, context: &ID3D11DeviceContext, shaders: &Shaders, params: GlassParams, textures: [Option<ID3D11ShaderResourceView>; 2]) -> Result<()> {
        self.paint(context, shaders, &self.overwrite, params, textures)
    }

    fn paint(&self, context: &ID3D11DeviceContext, shaders: &Shaders, blend: &ID3D11BlendState, params: GlassParams, textures: [Option<ID3D11ShaderResourceView>; 2]) -> Result<()> {
        let buffer = self.params.as_ref().context("glass params buffer missing")?;
        update_buffer(context, buffer, &[params])?;
        // SAFETY: slots the other pipelines do not use (b2, t4, t5, s1); the textures are unbound again.
        unsafe {
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            context.VSSetShader(&shaders.vertex, None);
            context.PSSetShader(&shaders.fragment, None);
            context.OMSetBlendState(blend, None, 0xFFFFFFFF);
            context.OMSetDepthStencilState(&self.no_depth, 0);
            context.VSSetConstantBuffers(2, Some(std::slice::from_ref(&self.params)));
            context.PSSetConstantBuffers(2, Some(std::slice::from_ref(&self.params)));
            context.PSSetSamplers(1, Some(std::slice::from_ref(&self.sampler)));
            context.PSSetShaderResources(4, Some(&textures));
            context.DrawInstanced(4, 1, 0, 0);
            context.PSSetShaderResources(4, Some(&[None, None]));
        }
        Ok(())
    }

    fn scratch(&mut self, device: &ID3D11Device, size: (u32, u32)) -> Result<Scratch> {
        let scratch = match self.spare.iter().position(|s| s.size == size) {
            Some(at) => self.spare.swap_remove(at),
            None => {
                let description = D3D11_TEXTURE2D_DESC {
                    Width: size.0,
                    Height: size.1,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
                    CPUAccessFlags: 0,
                    MiscFlags: 0,
                };
                let (mut texture, mut view, mut target) = (None, None, None);
                // SAFETY: plain descriptions and writable out parameters.
                unsafe {
                    device.CreateTexture2D(&description, None, Some(&mut texture))?;
                    let texture = texture.as_ref().context("creating a glass texture")?;
                    device.CreateShaderResourceView(texture, None, Some(&mut view))?;
                    device.CreateRenderTargetView(texture, None, Some(&mut target))?;
                }
                Scratch { texture: texture.context("creating a glass texture")?, view, target, size }
            }
        };
        self.taken.push(scratch.clone());
        Ok(scratch)
    }
}

/// `area` of what is being drawn into, to the whole of `to`.
fn copy(canvas: &Canvas, area: Area, to: &Scratch) {
    let source = D3D11_BOX { left: area.x0, top: area.y0, front: 0, right: area.x1, bottom: area.y1, back: 1 };
    // SAFETY: the area is inside the target, and `to` has its size and format.
    unsafe {
        canvas.context.CopySubresourceRegion(&to.texture, 0, 0, 0, 0, canvas.texture, 0, Some(&source));
    }
}
