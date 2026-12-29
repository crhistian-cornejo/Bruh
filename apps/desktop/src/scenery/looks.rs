//! Settings for the background of the chat and the appearance cards in General.
mod gallery;
#[cfg(target_os = "macos")]
pub(super) mod desktop;
mod preview;
use gallery::{Gallery, card, grid};
use super::{Kept, choose, dither, disintegrate::{self, Part, Scrap}, emblem, loops, photo::Photo, picture_file, place::{self, Backdrop, Choice, Landscape, PLACES, Scheme, hsla}, press::{self, Done, Job, Sight}};
use crate::{body::Body, feel::{self, Moving}, landscape::{self as engraving, Landscape as Engraved}, look::Look, room::settings::kit};
use bruh_system::chime::Chime;
use futures::{StreamExt, channel::mpsc::{UnboundedSender, unbounded}};
use gpui::{prelude::*, *};
use std::{path::PathBuf, sync::Arc, time::Instant};

/// The colour of what is chosen, or the blue of the system, for switches, sliders and the ring of the chosen one.
fn accent(cx: &App) -> Hsla {
    let k = cx.global::<Kept>();
    k.choice.backdrop.accent(k.dark).map_or_else(|| hsla(if k.dark { 0x0A84FF } else { 0x007AFF }), hsla)
}
fn whole(backdrop: Backdrop) -> bool { backdrop.place().is_some() || matches!(backdrop, Backdrop::Picture(_)) }
fn faded(colour: u32, alpha: f32) -> Hsla { hsla(colour).opacity(alpha) }

// MARK: Pieces of the settings

/// The buttons at the right of the rows: grey, in the ink of the text.
fn setting_button(id: &'static str, words: &'static str, cx: &App) -> Stateful<Div> {
    let l = Look::of(cx);
    div().id(id).focusable().tab_stop(true).aria_label(words).cursor_pointer().focus_visible(move |s| s.bg(l.ink.opacity(0.18))).h(px(28.0)).min_w(px(28.0)).px(px(12.0)).flex().items_center().justify_center().rounded(px(7.0)).bg(l.ink.opacity(0.08)).text_size(px(12.5)).font_weight(FontWeight::MEDIUM)
        .hover(move |s| s.bg(l.ink.opacity(0.12))).active(move |s| s.bg(l.ink.opacity(0.17))).child(words)
}
/// The switch of macOS in its small size: a long white knob that springs from side to side.
fn switch(id: &'static str, at: Moving, cx: &App) -> Stateful<Div> {
    let (l, t) = (Look::of(cx), at.value());
    let track = feel::tint(l.ink.opacity(0.16), accent(cx), t.clamp(0.0, 1.0));
    div().id(id).focusable().tab_stop(true).cursor_pointer().focus_visible(move |s| s.bg(l.hue)).w(px(44.0)).h(px(20.0)).flex_none().rounded_full().bg(track).relative()
        .child(div().absolute().top(px(2.0)).left(px(2.0 + 16.0 * t)).w(px(24.0)).h(px(16.0)).rounded_full().bg(white()).shadow_sm())
}
/// A thin track with its part filled and a white knob. `to` hears every step, and `true` when the hand lets go.
pub fn slider(value: f32, from: f32, to: f32, wide: f32, held: Entity<bool>, set: impl Fn(f32, bool, &mut Window, &mut App) + Clone + 'static, cx: &App) -> AnyElement {
    let (l, fill_ink) = (Look::of(cx), accent(cx));
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    canvas(|b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal), move |b, hitbox, window, _| {
        let middle = b.origin.y + b.size.height / 2.0;
        let bar = |wide: Pixels| Bounds::new(point(b.origin.x, middle - px(2.0)), size(wide, px(4.0)));
        window.paint_quad(fill(bar(b.size.width), l.ink.opacity(0.12)).corner_radii(px(2.0)));
        let x = b.origin.x + px(10.0) + (b.size.width - px(20.0)) * part;
        window.paint_quad(fill(bar(x - b.origin.x), if window.is_window_active() { fill_ink } else { l.ink.opacity(0.19) }).corner_radii(px(2.0)));
        let knob = Bounds::new(point(x - px(10.0), middle - px(8.0)), size(px(20.0), px(16.0)));
        window.paint_quad(quad(knob, px(8.0), white(), px(0.5), black().opacity(0.15), BorderStyle::Solid));
        let at = move |p: Point<Pixels>| from + (to - from) * (f32::from(p.x - b.origin.x - px(10.0)) / f32::from(b.size.width - px(20.0))).clamp(0.0, 1.0);
        let (down, down_set) = (held.clone(), set.clone());
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && hitbox.is_hovered(window) { down.write(cx, true); down_set(at(e.position), false, window, cx); });
        // Down and up can arrive before the next paint. Read the live state so a quick click is saved too.
        let moved = set.clone();
        let (up, set) = (held.clone(), set.clone());
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| if phase == DispatchPhase::Capture && *held.read(cx) { moved(at(e.position), false, window, cx); });
        window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| if phase == DispatchPhase::Capture && e.button == MouseButton::Left && *up.read(cx) { up.write(cx, false); set(at(e.position), true, window, cx); });
    }).w(px(wide)).h(px(20.0)).into_any_element()
}
/// The ring of the chosen one, which closes around it; a faint one under the pointer. `scale` is how far it still is.
pub(super) fn ringed(group: SharedString, on: bool, radius: f32, scale: f32, what: impl IntoElement, cx: &App) -> Div {
    let (l, ink) = (Look::of(cx), accent(cx));
    let out = px(-(scale - 1.0) * 60.0);
    let ring = div().absolute().top(out).left(out).right(out).bottom(out).rounded(px(radius))
        .map(|d| if on { d.border_2().border_color(ink) } else { d.border_1().border_color(transparent_black()).group_hover(group.clone(), move |s| s.border_color(l.ink.opacity(0.25))) });
    div().group(group).relative().p(px(3.0)).child(what).child(ring)
}
pub(super) fn name_under(title: &'static str, on: bool, cx: &App) -> Div {
    let l = Look::of(cx);
    div().w_full().text_center().truncate().text_size(px(11.0)).line_height(px(14.0)).map(|d| if on { d.font_weight(FontWeight::SEMIBOLD) } else { d.text_color(l.soft) }).child(title)
}
pub(super) fn square(mut d: Div, ratio: f32) -> Div { d.style().aspect_ratio = Some(ratio); d }
/// A landscape that lives in a small frame: the preview, or the card under the pointer.
#[derive(Default)]
struct Live { calm: bool, key: Option<(Sight, (u32, u32), (u32, u32))>, image: Option<Arc<RenderImage>>, sight: Option<Sight>, ticket: u64, busy: bool, time: f32, last: Option<Instant> }
impl Live {
    /// Asks for what is missing. `alive` moves it on.
    fn want(&mut self, sight: Sight, frame: Size<Pixels>, scale: f32, alive: bool, ticket: u64, reply: &UnboundedSender<Done>) {
        let (w, h) = (f32::from(frame.width), f32::from(frame.height));
        if w < 1.0 || h < 1.0 || self.busy { return; }
        let crop = press::seen(w, h);
        let grain = scale.min(1.5);
        let size = ((w * grain).round() as u32, (h * grain).round() as u32);
        let key = (sight, size, (crop.0.to_bits(), crop.1.to_bits()));
        let due = alive && self.last.is_none_or(|l| l.elapsed().as_secs_f32() > 0.9 / 24.0);
        if self.key == Some(key) && !due { return; }
        if alive { self.time += self.last.map_or(0.0, |l| l.elapsed().as_secs_f32().min(0.1)); self.last = Some(Instant::now()); }
        (self.key, self.ticket, self.busy) = (Some(key), ticket, true);
        press::ask(Job::Scene { ticket, sight, calm: self.calm, time: alive.then_some(press::START + self.time), size, crop }, reply);
    }
    fn shows(&self, sight: Sight) -> Option<Arc<RenderImage>> { self.image.clone().filter(|_| self.sight == Some(sight)) }
}

