//! A chat with no folder that turns out to be about one becomes a workspace: by itself when the user names it, and asking when it is
//! the agent who ended up there. Either way it is told, and it can be undone.
use super::*;
use crate::spaces::{self, Wish};

/// The folders where Bruh keeps what is its own: nothing there is a project of the user.
fn own(home: &Path) -> Vec<PathBuf> {
    let copies = std::env::var_os("BRUH_NATIVE_COPIES").map(PathBuf::from).unwrap_or_else(|| crate::process::home().join(".bruh"));
    vec![home.into(), copies]
}
/// Asides, threads and automations work where whoever made them said.
fn loose(chat: &Chat) -> bool { chat.project.is_none() && chat.copy.is_none() && chat.aside.is_none() && chat.born.is_none() && chat.automation.is_none() }

impl Desk {
    /// Keeps a folder among the workspaces, though no conversation of it is left. It says whether it was not there.
    pub fn keep_space(&self, path: &str) -> bool {
        let new = !self.read(|s| s.prefs.spaces.iter().any(|p| p == path));
        if !new && self.read(|s| s.prefs.projects.iter().any(|p| p == path)) { return false; }
        self.prefer(|p| { if !p.projects.iter().any(|k| k == path) { p.projects.push(path.into()); } if new { p.spaces.push(path.into()); } });
        new
    }
    /// Off the bar. The folder stays where it is, with all it has.
    pub fn drop_space(&self, path: &str) { self.prefer(|p| p.spaces.retain(|known| known != path)); }

    /// Before a turn: the folder its message asks for, if the chat has none.
    pub(super) fn settle(&self, chat: &Chat) -> Option<Chat> {
        let last = chat.items.last().filter(|i| i.mine && !i.auto && i.source.is_none())?;
        if !loose(chat) || chat.space.as_ref().is_some_and(|s| s.item == last.id) { return None; }
        let own = own(&self.home);
        let (known, nest) = self.read(|s| (s.prefs.projects.iter().chain(&s.prefs.spaces).cloned().collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>(), s.prefs.nest.clone()));
        let (path, made) = match spaces::wish(&last.text, &known, &own)? {
            Wish::There(path) => (path, false),
            Wish::New(name) if !nest.is_empty() => {
                let name = name.filter(|n| crate::create::named(n)).unwrap_or_else(|| spaces::name_for(&last.text));
                (self.blank_for(&chat.id, Path::new(&nest), &name).ok()?, true)
            }
            Wish::New(_) => return None,
        };
        let path = path.to_string_lossy().into_owned();
        let fresh = self.keep_space(&path);
        self.edit(&chat.id, |c| {
            // What was just made has nothing to be apart from.
            c.apart = !made && spaces::apart(&last.text).unwrap_or(c.apart);
            c.project = Some(path.clone());
            c.space = Some(Space { path, item: last.id.clone(), how: if made { Found::Made } else { Found::Set }, fresh, no: c.space.take().map(|s| s.no).unwrap_or_default() });
        });
        self.read(|s| s.chat(&chat.id).cloned())
    }
    /// After a turn: the project the agent ended up in, to be offered.
    pub(super) fn wandered(&self, chat: &str, steps: &[Step]) -> Option<String> {
        let c = self.read(|s| s.chat(chat).cloned()).filter(loose)?;
        // What a routine or a connector asked is not him looking for his project.
        c.items.iter().rev().find(|i| i.mine).filter(|i| !i.auto && i.source.is_none())?;
        let path = spaces::wandered(steps, &own(&self.home))?.to_string_lossy().into_owned();
        (!c.space.is_some_and(|s| s.no.contains(&path))).then_some(path)
    }
    /// The offer is taken: what comes next is done there, in the folder as it is or in a worktree of its own.
    pub fn take_space(&self, chat: &str, apart: bool) -> Done<()> {
        let c = self.still(chat)?;
        let path = c.space.as_ref().filter(|s| s.how == Found::Offer).map(|s| s.path.clone()).ok_or(t!("Esa carpeta ya no se ofrece."))?;
        self.enter_space(chat, &path, apart)
    }
    /// Gives a chat its folder: from here on it is of that workspace.
    pub fn enter_space(&self, chat: &str, path: &str, apart: bool) -> Done<()> {
        let c = self.still(chat)?;
        if !Path::new(path).is_dir() { return Err(tf!("No encuentro la carpeta «{project}».", project = path)); }
        if c.copy.is_some() { self.go(chat, &Spot::Folder)?; }
        self.keep_space(path);
        self.edit(chat, |c| { (c.project, c.apart, c.base) = (Some(path.into()), apart, String::new()); c.space = None; });
        Ok(())
    }
    /// The notice is read, or the offer refused: that folder is not offered here again.
    pub fn hush_space(&self, chat: &str) {
        self.edit(chat, |c| if let Some(s) = &mut c.space { if s.how == Found::Offer { let path = s.path.clone(); s.no.push(path); } s.how = Found::Told; });
    }
    /// Back to a chat with no folder. A worktree with work in it is kept, and so is a folder that was made.
    pub fn undo_space(&self, chat: &str) -> Done<()> {
        let c = self.still(chat)?;
        let Some(space) = c.space.clone() else { return Ok(()) };
        let apart = self.read(|s| s.prefs.apart);
        if c.copy.is_some() { self.go(chat, &Spot::Folder)?; }
        if space.fresh && !self.read(|s| s.chats.iter().any(|o| o.id != chat && o.project.as_ref() == Some(&space.path))) { self.drop_space(&space.path); }
        self.edit(chat, |c| { (c.project, c.apart) = (None, apart); if let Some(s) = &mut c.space { let path = s.path.clone(); s.no.push(path); s.how = Found::Told; } });
        Ok(())
    }
    /// Where the chat with no folder leaves what it makes.
    pub fn shelf(&self, chat: &str) -> PathBuf { self.home.join("trabajo").join(chat) }
    /// Makes a workspace of a chat: a new project with what it had made, and the chat in it. Its own files stay, for what it said
    /// links to them.
    pub fn grow(&self, chat: &str, parent: &Path, name: &str) -> Done<PathBuf> {
        self.still(chat)?;
        let at = self.blank_for(chat, parent, name)?;
        self.enter_space(chat, &at.to_string_lossy(), false)?;
        Ok(at)
    }
    fn blank_for(&self, chat: &str, parent: &Path, name: &str) -> Done<PathBuf> {
        // Another with that name does not stop it: it takes the next number.
        let free = std::iter::once(name.to_owned()).chain((2..100).map(|n| format!("{name} {n}"))).find(|n| parent.join(n).symlink_metadata().is_err()).unwrap_or_else(|| name.into());
        let at = crate::create::blank(parent, &free)?;
        copy_in(&self.shelf(chat), &at).map_err(|e| tf!("No pude guardar la carpeta: {e}", e = e))?;
        Ok(at)
    }
}
fn copy_in(from: &Path, to: &Path) -> std::io::Result<()> {
    let Ok(all) = std::fs::read_dir(from) else { return Ok(()) };
    for one in all.flatten() {
        let (what, at) = (one.file_type()?, to.join(one.file_name()));
        // Its own git, if it made one, is not the one of the project.
        if one.file_name() == ".git" || what.is_symlink() { continue; }
        if what.is_dir() { std::fs::create_dir_all(&at)?; copy_in(&one.path(), &at)?; } else { std::fs::copy(one.path(), &at)?; }
    }
    Ok(())
}
