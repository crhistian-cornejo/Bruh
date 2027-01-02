//! Creating an agent and editing it (`AgentForm.swift`).
use bruh_ui::components::{Cut, Key, Question, key};
use super::{At, avatar::{self, SKINS}, bits::{self, hairline, inset}, face, go};
use crate::{feel::{Tap, tap}, look::*, room::{Room, settings}, speech::tip::tip, typing::{catalog, menu::Entry}};
use bruh_core::{crew::{self, Profile}, model::Client};
use bruh_figure::Mood;
use bruh_system::chime::{Chime, Timbre};
use gpui::{prelude::*, *};

/// The red button of what cannot be undone.
pub fn destructive(id: &'static str, words: &'static str) -> Tap {
    tap(id, move |p, _, _| div().h(px(20.0)).px(px(11.0)).flex().items_center().rounded(px(5.0)).bg(rgb(0xff453a)).opacity(1.0 - 0.12 * p.light).text_size(px(11.0)).line_height(px(14.0)).text_color(white()).child(words)).h(px(20.0))
}

/// Takes what the fields say into the draft and keeps it, or says why it cannot.
pub fn save(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.crew.at != At::Form { return; }
    let Some(f) = room.parts.crew.fields() else { return };
    let text = |v: SharedString| v.trim().to_string();
    let (name, role, limits, soul) = (crew::handle(&f.name.read(cx).value()), text(f.role.read(cx).value()), text(f.limits.read(cx).value()), text(f.soul.read(cx).value()));
    let mut profile = room.parts.crew.draft.clone();
    (profile.name, profile.role, profile.limits, profile.soul) = (name, role, limits, soul);
    let id = profile.id.clone();
    match room.desk.put_agent(profile) {
        Ok(()) => go(room, At::Chat(id), window, cx),
        Err(why) => { room.parts.crew.problem = why; cx.notify(); }
    }
}

/// A title at the left, its choice at the right.
fn line(tag: &'static str, title: &'static str, says: impl Into<SharedString>, control: impl IntoElement) -> impl IntoElement {
    tip(tag, says).child(div().w_full().min_h(px(24.0)).flex().items_center().gap(px(8.0)).child(title).child(div().flex_1()).child(control))
}

fn cap_title(cap: Option<u64>) -> String { cap.map_or_else(|| t!("Sin tope").to_owned(), |n| bruh_system::usage::short(n as i64)) }
fn models(room: &Room, client: Client) -> Vec<(String, String)> {
    let offered = super::offered(room).into_iter().filter(|(c, _)| *c == client).map(|(_, m)| (m.id, m.name));
    std::iter::once((String::new(), t!("Automático").to_owned())).chain(offered).collect()
}
/// Only the efforts of a model that is in the list, as `AgentForm` does.
fn levels(room: &Room, client: Client, model: &str) -> Vec<String> {
    super::offered(room).into_iter().find(|(c, m)| *c == client && (bruh_core::catalog::same(&m.id, model, *c) || m.variants.values().any(|v| v == model))).map_or_else(Vec::new, |(_, m)| m.levels)
}

