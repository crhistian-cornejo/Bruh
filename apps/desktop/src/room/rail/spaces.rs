//! Shared helpers for workspace folders, recency filtering, and sectioned thread rows.
use super::*;
use crate::sides::marks::Since;
use crate::life::projects;

pub(super) const CHATS: &str = "part:chats";
/// How many chats with no folder are seen at first.
const FEW: usize = 8;

impl Room {
    /// The ones of the time asked for in «Desde».
    pub(super) fn lately(&self, rows: Vec<Entry>) -> Vec<Entry> { list::within(rows, self.parts.sides.marks.since, now(), self.chat.as_deref()) }
    pub(super) fn states(&self, all: &[Entry]) -> Vec<(&'static str, Vec<Entry>)> {
        list::by_state(all).into_iter().map(|(key, rows)| (key, self.lately(rows))).filter(|g| !g.1.is_empty()).collect()
    }
    /// How many are in sight before «Ver más»: with a time chosen, what was asked for is seen whole.
    pub(super) fn many(&self, usual: usize) -> usize { if self.parts.sides.marks.since == Since::All { usual } else { MATCHES } }
    /// The single list and the parts by state are cut in the same way in both layouts.
    pub(super) fn cut_rows(&mut self, key: &str, rows: &[Entry], open: bool, listed: bool, light: &Entity<crate::feel::RowLight>, cx: &mut Context<Self>) -> AnyElement {
        let (first, rest) = list::preview(rows, self.many(if listed { MANY } else { FEW }), 2, self.chat.as_deref());
        let wide = self.parts.sides.wide.contains(key);
        let seen = self.unfolding(&format!("in {key}"), open);
        let mut alerts = Vec::new();
        let mut ordinary = Vec::new();
        for group in first.chunk_by(|_, next| next.under) {
            let alert = group.iter().any(|e| list::needs_attention(&e.status));
            if !seen && !alert { continue; }
            let into = if alert { &mut alerts } else { &mut ordinary };
            into.extend(group.iter().map(|e| self.chat_row(e, listed, light, cx)));
        }
        let more = !rest.is_empty();
        let last = more.then(|| self.more_line(key, rest.len(), light, cx));
        let rest: Vec<AnyElement> = if more && self.unfolding(key, wide && open) { rest.into_iter().map(|e| self.chat_row(e, listed, light, cx)).collect() } else { vec![] };
        let key = key.to_owned();
        div().flex().flex_col().children(alerts).child(drawer(SharedString::from(format!("drawer-{key}")), open, move |_, _| {
            div().flex().flex_col().children(ordinary)
                .when(more, |d| d.child(drawer(SharedString::from(format!("wide-{key}")), wide, move |_, _| crate::frost::well(SharedString::from(format!("well-{key}")), px(258.0), rest).into_any_element())))
                .children(last).into_any_element()
        })).into_any_element()
    }
    /// A new conversation in that folder, or in none.
    pub(crate) fn begin_in(&mut self, project: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.show(None, window, cx);
        let opened = self.parts.sides.marks.folded.remove(project.as_deref().unwrap_or(CHATS));
        self.new.project = project;
        if opened { self.parts.sides.keep(); }
        cx.notify();
    }
}

/// A folder of his becomes a workspace: it stays in the bar and what comes next is in it.
pub(super) fn choose(chat: Option<String>, cx: &mut Context<Room>) {
    let paths = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(t!("Usar como proyecto").into()) });
    cx.spawn(async move |this, cx| {
        if let Ok(Ok(Some(paths))) = paths.await {
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |room, cx| {
                let path = path.to_string_lossy().into_owned();
                match &chat { Some(id) => { let done = room.desk.enter_space(id, &path, room.new.apart); room.say(done, cx); } None => { room.desk.keep_space(&path); projects::enter(room, Some(path)); } }
                cx.notify();
            });
        }
    }).detach();
}
/// What he had in a chat, in a project of its own.
pub(super) fn grow(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    let Some(parent) = projects::for_new(room) else { return };
    let title = room.desk.read(|s| s.chat(id).map(|c| c.title.clone())).unwrap_or_default();
    let done = room.desk.grow(id, &parent, &bruh_core::spaces::name_for(&title)).map(|_| ());
    room.say(done, cx);
    cx.notify();
}
