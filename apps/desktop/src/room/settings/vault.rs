//! «Contraseñas»: the logins the user brought, whether an agent may sign in with each and how they come in. None can be seen.
use super::{kit, *};
use crate::{feel::tap, typing::menu::{self, Entry}, web::logins::book};
use bruh_system::logins::{Import, Leave, Login, Logins, to_trash};
use gpui_component::input::{Input, InputState};
use std::{path::PathBuf, sync::Arc};

/// More rows than these are not read by anyone: the search finds the rest.
const SHOWN: usize = 100;

#[derive(Default)]
pub struct View {
    /// The invented ones of a photo, in the place of those of the user.
    pub demo: Option<Arc<Logins>>,
    /// `None` until they are read, away from the window.
    rows: Option<Vec<Login>>, fresh: bool,
    pub search: Option<Entity<InputState>>,
    removing: Option<String>, importing: bool,
    /// How the last import went, and its file while it is still there.
    brought: Option<Result<Import, String>>, file: Option<PathBuf>,
    /// What went well or wrong with that file.
    after: Option<String>,
    /// Whether the steps to export are open, once the user has said it. Until then, only while there is nothing here.
    steps: Option<bool>,
}
impl View {
    /// The page is left or come back to: the list is read again and nothing is half asked.
    pub fn leave(&mut self) { (self.fresh, self.removing) = (false, None); }
}

impl Room {
    pub(super) fn vault_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let l = Look::of(cx);
        if !self.parts.sides.nav.vault.fresh { self.vault_read(cx); }
        let field = match self.parts.sides.nav.vault.search.clone() {
            Some(field) => field,
            None => {
                let field = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Buscar por sitio o usuario…")));
                cx.subscribe(&field, |_, _, e: &InputEvent, cx| if matches!(e, InputEvent::Change) { cx.notify() }).detach();
                self.parts.sides.nav.vault.search = Some(field.clone());
                field
            }
        };
        let view = &self.parts.sides.nav.vault;
        let query = crate::sides::list::fold(field.read(cx).value().trim());
        let (total, found): (usize, Vec<Login>) = view.rows.as_deref().map_or((0, vec![]), |all| (all.len(), all.iter().filter(|r| query.is_empty() || crate::sides::list::fold(&format!("{} {} {}", r.site, r.user, r.title)).contains(&query)).cloned().collect()));
        let (read, importing, removing) = (view.rows.is_some(), view.importing, view.removing.clone());
        let (brought, offer, after) = (view.brought.clone(), view.file.is_some(), view.after.clone());

        let import = if importing { div().text_size(px(12.5)).text_color(l.soft).child(t!("Importando…")).into_any_element() }
            else { kit::strong("vault-import", t!("Importar CSV…"), cx).aria_label(t!("Importar CSV…")).focusable().tab_stop(true).on_click(cx.listener(|room, _, _, cx| room.vault_import(cx))).into_any_element() };
        let mut first = vec![kit::row(t!("Importar contraseñas"), t!("Se guardan en el llavero de este equipo. Bruh no las enseña: ni a ti ni a un agente."), None, Some(import), self.lit("Importar contraseñas"), cx)];
        match brought {
            Some(Ok(done)) => first.push(kit::row(tf!("{a} nuevas, {u} actualizadas y {s} saltadas", a = done.added, u = done.updated, s = done.skipped), t!("Se saltan las tarjetas, las notas, lo archivado y lo que no tiene contraseña o web."), None, None, false, cx)),
            Some(Err(why)) => first.push(kit::row(t!("No se pudo importar"), why, None, None, false, cx)),
            None => {}
        }
        if offer {
            let ask = div().flex().items_center().gap(px(6.0))
                .child(kit::button("vault-keep-file", t!("Conservar el CSV"), false, cx).aria_label(t!("Conservar el CSV")).focusable().tab_stop(true).on_click(cx.listener(|room, _, _, cx| { room.parts.sides.nav.vault.file = None; cx.notify(); })))
                .child(kit::button("vault-trash-file", t!("Mover a la papelera"), true, cx).aria_label(t!("Mover a la papelera")).focusable().tab_stop(true).on_click(cx.listener(|room, _, _, cx| room.vault_trash(cx))))
                .into_any_element();
            first.push(kit::row(t!("¿Muevo ese CSV a la papelera?"), t!("Tiene tus contraseñas sin cifrar."), None, Some(ask), false, cx));
        }
        if let Some(after) = after { first.push(kit::row(after, "", None, None, false, cx)); }
        let mut out = vec![kit::group("", None, first, "", cx).into_any_element()];

