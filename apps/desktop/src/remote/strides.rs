//! The work of an answer as the phone tells it: what was said and, between, each stretch of what was done, with the same names,
//! counts and lines the window gives them (`speech::rows`, `speech::said`). The phone only draws and moves them.
use super::*;
use crate::speech::{Passage, rows::{self, Tone, What}, said};

/// The rows that travel with an answer, the last ones: a turn of hours may have hundreds, and all of them are in its activity.
const MOST: usize = 60;
const NAME: usize = 160;
/// The sites of one search: the ones that are seen.
const SITES: usize = 10;

fn cut(text: String) -> String { review::veiled(&text).chars().take(NAME).collect() }
fn icon(what: What) -> &'static str {
    match what {
        What::Think => "think", What::Note => "note", What::Search => "search", What::Read => "read", What::Edit => "edit", What::Run => "run",
        What::Look => "look", What::Web => "web", What::Pages => "pages", What::Skill => "skill", What::Other(name) => name,
    }
}
fn stride(row: &rows::Row, seen: &[(String, String)]) -> words::Stride {
    let s = row.steps[0];
    // What was asked of a file that holds keys stays here, as in the activity.
    let name = if hidden(s) { bruh_core::clients::said_title(&s.title) } else { row.name() };
    let sites: Vec<String> = if matches!(row.what, What::Web | What::Pages) { row.sites().iter().map(|u| bruh_core::webs::host(u).to_owned()).collect() } else { vec![] };
    let meta = row.meta(sites.len()).into_iter().map(|(text, tone)| words::Remark { text, tone: match tone { Tone::Plain => "", Tone::Good => "good", Tone::Bad => "bad" }.into() }).collect();
    words::Stride {
        id: row.id().into(), kind: icon(row.what).into(), name: cut(name), meta, typed: row.typed(), running: row.running(), failed: row.failed(),
        sites: sites.into_iter().take(SITES).collect(), sights: seen.iter().filter(|(step, _)| row.steps.iter().any(|s| s.id == *step)).map(|(_, id)| id.clone()).collect(),
    }
}
/// What the line over the work says while it goes on; nothing when the state of the conversation says it better.
fn now(steps: &[Step], rows: &[rows::Row]) -> String {
    let thought = steps.iter().rev().find(|s| s.running).filter(|s| s.kind == bruh_core::model::Kind::Thinking).and_then(|s| said::sentence(&s.detail));
    thought.or_else(|| rows.iter().rev().find(|r| r.running()).and_then(|r| r.doing())).or_else(|| steps.iter().rev().find(|s| s.running).and_then(said::progress)).map(cut).unwrap_or_default()
}
/// What was said and done, in order, and the words that close it when they are not simply the text of the message. `live` is for a
/// turn at work, and whether its whole process is shown on the computer. `sights` are the pictures that travel with it.
pub(super) fn stretches(steps: &[Step], sights: &[words::Sight], (parts, rest): (Vec<Passage>, String), live: Option<bool>) -> (Vec<words::Stretch>, Option<String>) {
    let seen: Vec<(String, String)> = sights.iter().filter_map(|s| Some((steps.get(s.step as usize)?.id.clone(), s.id.clone()))).collect();
    let spoken = parts.iter().any(|p| matches!(p, Passage::Words(..)));
    let (last, mut room) = (parts.len(), MOST);
    let mut out: Vec<words::Stretch> = parts.iter().enumerate().rev().map(|(at, part)| match part {
        Passage::Words(id, said) => words::Stretch { id: format!("t{id}"), words: bruh_core::ui::mapped(said).into_owned(), ..words::Stretch::default() },
        Passage::Compacted(s) => words::Stretch { id: part.id(), words: s.detail.clone(), ..words::Stretch::default() },
        Passage::Work(steps) => {
            let rows = rows::rows(steps);
            let count = rows.iter().filter(|r| r.what != What::Think).count() as u32;
            // While it writes, its line is another one.
            let open = live.filter(|_| at + 1 == last && rest.is_empty());
            let kept = rows.len().min(room);
            room -= kept;
            let (more, less) = said::lines(steps).unwrap_or_default();
            words::Stretch {
                id: part.id(), told: if open.is_some() { now(steps, &rows) } else { cut(said::told(steps)) }, count, live: open.is_some(), whole: open == Some(true),
                since: if open.is_some() { steps[0].began as u64 } else { 0 }, took: if open.is_some() { 0 } else { said::lasted(steps).unwrap_or_default() as u32 },
                errors: said::errors(steps).unwrap_or_default(), added: more as u32, removed: less as u32,
                more: (rows.len() - kept) as u32, strides: rows[rows.len() - kept..].iter().map(|r| stride(r, &seen)).collect(), ..words::Stretch::default()
            }
        }
    }).collect();
    out.reverse();
    (out, spoken.then(|| bruh_core::ui::mapped(&rest).into_owned()))
}
/// The address of a site that a conversation looked at: the icon of no other one is asked for.
pub(super) fn looked<'a>(steps: impl Iterator<Item = &'a Step>, site: &str) -> Option<String> {
    let host = bruh_core::webs::host;
    steps.flat_map(|s| s.webs.iter().map(|w| w.face()).chain(Some(s.detail.clone()).filter(|d| s.webs.is_empty() && d.starts_with("http")))).find(|u| !site.is_empty() && host(u) == site)
}
