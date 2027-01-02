//! Changing a design by hand, in the inspector: the words, the letter, the colours and the space of the element that is picked, and the
//! variables of the whole design. What is measured in the page is what is shown; what is typed goes to the source as its own style.
use super::{fills, inspector::{choice, fold, line}, studio::Pick, view::{hover, menu_button}, *};
use crate::{look::*, room::Room, speech::Edge, typing::menu::Entry};
use bruh_core::board::{Piece, layers::{self, Op}};
use bruh_ui::components::{TextField, plain_area};
use serde_json::{Map, Value, json};

/// What each field changes: how the page tells it and how it is written. The last ones are parts of one style: `fills` writes them.
const FIELDS: [(&str, &str); COUNT] = [("color", "color"), ("background-color", "background-color"), ("font-size", "font-size"), ("line-height", "line-height"), ("letter-spacing", "letter-spacing"),
    ("padding-top", "padding-top"), ("padding-right", "padding-right"), ("padding-bottom", "padding-bottom"), ("padding-left", "padding-left"),
    ("margin-top", "margin-top"), ("margin-right", "margin-right"), ("margin-bottom", "margin-bottom"), ("margin-left", "margin-left"),
    ("row-gap", "gap"), ("border-top-left-radius", "border-radius"), ("opacity", "opacity"), ("border-top-width", "border-width"), ("border-top-color", "border-color"), ("width", "width"), ("height", "height"),
    ("", ""), ("", ""), ("", ""), ("", ""), ("", ""), ("", ""), ("", ""), ("", ""), ("", "")];
const COUNT: usize = 29;
/// How many of them are a style of their own.
const STYLES: usize = 20;
const OPACITY: usize = 15;
const LINE: usize = 3;
const EDGE: usize = 16;
pub(super) const FILL: usize = 20;
pub(super) const AT: usize = 21;
pub(super) const ANGLE: usize = 22;
pub(super) const SHADOW: usize = 23;
pub(super) const SHADE: usize = 26;
pub(super) const SIZE: usize = 27;
pub(super) const GRAIN: usize = 28;
fn tinted(i: usize) -> bool { matches!(i, 0 | 1 | 17 | FILL | SHADE) }

pub struct Hand {
    pub(super) fields: [Entity<InputState>; COUNT], words: Entity<TextareaState>, variable: Entity<InputState>,
    /// What the fields were last given, and of which element: what was typed goes to that one, whatever is picked by then.
    of: (String, usize), shown: [String; COUNT], said: String,
    /// What the element is filled with and the colour of it that is being changed.
    pub(super) fill: fills::Held,
    /// The variable that is being written, of which design, and what it was.
    writing: Option<(String, String, String)>,
}

pub(super) fn tidy(v: f64) -> String { let v = (v * 100.0).round() / 100.0; format!("{}", if v == 0.0 { 0.0 } else { v }) }
/// A value of the page as it is shown: without its unit when it is points, and nothing for what the browser decides.
fn face(i: usize, raw: &str) -> String {
    let raw = raw.trim();
    if matches!(raw, "normal" | "auto") { return String::new(); }
    if i == OPACITY { return raw.parse::<f64>().map_or(raw.into(), |v| tidy(v * 100.0)); }
    if !tinted(i) { if let Ok(v) = raw.trim_end_matches("px").parse::<f64>() { return tidy(v); } }
    raw.into()
}
/// What was typed, as the source takes it. Nothing takes the style away.
fn written(i: usize, said: &str) -> String {
    let said = said.trim();
    if tinted(i) {
        let bare = said.trim_start_matches('#');
        return if matches!(bare.len(), 3 | 4 | 6 | 8) && bare.chars().all(|c| c.is_ascii_hexdigit()) { format!("#{}", bare.to_ascii_lowercase()) } else { said.into() };
    }
    let Ok(v) = said.trim_end_matches(['%', ' ']).replace(',', ".").parse::<f64>() else { return said.into() };
    if i == OPACITY { return tidy((v / 100.0).clamp(0.0, 1.0)); }
    // A small number is a line height in lines, as designers write it; a big one, in points.
    if i == LINE && v <= 4.0 { return tidy(v); }
    format!("{}px", tidy(if matches!(i, 4 | 9..=12) { v } else { v.max(0.0) }))
}