        if total > 0 {
            out.push(div().h(px(32.0)).flex().items_center().gap(px(8.0)).px(px(12.0)).rounded(px(8.0)).bg(l.ink.opacity(0.06))
                .child(glyph("search", 16.0, l.soft)).child(div().flex_1().min_w_0().text_size(px(13.0)).child(Input::new(&field).appearance(false).bordered(false).px_0().h(px(22.0)).text_size(px(13.0))))
                .into_any_element());
        }
        let left = found.len().saturating_sub(SHOWN);
        let now = bruh_core::model::now();
        let mut rows: Vec<AnyElement> = found.into_iter().take(SHOWN).map(|login| self.vault_row(login, removing.as_deref(), now, cx)).collect();
        if rows.is_empty() && read {
            rows.push(if total == 0 { kit::empty("key", t!("Ninguna contraseña todavía"), t!("Importa un CSV para empezar."), cx) } else { kit::empty("search", t!("Sin coincidencias"), "", cx) });
        }
        if left > 0 { rows.push(kit::row("", tf!("Hay {n} más: búscalas arriba.", n = left), None, None, false, cx)); }
        let note = if total > 0 { t!("Nunca: el agente no sabe que existe. Preguntar: te pide permiso antes de entrar. Siempre: entra sin preguntar, también en automatizaciones.") } else { "" };
        out.push(kit::group(t!("Tus accesos"), None, rows, note, cx).into_any_element());