// MARK: The page

/// The small landscapes are drawn: General shows the chosen one too.
pub struct Ready;
impl EventEmitter<Ready> for Looks {}
pub struct Looks {
    /// What the search has just led to.
    found: Option<&'static str>,
    gallery: Gallery,
    scroll: ScrollHandle,
    body: Arc<Body>,
    reply: UnboundedSender<Done>,
    cards: [std::collections::HashMap<Landscape, Arc<RenderImage>>; 2],
    asked: [bool; 2],
    hovered: Option<Backdrop>,
    hovered_material: Option<bool>,
    preview: Live,
    vignette: Option<(ImageId, Arc<RenderImage>)>,
    card: Live,
    frames: [Size<Pixels>; 2],
    switches: [Moving; 6],
    /// What is out of focus in the sample: of what, for what size, and it.
    mist: Option<((Backdrop, u64, bool, [i32; 2], u8), Arc<RenderImage>)>,
    held: [Entity<bool>; 4],
    /// The small picture of each theme of the engraving, as last printed, and the one that lives under the pointer.
    prints: std::collections::HashMap<Engraved, ((bool, [u8; 3], usize), Arc<RenderImage>)>,
    theme_hot: Option<(Engraved, Instant)>,
    tickets: u64,
    _tasks: [Task<()>; 1],
}

