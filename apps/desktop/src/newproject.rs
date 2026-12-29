//! «Nuevo proyecto»: an empty folder under git, or a repository brought from GitHub. A card over the window, as the search.
use crate::{life::projects, look::*, room::Room, tunes::kit::tabs, typing::suggest::sheet};
use bruh_core::create::{self, Repo};
use gpui::{prelude::*, *};
use gpui_component::input::{Input, InputEvent, InputState};
use std::path::PathBuf;

#[derive(Default)]
pub struct State { open: Option<Sheet>, made: u64 }
struct Sheet {
    /// Which one it is: what was asked for one that was closed does not close the next.
    id: u64,
    github: bool,
    name: Entity<InputState>,
    from: Entity<InputState>,
    ssh: bool,
    repos: Option<Result<Vec<Repo>, String>>,
    chosen: Option<String>,
    busy: bool,
    error: Option<String>,
}
impl State { pub fn shown(&self) -> bool { self.open.is_some() } }

pub fn open(room: &mut Room, github: bool, window: &mut Window, cx: &mut Context<Room>) {
    let name = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Nombre del proyecto")));
    let from = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Busca en tus repositorios o pega una dirección")));
    for field in [&name, &from] {
        cx.subscribe(field, |room, field, e: &InputEvent, cx| if matches!(e, InputEvent::Change) {
            if let Some(s) = &mut room.parts.newproject.open { s.error = None; if field == s.from { s.chosen = None; } }
            cx.notify();
        }).detach();
    }
    room.parts.newproject.made += 1;
    room.parts.newproject.open = Some(Sheet { id: room.parts.newproject.made, github, name, from, ssh: true, repos: None, chosen: None, busy: false, error: None });
    turn(room, github, window, cx);
    projects::look(room, false, cx);
}
fn turn(room: &mut Room, github: bool, window: &mut Window, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.newproject.open else { return };
    (s.github, s.error) = (github, None);
    let field = if github { s.from.clone() } else { s.name.clone() };
    field.update(cx, |f, cx| f.focus(window, cx));
    // The list is asked once, and never under a script: its pictures must not show the repositories of anyone.
    if github && s.repos.is_none() && std::env::var_os("BRUH_SCRIPT").is_none() {
        let id = s.id;
        let work = cx.background_executor().spawn(async move { create::repos() });
        cx.spawn(async move |this, cx| {
            let all = work.await;
            let _ = this.update(cx, |room, cx| { if let Some(s) = room.parts.newproject.open.as_mut().filter(|s| s.id == id) { s.repos = Some(all); cx.notify(); } });
        }).detach();
    }
    cx.notify();
}
pub fn leave(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.newproject.open.take().is_none() { return; }
    room.fields.text.clone().update(cx, |f, cx| f.focus(window, cx));
    cx.notify();
}

/// What would be cloned: the chosen one of the list, or what is written when it is an address.
fn source(s: &Sheet, cx: &App) -> Option<(String, String)> {
    let written = s.from.read(cx).value().to_string();
    create::source(s.chosen.as_deref().unwrap_or(&written), s.ssh)
}

fn go(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some(parent) = projects::for_new(room) else { return };
    let Some(s) = &mut room.parts.newproject.open else { return };
    if s.busy { return; }
    let (url, name) = if s.github { let Some(found) = source(s, cx) else { return }; found } else { (String::new(), s.name.read(cx).value().trim().to_owned()) };
    if name.is_empty() { return; }
    (s.busy, s.error) = (true, None);
    let (id, github, called) = (s.id, s.github, name.clone());
    let work = cx.background_executor().spawn(async move { if github { create::clone(&url, &parent, &name) } else { create::blank(&parent, &name) } });
    cx.spawn_in(window, async move |this, cx| {
        let done = work.await;
        let _ = this.update_in(cx, |room, window, cx| {
            let here = room.parts.newproject.open.as_ref().is_some_and(|s| s.id == id);
            match done {
                Ok(path) => {
                    let path = path.to_string_lossy().into_owned();
                    room.desk.keep_space(&path);
                    // Closed while it worked: it joins the list, and nobody is taken away from what they are doing.
                    if here { leave(room, window, cx); crate::typing::additions::set_project(room, Some(path), window, cx); }
                    else { room.notice = Some(tf!("Se clonó {name}. Elígelo en el proyecto.", name = called)); }
                }
                Err(why) if here => { if let Some(s) = &mut room.parts.newproject.open { (s.busy, s.error) = (false, Some(why)); } }
                Err(why) => room.notice = Some(tf!("No pude clonar {name}: {why}", name = called, why = why)),
            }
            cx.notify();
        });
    }).detach();
    cx.notify();
}

pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    let parent = projects::for_new(room);
    let s = room.parts.newproject.open.as_ref()?;
    let found = s.github.then(|| source(s, cx)).flatten();
    let name = if s.github { found.as_ref().map(|f| f.1.clone()).unwrap_or_default() } else { s.name.read(cx).value().trim().to_owned() };
    let ready = !s.busy && parent.is_some() && if s.github { found.is_some() } else { create::named(&name) };
    let me = cx.entity().downgrade();
    let which = tabs("newproject-kind", &[t!("En blanco"), t!("Desde GitHub")], s.github as usize, window, cx, {
        let me = me.clone();
        move |i, window, cx| { let _ = me.update(cx, |room, cx| turn(room, i == 1, window, cx)); }
    });
    let s = room.parts.newproject.open.as_ref()?;
    // A field of the same ink as the rest of the card, without the ring of the borrowed control.
    let field = div().w_full().h(px(34.0)).px(px(10.0)).flex().items_center().rounded(corner::ROW).bg(l.ink.opacity(0.06)).text_size(text::BODY)
        .child(Input::new(if s.github { &s.from } else { &s.name }).appearance(false).px_0());
    let list = s.github.then(|| {
        let said = |words: String| div().h(px(72.0)).px(px(10.0)).flex().items_center().justify_center().text_center().text_size(text::NOTE).text_color(l.soft).child(words).into_any_element();
        match &s.repos {
            None => said(t!("Buscando tus repositorios…").into()),
            Some(Err(why)) => said(why.clone()),
            Some(Ok(all)) => {
                let typed = s.from.read(cx).value().trim().to_lowercase();
                let rows: Vec<AnyElement> = all.iter().filter(|r| r.name.to_lowercase().contains(&typed)).take(60).enumerate().map(|(n, r)| {
                    let on = s.chosen.as_deref() == Some(r.name.as_str());
                    let chosen = r.name.clone();
                    div().id(("newproject-repo", n)).h(px(40.0)).flex_none().px(px(10.0)).flex().items_center().gap(px(9.0)).rounded(corner::ROW).cursor_pointer()
                        .when(on, |d| d.bg(l.ink.opacity(0.09))).hover(|s| s.bg(l.ink.opacity(0.06)))
                        .child(glyph(if r.private { "lock" } else { "git-branch" }, 15.0, l.soft))
                        .child(div().flex_1().min_w_0().flex().flex_col()
                            .child(div().truncate().text_size(text::BODY).line_height(px(16.0)).child(r.name.clone()))
                            .when(!r.about.is_empty(), |d| d.child(div().truncate().text_size(text::SMALL).line_height(px(14.0)).text_color(l.soft).child(r.about.clone()))))
                        .when(on, |d| d.child(glyph("check", 15.0, l.ink)))
                        .on_click(cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.newproject.open { (s.chosen, s.error) = (Some(chosen.clone()), None); } cx.notify(); }))
                        .into_any_element()
                }).collect();
                if rows.is_empty() { said(if found.is_some() { t!("Se clonará la dirección escrita.").into() } else { t!("Sin coincidencias").into() }) }
                else { div().id("newproject-repos").max_h(px(200.0)).flex().flex_col().overflow_y_scroll().children(rows).into_any_element() }
            }
        }
    });
    let how = s.github.then(|| {
        let me = me.clone();
        let ssh = s.ssh;
        div().w(px(150.0)).flex_none().child(tabs("newproject-how", &["SSH", "HTTPS"], !ssh as usize, window, cx, move |i, _, cx| { let _ = me.update(cx, |room, cx| { if let Some(s) = &mut room.parts.newproject.open { s.ssh = i == 0; } cx.notify(); }); }))
    });
    let s = room.parts.newproject.open.as_ref()?;
    let place = parent.map(|p| {
        let home = bruh_core::process::home();
        let p: PathBuf = if name.is_empty() { p } else { p.join(&name) };
        tf!("Se guardará en {path}", path = crate::typing::git::shortened(&p, &home))
    });
    let words = match (s.github, s.busy) { (true, false) => t!("Clonar"), (true, true) => t!("Clonando…"), (false, false) => t!("Crear proyecto"), (false, true) => t!("Creando…") };
    let act = button("newproject-go", words, true, cx).when(!ready, |b| b.opacity(0.45)).when(ready, |b| b.on_click(cx.listener(|room, _, window, cx| go(room, window, cx))));
    let card = sheet(&l).w_full().max_w(px(460.0)).occlude().gap(px(10.0)).p(px(12.0))
        .child(div().flex().items_center().justify_between()
            .child(div().pl(px(2.0)).text_size(text::LEAD).font_weight(FontWeight::SEMIBOLD).child(t!("Nuevo proyecto")))
            .child(round("newproject-close", "x", t!("Cerrar"), cx).on_click(cx.listener(|room, _, window, cx| leave(room, window, cx)))))
        .child(which)
        .child(field)
        .children(list)
        .children(s.error.clone().map(|why| div().text_size(text::NOTE).text_color(l.bad).child(why)))
        .children(place.map(|words| div().min_w_0().truncate().text_size(text::SMALL).text_color(l.soft).child(words)))
        .child(div().flex().items_center().gap(px(8.0)).children(how).child(div().flex_1()).child(act))
        .capture_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| {
            match e.keystroke.key.as_str() { "enter" => go(room, window, cx), "escape" => leave(room, window, cx), _ => return }
            cx.stop_propagation();
        }));
    let ground = div().id("newproject-ground").absolute().inset_0().occlude().bg(black().opacity(0.18)).on_mouse_down(MouseButton::Left, cx.listener(|room, _, window, cx| leave(room, window, cx)));
    Some(deferred(div().absolute().inset_0().child(ground).child(div().absolute().left_0().right_0().top(px(56.0)).px(px(20.0)).flex().justify_center().child(rise("newproject", card, cx)))).with_priority(4).into_any_element())
}

/// `newproject blank` or `newproject github` opens it, `newproject demo` with repositories that are not anyone's, and
/// `newproject type x` writes in its field, `newproject go` presses its button.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "newproject" { return false; }
    let (word, more) = rest.split_once(' ').unwrap_or((rest, ""));
    match word {
        "blank" => open(room, false, window, cx),
        "github" => open(room, true, window, cx),
        "demo" => {
            open(room, true, window, cx);
            let repo = |name: &str, about: &str, private| Repo { name: name.into(), about: about.into(), private };
            if let Some(s) = &mut room.parts.newproject.open { s.repos = Some(Ok(vec![repo("ana/cometa", "Reproductor de música", true), repo("ana/portafolio", "Mi web personal", false), repo("estudio/atlas", "", true), repo("estudio/guia-de-marca", "Colores, tipografías y logos", false)])); }
        }
        "type" => if let Some(s) = &room.parts.newproject.open {
            let field = if s.github { s.from.clone() } else { s.name.clone() };
            field.update(cx, |f, cx| f.set_value(more.to_owned(), window, cx));
        }
        "go" => go(room, window, cx),
        _ => {}
    }
    cx.notify();
    true
}
