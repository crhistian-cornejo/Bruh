//! Ajustes › Proyectos y Git, the second part: Git preferences and the worktrees in use by conversations and their helpers.
use super::kit;
use crate::{clients::Writing, room::Room};
use bruh_core::git::Options;
use gpui::{prelude::*, *};
use std::{collections::BTreeMap, path::Path};

impl Room {
    /// `ready` is what a worktree needs before anybody works in it, if there is a project open.
    pub(super) fn git_settings(&mut self, ready: Option<AnyElement>, window: &mut Window, cx: &mut Context<Self>) -> [AnyElement; 2] {
        let (git, trees) = self.desk.read(|s| {
            let mut trees = BTreeMap::new();
            for copy in s.chats.iter().filter_map(|c| c.copy.as_ref()) { trees.insert(copy.root.clone(), copy.branch.clone()); }
            for (root, branch) in s.crew.helpers.working.values().flatten().filter_map(|h| h.worktree()) { trees.insert(root.to_owned(), branch.to_owned()); }
            (s.prefs.git.clone(), trees)
        });
        let author = kit::switch("git-author", git.coauthor, window, cx, |room, on, _, _| room.desk.prefer(|p| p.git.coauthor = on));
        let fix = kit::switch("git-fix", git.fix, window, cx, |room, on, _, _| room.desk.prefer(|p| p.git.fix = on));
        let link = kit::switch("git-link", git.link, window, cx, |room, on, _, _| room.desk.prefer(|p| p.git.link = on));
        let fresh = kit::switch("git-fresh", git.fresh, window, cx, |room, on, _, _| room.desk.prefer(|p| p.git.fresh = on));
        let choices = vec![
            kit::row(t!("Seguir al servidor"), t!("Mira cada minuto si hay commits nuevos, y los worktrees empiezan desde lo último."), None, Some(fresh), self.lit("Seguir al servidor"), cx),
            kit::row(t!("Añadir a Bruh como coautor"), t!("Incluye Co-authored-by en los commits de Bruh."), None, Some(author), self.lit("Añadir a Bruh como coautor"), cx),
            kit::row(t!("Corregir automáticamente"), t!("En las nuevas pull requests, corrige lo que falla, lo que piden al revisar y los conflictos, y sube los cambios a su rama."), None, Some(fix), self.lit("Corregir automáticamente"), cx),
            kit::row(t!("Enlazar la conversación"), t!("Añade un enlace a las nuevas pull requests. Solo se abre en el Mac que tiene la conversación."), None, Some(link), self.lit("Enlazar la conversación"), cx),
        ];
        let prefix = git.prefix;
        let control = if matches!(&self.parts.clients.writing, Some((Writing::GitPrefix, _))) {
            self.written(130.0, t!("Guardar"), |room, words, cx| {
                if !Options::valid_prefix(&words) { return room.say(Err(t!("Usa letras, números, guiones o barras entre palabras.").into()), cx); }
                room.parts.clients.writing = None;
                room.desk.prefer(|p| p.git.prefix = words);
                room.say(Ok(()), cx);
            }, cx)
        } else {
            Some(kit::button("git-prefix", prefix.clone(), false, cx).on_click(cx.listener(move |room, _, window, cx| room.write_here(Writing::GitPrefix, &prefix, "bruh", window, cx))).into_any_element())
        };
        let prefix = kit::row(t!("Prefijo de las ramas"), t!("Las ramas nuevas se llaman prefijo/nombre."), None, control, self.lit("Prefijo de las ramas"), cx);
        let title = format!("{} · {}", t!("Worktrees"), trees.len());
        let mut rows: Vec<AnyElement> = std::iter::once(prefix).chain(ready).collect();
        for (n, (root, branch)) in trees.into_iter().enumerate() {
            let path = root.clone();
            let show = kit::button(("git-tree", n), if cfg!(windows) { t!("Ver en el Explorador") } else { t!("Ver en Finder") }, false, cx)
                .on_click(move |_, _, cx| cx.reveal_path(Path::new(&path))).into_any_element();
            rows.push(kit::row(branch, root, None, Some(show), false, cx));
        }
        [kit::group("Git", None, choices, "", cx).into_any_element(), kit::group(title, None, rows, "", cx).into_any_element()]
    }
}
