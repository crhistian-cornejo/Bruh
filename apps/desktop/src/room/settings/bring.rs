//! Ajustes › Proyectos y Git: the conversations the user had in a terminal, to go on with them here (`bruh_core::clients::bring`).
use super::kit;
use crate::{look::*, room::Room, speech::brand, stage};
use bruh_core::clients::bring::Found;
use gpui::{prelude::*, *};

/// How many are shown before asking for the rest.
const FEW: usize = 6;

#[derive(Default)]
pub struct View {
    /// Nothing until they are looked for: it reads the disk, and most days nobody comes for them.
    found: Option<Vec<Found>>, looking: bool, all: bool,
    /// The one on its way, by its session, and what went wrong with the last.
    coming: Option<String>, why: Option<String>,
}

impl Room {
    fn look_outside(&mut self, cx: &mut Context<Self>) {
        let view = &mut self.parts.sides.nav.bring;
        if std::mem::replace(&mut view.looking, true) { return; }
        view.why = None;
        let desk = self.desk.clone();
        let work = cx.background_executor().spawn(async move { desk.outside() });
        cx.spawn(async move |this, cx| {
            let found = work.await;
            let _ = this.update(cx, |room, cx| { let view = &mut room.parts.sides.nav.bring; (view.found, view.looking) = (Some(found), false); cx.notify(); });
        }).detach();
        cx.notify();
    }
    fn bring_one(&mut self, one: Found, window: &mut Window, cx: &mut Context<Self>) {
        let view = &mut self.parts.sides.nav.bring;
        if view.coming.is_some() { return; }
        (view.coming, view.why) = (Some(one.id.clone()), None);
        let desk = self.desk.clone();
        let id = one.id.clone();
        let work = cx.background_executor().spawn(async move { desk.bring_in(&one) });
        cx.spawn_in(window, async move |this, cx| {
            let done = work.await;
            let _ = this.update_in(cx, |room, window, cx| {
                let view = &mut room.parts.sides.nav.bring;
                view.coming = None;
                match done {
                    Ok(chat) => {
                        if let Some(all) = &mut view.found { all.retain(|f| f.id != id); }
                        room.leave_settings(window, cx);
                        stage::open(room, stage::Page::Chat, window, cx);
                        room.show(Some(chat), window, cx);
                    }
                    Err(why) => view.why = Some(why),
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }
    pub(super) fn bring_group(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let view = &self.parts.sides.nav.bring;
        let (looking, all, why) = (view.looking, view.all, view.why.clone());
        let look = kit::button("bring-look", if looking { t!("Buscando…") } else { t!("Buscar conversaciones") }, false, cx).when(looking, |b| b.opacity(0.45))
            .when(!looking, |b| b.focusable().tab_stop(true).on_click(cx.listener(|room, _, _, cx| room.look_outside(cx)))).into_any_element();
        let mut rows = vec![kit::row(t!("Traer conversaciones"), t!("Las que tuviste con Claude Code o Codex en la terminal. Aquí sigues con una copia; la original no cambia."), None, Some(look), self.lit("Traer conversaciones"), cx)];
        if let Some(why) = why { rows.push(kit::row(t!("No se pudo traer"), why, None, None, false, cx)); }
        if let Some(found) = &view.found {
            if found.is_empty() { rows.push(kit::row(t!("No hay ninguna por traer"), "", None, None, false, cx)); }
            let (now, coming, left) = (bruh_core::model::now(), view.coming.clone(), found.len().saturating_sub(FEW));
            for one in found.iter().take(if all { found.len() } else { FEW }).cloned().collect::<Vec<_>>() {
                let here = coming.as_deref() == Some(one.id.as_str());
                let place = if one.folder.is_empty() { String::new() } else { format!("{} · ", crate::remote::name_of(&one.folder)) };
                let (note, mark) = (format!("{place}{}", crate::sides::list::ago(one.updated, now)), brand::maker(Some(one.client), "", 16.0).into_any_element());
                let title = one.title.clone();
                let act = kit::button(SharedString::from(format!("bring-{}", one.id)), if here { t!("Trayendo…") } else { t!("Traer") }, false, cx).when(coming.is_some(), |b| b.opacity(0.45))
                    .when(coming.is_none(), |b| b.focusable().tab_stop(true).aria_label(tf!("Traer «{title}»", title = title)).on_click(cx.listener(move |room, _, window, cx| room.bring_one(one.clone(), window, cx)))).into_any_element();
                rows.push(kit::row(title, note, Some(mark), Some(act), false, cx));
            }
            if left > 0 && !all {
                let more = kit::button("bring-more", tf!("Ver {n} más", n = left), false, cx).focusable().tab_stop(true).on_click(cx.listener(|room, _, _, cx| { room.parts.sides.nav.bring.all = true; cx.notify(); })).into_any_element();
                rows.push(div().text_color(Look::of(cx).ink).flex().justify_center().py(px(8.0)).child(more).into_any_element());
            }
        }
        kit::group("", None, rows, "", cx).into_any_element()
    }
    /// For the pictures: made up, and nothing of this computer is looked at.
    #[cfg(feature = "puppet")]
    pub(crate) fn bring_demo(&mut self, cx: &mut Context<Self>) {
        use bruh_core::model::{Client, now};
        let one = |client, n: usize, title: &str, folder: &str, hours: f64| Found { client, id: format!("demo-{n}"), path: Default::default(), title: title.into(), folder: folder.into(), updated: now() - hours * 3_600.0 };
        self.parts.sides.nav.bring.found = Some(vec![one(Client::Claude, 1, "Migra la búsqueda a un índice propio", "/proyectos/tienda", 0.6), one(Client::Codex, 2, "Revisa por qué falla el inicio de sesión en iPad", "/proyectos/app-movil", 5.0), one(Client::Claude, 3, "Escribe las pruebas del carrito", "/proyectos/tienda", 30.0)]);
        cx.notify();
    }
}