/// A colour as it is written, for its swatch. What this does not know is left without one.
pub fn colour(text: &str, variables: &[(String, String)]) -> Option<Hsla> { shade(text, variables, 0) }
fn shade(text: &str, variables: &[(String, String)], deep: usize) -> Option<Hsla> {
    let text = text.trim();
    if text.starts_with('#') { return Rgba::try_from(text).ok().map(Hsla::from); }
    if let Some(name) = text.strip_prefix("var(").and_then(|t| t.strip_suffix(')')) {
        let name = name.split(',').next()?.trim();
        return (deep < 6).then(|| variables.iter().find(|v| v.0 == name)).flatten().and_then(|v| shade(&v.1, variables, deep + 1));
    }
    let inner = text.strip_prefix("rgba(").or_else(|| text.strip_prefix("rgb("))?.strip_suffix(')')?;
    let all: Vec<f32> = inner.split([',', ' ', '/']).filter(|p| !p.is_empty()).filter_map(|p| p.strip_suffix('%').map_or_else(|| p.parse().ok(), |p| p.parse::<f32>().ok().map(|v| v / 100.0))).collect();
    (all.len() >= 3).then(|| Hsla::from(Rgba { r: all[0] / 255.0, g: all[1] / 255.0, b: all[2] / 255.0, a: all.get(3).copied().unwrap_or(1.0) }))
}
pub fn swatch(of: Option<Hsla>, size: f32, l: &Look) -> Div {
    let dot = div().size(px(size)).flex_none().rounded(px(size * 0.3)).border_1().border_color(l.ink.opacity(0.18));
    match of { Some(c) => dot.bg(c), None => dot.border_dashed() }
}

fn make(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.canvas.ui.hand.is_some() { return; }
    let fields = [(); COUNT].map(|_| cx.new(|cx| InputState::new(window, cx)));
    let words = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 6).submit_on_enter(true));
    let variable = cx.new(|cx| InputState::new(window, cx));
    for f in &fields { cx.subscribe(f, |room, _, e: &InputEvent, cx| if matches!(e, InputEvent::PressEnter { .. } | InputEvent::Blur) { commit(room, cx) }).detach(); }
    cx.subscribe(&words, |room, _, e: &InputEvent, cx| if matches!(e, InputEvent::PressEnter { shift: false, .. } | InputEvent::Blur) { commit(room, cx) }).detach();
    cx.subscribe(&variable, |room, _, e: &InputEvent, cx| if matches!(e, InputEvent::PressEnter { .. } | InputEvent::Blur) { commit(room, cx) }).detach();
    room.parts.canvas.ui.hand = Some(Hand { fields, words, variable, of: Default::default(), shown: Default::default(), said: String::new(), fill: Default::default(), writing: None });
}

/// How the element looks now. What is in the source goes before what was measured: the picture takes a moment to know.
fn values(room: &Room, piece: &Piece, n: usize, layer: &str) -> Option<([String; COUNT], String)> {
    let e = room.parts.canvas.ui.shots.element(&piece.id, n).filter(|e| !e.s.is_empty())?;
    let own = layers::styles(&piece.html, layer);
    let mut all: [String; COUNT] = std::array::from_fn(|i| {
        if i >= STYLES { return String::new(); }
        let written = own.iter().rev().find(|(k, _)| k == FIELDS[i].1).map(|(_, v)| v.as_str());
        // A variable is told by the colour it is, and a measure in other units by its points.
        match written.filter(|v| if tinted(i) { v.starts_with('#') } else { v.ends_with("px") || v.parse::<f64>().is_ok() }) { Some(v) => face(i, v), None => face(i, e.look(FIELDS[i].0)) }
    });
    fills::values(room, piece, n, layer, &mut all);
    Some((all, layers::words(&piece.html, layer).unwrap_or_default()))
}
pub(super) fn picked(room: &Room) -> Option<(Piece, usize, String)> {
    let s = room.parts.canvas.studio.as_ref()?;
    let pick = s.pick.as_ref().filter(|_| s.many.is_empty())?;
    let (n, piece) = (pick.n?, s.board.piece(&pick.piece)?.clone());
    let layer = layers::layer_at(&piece.html, n)?;
    Some((piece, n, layer))
}
fn sync(room: &mut Room, piece: &Piece, n: usize, layer: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    fills::sync(room, piece, n, layer);
    let Some((now, said)) = values(room, piece, n, layer) else { return false };
    let hand = room.parts.canvas.ui.hand.as_mut().unwrap();
    let other = hand.of != (piece.id.clone(), n);
    for (i, next) in now.into_iter().enumerate() {
        let has = hand.fields[i].read(cx).value().to_string();
        if other || has == hand.shown[i] {
            if has != next { hand.fields[i].update(cx, |f, cx| f.set_value(next.clone(), window, cx)); }
            hand.shown[i] = next;
        }
    }
    let has = hand.words.read(cx).value().to_string();
    if other || has == hand.said {
        if has != said { hand.words.update(cx, |f, cx| f.set_value(said.clone(), window, cx)); }
        hand.said = said;
    }
    hand.of = (piece.id.clone(), n);
    true
}