impl Looks {
    pub fn new(body: Arc<Body>, scroll: ScrollHandle, window: &mut Window, cx: &mut Context<Self>) -> Looks {
        let (reply, mut told) = unbounded::<Done>();
        let reader = cx.spawn_in(window, async move |this, cx| {
            while let Some(done) = told.next().await { if this.update_in(cx, |me, window, cx| me.arrived(done, window, cx)).is_err() { return; } }
        });
        cx.observe_global_in::<Kept>(window, |_, _, cx| cx.notify()).detach();
        #[cfg(target_os = "macos")]
        cx.observe_global_in::<desktop::State>(window, |_, _, cx| cx.notify()).detach();
        cx.observe_window_visibility(window, |_, _, _, cx| cx.notify()).detach();
        let choice = cx.global::<Kept>().choice;
        let on = |yes: bool| Moving::new(if yes { 1.0 } else { 0.0 });
        let held = std::array::from_fn(|_| cx.new(|_| false));
        Looks { found: None, gallery: Gallery::current(choice.backdrop), scroll, body, reply, cards: Default::default(), asked: [false; 2], hovered: None, hovered_material: None, preview: Live { calm: true, ..Live::default() }, vignette: None, card: Live::default(),
            frames: [Size::default(); 2], switches: [on(choice.motion), on(choice.depth), on(choice.letters), on(choice.feasts), on(choice.landscape_in_chat), on(choice.blur)], mist: None, held, prints: Default::default(), theme_hot: None, tickets: 0, _tasks: [reader] }
    }
    fn arrived(&mut self, done: Done, window: &mut Window, cx: &mut Context<Self>) {
        match done {
            Done::Card { dark, place, image } => {
                self.cards[dark as usize].insert(place, image);
                // Only the chosen one is seen outside this page.
                if cx.global::<Kept>().choice.backdrop == Backdrop::Place(place) { cx.emit(Ready); }
            }
            Done::Scene { ticket, image } => {
                let live = [&mut self.preview, &mut self.card].into_iter().find(|l| l.ticket == ticket);
                match live {
                    Some(l) => { l.busy = false; l.sight = l.key.map(|k| k.0); if let Some(old) = l.image.replace(image) { let _ = window.drop_image(old); } }
                    None => { let _ = window.drop_image(image); }
                }
            }
            Done::Failed(why) => { eprintln!("paisajes: {why}"); (self.preview.busy, self.card.busy) = (false, false); }
            _ => {}
        }
        cx.notify();
    }
    /// The small pictures, asked once and in the order they are seen, with those of the open gallery first.
    pub(super) fn cards_of(&mut self, dark: bool, scale: f32) {
        if !std::mem::replace(&mut self.asked[dark as usize], true) {
            let gradients = self.gallery == Gallery::Gradients;
            let order = gallery_of_places(gradients).chain(gallery_of_places(!gradients)).collect();
            press::ask(Job::Cards { dark, order, size: ((146.0 * scale) as u32, (94.0 * scale) as u32), crop: press::seen(146.0, 94.0) }, &self.reply);
        }
    }
    /// What is chosen, in small: the landscape or the picture of the user. Nothing over a plain colour.
    pub fn small(&mut self, dark: bool, scale: f32, cx: &App) -> Option<ImageSource> {
        match cx.global::<Kept>().choice.backdrop {
            Backdrop::Place(p) => { self.cards_of(dark, scale); self.cards[dark as usize].get(&p).cloned().map(ImageSource::Render) }
            Backdrop::Picture(photo) => Some(photo.preview(dark, 96.0, 64.0)),
            _ => None,
        }
    }
    fn pick(&mut self, backdrop: Backdrop, window: &mut Window, cx: &mut Context<Self>) {
        if backdrop == cx.global::<Kept>().choice.backdrop { return; }
        self.body.chimes.play(Chime::Pick); crate::typing::touch::align();
        choose(true, window, cx, |c| c.backdrop = backdrop);
    }
    fn hover(&mut self, backdrop: Backdrop, over: bool, cx: &mut Context<Self>) {
        let next = if over { Some(backdrop) } else { self.hovered.filter(|h| *h != backdrop) };
        if next == self.hovered { return; }
        self.hovered = next;
        cx.notify();
    }
    /// The copy is made off the window's thread; only an image that opens is taken.
    fn choose_picture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(t!("Usar de fondo").into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = asked.await else { return };
            let Some(from) = paths.into_iter().next() else { return };
            let copied = cx.background_executor().spawn(async move { take(from, picture_file()) }).await;
            let _ = this.update_in(cx, |me, window, cx| if copied {
                crate::shown::forget(&picture_file(), cx);
                me.body.chimes.play(Chime::Pick); crate::typing::touch::align();
                let stamp = bruh_core::model::now() as u64;
                choose(true, window, cx, |c| { c.backdrop = Backdrop::OWN; c.picture = stamp; });
            });
        }).detach();
    }

    /// One copy per print at the current colour and scale, shared by General, the preview and the gallery.
    pub(super) fn print(&mut self, which: Engraved, tone: Hsla, dark: bool, scale: f32, window: &mut Window) -> Arc<RenderImage> {
        let key = (dark, ink_bytes(tone), scale.round().max(1.0) as usize);
        if let Some((_, image)) = self.prints.get(&which).filter(|(k, _)| *k == key) { return image.clone(); }
        let image = engraving::thumbnail(which, key.1, dark, key.2);
        if let Some((_, old)) = self.prints.insert(which, (key, image.clone())) { let _ = window.drop_image(old); }
        image
    }

    // MARK: The cards

    fn place_card(&mut self, p: Landscape, choice: Choice, dark: bool, scale: f32, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let backdrop = Backdrop::Place(p);
        let (on, hot) = (choice.backdrop == backdrop, self.hovered == Some(backdrop));
        let sight = Sight { kind: p.kind(), dark };
        let mut shown = self.cards[dark as usize].get(&p).cloned();
        let mut probe = None;
        if hot {
            let alive = !p.gradient() && choice.motion && !cx.reduce_motion() && window.is_visible() && !super::power::saving();
            self.tickets += 1;
            self.card.want(sight, self.frames[1], scale, alive, self.tickets, &self.reply);
            if alive { super::beat::again(("tarjeta", cx.entity_id()).into(), 24.0, window, cx); }
            shown = self.card.shows(sight).or(shown);
            probe = Some(measure(cx.weak_entity(), 1, self.frames[1]));
        }
        let picture = square(div().relative().w_full().rounded(px(8.0)).bg(hsla(p.ground(dark))), 1.55)
            .children(shown.map(|i| img(ImageSource::Render(i)).absolute().size_full().rounded(px(8.0)).object_fit(ObjectFit::Fill))).children(probe);
        card(backdrop.key().into(), p.title(), on, picture, cx)
            .on_hover(cx.listener(move |me, over: &bool, _, cx| me.hover(backdrop, *over, cx)))
            .on_click(cx.listener(move |me, _, window, cx| me.pick(backdrop, window, cx))).into_any_element()
    }
    /// Set the sample type in the actual foreground, alongside the original accent.
    fn palette_card(&mut self, backdrop: Backdrop, choice: Choice, dark: bool, cx: &mut Context<Self>) -> AnyElement {
        let ink = match backdrop {
            Backdrop::Theme(i) => hsla(place::THEMES[i].tones(dark).text()),
            _ => if dark { white() } else { black() },
        };
        let face = div().w_full().h(px(72.0)).px(px(16.0)).flex().items_center().rounded(px(8.0)).bg(wash(backdrop, dark))
            .child(div().text_size(px(24.0)).font_weight(FontWeight::MEDIUM).text_color(ink).child("Aa"))
            .child(div().flex_1()).child(div().size(px(16.0)).rounded_full().bg(hsla(backdrop.light(dark))));
        card(backdrop.key().into(), backdrop.title(), choice.backdrop == backdrop, face, cx)
            .on_hover(cx.listener(move |me, over: &bool, _, cx| me.hover(backdrop, *over, cx)))
            .on_click(cx.listener(move |me, _, window, cx| me.pick(backdrop, window, cx))).into_any_element()
    }
    /// A theme of the engraving over the colours it will stand on. Under the pointer what moves in it does.
    fn theme_card(&mut self, which: Engraved, image: Arc<RenderImage>, choice: Choice, dark: bool, ink: [u8; 3], window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let on = !whole(choice.backdrop) && choice.land(engraving::feast::today()) == which;
        let [top, foot] = choice.backdrop.wash(dark).unwrap_or(if dark { [0x262626, 0x1B1B1B] } else { [0xFFFFFF, 0xF2F2F2] });
        let since = self.theme_hot.filter(|h| h.0 == which).map(|h| h.1);
        let alive = since.is_some() && !cx.reduce_motion() && window.is_visible() && !super::power::saving();
        if alive { super::beat::again(("tema", cx.entity_id()).into(), 12.0, window, cx); }
        let dots = engraving::afloat(which, ink, dark, 3.0 + since.filter(|_| alive).map_or(0.0, |s| s.elapsed().as_secs_f32()), !alive);
        let tone = l.ink;
        let lights = canvas(|_, _, _| {}, move |b: Bounds<Pixels>, _, window, _| {
            let grow = f32::from(b.size.width) / engraving::SMALL;
            for dot in &dots {
                let at = Bounds::new(point(b.origin.x + px(dot.x * grow), b.origin.y + px(dot.d * grow)), size(px(dot.size[0] * grow), px(dot.size[1] * grow)));
                let colour = dot.colour.map_or_else(|| tone.opacity(dot.level), |c| faded(c, dot.level));
                window.paint_quad(fill(at, colour).corner_radii(if dot.round { at.size.width.min(at.size.height) / 2.0 } else { px(0.0) }));
            }
        }).absolute().size_full();
        let picture = square(div().relative().w_full().rounded(px(8.0)).overflow_hidden().bg(linear_gradient(180.0, linear_color_stop(hsla(top), 0.0), linear_color_stop(hsla(foot), 1.0))), 1.55)
            .child(img(ImageSource::Render(image)).absolute().size_full().rounded(px(8.0)).object_fit(ObjectFit::Fill)).child(lights);
        card(format!("land-{}", which.key()).into(), which.title(), on, picture, cx)
            .on_hover(cx.listener(move |me, over: &bool, _, cx| {
                me.theme_hot = if *over { Some((which, Instant::now())) } else { me.theme_hot.filter(|h| h.0 != which) };
                cx.notify();
            }))
            .on_click(cx.listener(move |me, _, window, cx| {
                let now = cx.global::<Kept>().choice;
                if !whole(now.backdrop) && now.landscape == which && now.land(engraving::feast::today()) == which { return; }
                me.body.chimes.play(Chime::Pick); crate::typing::touch::align();
                choose(true, window, cx, |c| c.pick_land(which, engraving::feast::today()));
            })).into_any_element()
    }
    fn themes(&mut self, choice: Choice, scale: f32, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (tone, dark) = (Look::of(cx).ink, cx.global::<Kept>().dark);
        engraving::THEMES.into_iter().map(|which| {
            let image = self.print(which, tone, dark, scale, window);
            self.theme_card(which, image, choice, dark, ink_bytes(tone), window, cx)
        }).collect()
    }
    fn material_card(&mut self, solid: bool, on: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let l = Look::of(cx);
        let ink = if on { l.ink } else { l.soft };
        let symbol = if solid { crate::symbols::icon("square").weight(crate::symbols::Weight::Fill).size(px(16.0)).text_color(ink) } else { crate::look::glyph("droplet", 16.0, ink) };
        div().id(if solid { "material-solid" } else { "material-glass" }).h(px(28.0)).px(px(10.0)).flex().items_center().gap(px(6.0)).rounded(px(7.0)).text_size(px(12.5)).text_color(ink)
            .when(on, |d| d.bg(l.ink.opacity(0.11)))
            .child(symbol).child(if solid { t!("Sólido") } else { "Liquid Glass" })
    }
    /// A slider from 0 to 100 with its figure, which the keyboard moves too.
    fn percent(&self, id: &'static str, label: &'static str, value: f32, held: usize, set: impl Fn(f32, bool, &mut Window, &mut App) + Clone + 'static, cx: &App) -> Div {
        let l = Look::of(cx);
        let width = (f32::from(self.frames[0].width) - 150.0).clamp(84.0, 168.0);
        let track = div().id(id).focusable().tab_stop(true).role(Role::Slider).aria_label(label)
            .aria_min_numeric_value(0.0).aria_max_numeric_value(100.0).aria_numeric_value(value as f64).aria_value(format!("{value}%"))
            .rounded(px(6.0)).focus_visible(move |s| s.bg(l.ink.opacity(0.12)))
            .child(slider(value, 0.0, 100.0, width, self.held[held].clone(), set.clone(), cx))
            .on_key_down(move |e, window, cx| {
                let next = match e.keystroke.key.as_str() {
                    "left" | "down" => value - 5.0, "right" | "up" => value + 5.0,
                    "home" => 0.0, "end" => 100.0, _ => return,
                };
                cx.stop_propagation();
                set(next, true, window, cx);
            });
        div().flex().items_center().gap(px(10.0)).child(track)
            .child(div().w(px(36.0)).text_right().text_size(px(12.0)).text_color(l.soft).child(format!("{value}%")))
    }
    fn blur_control(&mut self, choice: Choice, cx: &mut Context<Self>) -> AnyElement {
        let value = if choice.blur { choice.blur_amount as f32 } else { 0.0 };
        let set = |v: f32, done: bool, window: &mut Window, cx: &mut App| choose(done, window, cx, |c| c.set_blur(v));
        self.percent("blur-amount", t!("Desenfoque"), value, 2, set, cx)
            .child(self.toggle(5, cx).role(Role::Switch).aria_label(t!("Desenfoque")).aria_toggled(if choice.blur { Toggled::True } else { Toggled::False }))
            .into_any_element()
    }
    fn grain_control(&self, choice: Choice, cx: &App) -> AnyElement {
        let set = |v: f32, done: bool, window: &mut Window, cx: &mut App| choose(done, window, cx, |c| c.grain = v.round().clamp(0.0, 100.0) as u8);
        self.percent("grain-amount", t!("Grano"), choice.grain as f32, 3, set, cx).into_any_element()
    }
    fn toggle(&mut self, at: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let id = ["sw-motion", "sw-depth", "sw-letters", "sw-feasts", "sw-land-chat", "sw-blur"][at];
        switch(id, self.switches[at], cx).on_click(cx.listener(move |me, _, window, cx| {
            let now = cx.global::<Kept>().choice;
            let on = ![now.motion, now.depth, now.letters, now.feasts, now.landscape_in_chat, now.blur][at];
            me.body.chimes.play(if on { Chime::On } else { Chime::Off });
            choose(true, window, cx, |c| {
                *[&mut c.motion, &mut c.depth, &mut c.letters, &mut c.feasts, &mut c.landscape_in_chat, &mut c.blur][at] = on;
                // Asked for again, the one that had stepped aside comes back.
                if at == 3 && on { c.aside = None; }
            });
        }))
    }
}

