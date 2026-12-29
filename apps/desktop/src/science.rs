//! «Bruh Ciencia»: the card that offers it over the field when the conversation is about papers, and the window where one says
//! once how the references are wanted. What it does is in `scholar`.
use crate::{feel::tap, look::*, room::Room, tunes::kit::tabs, typing::suggest::sheet};
use bruh_papers::scholar::{Style, academic};
use gpui::{prelude::*, *};
use std::{collections::HashMap, path::Path};

#[derive(Default)]
pub struct State {
    open: Option<Draft>,
    /// The message last looked at, by conversation and place, and whether it asks for it: the field is drawn many times.
    read: Option<(String, usize, bool)>,
    /// Whether each PDF attached looks academic; `false` too while it is being read.
    papers: HashMap<String, bool>,
}
struct Draft { style: Style, only_free: bool, bases: bool, focus: FocusHandle }
impl State { pub fn shown(&self) -> bool { self.open.is_some() } }

/// Whether the last message of the user is about academic work. In a project it is not offered: there one talks of code.
fn fits(room: &mut Room, cx: &mut Context<Room>) -> bool {
    let kept = room.desk.read(|s| (s.prefs.science.on, s.prefs.science.later));
    if kept != (false, false) { return false; }
    let Some(id) = room.chat.clone() else { return false };
    let Some((at, text, files)) = room.of(|c| c.items.iter().enumerate().rev().find(|(_, i)| i.mine).filter(|_| c.project.is_none()).map(|(n, i)| (n, i.text.clone(), i.files.clone()))).flatten() else { return false };
    let said = match &room.parts.science.read {
        Some((chat, place, said)) if *chat == id && *place == at => *said,
        _ => { let said = bruh_core::science::asks(&text); room.parts.science.read = Some((id, at, said)); said }
    };
    if said { return true; }
    let mut found = false;
    for file in files.into_iter().filter(|f| Path::new(f).extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))) {
        if let Some(yes) = room.parts.science.papers.get(&file) { found |= *yes; continue; }
        room.parts.science.papers.insert(file.clone(), false);
        cx.spawn(async move |this, cx| {
            let path = file.clone();
            if cx.background_executor().spawn(async move { academic(Path::new(&path)) }).await { let _ = this.update(cx, |room, cx| { room.parts.science.papers.insert(file, true); cx.notify(); }); }
        }).detach();
    }
    found
}