pub fn page(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let Some(f) = room.parts.crew.fields() else { return div().into_any_element() };
    let (name, role, limits, soul) = (f.name.clone(), f.role.clone(), f.limits.clone(), f.soul.clone());
    let p = room.parts.crew.draft.clone();
    let (existing, free, routines, projects) = room.desk.read(|s| (s.crew.member(&p.id).is_some(), s.crew.free_tone(), s.routines.iter().filter(|r| r.agent == p.id).count(), s.prefs.projects.clone()));
    let tone = p.tone.unwrap_or(free);
    let dressed = avatar::guise(&Profile { tone: Some(tone), ..p.clone() });
    let picture = avatar::lively(room, dressed, Mood::Warm, 34.0, Some(p.client), window, cx);
    let looks = looks(room, dressed, window, cx);
    let me = cx.weak_entity();
    let soft = |words: &str| div().text_size(px(10.0)).line_height(px(13.0)).text_color(l.soft).child(words.to_owned());
    let small = |d: Div| d.text_size(px(11.0)).line_height(px(13.0));
    // The smallest field brings four points at each side.
    // The field does not wrap its own hint, so the hint is drawn under it while it is empty.
    let area = |state: &Entity<gpui_component::input::TextareaState>, label: &'static str, hint: &'static str, cx: &App| {
        let empty = state.read(cx).value().is_empty();
        small(div().relative().mx(px(-4.0))).when(empty, |d| d.child(div().absolute().top_0().left(px(4.0)).right(px(4.0)).text_color(l.soft).child(hint)))
            .child(plain_area(state).text_size(px(11.0)).line_height(px(13.0)).py(px(0.0)).aria_label(label))
    };

    let who = inset(&l).flex().flex_col().gap(px(9.0))
        .child(div().h(px(34.0)).flex().items_center().gap(px(3.0)).text_size(px(15.0)).line_height(px(19.0)).font_weight(FontWeight::SEMIBOLD)
            .child(tip("agent-face", t!("Su cara")).child(div().pr(px(7.0)).child(picture)))
            .child(div().text_color(l.soft).child("@"))
            .child(div().flex_1().min_w_0().child(tip("agent-name", t!("Lo llamas con @nombre")).child(div().w_full().child(plain_input(&name).text_size(px(15.0)).px(px(0.0)).aria_label(t!("nombre")))))))
        .child(hairline(&l))
        .child(tip("agent-role", t!("Sus instrucciones")).child(area(&role, t!("Función"), t!("¿A qué se dedica? Por ejemplo: revisa errores de audio."), cx)))
        .child(hairline(&l))
        .child(tip("agent-limits", t!("Lo que nunca debe hacer (anti-jobs)")).child(div().flex().flex_col().gap(px(4.0))
            .child(div().flex().items_center().gap(px(5.0)).child(glyph("ban", 12.0, l.soft)).child(soft(t!("Límites (no hacer)"))))
            .child(area(&limits, t!("Límites"), t!("Qué NO debe hacer. Por ejemplo: no envíes correos, no toques producción, no borres archivos."), cx))));

    let spirit = tip("agent-soul", t!("Su carácter y lo que aprende")).child(inset(&l).flex().flex_col().gap(px(6.0))
        .child(div().flex().items_center().gap(px(6.0)).child(glyph("heart", 14.0, l.ink)).child(div().text_size(px(12.0)).line_height(px(15.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Alma"))).child(div().flex_1()).child(soft(t!("El agente también la reescribe"))))
        .child(area(&soul, t!("Alma"), t!("Quién es y cómo habla. Por ejemplo: directo, con humor seco, prefiere arreglos pequeños."), cx)));

    let picked = me.clone();
    // The picker providers first; the rest only when their program is here or the agent has one (`AgentForm.clients`).
    let mut listed: Vec<Client> = vec![Client::Codex, Client::Claude, Client::Antigravity, Client::Grok, Client::Devin, Client::Opencode];
    listed.extend(Client::ALL.into_iter().filter(|c| !listed.contains(c) && (room.parts.clients.installed(*c) || *c == p.client)).collect::<Vec<_>>());
    let clients = move |_: &mut Window, _: &mut App| listed.iter().map(|&c| { let me = picked.clone(); let title = if c == Client::Antigravity { "Gemini (Antigravity)" } else { c.name() }; Entry { logo: super::mark(c), ..Entry::row(title, move |_, cx| { let _ = me.update(cx, |room, cx| choose_client(room, c, cx)); }) }.on(c == p.client) }).collect();
    let all = models(room, p.client);
    let model_title = all.iter().find(|m| bruh_core::catalog::same(&m.0, &p.model, p.client)).map_or_else(|| bruh_core::catalog::short(&p.model, p.client, room.parts.clients.lists()), |m| m.1.clone());
    let (picked, now) = (me.clone(), p.model.clone());
    let model_menu = move |_: &mut Window, _: &mut App| all.iter().cloned().map(|(id, name)| { let me = picked.clone(); let on = id == now; Entry::row(name, move |_, cx| { let _ = me.update(cx, |room, cx| choose_model(room, id.clone(), cx)); }).on(on) }).collect();
    let mut how = inset(&l).flex().flex_col().gap(px(9.0)).text_size(px(11.0)).line_height(px(13.0))
        .child(line("agent-client", t!("Cliente"), t!("Qué cuenta y programa usa el agente"), bits::menu_field("agent-client-menu", p.client.name().into(), Some(crate::typing::controls::logo(p.client, 13.0).into_any_element()), clients, cx)));
    if !room.parts.clients.installed(p.client) {
        how = how.child(div().text_size(px(10.0)).line_height(px(13.0)).text_color(rgb(0xff9f0a)).child(if cfg!(windows) { tf!("{client} no está instalado en este PC.", client = p.client.name()) } else { tf!("{client} no está instalado en este Mac.", client = p.client.name()) }));
    }
    how = how.child(hairline(&l)).child(line("agent-model", t!("Modelo"), t!("Automático usa el modelo predeterminado del cliente"), bits::menu_field("agent-model-menu", model_title, None, model_menu, cx)));
    let some = levels(room, p.client, &p.model);
    if !some.is_empty() {
        let (picked, now) = (me.clone(), p.effort.clone());
        let title = catalog::label(&p.effort).to_owned();
        let menu = move |_: &mut Window, _: &mut App| std::iter::once(String::new()).chain(some.iter().cloned()).map(|level| {
            let me = picked.clone();
            let on = level == now;
            Entry::row(catalog::label(&level).to_owned(), move |_, cx| { let _ = me.update(cx, |room, cx| { room.parts.crew.draft.effort = level.clone(); cx.notify(); }); }).on(on)
        }).collect();
        how = how.child(hairline(&l)).child(line("agent-effort", t!("Esfuerzo"), t!("Más esfuerzo piensa mejor, pero tarda y gasta más"), bits::menu_field("agent-effort-menu", title, None, menu, cx)));
    }

    let (picked, now) = (me.clone(), p.cap);
    let caps = move |_: &mut Window, _: &mut App| [None, Some(200_000), Some(1_000_000), Some(5_000_000)].map(|cap| {
        let me = picked.clone();
        Entry::row(cap_title(cap), move |_, cx| { let _ = me.update(cx, |room, cx| { room.parts.crew.draft.cap = cap; cx.notify(); }); }).on(cap == now)
    }).into_iter().collect();
    how = how.child(hairline(&l)).child(line("agent-cap", t!("Tope diario"), t!("Tokens nuevos por día. Al llegar, no empieza otra tarea"), bits::menu_field("agent-cap-menu", cap_title(p.cap), None, caps, cx)));

    let (picked, now) = (me.clone(), p.beat);
    how = how.child(hairline(&l)).child(line("agent-beat", t!("Rondas"), t!("Cada cuánto vuelve solo a lo que dejó pendiente. Sin pendientes no gasta"), bits::menu_field("agent-beat-menu", super::pending::beat(p.beat), None, move |_, _| super::pending::beats(now, picked.clone(), |room, m| room.parts.crew.draft.beat = m), cx)));

    // Choosing one plays it: a name says little of a sound.
    let (picked, now) = (me.clone(), p.sound.clone());
    let own = Timbre::of("", tone);
    let timbre = if now == crew::SILENT { t!("Sin sonido").to_owned() } else if now.is_empty() { tf!("El suyo ({})", own.name()) } else { Timbre::of(&now, tone).name().to_owned() };
    let sounds = move |_: &mut Window, _: &mut App| {
        let choose = |key: &'static str, title: String, heard: Option<Timbre>| {
            let me = picked.clone();
            Entry::row(title, move |_, cx| { let _ = me.update(cx, |room, cx| { room.parts.crew.draft.sound = key.to_owned(); if let Some(t) = heard { room.body.chimes.play(Chime::Agent(t)); } cx.notify(); }); }).on(now == key)
        };
        let mut all = vec![choose("", tf!("El suyo ({})", own.name()), Some(own)), Entry::line()];
        all.extend(Timbre::ALL.map(|t| choose(t.key(), t.name().to_owned(), Some(t))));
        all.extend([Entry::line(), choose(crew::SILENT, t!("Sin sonido").to_owned(), None)]);
        all
    };
    how = how.child(hairline(&l)).child(line("agent-sound", t!("Sonido"), t!("Lo que suena cuando termina"), bits::menu_field("agent-sound-menu", timbre, None, sounds, cx)));

    let folder_name = p.folder.as_deref().map(crate::remote::name_of);
    let (picked, now, places) = (me.clone(), p.folder.clone(), projects);
    let folders = move |_: &mut Window, _: &mut App| {
        let set = |me: WeakEntity<Room>, to: Option<String>| move |_: &mut Window, cx: &mut App| { let _ = me.update(cx, |room, cx| { room.parts.crew.draft.folder = to.clone(); cx.notify(); }); };
        let mut all = vec![Entry::row(t!("Proyecto del chat"), set(picked.clone(), None)).sf("bubble.left", "message-circle").on(now.is_none())];
        for place in &places { all.push(Entry::row(crate::remote::name_of(place), set(picked.clone(), Some(place.clone()))).sf("folder", "folder").on(now.as_ref() == Some(place))); }
        all.push(Entry::line());
        let me = picked.clone();
        all.push(Entry::row(t!("Elegir otra carpeta…"), move |_, cx| { let _ = me.update(cx, |_, cx| choose_folder(cx)); }).sf("folder.badge.plus", "folder-plus"));
        all
    };
    let can = p.can_edit;
    let lever = Switch::new("agent-edits", can).on_change(cx.listener(|room, on: &bool, _, cx| { room.parts.crew.draft.can_edit = *on; cx.notify(); })).aria_label(t!("Puede hacer cambios"));
    let place = p.folder.clone().unwrap_or_else(|| t!("Trabaja en el proyecto activo del chat").into());
    let mut place_box = inset(&l).flex().flex_col().gap(px(9.0)).text_size(px(11.0)).line_height(px(13.0))
        .child(line("agent-folder", t!("Carpeta"), place, bits::menu_field("agent-folder-menu", folder_name.unwrap_or_else(|| t!("Proyecto del chat").into()), None, folders, cx)))
        .child(hairline(&l))
        .child(tip("agent-can", t!("Apagado, solo lee")).child(div().w_full().flex().items_center().gap(px(8.0))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0)).child(t!("Puede hacer cambios")).child(soft(t!("Edita y ejecuta comandos en su carpeta"))))
            .child(lever)));
    if can {
        let (now, me) = (super::access::level(&p), me.clone());
        let levels = move |_: &mut Window, _: &mut App| super::access::entries(&me, now, super::access::Whose::Draft, false);
        let says = now.map_or(t!("Lo mismo que la conversación que lo llama"), |a| a.brief());
        place_box = place_box.child(hairline(&l)).child(tip("agent-access-tip", t!("Lo que hace sin pedirte permiso")).child(div().w_full().flex().items_center().gap(px(8.0))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0)).child(t!("Permisos")).child(soft(says)))
            .child(bits::menu_field("agent-access-menu", super::access::title(now).into(), None, levels, cx))));
    }
    // Devin and Cursor take no tools of Bruh, so they have no apps to choose.
    if !matches!(p.client, Client::Devin | Client::Cursor) {
        room.desk.connections.refresh(false);
        let writes = if can && p.access == Some(bruh_core::model::Access::Full) { t!("Consulta, crea y envía sin preguntar") } else if can { t!("Consulta sin preguntar. Crear, enviar o borrar pide tu permiso") } else { t!("Solo consulta") };
        place_box = place_box.child(hairline(&l)).child(tip("agent-apps", t!("Las apps que puede usar. «Según su función» elige las que nombra su descripción")).child(div().w_full().flex().items_center().gap(px(8.0))
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0)).child(t!("Apps")).child(soft(writes)))
            .child(apps(room, &p, me.clone(), cx))));
    }
    // What it follows is said by name before it is created: a skill nobody sees is one nobody can take away.
    let installed = room.desk.skills();
    let named = Profile { name: crew::handle(&name.read(cx).value()), role: role.read(cx).value().to_string(), ..p.clone() };
    let crafts: Vec<(String, String)> = named.crafts(&installed).iter().map(|s| (s.name.clone(), s.short().to_owned())).collect();
    let follows = match (&p.skills, crafts.is_empty()) {
        (Some(_), true) => t!("No sigue ninguna").to_owned(),
        (None, true) => t!("Sin una fija: busca la que haga falta").to_owned(),
        (None, false) => crafts.iter().map(|c| c.1.as_str()).collect::<Vec<_>>().join(", "),
        (Some(_), false) => t!("Las sigue en cada tarea").to_owned(),
    };
    place_box = place_box.child(hairline(&l)).child(tip("agent-skills", t!("Las instrucciones que sigue siempre. «Según su función» elige las que encajan")).child(div().w_full().flex().items_center().gap(px(8.0))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0)).child("Skills").child(soft(&follows)))
        .child(skills(&p, &crafts, &installed, me.clone(), cx))));
    if existing {
        let id = p.id.clone();
        let words = match routines { 0 => t!("Programar…").to_owned(), 1 => t!("1 programada").into(), n => tf!("{n} programadas", n = n) };
        let programme = bits::button("agent-schedule", words, l.ink, cx).on_click(cx.listener(move |room, _, window, cx| {
            settings::automations::page::visit(room, window, cx);
            if routines == 0 { room.plan_for(&id, window, cx); }
        }));
        place_box = place_box.child(hairline(&l)).child(line("agent-routines", t!("Automatizaciones"), t!("Lo que hace solo, a una hora, y te envía al teléfono"), programme));
    }

    let warning = super::access::warning(room, cx);
    let problem = room.parts.crew.problem.clone();
    let mut foot = div().flex_none().w_full().flex().items_center().gap(px(8.0));
    if room.parts.crew.removing {
        let id = p.id.clone();
        foot = foot.child(Question::new("trash", t!("¿Eliminar el agente y su chat?")).ink(l.bad).says(t!("No se puede deshacer."))
            .key(key("agent-no", t!("Cancelar"), Key::Keep, Cut::FULL, cx).on_click(cx.listener(|room, _, _, cx| { room.parts.crew.removing = false; cx.notify(); })))
            .key(key("agent-gone", t!("Eliminar"), Key::Loses, Cut::FULL, cx).on_click(cx.listener(move |room, _, window, cx| {
                // Its automations have nobody to do them.
                let gone: Vec<String> = room.desk.read(|s| s.routines.iter().filter(|r| r.agent == id).map(|r| r.id.clone()).collect());
                for r in gone { room.desk.drop_routine(&r); }
                room.desk.remove_agent(&id);
                go(room, At::List, window, cx);
            }))));
    } else {
        if existing {
            foot = foot.child(tip("agent-remove-tip", t!("Elimina también su chat")).child(bits::button("agent-remove", t!("Eliminar…"), l.ink, cx).on_click(cx.listener(|room, _, _, cx| { room.parts.crew.removing = true; cx.notify(); }))));
        }
        let back = if existing { At::Chat(p.id.clone()) } else { At::List };
        foot = foot.child(div().flex_1())
            .child(bits::button("agent-cancel", t!("Cancelar"), l.ink, cx).on_click(cx.listener(move |room, _, window, cx| go(room, back.clone(), window, cx))))
            .child(bits::prominent("agent-save", if existing { t!("Guardar") } else { t!("Crear agente") }, window, cx).on_click(cx.listener(|room, _, window, cx| save(room, window, cx))));
    }
    let panels = div().id("agent-form").flex().flex_col().gap(px(10.0))
        .child(div().flex_none().child(who)).child(div().flex_none().child(looks)).child(div().flex_none().child(spirit)).child(div().flex_none().child(how)).child(div().flex_none().child(place_box));
    let panels = bits::faded("agent-form-scroll", panels, window, cx);
    div().flex_1().min_h_0().flex().flex_col().gap(px(10.0))
        .child(panels)
        .children(warning)
        .children((!problem.is_empty()).then(|| div().flex_none().w_full().text_center().text_size(px(10.0)).line_height(px(13.0)).text_color(rgb(0xff9f0a)).child(problem)))
        .child(foot)
        .into_any_element()
}