        // The steps are for the first day: whoever has their logins here finds them under one line.
        let open = self.parts.sides.nav.vault.steps.unwrap_or(total == 0);
        let turn = kit::button("vault-steps", if open { t!("Ocultar los pasos") } else { t!("Ver los pasos") }, false, cx).focusable().tab_stop(true).aria_expanded(open)
            .on_click(cx.listener(move |room, _, _, cx| { room.parts.sides.nav.vault.steps = Some(!open); cx.notify(); })).into_any_element();
        let mut how = vec![kit::row(t!("Cómo exportarlas"), t!("Desde Contraseñas de Apple, 1Password, NordPass, Chrome o Bitwarden, en CSV."), None, Some(turn), self.lit("Cómo exportarlas"), cx)];
        if open {
            how.extend([("Contraseñas de Apple", t!("En la app Contraseñas: Archivo → Exportar todas las contraseñas a un archivo.")),
                ("1Password", t!("Con la app abierta: Archivo → Exportar, elige la cuenta y el formato CSV.")),
                ("NordPass", t!("Ajustes (Settings) → Importar y exportar → Exportar elementos (Export items), con tu contraseña maestra."))]
                .map(|(name, steps)| kit::row(bruh_lang::tr(name), steps, None, None, false, cx)));
        }
        out.push(kit::group("", None, how, if open { t!("El CSV va sin cifrar: bórralo al terminar.") } else { "" }, cx).into_any_element());
        out
    }

    /// One login: its site, who, when it was last used, and what an agent may do with it.
    fn vault_row(&mut self, login: Login, removing: Option<&str>, now: f64, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let id = login.id.clone();
        let user = if login.user.is_empty() { t!("(sin usuario)").to_owned() } else { login.user.clone() };
        if removing == Some(id.as_str()) {
            let ask = div().flex().items_center().gap(px(6.0))
                .child(kit::button("vault-keep", t!("No"), false, cx).aria_label(t!("No")).focusable().tab_stop(true).on_click(cx.listener(|room, _, _, cx| { room.parts.sides.nav.vault.removing = None; cx.notify(); })))
                .child(kit::button("vault-remove", t!("Eliminar"), true, cx).aria_label(t!("Eliminar")).focusable().tab_stop(true).on_click(cx.listener(move |room, _, _, cx| { let id = id.clone(); room.vault_change(cx, move |book| book.remove(&id)) })))
                .into_any_element();
            return kit::row(tf!("¿Eliminar el acceso de {user} en {site}?", user = user, site = login.site), t!("Se borra también del llavero."), None, Some(ask), false, cx);
        }
        let used = match login.used {
            Some(at) if login.by.is_empty() => tf!("Último uso: {when}", when = crate::sides::list::ago(at as f64, now)),
            Some(at) => tf!("Último uso: {when}, {who}", when = crate::sides::list::ago(at as f64, now), who = login.by),
            None => t!("Sin usar").to_owned(),
        };
        let art = div().size(px(26.0)).flex_none().flex().items_center().justify_center().child(glyph("globe", 18.0, l.ink)).into_any_element();
        let gone = crate::speech::tip(SharedString::from(format!("vault-tip-{id}")), t!("Eliminar")).child(kit::remove(SharedString::from(format!("vault-x-{id}")), "trash", cx)
            .aria_label(t!("Eliminar")).focusable().tab_stop(true).on_click(cx.listener({ let id = id.clone(); move |room, _, _, cx| { room.parts.sides.nav.vault.removing = Some(id.clone()); cx.notify(); } })));
        let control = div().flex().items_center().gap(px(8.0)).child(leave_menu(id, login.agents, cx)).child(gone).into_any_element();
        kit::row(login.site, format!("{user} · {used}"), Some(art), Some(control), false, cx)
    }

    fn vault_read(&mut self, cx: &mut Context<Self>) {
        let book = book(self);
        self.parts.sides.nav.vault.fresh = true;
        cx.spawn(async move |this, cx| {
            let rows = cx.background_executor().spawn(async move { book.all() }).await;
            let _ = this.update(cx, |room, cx| { room.parts.sides.nav.vault.rows = Some(rows); cx.notify(); });
        }).detach();
    }
    /// A change to the list, away from the window, and the list read again.
    fn vault_change(&mut self, cx: &mut Context<Self>, work: impl FnOnce(&Logins) -> Result<(), String> + Send + 'static) {
        let book = book(self);
        self.parts.sides.nav.vault.removing = None;
        cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { work(&book) }).await;
            let _ = this.update(cx, |room, cx| { room.say(done, cx); room.vault_read(cx); });
        }).detach();
        cx.notify();
    }
    fn vault_import(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(t!("Importar").into()) });
        let book = book(self);
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            if this.update(cx, |room, cx| { let v = &mut room.parts.sides.nav.vault; (v.importing, v.brought, v.file, v.after) = (true, None, None, None); cx.notify(); }).is_err() { return; }
            let from = path.clone();
            let done = cx.background_executor().spawn(async move { book.import(&from) }).await;
            let _ = this.update(cx, |room, cx| {
                let v = &mut room.parts.sides.nav.vault;
                // Only what was read is offered to the trash.
                (v.importing, v.file, v.brought) = (false, done.is_ok().then_some(path), Some(done));
                room.vault_read(cx);
                cx.notify();
            });
        }).detach();
    }
    fn vault_trash(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.parts.sides.nav.vault.file.take() else { return };
        cx.spawn(async move |this, cx| {
            let from = path.clone();
            let done = cx.background_executor().spawn(async move { to_trash(&from) }).await;
            let _ = this.update(cx, |room, cx| {
                let v = &mut room.parts.sides.nav.vault;
                v.after = Some(match done { Ok(()) => t!("El CSV está en la papelera. Vacíala para borrarlo del todo.").to_owned(), Err(why) => { v.file = Some(path); why } });
                cx.notify();
            });
        }).detach();
        cx.notify();
    }

    /// `vault demo`, `vault empty`, `vault said`, `vault remove` and `vault find words`: the page with invented logins, for photos.
    #[cfg(feature = "puppet")]
    pub(crate) fn vault_order(&mut self, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if what == "bring" { self.bring_demo(cx); self.configure(Some(Page::Projects), window, cx); return true; }
        if what != "vault" { return false; }
        let (verb, words) = rest.split_once(' ').unwrap_or((rest, ""));
        let now = bruh_core::model::now() as i64;
        let made = |n: usize, site: &str, user: &str, agents, used: Option<i64>, by: &str| Login { id: format!("demo-{n}"), site: site.into(), user: user.into(), title: site.into(), agents, created: now - 864_000, used: used.map(|s| now - s), by: by.into() };
        match verb {
            "demo" | "empty" => {
                let rows = if verb == "empty" { vec![] } else { vec![made(1, "github.com", "ana.prueba", Leave::Ask, Some(7_200), "Vera"), made(2, "github.com", "bot-de-pruebas@ejemplo.com", Leave::Always, Some(172_800), "Bruh"),
                    made(3, "localhost:3000", "admin", Leave::Always, None, ""), made(4, "panel.un-nombre-de-empresa-bastante-largo.example.com", "nombre.apellido.muy.largo@un-dominio-largo.example.com", Leave::Never, None, ""), made(5, "www.ejemplo.pe", "", Leave::Never, Some(2_592_000), "Bruh")] };
                self.parts.sides.nav.vault = View { demo: Some(Arc::new(Logins::pretend(rows))), ..View::default() };
            }
            "said" => { let v = &mut self.parts.sides.nav.vault; (v.brought, v.file) = (Some(Ok(Import { added: 128, updated: 4, skipped: 17 })), Some(PathBuf::from("exportado.csv"))); }
            "remove" => self.parts.sides.nav.vault.removing = Some("demo-1".into()),
            "find" => if let Some(field) = self.parts.sides.nav.vault.search.clone() { field.update(cx, |f, cx| f.set_value(words.to_owned(), window, cx)) },
            _ => eprintln!("vault demo | empty | said | remove | find <palabras>"),
        }
        self.configure(Some(Page::Vault), window, cx);
        true
    }
}