/// Applies what was typed, all of it as one step.
pub fn commit(room: &mut Room, cx: &mut Context<Room>) {
    let Some(hand) = room.parts.canvas.ui.hand.as_mut() else { return };
    let (mut styles, mut others) = (Map::new(), vec![]);
    for (i, f) in hand.fields.iter().enumerate() {
        let said = f.read(cx).value().to_string();
        if said == hand.shown[i] { continue; }
        if i >= STYLES { others.push((i, if tinted(i) { written(i, &said) } else { said.trim().replace(',', ".") })); hand.shown[i] = said; continue; }
        styles.insert(FIELDS[i].1.into(), Value::String(written(i, &said)));
        hand.shown[i] = said;
    }
    let said = hand.words.read(cx).value().to_string();
    let text = (said != hand.said).then(|| { hand.said = said.clone(); said });
    let (id, n) = hand.of.clone();
    // It is called by its words, here and in the chat.
    if let (Some(text), Some(pick)) = (text.as_ref().filter(|t| !t.trim().is_empty()), room.parts.canvas.studio.as_mut().and_then(|s| s.pick.as_mut()).filter(|p| p.piece == id && p.n == Some(n))) { pick.name = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect(); }
    let hand = room.parts.canvas.ui.hand.as_mut().unwrap();
    let variable = hand.writing.take().map(|(piece, name, was)| (piece, name, was, hand.variable.read(cx).value().trim().to_string()));
    if let Some((piece, name, was, now)) = variable {
        if now != was && !now.is_empty() { apply(room, &piece, |_| vec![Op::SetVariables { variables: Map::from_iter([(name, Value::String(now))]) }], cx); }
        cx.notify();
    }
    if !others.is_empty() { styles.extend(fills::written(room, &id, n, &others)); }
    // A border without a kind is not drawn, whatever its width.
    if styles.contains_key(FIELDS[EDGE].1) && room.parts.canvas.ui.shots.element(&id, n).is_none_or(|e| matches!(e.look("border-top-style"), "" | "none")) { styles.insert("border-style".into(), json!("solid")); }
    if styles.is_empty() && text.is_none() { return; }
    apply(room, &id, |html| {
        let Some(layer) = layers::layer_at(html, n) else { return vec![] };
        let mut ops = vec![];
        if let Some(text) = text.filter(|t| !t.trim().is_empty()) { ops.push(Op::SetText { layer: layer.clone(), text }); }
        if !styles.is_empty() { ops.push(Op::SetStyles { layer, styles }); }
        ops
    }, cx);
}
/// Does them, or says why not.
fn apply(room: &mut Room, id: &str, ops: impl FnOnce(&str) -> Vec<Op>, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    let Some(html) = s.board.piece(id).map(|p| p.html.clone()) else { return };
    let ops = ops(&html);
    if let Err(why) = s.by_hand(id, &ops) { s.notice = why; }
    cx.notify();
}
/// One style of the element that is picked.
pub fn style(room: &mut Room, name: &str, value: &str, cx: &mut Context<Room>) { put(room, &[(name, value.to_owned())], cx) }
/// Several at once, as one step.
pub fn put(room: &mut Room, all: &[(&str, String)], cx: &mut Context<Room>) {
    commit(room, cx);
    let Some((piece, _, layer)) = picked(room) else { return };
    let styles = all.iter().map(|(name, value)| ((*name).to_owned(), json!(value))).collect();
    apply(room, &piece.id, |_| vec![Op::SetStyles { layer, styles }], cx);
}
/// Up and down change a measure by one, or by ten with Shift. `false` when none of them has the keyboard.
pub fn arrows(room: &mut Room, by: f64, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let Some(hand) = &room.parts.canvas.ui.hand else { return false };
    let Some((i, field)) = hand.fields.iter().enumerate().filter(|(i, _)| !tinted(*i)).find(|(_, f)| f.read(cx).focus_handle(cx).is_focused(window)).map(|(i, f)| (i, f.clone())) else { return false };
    let has = field.read(cx).value().to_string();
    let v = if has.trim().is_empty() { Some(0.0) } else { has.trim().replace(',', ".").parse::<f64>().ok() };
    let Some(v) = v else { return true };
    // Lines and letters are changed by a little.
    let by = if i == LINE && v <= 4.0 || i == 4 { by / 10.0 } else { by };
    field.update(cx, |f, cx| f.set_value(tidy(v + by), window, cx));
    commit(room, cx);
    true
}