/// Its face: the silhouettes in its own colour, and the colours. The one it has is marked even if nobody chose it.
fn looks(room: &mut Room, now: usize, window: &mut Window, cx: &mut Context<Room>) -> Div {
    const SIDE: f32 = 34.0;
    let l = Look::of(cx);
    let (tone, skin) = (now % 1000, avatar::skin_of(now));
    let shown = avatar::worn(now);
    let ring = move |on: bool| if on { l.ink.opacity(0.85) } else { l.ink.opacity(0.0) };
    let shapes: Vec<AnyElement> = avatar::offered().enumerate().map(|(i, (key, title))| {
        let name = bruh_lang::tr(title);
        let picture = face(room, avatar::dressed(tone, i + 1, skin), Mood::Calm, SIDE, None, window, cx);
        tip(SharedString::from(format!("agent-shape-{i}")), name).child(press(div().id(("agent-shape", i)).p(px(4.0)).rounded(px(11.0)).border_2().border_color(ring(i == shown)).hover(move |d| d.bg(l.ink.opacity(0.06)))).aria_label(name).child(picture)
            .on_click(cx.listener(move |room, _, _, cx| { room.parts.crew.draft.shape = key.into(); room.body.chimes.play(Chime::Pick); cx.notify(); }))).into_any_element()
    }).collect();
    let mine = avatar::colors(now);
    let skins: Vec<AnyElement> = SKINS.into_iter().enumerate().map(|(i, name)| {
        let (name, all) = (bruh_lang::tr(name), avatar::colors(avatar::dressed(0, 0, i + 1)));
        let fill = linear_gradient(145.0, linear_color_stop(rgb(all[1]), 0.1), linear_color_stop(rgb(all[3]), 0.9));
        tip(SharedString::from(format!("agent-skin-{i}")), name).child(press(div().id(("agent-skin", i)).size(px(25.0)).flex().items_center().justify_center().rounded_full().border_2().border_color(ring(all == mine))).aria_label(name)
            .child(div().size(px(17.0)).rounded_full().bg(fill))
            .on_click(cx.listener(move |room, _, _, cx| { room.parts.crew.draft.skin = Some(i); room.body.chimes.play(Chime::Pick); cx.notify(); }))).into_any_element()
    }).collect();
    inset(&l).flex().flex_col().gap(px(7.0))
        .child(div().flex().flex_wrap().gap(px(2.0)).mx(px(-4.0)).children(shapes))
        .child(hairline(&l))
        .child(div().flex().flex_wrap().gap(px(3.0)).mx(px(-3.0)).children(skins))
}

