//! What is known of the pull requests that a text only names: their title and how they go, for their pills. What the page has read
//! is used as it is; the rest is asked to GitHub a few at a time, and never while nobody looks at it.
use super::{At, EVERY, kit};
use crate::look::Look;
use bruh_core::pulls::{self as core, Glance, Repo};
use gpui::*;
use std::{collections::HashMap, path::Path, time::Instant};

/// How many are asked at once.
const MOST: usize = 3;

#[derive(Default)]
struct Known {
    seen: HashMap<At, (Option<Glance>, Option<Instant>)>,
    /// The repository each folder goes up to. Its git is asked once.
    homes: HashMap<String, Option<Repo>>,
    /// The one of the conversation in sight, for what its answers only call «PR #2».
    front: Option<Repo>,
    asking: usize,
    /// Made up for a picture: nothing is asked.
    quiet: bool,
}
impl Global for Known {}

pub(super) fn tell<'a>(repo: &Repo, all: impl IntoIterator<Item = &'a core::Pull>, cx: &mut App) {
    let known = cx.default_global::<Known>();
    for p in all { known.seen.insert((repo.clone(), p.number), (Some(Glance::from(p)), Some(Instant::now()))); }
}
#[cfg(feature = "puppet")]
pub(super) fn hush(cx: &mut App) { cx.default_global::<Known>().quiet = true; }

/// What there is of one. If it is not known, or is old, it is asked and the window is drawn again when it comes.
pub(crate) fn look(at: &At, cx: &mut App) -> Option<Glance> {
    let known = cx.default_global::<Known>();
    let kept = known.seen.get(at);
    let found = kept.and_then(|k| k.0.clone());
    // One that did not come is not insisted on either.
    if known.quiet || known.asking >= MOST || kept.is_some_and(|k| k.1.is_none_or(|when| when.elapsed() < EVERY)) { return found; }
    known.asking += 1;
    known.seen.insert(at.clone(), (found.clone(), None));
    let (repo, number) = at.clone();
    let work = cx.background_executor().spawn(async move { core::glance(&std::env::temp_dir(), &repo, number) });
    let at = at.clone();
    cx.spawn(async move |cx| {
        let got = work.await;
        cx.update(|cx| {
            let known = cx.default_global::<Known>();
            known.asking -= 1;
            let kept = known.seen.entry(at).or_default();
            (kept.0, kept.1) = (got.ok().or(kept.0.take()), Some(Instant::now()));
            cx.refresh_windows();
        });
    }).detach();
    found
}
/// The drawing and the colour of one, the same as in its page.
pub(crate) fn sign(found: Option<&Glance>, l: &Look) -> (&'static str, Hsla) { found.map_or(("git-pull-request", l.soft), |g| kit::sign_of(g.state, g.draft, l)) }

pub(super) fn front(repo: Option<Repo>, cx: &mut App) {
    let known = cx.default_global::<Known>();
    if known.front != repo { known.front = repo; cx.defer(|cx| cx.refresh_windows()); }
}
pub(crate) fn here(cx: &App) -> Option<Repo> { cx.try_global::<Known>().and_then(|k| k.front.clone()) }

/// The repository of a folder, once its git has said it.
pub(super) fn home(folder: &str, cx: &mut App) -> Option<Repo> {
    let known = cx.default_global::<Known>();
    if let Some(found) = known.homes.get(folder) { return found.clone(); }
    known.homes.insert(folder.to_owned(), None);
    let folder = folder.to_owned();
    let work = cx.background_executor().spawn({ let folder = folder.clone(); async move { core::remote_of(Path::new(&folder)).filter(|r| r.host == "github.com") } });
    cx.spawn(async move |cx| {
        let Some(found) = work.await else { return };
        cx.update(|cx| { cx.default_global::<Known>().homes.insert(folder, Some(found)); cx.refresh_windows(); });
    }).detach();
    None
}