fn ink_bytes(tone: Hsla) -> [u8; 3] {
    let tone = Rgba::from(tone);
    [tone.r, tone.g, tone.b].map(|v| (v * 255.0).round() as u8)
}

/// The places of a gallery as they are seen: the order is independent of the indices used by the shader.
fn gallery_of_places(gradients: bool) -> impl Iterator<Item = Landscape> {
    const FIRST: [Landscape; 10] = [Landscape::Volcano, Landscape::Jacaranda, Landscape::Falls, Landscape::Canyon, Landscape::Beach, Landscape::LavenderField, Landscape::Bamboo, Landscape::Summits, Landscape::Lighthouse, Landscape::Aurora];
    FIRST.into_iter().chain(PLACES.into_iter().filter(|p| !FIRST.contains(p))).filter(move |p| p.gradient() == gradients)
}
/// Keeps the size of a frame, to print its picture at it.
fn measure(me: WeakEntity<Looks>, at: usize, known: Size<Pixels>) -> impl IntoElement {
    canvas(move |b, window, cx| if b.size != known { let me = me.clone(); window.defer(cx, move |_, cx| { let _ = me.update(cx, |me, cx| { me.frames[at] = b.size; cx.notify(); }); }); }, |_, _, _, _| {}).absolute().size_full()
}
fn take(from: PathBuf, to: PathBuf) -> bool {
    // Whole, and by what is in it: one that only seems a picture would leave the window plain.
    if super::backdrop::picture(&from).is_err() { return false; }
    // The one in use goes only when the new one is already here.
    let fresh = to.with_extension("nuevo");
    if let Some(folder) = to.parent() { let _ = std::fs::create_dir_all(folder); }
    std::fs::copy(from, &fresh).is_ok() && std::fs::rename(&fresh, to).is_ok()
}