/// The families there are to choose: what the design already uses goes first.
fn families(room: &Room, piece: &Piece) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = vec![];
    let short = |f: &str| f.split(',').next().unwrap_or("").trim().trim_matches(['"', '\'']).to_owned();
    let mut add = |name: String, value: String| if !name.is_empty() && !all.iter().any(|x| x.0 == name) { all.push((name, value)); };
    for e in room.parts.canvas.ui.shots.elements(&piece.id) { let f = e.look("font-family"); add(called(&short(f)), f.into()); }
    for (name, value) in [("Avenir Next", "\"Avenir Next\", \"Helvetica Neue\", sans-serif"), ("Helvetica Neue", "\"Helvetica Neue\", Arial, sans-serif"), ("Georgia", "Georgia, \"Times New Roman\", serif"), ("Didot", "Didot, \"Bodoni MT\", Georgia, serif"), ("Menlo", "ui-monospace, Menlo, Consolas, monospace")] { add(name.into(), value.into()); }
    add(t!("La del sistema").into(), "-apple-system, BlinkMacSystemFont, \"Segoe UI\", sans-serif".into());
    all
}
fn called(name: &str) -> String { match name { "-apple-system" | "system-ui" | "BlinkMacSystemFont" => t!("La del sistema").into(), "ui-monospace" => "Menlo".into(), n => n.into() } }
fn weight(w: &str) -> &'static str { match w { "300" => t!("Fina"), "500" => t!("Media"), "600" => t!("Seminegrita"), "700" | "bold" => t!("Negrita"), "800" | "900" => t!("Muy negra"), _ => t!("Normal") } }

/// Not a style, but the colour of the fill that is being changed, or the one of the shadow.
pub(super) const STOP: &str = "stop";
pub(super) const CAST: &str = "cast";
fn tint(room: &mut Room, prop: &str, value: &str, cx: &mut Context<Room>) {
    let i = match prop { STOP => FILL, CAST => SHADE, name => return style(room, name, value, cx) };
    commit(room, cx);
    let Some((piece, n, _)) = picked(room) else { return };
    let styles = fills::written(room, &piece.id, n, &[(i, value.to_owned())]);
    let styles: Vec<(&str, String)> = styles.iter().map(|(k, v)| (k.as_str(), v.as_str().unwrap_or_default().to_owned())).collect();
    put(room, &styles, cx);
}
/// The colours to choose from: the variables of the design, and the others that are in it.
pub(super) fn colours(room: &Room, piece: &Piece, me: &WeakEntity<Room>, prop: &'static str) -> Vec<Entry> {
    let variables = layers::variables(&piece.html);
    let set = |value: String, title: String, of: Hsla| {
        let me = me.clone();
        Entry::row(title, move |_, cx| { let _ = me.update(cx, |room, cx| tint(room, prop, &value, cx)); }).picture(move |_, cx| swatch(Some(of), 15.0, &Look::of(cx)).into_any_element())
    };
    let mut all = vec![];
    for (name, value) in variables.iter().filter_map(|(n, v)| colour(v, &variables).map(|c| (n, c))) { all.push(set(format!("var({name})"), name.trim_start_matches('-').replace('-', " "), value)); }
    if !all.is_empty() { all.insert(0, Entry::header(t!("Variables"))); }
    let mut had: Vec<String> = vec![];
    for e in room.parts.canvas.ui.shots.elements(&piece.id) { for c in [e.look("color"), e.look("background-color")] { if !c.is_empty() && !had.iter().any(|h| h == c) { had.push(c.into()); } } }
    let used: Vec<Entry> = had.into_iter().filter_map(|h| colour(&h, &[]).map(|c| (h, c))).filter(|(_, c)| !variables.iter().any(|v| colour(&v.1, &variables) == Some(*c))).take(8).map(|(h, c)| set(h.clone(), h, c)).collect();
    if !used.is_empty() { all.push(Entry::header(t!("En el diseño"))); all.extend(used); }
    if matches!(prop, STOP | CAST) { return all; }
    all.push(Entry::line());
    let me = me.clone();
    all.push(Entry::row(t!("Quitar"), move |_, cx| { let _ = me.update(cx, |room, cx| style(room, prop, "", cx)); }));
    all
}

