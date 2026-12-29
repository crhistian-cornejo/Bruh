//! The first look of a file (`FilePreview`) and the small ones of what a turn is making (`WorkPreview`). Images are
//! themselves; on the Mac the rest shows its first page. It is all found away from the window, once.
use crate::speech::tip::Named as _;
use super::{Slide, Slides, document, files::{self, Media}, placed_whole};
use crate::{feel::tap, look::*};
use gpui::{prelude::*, *};
use std::{collections::HashMap, path::{Path, PathBuf}, time::Duration};

/// Maximum in-memory thumbnail metadata entries kept in `Shots`.
const MAX_SHOTS: usize = 2048;
/// Coalescing window to batch multiple thumbnail completions into a single targeted UI notification.
const NOTIFY_COALESCE: Duration = Duration::from_millis(32);

#[derive(Clone)]
enum Shot { Waiting(u64), Ready(PathBuf, f32, f32), None }
#[derive(Default)]
struct Shots {
    entries: HashMap<PathBuf, Shot>,
    pending_notify: bool,
    next: u64,
}
impl Global for Shots {}

/// Seen again, a file is looked at again: a turn may have written it anew.
pub(super) fn forget(path: &Path, cx: &mut App) {
    let previous = cx.default_global::<Shots>().entries.remove(path);
    if let Some(Shot::Ready(file, ..)) = previous && file != path { crate::shown::forget(&file, cx); }
    crate::shown::forget(path, cx);
    ImageSource::from(path.to_owned()).remove_asset(cx);
}

impl Shots {
    fn begin(&mut self, path: &Path) -> u64 {
        if self.entries.len() >= MAX_SHOTS { self.entries.retain(|_, s| matches!(s, Shot::Waiting(_))); }
        self.next += 1;
        self.entries.insert(path.into(), Shot::Waiting(self.next));
        self.next
    }

    fn finish(&mut self, path: &Path, ticket: u64, found: Shot) -> bool {
        let Some(entry) = self.entries.get_mut(path) else { return false };
        if !matches!(entry, Shot::Waiting(current) if *current == ticket) { return false; }
        let ready = matches!(found, Shot::Ready(..));
        *entry = found;
        ready
    }
}

fn shot(path: &Path, cx: &mut App) -> Shot {
    let shots = cx.default_global::<Shots>();
    if let Some(found) = shots.entries.get(path) { return found.clone(); }
    let ticket = shots.begin(path);
    let cache = cx.try_global::<Cache>().map(|c| c.0.clone());
    let at = path.to_path_buf();
    let read = cx.background_spawn(async move {
        let end = at.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        // What the window cannot decode is left to the system.
        let own = files::kind(&at) == Media::Image && !matches!(end.as_str(), "heic" | "heif");
        let file = if files::runs(&at) || !at.is_file() { None } else if own { Some(at.clone()) } else { cache.and_then(|c| crate::outputs::thumbnail(&at, &c)) };
        match file {
            Some(file) => { let (w, h) = image::image_dimensions(&file).map_or((1.0, 1.0), |(w, h)| (w.max(1) as f32, h.max(1) as f32)); Shot::Ready(file, w, h) }
            None => Shot::None,
        }
    });
    let key = path.to_path_buf();
    cx.spawn(async move |cx| {
        let found = read.await;
        let schedule = cx.update(|cx| {
            let shots = cx.default_global::<Shots>();
            if shots.finish(&key, ticket, found) && !shots.pending_notify {
                shots.pending_notify = true;
                true
            } else {
                false
            }
        });
        if schedule {
            cx.background_executor().timer(NOTIFY_COALESCE).await;
            cx.update(|cx| {
                cx.default_global::<Shots>().pending_notify = false;
                super::notify_thumbs(cx);
            });
        }
    }).detach();
    Shot::Waiting(ticket)
}
/// Where the drawn pages are kept.
struct Cache(PathBuf);
impl Global for Cache {}
pub(super) fn keep_in(folder: PathBuf, cx: &mut App) {
    let cleanup = folder.clone();
    cx.set_global(Cache(folder));
    cx.background_spawn(async move { crate::outputs::maybe_prune_cache(&cleanup); }).detach();
}

/// `FilePreview`: the file fitted in `size`, or the sheet of its format.
pub fn preview(path: &Path, size: f32, cx: &mut App) -> AnyElement {
    let face = div().flex_none().size(px(size)).flex().items_center().justify_center();
    match shot(path, cx) {
        Shot::Ready(file, w, h) => {
            let fit = size / w.max(h);
            face.child(div().w(px(w * fit)).h(px(h * fit)).rounded(px(4.0)).shadow(vec![shadow(0.15, 2.0, 1.0)]).child(img(crate::shown::at(file, w * fit, h * fit)).size_full().object_fit(ObjectFit::Contain).rounded(px(4.0)))).into_any_element()
        }
        _ => face.child(files::sheet(path, size.min(34.0), cx)).into_any_element(),
    }
}
/// The shape of an image already looked at, for it to grow from its place.
fn ratio(path: &Path, cx: &mut App) -> f32 { match shot(path, cx) { Shot::Ready(_, w, h) => w / h, _ => 1.0 } }