impl Render for Looks {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (choice, dark) = (cx.global::<Kept>().choice, cx.global::<Kept>().dark);
        for (sw, on) in self.switches.iter_mut().zip([choice.motion, choice.depth, choice.letters, choice.feasts, choice.landscape_in_chat, choice.blur]) {
            let goal = if on { 1.0 } else { 0.0 };
            if cx.reduce_motion() { sw.jump(goal); } else { sw.ease(goal, 0.16, feel::ease_out); }
        }
        if self.switches.iter().any(Moving::moving) { window.request_animation_frame(); }
        let scale = window.scale_factor().min(2.0);
        let gallery = self.gallery;
        let cells = match gallery {
            Gallery::Places | Gallery::Gradients => {
                self.cards_of(dark, scale);
                gallery_of_places(gallery == Gallery::Gradients).map(|p| self.place_card(p, choice, dark, scale, window, cx)).collect()
            }
            Gallery::Themes => place::colours().map(|b| self.palette_card(b, choice, dark, cx)).collect(),
            Gallery::Prints => self.themes(choice, scale, window, cx),
            Gallery::Picture => Photo::GALLERY.into_iter().map(|photo| {
                let backdrop = Backdrop::Picture(photo);
                let face = square(div().relative().w_full().rounded(px(8.0)), 1.55)
                    .child(img(photo.preview(dark, 192.0, 124.0)).absolute().size_full().rounded(px(8.0)).object_fit(ObjectFit::Cover));
                card(backdrop.key().into(), backdrop.title(), choice.backdrop == backdrop, face, cx)
                    .on_hover(cx.listener(move |me, over: &bool, _, cx| me.hover(backdrop, *over, cx)))
                    .on_click(cx.listener(move |me, _, window, cx| me.pick(backdrop, window, cx))).into_any_element()
            }).collect(),
        };
        let l = Look::of(cx);
        let whole = whole(choice.backdrop);
        let found = self.found;
        let row = |title: &'static str, note: &'static str, control: AnyElement, cx: &App| kit::row(bruh_lang::tr(title), note, None, Some(control), found == Some(title), cx);
        let mut adjustments = Vec::new();
        let mut rows = Vec::new();
        if gallery == Gallery::Themes {
            let cards = [false, true].map(|solid| {
                let card = self.material_card(solid, choice.solid == solid, cx);
                if whole { return card; }
                card.cursor_pointer().focusable().tab_stop(true).aria_selected(choice.solid == solid).focus_visible(move |s| s.bg(l.ink.opacity(0.14))).hover(move |s| s.bg(l.ink.opacity(0.07)))
                    .on_hover(cx.listener(move |me, over: &bool, _, cx| { me.hovered_material = if *over { Some(solid) } else { me.hovered_material.filter(|h| *h != solid) }; cx.notify(); }))
                    .on_click(cx.listener(move |me, _, window, cx| { if cx.global::<Kept>().choice.solid != solid { me.body.chimes.play(Chime::Pick); crate::typing::touch::align(); choose(true, window, cx, |c| c.solid = solid); } }))
            });
            let note = if whole { t!("Un paisaje o una imagen cubre la ventana entera.") } else { "" };
            rows.push(row(mark!("Material"), note, div().flex().gap(px(4.0)).when(whole, |d| d.opacity(0.45)).children(cards).into_any_element(), cx));
            if !whole && (choice.solid || choice.backdrop != Backdrop::Natural) {
                rows.push(row(mark!("Letras en las esquinas"), t!("Una trama tenue detrás de tus conversaciones."), self.toggle(2, cx).into_any_element(), cx));
            }
        }
        if gallery == Gallery::Picture {
            let has = picture_file().exists();
            let picture = div().flex().items_center().gap(px(8.0))
                .when(has, |d| d.child(img(crate::shown::at(picture_file(), 42.0, 28.0)).w(px(42.0)).h(px(28.0)).rounded(px(5.0)).object_fit(ObjectFit::Cover))
                    .when(choice.backdrop != Backdrop::OWN, |d| d.child(setting_button("use-picture", t!("Usar"), cx).on_click(cx.listener(|me, _, window, cx| me.pick(Backdrop::OWN, window, cx))))))
                .child(setting_button("choose-picture", t!("Elegir…"), cx).on_click(cx.listener(|me, _, window, cx| me.choose_picture(window, cx))));
            rows.push(row(mark!("Imagen propia"), t!("Se copia en Bruh, así que sigue ahí si mueves la original."), picture.into_any_element(), cx));
            if matches!(choice.backdrop, Backdrop::Picture(_)) {
                let set = |value: f32, done: bool, window: &mut Window, cx: &mut App| choose(done, window, cx, |c| c.dim = value);
                rows.push(row(mark!("Atenuar"), "", slider(choice.dim, 0.0, 0.85, 170.0, self.held[0].clone(), set, cx).into_any_element(), cx));
            }
        }
        if matches!(gallery, Gallery::Places | Gallery::Gradients) && choice.backdrop.place().is_some() {
            let set = |value: f32, done: bool, window: &mut Window, cx: &mut App| choose(done, window, cx, |c| c.presence = value);
            adjustments.push(row(mark!("Presencia"), t!("Cuánto se ve el fondo detrás del chat."), slider(choice.presence, 0.2, 1.0, 168.0, self.held[1].clone(), set, cx), cx));
            if choice.backdrop.place().is_some_and(|p| !p.gradient()) { rows.push(row(mark!("Movimiento"), t!("Se para con la ventana tapada, en bajo consumo y con «Reducir movimiento»."), self.toggle(0, cx).into_any_element(), cx)); }
        }
        if matches!((gallery, choice.backdrop), (Gallery::Places | Gallery::Gradients, Backdrop::Place(_)) | (Gallery::Themes, Backdrop::Palette(_) | Backdrop::Theme(_))) {
            adjustments.push(row(mark!("Grano"), t!("Cuánto se nota la textura del fondo."), self.grain_control(choice, cx), cx));
        }
        if matches!((gallery, choice.backdrop), (Gallery::Places | Gallery::Gradients, Backdrop::Place(_)) | (Gallery::Picture, Backdrop::Picture(_))) {
            adjustments.push(row(mark!("Desenfoque"), t!("Suaviza el centro del fondo, detrás del texto."), self.blur_control(choice, cx), cx));
            rows.push(row(mark!("Profundidad"), t!("El fondo se mueve un poco con el puntero."), self.toggle(1, cx).into_any_element(), cx));
        }
        if gallery == Gallery::Prints {
            rows.push(row(mark!("Mantener en el chat"), t!("Atenuado, para no estorbar la lectura."), self.toggle(4, cx).into_any_element(), cx));
            rows.push(row(mark!("Celebraciones"), t!("Halloween, Navidad y Año Nuevo, desde dos días antes."), self.toggle(3, cx).into_any_element(), cx));
        }
        let width = f32::from(self.frames[0].width);
        div().w_full().flex_none().flex().flex_col().gap(px(16.0))
            .when(!adjustments.is_empty(), |d| d.child(kit::group("", None, adjustments, "", cx)))
            .when(!cells.is_empty(), |d| d.child(grid(if width > 0.0 { width } else { 660.0 }, cells)))
            .when(!rows.is_empty(), |d| d.child(kit::group("", None, rows, "", cx)))
    }
}

