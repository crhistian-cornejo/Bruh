//! Who chooses the music: the families in a row, the models of the one that is seen and how much it thinks. All at a glance.
use super::menu;
use crate::{body::MUSIC_ENGINE, feel::{self, RowLight, row, rows}, look::{Look, glyph}, room::Room, typing::{catalog, controls::logo, effort}};
use bruh_core::model::{Client, Engine};
use gpui::{prelude::*, *};

pub(super) fn chip(room: &mut Room, named: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let (lists, missing) = room.desk.lists();
    let now = room.desk.music_engine(room.body.prefs.get(MUSIC_ENGINE));
    let short = catalog::short(&now.model, now.client, &lists);
    let face = div().h(px(26.0)).px(px(8.0)).flex().items_center().gap(px(5.0)).rounded_full().bg(l.ink.opacity(0.06)).child(logo(now.client, 13.0))
        .when(named, |d| d.child(div().whitespace_nowrap().text_size(px(12.0)).text_color(l.ink.opacity(0.75)).child(short.clone())).child(glyph("chevron-down", 12.0, l.soft)));
    let seen = window.use_keyed_state("music-family", cx, |_, _| None::<Client>);
    let light = window.use_keyed_state("music-models-light", cx, |_, _| RowLight::new(f32::from(crate::look::corner::ROW)));
    let knob = window.use_keyed_state("music-effort", cx, |_, _| effort::Knob::default());
    let act = cx.weak_entity();
    let closed = seen.clone();
    menu::hung("music-engine", t!("Quién elige la música"), face, move |_, cx| closed.update(cx, |s, _| *s = None), move |window, cx| {
        let _ = &window;
        let families = catalog::rail(&lists, &missing);
        let family = seen.read(cx).filter(|c| families.contains(c)).unwrap_or(now.client);
        let set = |engine: Engine| { let act = act.clone(); move |cx: &mut App| { let _ = act.update(cx, |room, cx| { room.body.prefs.set(MUSIC_ENGINE, engine.clone()); cx.notify(); }); } };
        let tabs = families.iter().enumerate().map(|(i, c)| {
            let (seen, c, on) = (seen.clone(), *c, *c == family);
            feel::tap(("music-family-tab", i), move |t, _, _| div().w_full().h(px(30.0)).flex().items_center().justify_center().rounded(px(9.0)).bg(l.ink.opacity(if on { 0.1 } else { 0.06 * t.light })).child(logo(c, 16.0 * t.scale)))
                .flex_1().h(px(30.0)).aria_label(catalog::title(c)).on_click(move |_, _, cx| seen.update(cx, |s, cx| { *s = Some(c); cx.notify(); }))
        });
        let mut list = rows(&light, l.ink.opacity(0.07)).flex().flex_col();
        for (i, (client, m)) in catalog::offered(&lists, &missing).iter().filter(|m| m.0 == family).enumerate() {
            let (on, pick) = (catalog::chosen(&now, *client, m, &lists), set(catalog::choose(*client, m, &now)));
            list = list.child(crate::feel::stir(("music-model", i), row(&light, ("music-model", i)).h(px(30.0)).flex_none().flex().items_center().gap(px(8.0)).px(px(9.0)).cursor_pointer()
                .child(div().flex_none().max_w(px(150.0)).truncate().text_size(px(13.0)).font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL }).child(catalog::short(&m.id, *client, &lists)))
                .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(l.soft).child(catalog::detail(*client, &m.id)))
                .child(div().w(px(14.0)).flex_none().children(on.then(|| glyph("check", 14.0, l.ink)))).on_click(move |_, _, cx| pick(cx))));
        }
        let levels = catalog::levels(&now, &lists);
        let engine = now.clone();
        let act = act.clone();
        let think = (levels.len() > 1).then(|| effort::slider(knob.clone(), short.clone(), levels, now.effort.clone(), move |level, _, cx| { let engine = Engine::new(engine.client, &engine.model, &level); let _ = act.update(cx, |room, cx| { room.body.prefs.set(MUSIC_ENGINE, engine); cx.notify(); }); }, 1.0, cx));
        div().w(px(272.0)).p(px(7.0)).flex().flex_col().gap(px(6.0)).child(div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).px(px(8.0)).pt(px(3.0)).child(t!("Quién elige la música")))
            .when(families.len() > 1, |d| d.child(div().w_full().flex().gap(px(4.0)).children(tabs)))
            .child(div().id(SharedString::from(format!("music-models-{}", family.program()))).max_h(px(214.0)).overflow_y_scroll().child(list)).children(think.map(|t| t.pb(px(5.0)))).into_any_element()
    }, window, cx)
}