/// What a video looks like before it plays, and its shape.
pub(super) fn still(path: &Path, cx: &mut App) -> Option<(PathBuf, f32)> { match shot(path, cx) { Shot::Ready(file, w, h) => Some((file, w / h)), _ => None } }

/// «Vista previa» while the turn works: the last three files it has handed over, and the name of the newest.
pub fn work(handed: &[String], cx: &mut App) -> Option<AnyElement> {
    let latest = PathBuf::from(handed.last()?);
    let l = Look::of(cx);
    let mut row = div().w_full().flex().items_center().gap(px(7.0));
    let shown: Vec<PathBuf> = handed.iter().skip(handed.len().saturating_sub(3)).map(PathBuf::from).collect();
    let spot = |path: &Path| SharedString::from(format!("work·{}", path.display()));
    // The pictures and videos among them are looked at together.
    let seen: std::rc::Rc<Vec<PathBuf>> = std::rc::Rc::new(shown.iter().filter(|p| matches!(files::kind(p), Media::Image | Media::Video)).cloned().collect());
    for (n, path) in shown.iter().cloned().enumerate() {
        let name: SharedString = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default().into();
        let cell = div().id(("work", n)).relative().flex_none();
        let (drawn, at, tip) = (path.clone(), path.clone(), name.clone());
        let (here, away, seen) = (spot(&path), super::out(&spot(&path), cx), seen.clone());
        let face = tap(SharedString::from(format!("work{n}-{}", path.display())), move |p, _, cx| div().relative().when(!away, |d| d.child(preview(&drawn, 48.0 * p.scale, cx)))).size(px(48.0)).flex().items_center().justify_center()
            .says(tip.clone(), "").aria_label(tf!("Abrir {name}", name = name))
            .on_click(move |_, window, cx| {
                // Images and videos grow where they are; beside the chat goes what cannot be seen in it.
                if matches!(files::kind(&at), Media::Image | Media::Video) {
                    let all = seen.iter().map(|p| Slide { path: p.clone(), ratio: ratio(p, cx), spot: spot(p) }).collect();
                    let found = seen.iter().position(|p| *p == at).unwrap_or(0);
                    return super::enlarge(Slides { all, at: found, by: t!("Vista previa").into(), follow: None }, window, cx);
                }
                if crate::outputs::beside(&at, window, cx) { return; }
                if document::readable(&at) { super::read(at.clone(), window, cx) } else { files::open(&at, cx) }
            });
        row = row.child(files::menu(cell.child(face).child(placed_whole(here, 4.0)), path));
    }
    let title = if handed.len() == 1 { t!("Vista previa").to_owned() } else { tf!("{} archivos", handed.len()) };
    let newest = latest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Some(row.child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0)).text_size(px(10.0)).line_height(px(13.0))
        .child(div().font_weight(FontWeight::MEDIUM).child(title))
        .child(div().truncate().text_color(l.soft).child(files::middle(&newest, 44))))
        .into_any_element())
}

#[cfg(test)]
mod tests {
    use super::{MAX_SHOTS, Shot, Shots};
    use std::path::PathBuf;

    #[test]
    fn stale_tickets_never_overwrite_newer_loads() {
        let mut shots = Shots::default();
        let path = PathBuf::from("/tmp/page.pdf");
        let first = shots.begin(&path);
        let second = shots.begin(&path);
        assert!(!shots.finish(&path, first, Shot::Ready(path.clone(), 10.0, 10.0)));
        assert!(shots.finish(&path, second, Shot::Ready(path.clone(), 20.0, 10.0)));
        assert!(matches!(shots.entries.get(&path), Some(Shot::Ready(_, 20.0, 10.0))));
    }

    #[test]
    fn cache_evicts_completed_entries_at_limit_while_keeping_in_flight() {
        let mut shots = Shots::default();
        let active = PathBuf::from("/tmp/active.png");
        let _active_ticket = shots.begin(&active);
        for i in 0..MAX_SHOTS {
            let p = PathBuf::from(format!("/tmp/done-{i}.png"));
            let t = shots.begin(&p);
            shots.finish(&p, t, Shot::None);
        }
        let next = PathBuf::from("/tmp/next.png");
        let _ = shots.begin(&next);
        assert!(shots.entries.contains_key(&active));
        assert!(shots.entries.contains_key(&next));
        assert!(shots.entries.len() < MAX_SHOTS);
    }
}