pub(super) fn cell(field: &Entity<InputState>, name: &'static str, off: bool, cx: &mut Context<Room>) -> impl IntoElement + use<> {
    let l = Look::of(cx);
    TextField::new(field, cx).words(12.0).disabled(off).label(name).flex_1().min_w_0().pr(px(4.0)).gap(px(6.0)).h(px(28.0)).rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.055)).when(off, |d| d.opacity(0.5))
        .child(div().flex_none().text_size(text::SMALL).text_color(l.soft).child(name))
        .on_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" {
            cx.stop_propagation();
            forget(room, window, cx);
        }))
}
/// Back to what it was, and the keys to the canvas.
fn forget(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if let Some(h) = &mut room.parts.canvas.ui.hand { h.of = Default::default(); h.writing = None; let had: Vec<_> = h.fields.iter().map(|f| f.read(cx).value().to_string()).collect(); for (i, v) in had.into_iter().enumerate() { h.shown[i] = v; } }
    if let Some(focus) = room.parts.canvas.ui.focus.clone() { focus.focus(window, cx); }
    cx.notify();
}
pub(super) fn pair() -> Div { div().flex().gap(px(6.0)) }

/// The element that is picked, to change it.
pub fn element(room: &mut Room, pick: &Pick, mut body: Stateful<Div>, window: &mut Window, cx: &mut Context<Room>) -> Stateful<Div> {
    make(room, window, cx);
    let l = Look::of(cx);
    let Some((piece, n, layer)) = picked(room).filter(|p| p.0.id == pick.piece) else { return body };
    if !sync(room, &piece, n, &layer, window, cx) {
        return body.child(div().pt(px(12.0)).text_size(text::NOTE).text_color(l.soft).child(t!("Se está midiendo…")));
    }
    let off = piece.locked || room.parts.canvas.studio.as_ref().is_some_and(|s| s.busy(&piece.id));
    let look = |k: &str| room.parts.canvas.ui.shots.element(&piece.id, n).map(|e| e.look(k).to_owned()).unwrap_or_default();
    let own = layers::styles(&piece.html, &layer);
    let value = |k: &str| own.iter().rev().find(|(x, _)| x == k).map_or_else(|| look(k), |x| x.1.clone());
    let (family, heavy, side, display) = (value("font-family"), value("font-weight"), value("text-align"), value("display"));
    let (way, across, along) = (value("flex-direction"), value("align-items"), value("justify-content"));
    let hand = room.parts.canvas.ui.hand.as_ref().unwrap();
    let (f, words, said) = (hand.fields.clone(), hand.words.clone(), !hand.said.is_empty());
    let me = cx.entity().downgrade();
    if said {
        body = body.child(div().px(px(8.0)).py(px(5.0)).rounded(corner::SMALL).bg(l.ink.opacity(0.055)).child(plain_area(&words).text_size(px(12.0)).disabled(off)));
    }
    let set = |all: Vec<(String, bool, Vec<(&'static str, &'static str)>)>| { let me = me.clone(); move |_: &mut Window, _: &mut App| all.iter().map(|(name, on, styles)| {
        let (me, styles) = (me.clone(), styles.clone());
        Entry::row(name.clone(), move |_, cx| { let _ = me.update(cx, |room, cx| put(room, &styles.iter().map(|(k, v)| (*k, (*v).to_owned())).collect::<Vec<_>>(), cx)); }).on(*on)
    }).collect::<Vec<_>>() };

    let (head, open) = fold(room, "layout", t!("Disposición"), cx);
    body = body.child(head);
    if open {
        let (flex, grid) = (display.contains("flex"), display.contains("grid"));
        let column = way.starts_with("column");
        let ways = vec![(t!("Bloque").to_owned(), !flex && !grid, vec![("display", "block")]), (t!("Fila").into(), flex && !column, vec![("display", "flex"), ("flex-direction", "row")]), (t!("Columna").into(), flex && column, vec![("display", "flex"), ("flex-direction", "column")]), (t!("Cuadrícula").into(), grid, vec![("display", "grid")])];
        let now = ways.iter().find(|w| w.1).map(|w| w.0.clone()).unwrap_or_default();
        body = body.child(pair().child(cell(&f[18], "W", off, cx)).child(cell(&f[19], "H", off, cx)))
            .child(line(t!("Reparto"), choice("hand-way", t!("Reparto"), now, cx, set(ways)), &l));
        if flex || grid {
            let ends = |name: &'static str, now: &str, more: (&'static str, &'static str)| -> (String, Vec<(String, bool, Vec<(&'static str, &'static str)>)>) {
                let on = |v: &str| now == v || v == "flex-start" && now == "start" || v == "flex-end" && now == "end" || v == more.1 && matches!(now, "normal" | "") && more.1 == "stretch" || v == "flex-start" && matches!(now, "normal" | "") && more.1 != "stretch";
                let all: Vec<_> = [(t!("Al principio"), "flex-start"), (t!("Al centro"), "center"), (t!("Al final"), "flex-end"), more].into_iter().map(|(words, v)| (words.to_owned(), on(v), vec![(name, v)])).collect();
                (all.iter().find(|x| x.1).map_or_else(|| now.to_owned(), |x| x.0.clone()), all)
            };
            let ((a, across), (b, along)) = (ends("align-items", &across, (t!("Estirar"), "stretch")), ends("justify-content", &along, (t!("Repartir el espacio"), "space-between")));
            body = body.child(line(t!("A lo ancho"), choice(if column { "hand-across" } else { "hand-along" }, t!("A lo ancho"), if column { a.clone() } else { b.clone() }, cx, set(if column { across.clone() } else { along.clone() })), &l))
                .child(line(t!("A lo alto"), choice(if column { "hand-along" } else { "hand-across" }, t!("A lo alto"), if column { b } else { a }, cx, set(if column { along } else { across })), &l))
                .child(pair().pt(px(6.0)).child(cell(&f[13], t!("Separación"), off, cx)));
        }
        // The four sides in one row, as the hands of a clock.
        for (name, first) in [(t!("Relleno"), 5usize), (t!("Margen"), 9)] {
            let mut four = div().flex().gap(px(4.0));
            for (k, side) in [(0usize, "arrow-up"), (1, "arrow-right"), (2, "arrow-down"), (3, "arrow-left")] {
                four = four.child(small(&f[first + k], side, [t!("Arriba"), t!("Der."), t!("Abajo"), t!("Izq.")][k], off, cx));
            }
            body = body.child(super::inspector::caption(name, &l)).child(four);
        }
    }

    let (head, open) = fold(room, "type", t!("Tipografía"), cx);
    body = body.child(head);
    if open {
        let fonts = families(room, &piece);
        let now = called(family.split(',').next().unwrap_or("").trim().trim_matches(['"', '\'']));
        let faces = { let (me, now) = (me.clone(), now.clone()); move |_: &mut Window, _: &mut App| fonts.iter().map(|(name, value)| { let (me, value) = (me.clone(), value.clone()); Entry::row(name.clone(), move |_, cx| { let _ = me.update(cx, |room, cx| style(room, "font-family", &value, cx)); }).on(*name == now) }).collect() };
        let weights = set(["300", "400", "500", "600", "700", "800"].into_iter().map(|w| (weight(w).to_owned(), weight(w) == weight(&heavy), vec![("font-weight", w)])).collect());
        let ink = l.ink;
        let mut sides = div().flex().gap(px(1.0));
        for (to, icon, name) in [("left", "text-align-start", t!("Alinear a la izquierda")), ("center", "text-align-center", t!("Centrar")), ("right", "text-align-end", t!("Alinear a la derecha"))] {
            let on = side == to || to == "left" && side == "start" || to == "right" && side == "end";
            sides = sides.child(hover(SharedString::from(format!("hand-{to}")), name, "", Edge::Trailing, cx, move |s| div().size(px(26.0)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).when(on, |d| d.bg(ink.opacity(0.13))).child(glyph(icon, 14.0 * s, ink)))
                .click(cx.listener(move |room, _, _, cx| style(room, "text-align", to, cx))).done());
        }
        body = body.child(choice("hand-family", t!("Tipografía"), now, cx, faces))
            .child(div().pt(px(6.0)).flex().items_center().justify_between().child(choice("hand-weight", t!("Grosor"), weight(&heavy).into(), cx, weights)).child(sides))
            .child(pair().pt(px(6.0)).child(cell(&f[2], t!("Cuerpo"), off, cx)).child(cell(&f[LINE], t!("Línea"), off, cx)))
            .child(pair().pt(px(6.0)).child(cell(&f[4], t!("Entre letras"), off, cx)))
            .child(ink_row(room, &piece, 0, t!("Texto"), off, cx).pt(px(6.0)));
    }

    body = fills::ground(room, &piece, body, off, cx);

    let (head, open) = fold(room, "edge", t!("Borde"), cx);
    body = body.child(head);
    if open {
        body = body.child(pair().child(cell(&f[EDGE], t!("Grosor"), off, cx)).child(cell(&f[14], t!("Esquinas"), off, cx))).child(ink_row(room, &piece, 17, t!("Color"), off, cx).pt(px(6.0)));
    }

    let (head, open) = fold(room, "effects", t!("Efectos"), cx);
    body = body.child(head);
    if open { body = fills::shade(room, &piece, body.child(pair().child(cell(&f[OPACITY], t!("Opacidad"), off, cx))), off, cx); }
    body
}
/// A colour with its square, which opens the ones to choose from, and what it is written.
pub(super) fn ink_row(room: &Room, piece: &Piece, i: usize, name: &'static str, off: bool, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let Some(hand) = &room.parts.canvas.ui.hand else { return div() };
    let (f, of, me) = (hand.fields[i].clone(), piece.id.clone(), cx.entity().downgrade());
    let dot = colour(&f.read(cx).value(), &layers::variables(&piece.html));
    let prop = match i { FILL => STOP, SHADE => CAST, i => FIELDS[i].1 };
    let dot = menu_button(SharedString::from(format!("hand-colour-{i}")), t!("Elegir un color"), Edge::Leading, true, cx, move |_, cx| me.clone().update(cx, |room, cx| {
        let me = cx.entity().downgrade();
        room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(&of)).cloned().map(|p| colours(room, &p, &me, prop)).unwrap_or_default()
    }).unwrap_or_default(), div().p(px(3.0)).child(swatch(dot, 20.0, &l)));
    div().flex().items_center().gap(px(5.0)).child(dot).child(cell(&f, name, off, cx))
}
/// A field told by a sign, where four go in a row.
fn small(field: &Entity<InputState>, icon: &'static str, name: &'static str, off: bool, cx: &mut Context<Room>) -> impl IntoElement + use<> {
    let l = Look::of(cx);
    TextField::new(field, cx).words(11.0).disabled(off).label(name).flex_1().min_w_0().pl(px(4.0)).pr(px(2.0)).gap(px(2.0)).rounded(corner::SMALL).bg(l.ink.opacity(0.055)).when(off, |d| d.opacity(0.5))
        .child(glyph(icon, 9.0, l.soft).flex_none())
        .on_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" { cx.stop_propagation(); forget(room, window, cx) }))
}

