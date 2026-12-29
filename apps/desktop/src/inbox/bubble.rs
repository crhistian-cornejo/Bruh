//! The balloons of each app, so that a conversation reads here as it does there: Messages with its tail at the foot of the last of
//! a run, WhatsApp with its own at the head of the first and the time inside.
use super::*;
use gpui::PathBuilder;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style { Plain, Messages, WhatsApp }
impl Style {
    pub fn of(source: Source) -> Style { match source { Source::IMessage => Style::Messages, Source::WhatsApp => Style::WhatsApp, _ => Style::Plain } }
    /// Which of a run carries the tail.
    pub fn tail(self, first: bool, last: bool) -> bool { if self == Style::WhatsApp { first } else { last } }
    /// The corner of a balloon, and of the picture inside it or on its own.
    pub fn corner(self) -> f32 { if self == Style::WhatsApp { 9.0 } else { 17.0 } }
    pub fn picture(self) -> f32 { match self { Style::Plain => 13.0, Style::Messages => 17.0, Style::WhatsApp => 7.0 } }
}

/// The colour of a balloon and the ink on it. What comes is a step of the ink over whatever is behind: a grey of its own was lost
/// on the grounds that have nearly that grey.
#[derive(Clone, Copy)]
pub struct Skin { pub fill: Hsla, pub ink: Hsla, /** White on a light ground needs the thin shadow of WhatsApp to be seen. */ shade: bool }
pub fn skin(style: Style, mine: bool, sms: bool, l: &Look, cx: &App) -> Skin {
    let dark = l.paper.l < 0.5;
    let of = |fill: u32, ink: u32| Skin { fill: rgb(fill).into(), ink: rgb(ink).into(), shade: false };
    match (style, mine) {
        (Style::Messages, true) if sms => of(if dark { 0x2aa84a } else { 0x30b850 }, 0xffffff),
        (Style::Messages, true) => of(if dark { 0x0a7cf5 } else { 0x0a7cff }, 0xffffff),
        (Style::WhatsApp, true) => Skin { shade: !dark, ..if dark { of(0x144d37, 0xf4f8f5) } else { of(0xd9fdd3, 0x0f1712) } },
        (Style::WhatsApp, false) if !dark => Skin { shade: true, ..of(0xffffff, 0x0f1712) },
        (Style::Plain, true) => { let (fill, ink) = crate::scenery::main_colours(cx); Skin { fill, ink, shade: false } }
        (_, false) => Skin { fill: l.ink.opacity(if dark { 0.13 } else { 0.085 }), ink: l.ink, shade: false },
    }
}
/// The button that sends in each app: the blue or the green of what one says in Messages, the strong green of WhatsApp.
pub fn send(style: Style, sms: bool, l: &Look, cx: &App) -> Option<(Hsla, Hsla)> {
    match style {
        Style::Plain => None,
        Style::Messages => { let own = skin(style, true, sms, l, cx); Some((own.fill, own.ink)) }
        Style::WhatsApp => Some((rgb(0x1fa855).into(), white())),
    }
}
/// The ground of the chats of WhatsApp by day, so that their white is seen as white. By night Bruh's own serves.
pub fn ground(style: Style, l: &Look) -> Option<Hsla> { (style == Style::WhatsApp && l.paper.l >= 0.5).then(|| Hsla::from(rgb(0xe9dfd2)).opacity(0.5)) }

/// The colour of a name in a group of WhatsApp: always the same for the same one.
pub fn name(who: &str, l: &Look) -> Hsla {
    const HUES: [f32; 8] = [0.58, 0.09, 0.94, 0.46, 0.76, 0.02, 0.34, 0.83];
    let dark = l.paper.l < 0.5;
    hsla(HUES[seed(who) % HUES.len()], 0.62, if dark { 0.72 } else { 0.33 }, 1.0)
}
pub fn seed(who: &str) -> usize { who.chars().fold(7, |h, c| (h * 40 + c as usize * 20) % 9973) }

/// A balloon with its words, or whatever it holds, `pad` in from its sides.
pub fn bubble(style: Style, skin: Skin, mine: bool, tail: bool, pad: (f32, f32), inside: impl IntoElement) -> Div {
    let inside = div().relative().min_w_0().px(px(pad.0)).py(px(pad.1)).text_color(skin.ink).child(inside);
    let shade = || vec![gpui::BoxShadow { color: black().opacity(0.13), offset: point(px(0.0), px(1.0)), blur_radius: px(1.0), spread_radius: px(0.0), inset: false }];
    if !tail { return div().relative().rounded(px(style.corner())).bg(skin.fill).when(skin.shade, |d| d.shadow(shade())).child(inside); }
    let shape = canvas(|_, _, _| {}, move |b, _, window, _| {
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let outline = |down: f32| {
            let at = |x: f32, y: f32| b.origin + point(px(if mine { w - x } else { x }), px(y + down));
            let mut path = PathBuilder::fill();
            let r = style.corner().min(h / 2.0);
            // A cubic that reads as a quarter of a circle.
            let k = r * (1.0 - 0.5523);
            // The far side is the same in both: from the head to the foot.
            let far = |path: &mut PathBuilder| {
                path.line_to(at(w - r, 0.0));
                path.cubic_bezier_to(at(w, r), at(w - k, 0.0), at(w, k));
                path.line_to(at(w, h - r));
                path.cubic_bezier_to(at(w - r, h), at(w, h - k), at(w - k, h));
            };
            if style == Style::WhatsApp {
                path.move_to(at(-5.4, 0.0));
                far(&mut path);
                path.line_to(at(r, h));
                path.cubic_bezier_to(at(0.0, h - r), at(k, h), at(0.0, h - k));
                path.line_to(at(0.0, 11.0f32.min(h - r)));
                path.line_to(at(-6.6, 2.7));
                path.curve_to(at(-5.4, 0.0), at(-8.2, 0.0));
            } else {
                path.move_to(at(r, 0.0));
                far(&mut path);
                path.line_to(at(18.0f32.min(w - r), h));
                path.cubic_bezier_to(at(7.0, h - 4.0), at(14.5, h), at(10.5, h - 1.2));
                path.cubic_bezier_to(at(-5.0, h), at(3.6, h - 0.8), at(-0.4, h + 0.5));
                path.cubic_bezier_to(at(0.0, h - 11.0), at(-1.4, h - 2.2), at(0.0, h - 5.5));
                path.line_to(at(0.0, r));
                path.cubic_bezier_to(at(r, 0.0), at(0.0, k), at(k, 0.0));
            }
            path.close();
            path.build()
        };
        if skin.shade { if let Ok(path) = outline(1.0) { window.paint_path(path, black().opacity(0.13)); } }
        if let Ok(path) = outline(0.0) { window.paint_path(path, skin.fill); }
    }).absolute().size_full();
    div().relative().child(shape).child(inside)
}