fn word(leave: Leave) -> &'static str { match leave { Leave::Never => t!("Nunca"), Leave::Ask => t!("Preguntar"), Leave::Always => t!("Siempre") } }
/// What an agent may do with a login, and its menu.
fn leave_menu(id: String, now: Leave, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let me = cx.entity().downgrade();
    let face = tap(SharedString::from(format!("vault-face-{id}")), move |p, _, _| div().h_full().px(px(8.0)).flex().items_center().gap(px(6.0)).rounded(px(7.0)).bg(l.ink.opacity(if p.held { 0.12 } else { 0.07 * p.light }))
        .child(div().text_size(px(13.0)).whitespace_nowrap().child(word(now))).child(glyph("chevron-down", 12.0, l.soft))).h(px(28.0)).flex_none();
    let key = SharedString::from(format!("vault-leave-{id}"));
    let entries = move |_: &mut Window, _: &mut App| {
        let mut all = vec![Entry::header(t!("¿Puede entrar un agente?"))];
        all.extend([Leave::Never, Leave::Ask, Leave::Always].into_iter().map(|leave| {
            let (me, id) = (me.clone(), id.clone());
            Entry::row(word(leave), move |_, cx| { let id = id.clone(); let _ = me.update(cx, |room, cx| room.vault_change(cx, move |book| book.allow(&id, leave))); }).on(leave == now)
        }));
        all
    };
    menu::trigger(key, true, entries, face).aria_label(tf!("Agentes: {what}", what = word(now))).focusable().tab_stop(true).into_any_element()
}