/// What the field says of the apps it may use.
pub(super) fn apps_title(profile: &Profile, chosen: &[String]) -> String {
    if profile.all_apps { return t!("Todas").into(); }
    let Some(own) = &profile.apps else { return t!("Según su función").into() };
    match chosen.len() { _ if own.is_empty() => t!("Ninguna").into(), 0 => tf!("{} sin conectar", own.len()), 1 | 2 => chosen.join(", "), n => tf!("{n} apps", n = n) }
}
fn apps(room: &Room, p: &Profile, me: WeakEntity<Room>, cx: &mut Context<Room>) -> AnyElement {
    let all: Vec<String> = room.desk.connections.connectors().into_iter().filter(|c| !c.is_own()).map(|c| c.name).collect();
    // The ones it has now, by the names of the list.
    let on: Vec<String> = p.apps.clone().unwrap_or_else(|| p.readable(&room.desk.connections.claude_ready())).iter().map(|a| crew::app(a)).collect();
    let chosen: Vec<String> = all.iter().filter(|a| on.contains(&crew::app(a))).cloned().collect();
    let (title, every, choosy, none) = (apps_title(p, &chosen), p.all_apps, p.choosy(), !p.all_apps && p.apps.as_ref().is_some_and(Vec::is_empty));
    let menu = move |_: &mut Window, _: &mut App| {
        let pick = |all_apps: bool, some: Option<Vec<String>>| { let me = me.clone(); move |_: &mut Window, cx: &mut App| { let _ = me.update(cx, |room, cx| { (room.parts.crew.draft.all_apps, room.parts.crew.draft.apps) = (all_apps, some.clone()); cx.notify(); }); } };
        let mut rows = vec![Entry::row(t!("Todas"), pick(true, None)).sf("square.grid.2x2", "layout-grid").on(every), Entry::row(t!("Según su función"), pick(false, None)).sf("magnifyingglass", "search").on(!choosy),
            Entry::row(t!("Ninguna"), pick(false, Some(vec![]))).sf("circle.slash", "ban").on(none)];
        if !all.is_empty() { rows.extend([Entry::line(), Entry::header(t!("Solo estas"))]); }
        let now = if every { vec![] } else { chosen.clone() };
        for app in &all {
            let had = now.contains(app);
            let next = if had { now.iter().filter(|a| *a != app).cloned().collect() } else { now.iter().cloned().chain([app.clone()]).collect() };
            rows.push(Entry::row(app.clone(), pick(false, Some(next))).logo(crate::links::mark(app)).on(had));
        }
        rows
    };
    bits::menu_field("agent-apps-menu", title.into(), None, menu, cx).into_any_element()
}