/// What a variable is about, to keep together the ones that are alike.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sort { Colour, Letter, Measure, Shadow, Other }
fn sort(name: &str, value: &str, all: &[(String, String)]) -> Sort {
    if colour(value, all).is_some() || ["oklch(", "oklab(", "hsl(", "hsla(", "color-mix(", "color("].iter().any(|k| value.starts_with(k)) { return Sort::Colour; }
    if value.contains("serif") || value.contains("monospace") || value.contains("system") || name.contains("font") && value.contains(',') { return Sort::Letter; }
    if bruh_core::board::fill::shadows(value).is_some_and(|s| !s.is_empty()) { return Sort::Shadow; }
    if value.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '.' | '-')) && !value.contains(' ') || value.starts_with("clamp(") || value.starts_with("calc(") || value.starts_with("min(") || value.starts_with("max(") { return Sort::Measure; }
    Sort::Other
}
/// The variables of a design, in families: a click on one writes in it.
pub fn variables(room: &mut Room, piece: &Piece, mut body: Stateful<Div>, window: &mut Window, cx: &mut Context<Room>) -> Stateful<Div> {
    let all = layers::variables(&piece.html);
    if all.is_empty() { return body; }
    make(room, window, cx);
    let l = Look::of(cx);
    for (key, title, kind) in [("v-colour", t!("Colores"), Sort::Colour), ("v-letter", t!("Tipografías"), Sort::Letter), ("v-measure", t!("Medidas"), Sort::Measure), ("v-shadow", t!("Sombras"), Sort::Shadow), ("v-other", t!("Otras variables"), Sort::Other)] {
        let own: Vec<(usize, &(String, String))> = all.iter().enumerate().filter(|(_, v)| sort(&v.0, &v.1, &all) == kind).take(60).collect();
        if own.is_empty() { continue; }
        let (head, open) = fold(room, key, title, cx);
        body = body.child(head);
        if !open { continue; }
        // The palette at a glance.
        if kind == Sort::Colour && own.len() > 2 {
            body = body.child(own.iter().filter_map(|(_, v)| colour(&v.1, &all)).fold(div().h(px(26.0)).mb(px(6.0)).flex_none().flex().rounded(corner::SMALL).overflow_hidden().border_1().border_color(l.ink.opacity(0.10)), |d, c| d.child(div().flex_1().h_full().bg(c))));
        }
        let hand = room.parts.canvas.ui.hand.as_ref().unwrap();
        let (writing, field) = (hand.writing.as_ref().filter(|w| w.0 == piece.id).map(|w| w.1.clone()), hand.variable.clone());
        for (i, (name, value)) in own {
            let title = name.trim_start_matches('-').to_owned();
            // What does not fit beside its name goes under it, whole.
            let long = title.chars().count() + value.chars().count() > 25;
            let mut row = div().id(("hand-variable", i)).min_h(px(28.0)).flex_none().px(px(5.0)).flex().items_center().gap(px(7.0)).rounded(corner::SMALL).text_size(px(12.0));
            if kind == Sort::Colour { row = row.child(swatch(colour(value, &all), 17.0, &l)); }
            if writing.as_deref() == Some(name) {
                row = row.bg(l.ink.opacity(0.055)).child(div().flex_none().max_w(px(76.0)).truncate().text_color(l.soft).child(title)).child(TextField::new(&field, cx).words(12.0).label(t!("Valor")).flex_1().min_w_0());
            } else {
                let (id, name, value) = (piece.id.clone(), name.clone(), value.clone());
                row = row.cursor_pointer().hover(|s| s.bg(l.ink.opacity(0.06)));
                row = if long { row.py(px(5.0)).child(div().flex_1().min_w_0().flex().flex_col().child(div().truncate().child(title)).child(div().text_size(text::SMALL).text_color(l.soft).line_clamp(3).child(value.clone()))) }
                    else { row.child(div().flex_1().min_w_0().truncate().child(title)).child(div().flex_none().text_color(l.soft).child(value.clone())) };
                row = row.on_click(cx.listener(move |room, _, window, cx| {
                    commit(room, cx);
                    let Some(h) = &mut room.parts.canvas.ui.hand else { return };
                    h.writing = Some((id.clone(), name.clone(), value.clone()));
                    let value = value.clone();
                    h.variable.update(cx, |f, cx| { f.set_value(value, window, cx); f.focus(window, cx); });
                    cx.notify();
                }));
            }
            body = body.child(row);
        }
    }
    body
}