/// The preview, over what scrolls: it stays in sight while one goes down through the cards.
pub struct Above(Entity<Looks>, #[allow(dead_code)] Subscription);
impl Above { pub fn new(looks: Entity<Looks>, cx: &mut Context<Self>) -> Above { let watch = cx.observe(&looks, |_, _, cx| cx.notify()); Above(looks, watch) } }
impl Render for Above {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (choice, dark) = (cx.global::<Kept>().choice, cx.global::<Kept>().dark);
        let scale = window.scale_factor().min(2.0);
        self.0.update(cx, |looks, cx| div().w_full().flex().flex_col().gap(px(16.0))
            .child(looks.preview(choice, dark, scale, window, cx)).child(looks.tabs(cx)))
    }
}

// MARK: The theme

/// The colour under what is chosen, in small. Natural, which is what there is behind, is a grey light.
fn wash(backdrop: Backdrop, dark: bool) -> Background {
    let natural = if dark { [0x373737, 0x1E1E1E] } else { [0xFAFAFA, 0xE3E3E3] };
    let [top, foot] = backdrop.wash(dark).or_else(|| backdrop.place().map(|p| [p.haze(dark); 2])).unwrap_or(natural);
    linear_gradient(135.0, linear_color_stop(hsla(top), 0.0), linear_color_stop(hsla(foot), 1.0))
}
/// The same engraving as in the gallery, even when the background itself is plain.
pub(super) fn swatch(small: Option<ImageSource>, looks: &mut Looks, scale: f32, window: &mut Window, cx: &App) -> (String, Div) {
    let k = cx.global::<Kept>();
    let backdrop = k.choice.backdrop;
    let mut name = backdrop.title().to_string();
    let image = if whole(backdrop) { small } else {
        let print = k.choice.land(engraving::feast::today());
        name = format!("{}  /  {}", name, print.title());
        Some(ImageSource::Render(looks.print(print, Look::of(cx).ink, k.dark, scale, window)))
    };
    (name, div().relative().w(px(76.0)).h(px(48.0)).flex_none().rounded(px(8.0)).bg(wash(backdrop, k.dark))
        .children(image.map(|i| img(i).absolute().size_full().rounded(px(8.0)).object_fit(ObjectFit::Cover))))
}
/// A theme as a small window over the background of the user, as General shows them: light, dark and as the computer.
pub fn theme_cards(body: Arc<Body>, small: [Option<ImageSource>; 2], cx: &App) -> Div {
    let l = Look::of(cx);
    let k = cx.global::<Kept>();
    let (scheme, backdrop) = (k.choice.scheme, k.choice.backdrop);
    let sketch = |dark: bool| -> Div {
        let ink = if dark { white() } else { black() };
        let ground = wash(backdrop, dark);
        let capsule = |w: f32, a: f32| div().w(px(w)).h(px(2.5)).rounded_full().bg(ink.opacity(a));
        let bar = div().w(px(20.0)).h_full().pt(px(4.0)).flex().flex_col().items_center().gap(px(4.0)).bg(ink.opacity(0.07)).rounded_tl(px(5.0))
            .child(div().flex().gap(px(2.0)).mb(px(1.0)).children([0xFF453Au32, 0xFFD60A, 0x32D74B].map(|c| div().size(px(3.0)).rounded_full().bg(hsla(c)))))
            .children((0..3).map(|_| capsule(13.0, 0.2)));
        let main = div().flex_1().h_full().pt(px(10.0)).pl(px(5.0)).pr(px(4.0)).pb(px(5.0)).flex().flex_col().gap(px(3.0))
            .child(capsule(27.0, 0.25)).child(capsule(18.0, 0.25)).child(div().flex_1()).child(div().w_full().h(px(8.0)).rounded(px(3.0)).bg(ink.opacity(0.09)));
        div().w(px(76.0)).h(px(50.0)).flex_none().relative().rounded(px(7.0)).bg(ground)
            .children(small[dark as usize].clone().map(|i| img(i).absolute().size_full().rounded(px(7.0)).object_fit(ObjectFit::Cover)))
            .child(div().absolute().right_0().bottom_0().w(px(62.0)).h(px(38.0)).flex().rounded_tl(px(5.0)).rounded_br(px(7.0)).bg(if dark { hsla(0x212121) } else { white() }).child(bar).child(main))
    };
    let cards = [Scheme::Light, Scheme::Dark, Scheme::System].map(|item| {
        let on = scheme == item;
        let face = div().relative().w(px(76.0)).h(px(50.0)).map(|d| match item {
            Scheme::Light => d.child(sketch(false)),
            Scheme::Dark => d.child(sketch(true)),
            // Its right half is the dark one.
            Scheme::System => d.child(sketch(false)).child(div().absolute().top_0().left(px(38.0)).w(px(38.0)).h(px(50.0)).overflow_hidden().child(div().absolute().left(px(-38.0)).top_0().child(sketch(true)))),
        }).child(div().absolute().inset_0().rounded(px(7.0)).border_1().border_color(l.ink.opacity(0.12)));
        let body = body.clone();
        div().id(item.key()).aria_label(item.title()).aria_selected(on).focusable().tab_stop(true).rounded(px(10.0)).focus_visible(move |s| s.bg(l.ink.opacity(0.12))).cursor_pointer().flex().flex_col().items_center().gap(px(4.0)).child(ringed(item.key().into(), on, 10.0, 1.0, face, cx))
            .child(div().text_size(px(11.0)).line_height(px(14.0)).map(|d| if on { d.font_weight(FontWeight::SEMIBOLD) } else { d.text_color(l.soft) }).child(item.title()))
            .active(|s| s.opacity(0.82))
            .on_click(move |_, window, cx| { if !on { body.chimes.play(Chime::Pick); crate::typing::touch::align(); choose(true, window, cx, |c| c.scheme = item); } })
    });
    div().flex().items_start().gap(px(10.0)).py(px(3.0)).children(cards)
}

