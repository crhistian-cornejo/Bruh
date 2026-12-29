//! More than one account of Claude and of ChatGPT, under the sessions: which one answers, a new one, and whether they take turns.
use super::{kit, *};
use crate::clients::Writing;
use bruh_core::model::Client;
use gpui_component::input::InputState;

impl Room {
    /// Opens a field in its row, with the words that are there now.
    pub(super) fn write_here(&mut self, what: Writing, now: &str, hint: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let state = cx.new(|cx| InputState::new(window, cx).placeholder(hint).default_value(now.to_owned()));
        state.update(cx, |f, cx| f.focus(window, cx));
        self.parts.clients.writing = Some((what, state));
        cx.notify();
    }
    /// The field, with its yes and its no.
    pub(super) fn written(&self, width: f32, yes: &'static str, done: fn(&mut Room, String, &mut Context<Room>), cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = self.parts.clients.writing.as_ref()?.1.clone();
        let read = state.clone();
        let accept = std::rc::Rc::new(cx.listener(move |room, _: &(), _, cx| { let words = read.read(cx).value().trim().to_string(); done(room, words, cx); cx.notify(); }));
        let enter = accept.clone();
        Some(div().flex().items_center().gap(px(8.0))
            .child(kit::field(&state, width, cx).on_key_down(move |e, window, cx| if e.keystroke.key == "enter" { enter(&(), window, cx) }))
            .child(kit::button("write-no", t!("Cancelar"), false, cx).on_click(cx.listener(|room, _, _, cx| { room.parts.clients.writing = None; cx.notify(); })))
            .child(kit::strong("write-yes", yes, cx).on_click(move |_, window, cx| accept(&(), window, cx))).into_any_element())
    }

    pub(super) fn more_accounts(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mut rows: Vec<AnyElement> = [Client::Claude, Client::Codex].into_iter().map(|client| {
            let all = self.desk.people(client);
            let now = all.iter().find(|a| a.on).cloned();
            let naming = matches!(&self.parts.clients.writing, Some((Writing::Account(c), _)) if *c == client);
            let dropping = self.parts.clients.dropping == Some(client);
            let control = if naming { self.written(170.0, t!("Añadir"), name_it, cx) } else if let (true, Some(one)) = (dropping, now.clone()) {
                Some(div().flex().items_center().gap(px(8.0))
                    .child(kit::button("drop-no", t!("Cancelar"), false, cx).on_click(cx.listener(|room, _, _, cx| { room.parts.clients.dropping = None; cx.notify(); })))
                    .child(kit::button("drop-yes", tf!("Quitar {name}", name = one.name), true, cx).on_click(cx.listener(move |room, _, _, cx| {
                        room.parts.clients.dropping = None;
                        let done = room.desk.drop_account(client, &one.id);
                        room.say(done, cx);
                        another(room, client, cx);
                    }))).into_any_element())
            } else {
                let mut options: Vec<(SharedString, SharedString)> = vec![("".into(), t!("La de siempre").into())];
                options.extend(all.iter().map(|a| (SharedString::from(a.id.clone()), SharedString::from(a.name.clone()))));
                let (id, set): (&'static str, fn(&mut Room, &'static str, &str, &mut Context<Room>)) = match client {
                    Client::Claude => ("who-claude", |room, _, id, cx| { room.desk.choose_account(Client::Claude, id); another(room, Client::Claude, cx); }),
                    _ => ("who-codex", |room, _, id, cx| { room.desk.choose_account(Client::Codex, id); another(room, Client::Codex, cx); }),
                };
                Some(div().flex().items_center().gap(px(8.0))
                    .when(now.is_some(), |d| d.child(kit::button(("drop", client as usize), t!("Quitar…"), false, cx).on_click(cx.listener(move |room, _, _, cx| { room.parts.clients.dropping = Some(client); cx.notify(); }))))
                    .child(kit::button(("another", client as usize), t!("Añadir…"), false, cx).on_click(cx.listener(move |room, _, window, cx| room.write_here(Writing::Account(client), "", t!("Trabajo"), window, cx))))
                    .when(!all.is_empty(), |d| d.child(kit::menu(id, id, options, now.map(|a| a.id).unwrap_or_default().into(), cx, set))).into_any_element())
            };
            let logo = div().size(px(26.0)).flex_none().flex().items_center().justify_center().child(crate::speech::brand::logo(Some(client), 22.0)).into_any_element();
            kit::row(client.name(), if naming { t!("Al añadirla se abre su inicio de sesión.") } else { "" }, Some(logo), control, self.lit("Varias cuentas"), cx)
        }).collect();
        if self.desk.read(|s| !s.prefs.people.is_empty()) {
            let turns = kit::switch("take-turns", self.desk.read(|s| s.prefs.take_turns), window, cx, |room, on, _, _| room.desk.prefer(|p| p.take_turns = on));
            rows.push(kit::row(t!("Turnarse"), t!("Si una se queda sin cupo, sigue la otra con lo que faltaba."), None, Some(turns), self.lit("Varias cuentas"), cx));
        }
        kit::group(t!("Varias cuentas"), None, rows, t!("Cada una con su sesión y su cupo. Tus reglas y skills son las mismas en todas."), cx).into_any_element()
    }
}
fn name_it(room: &mut Room, name: String, cx: &mut Context<Room>) {
    let Some((Writing::Account(client), _)) = room.parts.clients.writing.as_ref().map(|(w, s)| (w.clone(), s.clone())) else { return };
    match room.desk.add_account(client, &name) {
        Ok(_) => { room.parts.clients.writing = None; another(room, client, cx); crate::clients::sign_in(room, client, cx); }
        Err(why) => room.say(Err::<(), _>(why), cx),
    }
}
/// Another account answers: whether it is signed in and what is left of its quota are asked again.
fn another(room: &mut Room, client: Client, cx: &mut Context<Room>) {
    crate::clients::ask(room, client, cx);
    crate::usage::forget(room, client, cx);
    cx.notify();
}
