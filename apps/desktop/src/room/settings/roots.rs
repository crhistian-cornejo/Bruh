//! Ajustes › Proyectos y Git, as `ProjectSettings.swift`.
use super::kit;
use crate::{life::{copies, projects}, remote::name_of, room::Room};
use gpui::{prelude::*, *};

/// A path with `~` for the home of the user.
fn short(path: &str) -> String {
    let home = bruh_core::process::home().to_string_lossy().into_owned();
    match path.strip_prefix(&home) { Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with(['/', '\\'])) => format!("~{rest}"), _ => path.to_owned() }
}
fn choose(cx: &mut Context<Room>) {
    let paths = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(t!("Usar como raíz").into()) });
    cx.spawn(async move |this, cx| {
        if let Ok(Ok(Some(paths))) = paths.await { let _ = this.update(cx, |room, cx| projects::set_root(room, paths.into_iter().next(), cx)); }
    }).detach();
}

impl Room {
    pub(super) fn projects(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        projects::look(self, false, cx);
        let active = self.of(|c| c.project.clone()).flatten().or_else(|| self.new.project.clone());
        let active_path = active.clone();
        let note = active.as_deref().map(short).unwrap_or(t!("El chat no trabaja en ninguna carpeta.").into());
        let all = self.desk.read(|s| s.prefs.projects.clone());
        let mut options: Vec<(SharedString, SharedString)> = vec![("".into(), t!("Sin proyecto").into())];
        options.extend(all.iter().map(|p| (SharedString::from(p.clone()), SharedString::from(name_of(p)))));
        let pick = kit::menu("project", "project", options, active.clone().unwrap_or_default().into(), cx, |room, _, path, _| projects::enter(room, (!path.is_empty()).then(|| path.to_owned())));
        let control = div().flex().items_center().gap(px(8.0)).child(pick).when_some(active, |d, path| {
            d.child(kit::button("reveal", if cfg!(windows) { t!("Ver en el Explorador") } else { t!("Ver en Finder") }, false, cx).on_click(move |_, _, cx| cx.reveal_path(std::path::Path::new(&path))))
        }).into_any_element();
        let root = projects::root(self);
        let usual = if cfg!(windows) { t!("Tus carpetas de proyectos, como ~\\Developer, y las de OneDrive con un repositorio") } else { t!("Tus carpetas de proyectos, como ~/Developer, y las de iCloud Drive con un repositorio") };
        let place = root.as_ref().map(|r| short(&r.to_string_lossy())).unwrap_or(usual.into());
        let buttons = div().flex().items_center().gap(px(8.0))
            .when(root.is_some(), |d| d.child(kit::button("usual", t!("Usar las habituales"), false, cx).on_click(cx.listener(|room, _, _, cx| projects::set_root(room, None, cx)))))
            .child(kit::button("root", t!("Elegir carpeta…"), false, cx).on_click(cx.listener(|_, _, _, cx| choose(cx)))).into_any_element();
        // What a copy needs before anybody works in it: only for the project that is open.
        let ready = active_path.map(|path| {
            use crate::clients::Writing;
            let command = self.desk.setup_of(&path);
            let writing = matches!(&self.parts.clients.writing, Some((Writing::Setup(p), _)) if *p == path);
            let control = if writing { self.written(230.0, t!("Guardar"), |room, words, _| { if let Some((Writing::Setup(path), _)) = room.parts.clients.writing.take() { room.desk.set_setup(&path, &words); } }, cx) } else {
                let now = command.clone();
                Some(kit::button("setup", if command.is_empty() { t!("Añadir…") } else { t!("Cambiar…") }, false, cx).on_click(cx.listener(move |room, _, window, cx| room.write_here(Writing::Setup(path.clone()), &now, "npm ci", window, cx))).into_any_element())
            };
            let note = if command.is_empty() { t!("Un comando que instala lo que falta, como npm ci. También sirve .bruh/preparar.sh en el proyecto.").to_owned() } else { command };
            kit::row(t!("Preparar las copias"), note, None, control, self.lit("Preparar las copias"), cx)
        });
        let [git, trees] = self.git_settings(ready, window, cx);
        copies::measure(self, cx);
        let busy = copies::cleaning(self);
        let free = kit::button("free-copies", t!("Liberar espacio"), false, cx).when(busy, |b| b.opacity(0.45)).when(!busy, |b| b.on_click(cx.listener(|room, _, _, cx| copies::clean(room, cx)))).into_any_element();
        let kept = tf!("Lo que cambió cada respuesta, para verlo y deshacerlo. {now}", now = copies::told(self));
        vec![
            kit::group("", None, vec![kit::row(t!("Proyecto activo"), note, None, Some(control), self.lit("Proyecto activo"), cx), kit::row(t!("Dónde buscar"), place, None, Some(buttons), self.lit("Dónde buscar"), cx)], t!("También puedes cambiarlo desde el chat con #."), cx).into_any_element(),
            git,
            trees,
            self.bring_group(cx),
            kit::group("", None, vec![kit::row(t!("Copias para deshacer"), kept.trim_end().to_owned(), None, Some(free), self.lit("Copias para deshacer"), cx)], t!("Se limpian solas una vez al día. Solo se va lo que ninguna conversación puede ya deshacer; tus archivos no se tocan."), cx).into_any_element(),
        ]
    }
}