/// The card over the field. `wide` is what the field measures, or 0 before it is known.
pub fn offer(room: &mut Room, wide: f32, cx: &mut Context<Room>) -> Option<AnyElement> {
    if room.parts.science.shown() || !fits(room, cx) { return None; }
    let l = Look::of(cx);
    let narrow = wide > 0.0 && wide < 520.0;
    let tile = div().size(px(36.0)).flex_none().flex().items_center().justify_center().rounded(corner::ROW).bg(l.ink.opacity(0.07)).child(glyph("flask", 20.0, l.ink));
    let words = div().flex_1().min_w_0().flex().flex_col()
        .child(div().text_size(text::BODY).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Activa Bruh Ciencia")))
        .child(div().text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(t!("Papers similares y referencias a tu manera.")));
    let buttons = div().flex_none().flex().items_center().justify_end().gap(px(6.0))
        .child(button("science-later", t!("Ahora no"), false, cx).on_click(cx.listener(|room, _, _, cx| { room.desk.prefer(|p| p.science.later = true); cx.notify(); })))
        .child(button("science-open", t!("Configurar"), true, cx).on_click(cx.listener(|room, _, window, cx| open(room, window, cx))));
    let head = div().flex().items_center().gap(px(10.0)).child(tile).child(words);
    let card = div().p(px(10.0)).rounded(corner::PANEL).bg(crate::scenery::field(0.06, cx)).border_1().border_color(l.ink.opacity(0.10))
        .map(|d| if narrow { d.flex().flex_col().gap(px(8.0)).child(head).child(buttons) } else { d.child(head.child(buttons)) });
    Some(rise("science-offer", card, cx))
}

pub fn open(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let kept = room.desk.read(|s| s.prefs.science.clone());
    let focus = cx.focus_handle();
    focus.focus(window, cx);
    room.parts.science.open = Some(Draft { style: Style::of(&kept.style).unwrap_or(Style::ALL[0]), only_free: kept.only_free, bases: kept.bases, focus });
    cx.notify();
}
fn leave(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.science.open.take().is_none() { return; }
    room.fields.text.clone().update(cx, |f, cx| f.focus(window, cx));
    cx.notify();
}
fn keep(room: &mut Room, on: bool, window: &mut Window, cx: &mut Context<Room>) {
    let Some(d) = &room.parts.science.open else { return };
    let (style, only_free, bases) = (d.style.name().to_owned(), d.only_free, d.bases);
    // Whoever turned it off has already said no: it is not offered again.
    room.desk.prefer(|p| p.science = bruh_core::science::Science { on, later: true, style, only_free, bases });
    leave(room, window, cx);
}

pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let d = room.parts.science.open.as_ref()?;
    let (style, only_free, bases, focus) = (d.style, d.only_free, d.bases, d.focus.clone());
    let l = Look::of(cx);
    let on = room.desk.read(|s| s.prefs.science.on);
    let me = cx.entity().downgrade();
    let me_too = me.clone();
    let row = |art: &str, words: &'static str, more: &'static str| div().flex().items_center().gap(px(10.0))
        .child(div().size(px(32.0)).flex_none().flex().items_center().justify_center().rounded(corner::ROW).bg(l.ink.opacity(0.06)).child(glyph(art, 18.0, l.ink)))
        .child(div().flex_1().min_w_0().flex().flex_col()
            .child(div().text_size(text::BODY).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).child(words))
            .child(div().text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(more)));
    let label = |words: &'static str| div().px(px(2.0)).text_size(text::NOTE).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(words);
    let styles = Style::ALL.into_iter().enumerate().map(|(n, one)| {
        let lit = one == style;
        tap(("science-style", n), move |p, _, _| div().h(px(28.0)).px(px(11.0)).flex().items_center().rounded_full().text_size(text::NOTE).font_weight(FontWeight::MEDIUM)
            .bg(if lit { l.ink } else { l.ink.opacity(0.06 + 0.05 * p.light) }).text_color(if lit { l.paper } else { l.ink }).child(one.name()))
            .h(px(28.0)).aria_label(one.name())
            .on_click(cx.listener(move |room, _, _, cx| { if let Some(d) = &mut room.parts.science.open { d.style = one; } cx.notify(); }))
    }).collect::<Vec<_>>();
    let which = tabs("science-free", &[t!("Solo gratuitos"), t!("También de pago")], !only_free as usize, window, cx, move |i, _, cx| { let _ = me.update(cx, |room, cx| { if let Some(d) = &mut room.parts.science.open { d.only_free = i == 0; } cx.notify(); }); });
    let who = me_too.clone();
    let life = crate::tunes::kit::switch("science-bases", None, t!("Bases de ciencias de la vida"), bases, "", true, cx, move |on, cx| { let _ = who.update(cx, |room, cx| { if let Some(d) = &mut room.parts.science.open { d.bases = on; } cx.notify(); }); });
    // Claude Science lives inside Claude, in its own page: it is only a way there.
    let theirs = tap("science-claude", move |p, _, _| div().w_full().flex().items_center().gap(px(8.0)).p(px(8.0)).rounded(corner::TILE).border_1().border_color(l.ink.opacity(0.10)).bg(l.ink.opacity(0.05 * p.light))
        .child(svg().path("providers/claude.svg").size(px(18.0)).flex_none().text_color(l.ink))
        .child(div().flex_1().min_w_0().flex().flex_col()
            .child(div().text_size(text::BODY).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).child(t!("Abrir Claude Science")))
            .child(div().text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(t!("El de Anthropic, en el navegador. Pide un plan de pago de Claude."))))
        .child(glyph("arrow-up-right", 14.0, l.soft))).w_full().aria_label(t!("Abrir Claude Science")).on_click(|_, _, cx| cx.open_url("https://claude.ai/science"));
    // The small chat is shorter than all of this and its window is larger than its silhouette: there it says only what is chosen,
    // stays inside, and darkens nothing around.
    let roomy = room.parts.stage.roomy();
    let tall = window.viewport_size().height - px(if roomy { 76.0 } else { 84.0 });
    let body = div().id("science-body").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().gap(px(12.0))
        // Who has it on already knows.
        .when(!on, |d| d.child(div().flex_none().px(px(2.0)).text_size(text::BODY).line_height(px(18.0)).text_color(l.soft).child(t!("Investiga con cualquier modelo. Elige una vez y Bruh no te lo vuelve a preguntar."))))
        .when(roomy, |d| d.child(div().flex_none().flex().flex_col().gap(px(10.0)).p(px(10.0)).rounded(corner::TILE).border_1().border_color(l.ink.opacity(0.10))
            .child(row("files", t!("Papers similares"), t!("A partir de tu PDF, ordenados por parecido")))
            .child(row("search", t!("Seis fuentes académicas"), t!("OpenAlex, Crossref, arXiv, Europe PMC y más")))
            .child(row("file-text", t!("Referencias con norma"), t!("Con los datos de la fuente, no de memoria")))))
        .child(div().flex_none().flex().flex_col().gap(px(7.0)).child(label(t!("Formato de las referencias"))).child(div().flex().flex_wrap().gap(px(6.0)).children(styles)))
        .child(div().flex_none().flex().flex_col().gap(px(7.0)).child(label(t!("Qué papers buscar"))).child(which))
        .child(div().flex_none().flex().flex_col().gap(px(3.0)).px(px(2.0)).text_size(text::BODY).child(life)
            .child(div().text_size(text::NOTE).line_height(px(16.0)).text_color(l.soft).child(t!("UniProt, PDB, ChEMBL, PubChem, ensayos clínicos y más"))))
        .when(roomy, |d| d.child(div().flex_none().child(theirs)))
        .child(div().flex_none().flex().items_start().gap(px(6.0)).px(px(2.0)).child(glyph("lock", 14.0, l.soft)).child(div().flex_1().min_w_0().text_size(text::SMALL).line_height(px(15.0)).text_color(l.soft).child(t!("Tus documentos no se envían: solo su DOI y lo que se busca."))));
    let card = sheet(&l).id("science-card").track_focus(&focus).w_full().max_w(px(460.0)).max_h(tall).occlude().gap(px(12.0)).p(px(14.0))
        .child(div().flex().items_center().justify_between()
            .child(div().flex().items_center().gap(px(8.0)).pl(px(2.0)).child(glyph("flask", 20.0, l.ink)).child(div().text_size(text::LEAD).font_weight(FontWeight::SEMIBOLD).child(t!("Bruh Ciencia"))))
            .child(round("science-close", "x", t!("Cerrar"), cx).on_click(cx.listener(|room, _, window, cx| leave(room, window, cx)))))
        .child(body)
        .child(div().flex().items_center().gap(px(8.0))
            .when(on, |d| d.child(button("science-off", t!("Desactivar"), false, cx).on_click(cx.listener(|room, _, window, cx| keep(room, false, window, cx)))))
            .child(div().flex_1())
            .child(button("science-go", if on { t!("Guardar") } else { t!("Activar") }, true, cx).on_click(cx.listener(|room, _, window, cx| keep(room, true, window, cx)))))
        .on_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| {
            match e.keystroke.key.as_str() { "enter" => keep(room, true, window, cx), "escape" => leave(room, window, cx), _ => return }
            cx.stop_propagation();
        }));
    let ground = div().id("science-ground").absolute().inset_0().occlude().when(roomy, |d| d.bg(black().opacity(0.18))).on_mouse_down(MouseButton::Left, cx.listener(|room, _, window, cx| leave(room, window, cx)));
    Some(deferred(div().absolute().inset_0().child(ground).child(div().absolute().left_0().right_0().top(px(56.0)).px(px(20.0)).flex().justify_center().child(rise("science", card, cx)))).with_priority(4).into_any_element())
}