/// What the field says of the skills it follows.
pub(super) fn skills_title(profile: &Profile, now: &[String]) -> String {
    let Some(own) = &profile.skills else { return t!("Según su función").into() };
    match now.len() { _ if own.is_empty() => t!("Ninguna").into(), 0 => tf!("{} sin instalar", own.len()), 1 | 2 => now.join(", "), n => tf!("{n} skills", n = n) }
}
fn skills(p: &Profile, now: &[(String, String)], installed: &[bruh_core::skills::Skill], me: WeakEntity<Room>, cx: &mut Context<Room>) -> AnyElement {
    let title = skills_title(p, &now.iter().map(|n| n.1.clone()).collect::<Vec<_>>());
    let all: Vec<(String, String)> = installed.iter().map(|s| (s.name.clone(), s.short().to_owned())).collect();
    let (by_role, none) = (p.skills.is_none(), p.skills.as_ref().is_some_and(Vec::is_empty));
    // Choosing starts from what it has, also from what its role gave it.
    let now: Vec<String> = now.iter().map(|n| n.0.clone()).collect();
    let menu = move |_: &mut Window, _: &mut App| {
        let pick = |some: Option<Vec<String>>| { let me = me.clone(); move |_: &mut Window, cx: &mut App| { let _ = me.update(cx, |room, cx| { room.parts.crew.draft.skills = some.clone(); cx.notify(); }); } };
        let mut rows = vec![Entry::row(t!("Según su función"), pick(None)).sf("magnifyingglass", "search").on(by_role), Entry::row(t!("Ninguna"), pick(Some(vec![]))).sf("circle.slash", "ban").on(none)];
        if !all.is_empty() { rows.extend([Entry::line(), Entry::header(t!("Solo estas"))]); }
        for (name, short) in &all {
            let had = now.contains(name);
            let next = if had { now.iter().filter(|n| *n != name).cloned().collect() } else { now.iter().cloned().chain([name.clone()]).collect() };
            rows.push(Entry::row(short.clone(), pick(Some(next))).on(had));
        }
        rows
    };
    bits::menu_field("agent-skills-menu", title.into(), None, menu, cx).into_any_element()
}

/// A model of one client means nothing to another.
fn choose_client(room: &mut Room, client: Client, cx: &mut Context<Room>) {
    let listed = models(room, client);
    let draft = &mut room.parts.crew.draft;
    draft.client = client;
    if !listed.iter().any(|m| m.0 == draft.model) { (draft.model, draft.effort) = (String::new(), String::new()); }
    cx.notify();
}
fn choose_model(room: &mut Room, model: String, cx: &mut Context<Room>) {
    let some = levels(room, room.parts.crew.draft.client, &model);
    let draft = &mut room.parts.crew.draft;
    draft.model = model;
    if !some.contains(&draft.effort) { draft.effort = String::new(); }
    cx.notify();
}
fn choose_folder(cx: &mut Context<Room>) {
    let asked = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(t!("Dar acceso").into()) });
    cx.spawn(async move |this, cx| if let Ok(Ok(Some(paths))) = asked.await {
        let _ = this.update(cx, |room, cx| { if let Some(p) = paths.first() { room.parts.crew.draft.folder = Some(p.to_string_lossy().into_owned()); cx.notify(); } });
    }).detach();
}