#[cfg(feature = "puppet")]
pub fn type_in(room: &mut Room, i: usize, words: &str, window: &mut Window, cx: &mut Context<Room>) {
    make(room, window, cx);
    let h = room.parts.canvas.ui.hand.as_ref().unwrap();
    // After the words of the element, the variable that is being written.
    if i == 17 { h.variable.clone().update(cx, |f, cx| f.set_value(words.to_owned(), window, cx)); return commit(room, cx); }
    let i = if i > 17 { i - 2 } else if i == 16 { COUNT } else { i };
    if i < COUNT { h.fields[i].clone().update(cx, |f, cx| f.set_value(words.to_owned(), window, cx)); } else { h.words.clone().update(cx, |f, cx| f.set_value(words.to_owned(), window, cx)); }
    commit(room, cx);
}

#[cfg(test)]
mod tests {
    use super::{OPACITY, LINE, Sort, colour, face, sort, written};
    #[test]
    fn measures_are_shown_bare_and_written_whole() {
        assert_eq!((face(2, "18px"), face(3, "normal"), face(OPACITY, "0.5"), face(5, "7.333px")), ("18".into(), String::new(), "50".into(), "7.33".into()));
        assert_eq!((written(2, "18"), written(LINE, "1,4"), written(LINE, "28"), written(OPACITY, "50 %"), written(2, "1.5rem")), ("18px".into(), "1.4".into(), "28px".into(), "0.5".into(), "1.5rem".into()));
        // Only the margins and the letters go under zero.
        assert_eq!((written(5, "-4"), written(9, "-4"), written(2, "")), ("0px".into(), "-4px".into(), String::new()));
        assert_eq!((written(0, "FFAA00"), written(1, "var(--x)")), ("#ffaa00".into(), "var(--x)".into()));
    }
    #[test]
    fn variables_are_told_apart() {
        for (name, value, kind) in [("--a", "#c60", Sort::Colour), ("--b", "oklch(0.7 0.1 40)", Sort::Colour), ("--c", "var(--a)", Sort::Colour), ("--letra", "\"Avenir Next\", sans-serif", Sort::Letter), ("--r", "12px", Sort::Measure),
            ("--t", "clamp(1rem, 2vw, 3rem)", Sort::Measure), ("--s", "0 8px 24px rgba(0,0,0,.2)", Sort::Shadow), ("--curva", "cubic-bezier(.2, 0, 0, 1)", Sort::Other), ("--g", "linear-gradient(red, blue)", Sort::Other)] {
            assert_eq!(sort(name, value, &[("--a".into(), "#c60".into())]), kind, "{name}");
        }
    }
    #[test]
    fn a_colour_is_known_through_its_variables() {
        let v = vec![("--a".to_owned(), "var(--b)".to_owned()), ("--b".to_owned(), "#ff0000".to_owned()), ("--c".to_owned(), "var(--c)".to_owned())];
        assert_eq!(colour("var(--a)", &v), colour("rgb(255, 0, 0)", &v));
        assert!(colour("var(--c)", &v).is_none() && colour("12px", &v).is_none());
    }
}