/// `science demo words` shows a conversation that asks that, `science pdf /path` one that only brings a document, `science open`
/// the window, `science like` looks for real, and `science state` says what is kept.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "science" { return false; }
    let (word, more) = rest.split_once(' ').unwrap_or((rest, ""));
    match word {
        "demo" | "pdf" => {
            let mut mine = bruh_core::model::Item::mine(if word == "pdf" { "¿De qué trata?" } else { more });
            if word == "pdf" { mine.files = vec![more.into()]; }
            let id = room.desk.start(bruh_core::desk::New { title: "Regresión con R".into(), ..Default::default() });
            room.desk.edit(&id, |c| { c.items.push(mine); c.items.push(bruh_core::model::Item::note("Leí el manual: trata de regresión y de análisis de varianza con R.", false)); });
            room.show(Some(id), window, cx);
        }
        "open" => open(room, window, cx),
        "on" => { room.desk.prefer(|p| p.science = bruh_core::science::Science { on: true, later: true, ..Default::default() }); }
        // `science like /path the topic`, asked for real through the tool a model has; the path has no spaces.
        "like" => {
            let (path, topic) = more.split_once(' ').unwrap_or((more, ""));
            let (desk, input) = (room.desk.clone(), serde_json::json!({"path": path, "topic": topic, "count": 6, "only_free": false, "style": "APA 7"}));
            std::thread::spawn(move || eprintln!("— similares —\n{}\n— fin —", crate::scholar::run(&desk, "", "find_similar", &input, true, false, false).unwrap_or_else(|e| format!("ERROR {e}"))));
        }
        // `science life drugs metformin`, asked for real; `science bases` turns them on.
        "bases" => { room.desk.prefer(|p| p.science = bruh_core::science::Science { on: true, later: true, bases: true, ..Default::default() }); }
        "life" => {
            let (base, query) = more.split_once(' ').unwrap_or((more, ""));
            let (desk, input) = (room.desk.clone(), serde_json::json!({"base": base, "query": query, "count": 3}));
            std::thread::spawn(move || eprintln!("— bases —\n{}\n— fin —", crate::bases::run(&desk, &input).unwrap_or_else(|e| format!("ERROR {e}"))));
        }
        "state" => eprintln!("ciencia: {:?}", room.desk.read(|s| s.prefs.science.clone())),
        _ => {}
    }
    cx.notify();
    true
}