// MARK: The pieces, to look at them

/// The pieces the other parts use, side by side, for the pictures of a script.
#[cfg_attr(not(feature = "puppet"), allow(dead_code))]
pub struct Pieces { pub held: Option<f32>, since: Instant }
#[cfg_attr(not(feature = "puppet"), allow(dead_code))]
impl Pieces {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Pieces { Pieces { held: Some(0.0), since: Instant::now() } }
}
#[cfg_attr(not(feature = "puppet"), allow(dead_code))]
fn sample(cx: &App) -> Scrap {
    let l = Look::of(cx);
    let words = |x: f32, y: f32, size: f32, weight, colour, words: &'static str| Part::Words { x, y, size, weight, colour, words: words.into() };
    Scrap { width: 320.0, height: 74.0, radius: 12.0, ground: l.card, line: Some(l.line), parts: vec![
        Part::Fill { x: 14.0, y: 16.0, width: 26.0, height: 26.0, radius: 7.0, colour: hsla(0xE25D4C) },
        words(50.0, 15.0, 13.0, FontWeight::SEMIBOLD, l.ink, "Ordenar las capturas"),
        words(50.0, 34.0, 12.0, FontWeight::NORMAL, l.soft, "Terminado hace un momento"),
        words(14.0, 52.0, 11.0, FontWeight::NORMAL, l.faint, "12 archivos movidos a Imágenes"),
    ] }
}
impl Render for Pieces {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = Look::of(cx);
        let dark = cx.global::<Kept>().dark;
        let tint = dither::ink(0, dark);
        div().size_full().bg(l.paper).text_color(l.ink).p(px(40.0)).flex().flex_col().gap(px(24.0))
            .child(div().flex().items_center().gap(px(20.0)).child(emblem::emblem(64.0)).child(loops::reply_matrix("m", tint, 4.0)).child(loops::spinner("s", tint)).child(loops::shimmer("sh", "Pensando…")))
            .child(dither::image_in_progress("dit", dither::colors(2), self.since, 1.5, "Generando imagen", cx))
            .child(disintegrate::disintegrate("dust", sample(cx)).trailing(10.0).held(self.held))
            .child(div().text_size(px(13.0)).child("Lo de debajo sube cuando la tarjeta se va."))
    }
}
