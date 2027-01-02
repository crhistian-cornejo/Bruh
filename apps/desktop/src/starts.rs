//! What a new chat can begin with, as cards under its field: first what was left half way in the project, and then things to ask for.
//! They go as soon as something is written, and they only show where there is room for them.
use crate::{feel::{follow, smooth, stir}, look::*, room::{Room, settings::automations::page}};
use gpui::{prelude::*, *};

/// How high one is and the air between them. With less than `LEAST` under the field there are none.
const HIGH: f32 = 76.0;
const AIR: f32 = 8.0;
const LEAST: f32 = 104.0;

/// What one does.
#[derive(Clone, PartialEq, Debug)]
enum Does { Open(String), Changes, Pulls, Say(&'static str), Dig, Agent, Routine, Canvas }
#[derive(Clone, PartialEq, Debug)]
struct Start { icon: &'static str, title: SharedString, note: SharedString, does: Does }
fn start(icon: &'static str, title: impl Into<SharedString>, note: impl Into<SharedString>, does: Does) -> Start { Start { icon, title: title.into(), note: note.into(), does } }

/// What is known of where the chat will work.
#[derive(Default)]
struct Known { project: bool, last: Option<(String, String)>, files: usize, pulls: usize, agents: bool }
/// In their order: what was being done goes first, and the rest fills the line.
fn all(k: &Known) -> Vec<Start> {
    let mut all = vec![];
    if let Some((id, title)) = &k.last { all.push(start("clock", t!("Seguir el último"), title.clone(), Does::Open(id.clone()))); }
    if k.files > 0 { all.push(start("file-diff", t!("Revisar los cambios"), if k.files == 1 { t!("1 archivo sin guardar").into() } else { tf!("{n} archivos sin guardar", n = k.files) }, Does::Changes)); }
    if k.pulls > 0 { all.push(start("git-pull-request", "Pull requests", if k.pulls == 1 { t!("1 abierta").into() } else { tf!("{n} abiertas", n = k.pulls) }, Does::Pulls)); }
    if k.project {
        all.push(start("compass", t!("Entender el proyecto"), t!("Qué hace cada parte"), Does::Say(t!("Explícame cómo está organizado este proyecto, qué hace cada parte y por dónde empezarías a leerlo."))));
        all.push(start("wrench", t!("Buscar fallos"), t!("Y cómo arreglarlos"), Does::Say(t!("Revisa el proyecto, encuentra los fallos más graves y propón cómo arreglar cada uno."))));
        all.push(start("flask", t!("Añadir pruebas"), t!("A lo que hoy no las tiene"), Does::Say(t!("Mira qué partes importantes del proyecto no tienen pruebas y escríbelas."))));
    }
    all.push(start("file-text", t!("Crear un archivo"), t!("Word, PDF o Excel"), Does::Say(t!("Crea un documento sobre"))));
    all.push(start("binoculars", t!("Investigar a fondo"), t!("Con muchas fuentes"), Does::Dig));
    all.push(start("calendar-clock", t!("Automatizar algo"), t!("Se hace solo, a su hora"), Does::Routine));
    if !k.agents { all.push(start("users", t!("Crear un agente"), t!("Con cara y memoria"), Does::Agent)); }
    all.push(start("shapes", t!("Diseñar en el lienzo"), t!("Pantallas y carteles"), Does::Canvas));
    all
}
/// How many fit in that width, four as much.
fn many(wide: f32) -> usize { (((wide + AIR) / (152.0 + AIR)) as usize).clamp(1, 4) }

fn known(room: &mut Room, cx: &mut Context<Room>) -> Known {
    let folder = room.new.folder();
    let last = room.desk.read(|s| {
        let mut talks: Vec<_> = s.talks().filter(|c| !c.items.is_empty() && c.band.is_none() && (folder.is_none() || c.project == folder)).collect();
        talks.sort_by(|a, b| b.updated.total_cmp(&a.updated));
        talks.first().map(|c| (c.id.clone(), c.title.clone()))
    });
    let head = &room.parts.typing.head;
    let files = if folder.as_ref().is_some_and(|f| head.0 == std::path::Path::new(f)) { head.1.files } else { 0 };
    let agents = room.desk.read(|s| !s.crew.members.is_empty());
    Known { project: folder.is_some(), last, files, pulls: if folder.is_some() { crate::pulls::open_previews(room, cx).len() } else { 0 }, agents }
}
fn run(room: &mut Room, does: Does, window: &mut Window, cx: &mut Context<Room>) {
    match does {
        Does::Open(id) => room.show(Some(id), window, cx),
        Does::Changes => crate::review::open_project(room, cx),
        Does::Pulls => crate::stage::open(room, crate::stage::Page::Pulls, window, cx),
        // It is left written, to be changed before it goes.
        Does::Say(words) => room.fields.write(words, window, cx),
        Does::Dig => { if !room.dig { crate::typing::dig::toggle(room, window, cx); } room.fields.text.update(cx, |f, cx| f.focus(window, cx)); }
        Does::Agent => room.create_agent(window, cx),
        Does::Routine => page::visit(room, window, cx),
        Does::Canvas => crate::canvas::begin(room, window, cx),
    }
    cx.notify();
}

/// Under the field of a new chat, in `free` points that are empty there.
pub fn view(room: &mut Room, free: f32, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if !crate::interface::new() { return None; }
    let idle = free >= LEAST && !room.dig && !room.goal && !room.comparing && room.files.is_empty() && room.fields.text.read(cx).value().is_empty();
    let shown = follow("starts", if idle { 1.0 } else { 0.0 }, smooth(0.25), window, cx).clamp(0.0, 1.0);
    if shown < 0.01 { return None; }
    let l = Look::of(cx);
    let wide = f32::from(room.parts.typing.composer_at.get().size.width);
    // The landscape runs behind them too, and has to be hidden as it is behind the field.
    crate::scenery::over_land(1.0);
    let ground = crate::scenery::field(0.05, cx);
    crate::scenery::over_land(0.0);
    let cards = all(&known(room, cx)).into_iter().take(many(if wide > 0.0 { wide } else { 600.0 })).enumerate().map(|(n, one)| {
        let does = one.does.clone();
        let id = SharedString::from(format!("start-{n}-{}", one.icon));
        stir(id.clone(), div().id(id).flex_1().min_w_0().h(px(HIGH)).px(px(12.0)).py(px(10.0)).flex().flex_col().justify_between().rounded(px(12.0)).cursor_pointer()
            .bg(ground).border_1().border_color(l.ink.opacity(0.08)).hover(|s| s.border_color(l.ink.opacity(0.2))).active(|s| s.opacity(0.85))
            .focusable().tab_stop(true).aria_label(one.title.clone())
            .child(glyph(one.icon, 17.0, l.ink))
            .child(div().w_full().flex().flex_col()
                .child(div().truncate().text_size(px(12.5)).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).child(one.title))
                .child(div().w_full().flex().text_size(text::SMALL).line_height(px(15.0)).text_color(l.soft).child(bruh_ui::components::fading(one.note))))
            .on_click(cx.listener(move |room, _, window, cx| run(room, does.clone(), window, cx))))
    }).collect::<Vec<_>>();
    Some(div().w_full().flex().justify_center().px(px(14.0)).opacity(shown).relative().top(px((1.0 - shown) * 6.0))
        .child(div().w_full().max_w(px(660.0)).flex().gap(px(AIR)).children(cards)).into_any_element())
}

#[cfg(test)]
mod tests {
    use super::{Does, Known, all, many};
    #[test]
    fn what_was_left_half_way_goes_first() {
        let k = Known { project: true, last: Some(("a".into(), "El audio".into())), files: 3, pulls: 1, agents: true };
        let found: Vec<Does> = all(&k).into_iter().map(|s| s.does).take(3).collect();
        assert_eq!(found, [Does::Open("a".into()), Does::Changes, Does::Pulls]);
        // Who has nothing still has a whole line.
        assert!(all(&Known::default()).len() >= 4);
        assert!(all(&Known::default()).iter().any(|s| s.does == Does::Agent) && !all(&k).iter().any(|s| s.does == Does::Agent));
    }
    #[test]
    fn as_many_as_fit() { assert_eq!((many(646.0), many(500.0), many(330.0), many(100.0)), (4, 3, 2, 1)); }
}
