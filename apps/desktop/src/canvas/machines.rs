//! The machines a page is seen in, with their names as they are sold: a computer, a tablet and a phone, one of them or all beside
//! each other. It only changes how the page is looked at; the design keeps the width it is drawn for until its inspector changes it.
use super::{view::{hover, menu_button}, *};
use crate::{look::*, room::Room, speech::Edge, typing::menu::Entry};
use bruh_core::board::{Kind, Piece, design::{self, Format, Screen}};
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Seen { /// As it is drawn, with the room there is.
    #[default] Own, One(usize), All }
/// What is chosen, and the machine of each kind that was chosen last.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Machines { pub seen: Seen, pub each: [Screen; 3] }
const KINDS: [Format; 3] = [Format::Page, Format::Tablet, Format::Phone];
const KEY: &str = "canvas.screens";

impl Machines {
    /// «all|1280|820|390»: the machines are told by their width, which no two of a kind share.
    fn read(text: &str) -> Machines {
        let mut parts = text.split('|');
        let seen = match parts.next() { Some("all") => Seen::All, Some("0") => Seen::One(0), Some("1") => Seen::One(1), Some("2") => Seen::One(2), _ => Seen::Own };
        let each = KINDS.map(|k| {
            let wide = parts.next().and_then(|w| w.parse::<f64>().ok());
            *k.screens().iter().find(|s| Some(s.w) == wide).unwrap_or(&k.screens()[0])
        });
        Machines { seen, each }
    }
    fn written(&self) -> String {
        let seen = match self.seen { Seen::All => "all".to_owned(), Seen::One(i) => i.to_string(), Seen::Own => String::new() };
        format!("{seen}|{}|{}|{}", self.each[0].w, self.each[1].w, self.each[2].w)
    }
    /// What the page that shows it is given. A component has no machine.
    pub fn told(&self, piece: &Piece) -> Value {
        if Format::of(piece.w) == Format::Component { return json!([]); }
        let round = [10, 24, 44];
        let one = |i: usize| json!({"name": self.each[i].name, "w": self.each[i].w, "h": self.each[i].h, "r": round[i]});
        match self.seen { Seen::Own => json!([]), Seen::One(i) => json!([one(i)]), Seen::All => json!([one(0), one(1), one(2)]) }
    }
}
pub fn now(room: &Room) -> Machines { Machines::read(&room.body.prefs.get::<String>(KEY).unwrap_or_default()) }
pub fn see(room: &mut Room, change: impl FnOnce(&mut Machines), cx: &mut Context<Room>) {
    let mut m = now(room);
    change(&mut m);
    room.body.prefs.set(KEY, m.written());
    cx.notify();
}
fn measure(s: &Screen) -> String { format!("{} × {}", s.w, s.h) }

/// Every machine, under the name of its kind.
fn list(on: impl Fn(usize, &Screen) -> bool, row: impl Fn(usize, Screen) -> Entry) -> Vec<Entry> {
    let mut all = vec![];
    for (i, kind) in KINDS.iter().enumerate() {
        all.push(Entry::header(match i { 0 => t!("Ordenador"), 1 => t!("Tableta"), _ => t!("Móvil") }));
        for s in kind.screens() { all.push(row(i, *s).note(measure(s)).on(on(i, s))); }
    }
    all
}

/// The buttons over a page that is being looked at.
pub fn buttons(room: &Room, piece: &Piece, cx: &mut Context<Room>) -> Option<Div> {
    if Format::of(piece.w) == Format::Component { return None; }
    let l = Look::of(cx);
    let m = now(room);
    let button = |id: &'static str, icon: &'static str, name: String, seen: Seen, cx: &mut Context<Room>| {
        let (on, ink) = (m.seen == seen, l.ink);
        hover(id, name, "", Edge::Center, cx, move |s| div().size(px(26.0)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).when(on, |d| d.bg(ink.opacity(0.13))).child(glyph(icon, 15.5 * s, ink.opacity(if on { 1.0 } else { 0.62 }))))
            .below().click(cx.listener(move |room, _, _, cx| see(room, |m| m.seen = if m.seen == seen { Seen::Own } else { seen }, cx))).done()
    };
    let me = cx.entity().downgrade();
    let words = match m.seen { Seen::Own => t!("Su tamaño").to_owned(), Seen::One(i) => m.each[i].name.to_owned(), Seen::All => t!("Los tres").to_owned() };
    Some(div().flex().flex_none().items_center().gap(px(2.0)).p(px(2.0)).rounded(crate::look::corner::TILE).bg(l.ink.opacity(0.05))
        .child(button("machine-desk", "monitor", tf!("Ver en {name}", name = m.each[0].name), Seen::One(0), cx))
        .child(button("machine-tablet", "ipad", tf!("Ver en {name}", name = m.each[1].name), Seen::One(1), cx))
        .child(button("machine-phone", "smartphone", tf!("Ver en {name}", name = m.each[2].name), Seen::One(2), cx))
        .child(button("machine-all", "columns-3", t!("Ver los tres a la vez").to_owned(), Seen::All, cx))
        .child(menu_button("machine-list", t!("Elegir la pantalla"), Edge::Center, true, cx, move |_, _| {
            let all = me.clone();
            let mut rows = list(|i, s| m.each[i] == *s && m.seen != Seen::Own && (m.seen == Seen::All || m.seen == Seen::One(i)), |i, s| {
                let me = all.clone();
                // With the three in sight, only the one of its kind changes.
                Entry::row(s.name, move |_, cx| { let _ = me.update(cx, |room, cx| see(room, |m| { m.each[i] = s; if m.seen != Seen::All { m.seen = Seen::One(i); } }, cx)); })
            });
            rows.push(Entry::line());
            let me = me.clone();
            rows.push(Entry::row(t!("Su tamaño"), move |_, cx| { let _ = me.update(cx, |room, cx| see(room, |m| m.seen = Seen::Own, cx)); }).on(m.seen == Seen::Own));
            rows
        }, div().h(px(26.0)).pl(px(8.0)).pr(px(8.0)).flex().items_center().gap(px(5.0)).text_size(px(11.5)).font_weight(FontWeight::MEDIUM).whitespace_nowrap().child(words).child(glyph("chevron.down", 10.0, l.soft).bold(true)))))
}

/// The machines a design can be drawn for, for its inspector.
pub fn sizes(me: &WeakEntity<Room>, piece: &Piece) -> Vec<Entry> {
    let (id, wide) = (piece.id.clone(), piece.w);
    let own = design::screen_of(wide);
    list(|_, s| own == Some(*s), |_, s| {
        let (me, id) = (me.clone(), id.clone());
        Entry::row(s.name, move |_, cx| {
            let _ = me.update(cx, |room, cx| {
                // It is as tall as what is in it: the height is measured again.
                if let Some(st) = &mut room.parts.canvas.studio { st.update(&id, Some(t!("Cambiar la pantalla")), |p| (p.w, p.h, p.sized) = (s.w, s.h, false)); }
                cx.notify();
            });
        })
    })
}
pub fn called(piece: &Piece) -> String { design::screen_of(piece.w).map_or_else(|| format!("{} px", piece.w.round()), |s| s.name.to_owned()) }

/// Opens a page with the three machines beside each other.
pub fn beside(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    if room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(id)).is_none_or(|p| p.kind != Kind::Page || p.empty()) { return; }
    if let Some(s) = &mut room.parts.canvas.studio { s.enter(id); if let Some(o) = &mut s.open { o.code = false; } }
    see(room, |m| m.seen = Seen::All, cx);
}

#[cfg(test)]
mod tests {
    use super::{KINDS, Kind, Machines, Piece, Seen, json};
    #[test]
    fn the_machines_are_remembered_and_begin_with_the_small_laptop() {
        let m = Machines::read("");
        assert_eq!((m.seen, m.each[0].name, m.each[0].w), (Seen::Own, "MacBook Air 13″", 1280.0));
        let next = Machines { seen: Seen::All, each: [KINDS[0].screens()[1], m.each[1], m.each[2]] };
        assert_eq!(Machines::read(&next.written()), next);
        // A machine that is not there any more leaves its place to the first.
        assert_eq!(Machines::read("1|99|x").each, m.each);
    }
    #[test]
    fn a_component_is_not_seen_in_a_machine() {
        let m = Machines { seen: Seen::All, ..Machines::read("") };
        assert_eq!(m.told(&Piece::new(Kind::Page, "Botón", 0.0, 0.0, 480.0, 100.0)), json!([]));
        assert_eq!(m.told(&Piece::new(Kind::Page, "Inicio", 0.0, 0.0, 1280.0, 832.0)).as_array().unwrap().len(), 3);
    }
}
