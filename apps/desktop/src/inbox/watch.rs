//! The databases of the chats are read only when they were written. On the Mac the system says so at once; in case it does not, they
//! are also looked at every few seconds while the inbox is in sight, and now and then for the count beside it.
use super::*;
use std::time::SystemTime;

/// When the database and its log were written, and how long the log is.
pub type Stamp = (Option<SystemTime>, Option<SystemTime>, u64);
const EVERY: Duration = Duration::from_secs(3);

fn stamp(path: &std::path::Path) -> Stamp {
    let log = std::fs::metadata(PathBuf::from(format!("{}-wal", path.display()))).ok();
    (std::fs::metadata(path).and_then(|m| m.modified()).ok(), log.as_ref().and_then(|m| m.modified().ok()), log.map_or(0, |m| m.len()))
}

/// Reads again if one of them was written since the last time, or could not be read then.
pub fn check(room: &mut Room, cx: &mut Context<Room>) {
    let s = &mut room.parts.inbox;
    if s.fake { return; }
    let mut changed = vec![];
    for source in [Source::IMessage, Source::WhatsApp] {
        if !s.marks.shows(source) { continue; }
        let Some(path) = database(source) else { continue };
        let now = stamp(&path);
        // Written while it is being read, it is read once more after; `read_one` keeps that.
        if s.stamps.insert(source, now) != Some(now) || !matches!(s.reading.get(&source), Some(Reading::Read | Reading::Loading)) { changed.push(source); }
    }
    for source in changed { read_one(room, source, cx); }
}

pub fn start(cx: &mut Context<Room>) {
    cx.spawn(async move |this, cx| loop {
        cx.background_executor().timer(EVERY).await;
        if this.update(cx, |room, cx| if room.parts.stage.page == Page::Inbox { check(room, cx) }).is_err() { return; }
    }).detach();
}

/// After one word that it was written, the others of the same moment are taken together.
#[cfg(target_os = "macos")]
const TOGETHER: Duration = Duration::from_millis(150);

/// Who is told by the system when each database is written.
#[derive(Default)]
pub struct Eyes {
    #[cfg(target_os = "macos")]
    all: HashMap<Source, bruh_system::stir::Eye>,
}
impl Eyes {
    pub fn shut(&mut self, source: Source) {
        #[cfg(target_os = "macos")]
        self.all.remove(&source);
        #[cfg(not(target_os = "macos"))]
        let _ = source;
    }
}
/// From now on what is written there is read at once. Bruh's own line to WhatsApp already says when something comes.
#[cfg(target_os = "macos")]
pub fn follow(room: &mut Room, source: Source, path: &std::path::Path, cx: &mut Context<Room>) {
    if source == Source::WhatsApp && local::lined() { return room.parts.inbox.eyes.shut(source); }
    if room.parts.inbox.eyes.all.get(&source).is_some_and(|e| e.path() == path) { return; }
    let (tell, mut told) = mpsc::unbounded();
    let Some(eye) = bruh_system::stir::Eye::on(path, move || { let _ = tell.unbounded_send(()); }) else { return };
    room.parts.inbox.eyes.all.insert(source, eye);
    cx.spawn(async move |this, cx| while told.next().await.is_some() {
        if this.update(cx, check).is_err() { return; }
        cx.background_executor().timer(TOGETHER).await;
        // One word of those that came meanwhile is enough for all of them.
        let mut more = false;
        while let Ok(()) = told.try_recv() { more = true; }
        if more && this.update(cx, check).is_err() { return; }
    }).detach();
}
#[cfg(not(target_os = "macos"))]
pub fn follow(_: &mut Room, _: Source, _: &std::path::Path, _: &mut Context<Room>) {}
