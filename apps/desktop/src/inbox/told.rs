//! What the files of a conversation say, for Bruh to answer about them: voice notes turned into words by this same computer, the
//! words of the documents and the pictures as they are. Only when the user asks, and only of what is read then.
use bruh_core::inbox::{Form, Item, Told, read_of};
use crate::room::Room;
use gpui::*;
use std::{path::Path, time::Duration};

/// The most of each kind, the last ones first.
const VOICES: usize = 8;
const PAPERS: usize = 4;
const PICTURES: usize = 8;
/// A picture larger than this is not taken by who answers.
const HEAVY: u64 = 5_000_000;
/// How long it waits for what WhatsApp had not brought yet.
const WAIT: Duration = Duration::from_secs(20);

/// The messages whose file is worth having, by conversation: (item, thread, message).
fn wanted(items: &[Item]) -> Vec<(String, String, String)> {
    let mut all: Vec<_> = read_of(items).filter(|(i, m)| i.direct && m.media.as_ref().is_some_and(|x| x.path.is_empty() && matches!(x.form, Form::Photo | Form::Audio | Form::Document))).map(|(i, m)| (i.id.clone(), i.thread.clone(), m.id.clone())).collect();
    all.drain(..all.len().saturating_sub(VOICES));
    all
}
/// Asks WhatsApp for what is missing and gives back the conversations with it, or as they are when it takes too long.
pub async fn gather(this: &WeakEntity<Room>, items: Vec<Item>, cx: &mut AsyncApp) -> Vec<Item> {
    let missing = wanted(&items);
    if missing.is_empty() { return items; }
    let _ = this.update(cx, |room, cx| for (_, chat, id) in &missing { super::wa::fetch(room, chat, id, cx); });
    let mut now = items;
    for _ in 0..WAIT.as_millis() / 250 {
        cx.background_executor().timer(Duration::from_millis(250)).await;
        let Ok((fresh, lost)) = this.update(cx, |room, _| {
            let all = super::all(room);
            (now.iter().map(|i| all.iter().find(|a| a.id == i.id).unwrap_or(i).clone()).collect::<Vec<_>>(), missing.iter().filter(|m| room.parts.inbox.wa.gone(&m.2)).map(|m| m.2.clone()).collect::<Vec<_>>())
        }) else { break };
        now = fresh;
        if wanted(&now).iter().all(|w| lost.contains(&w.2)) { break; }
    }
    now
}
/// Reads them. It takes a while, so it goes away from the window.
pub fn read(items: &[Item]) -> Told {
    let mut told = Told::default();
    let (mut voices, mut papers) = (0, 0);
    let mut all: Vec<_> = read_of(items).map(|(_, m)| m).filter(|m| m.media.is_some()).collect();
    all.reverse();
    for m in all {
        let Some(media) = &m.media else { continue };
        let path = Path::new(&media.path);
        match media.form {
            Form::Audio if voices < VOICES && !media.path.is_empty() => {
                voices += 1;
                told.words.insert(m.id.clone(), bruh_voice::transcribe(path).unwrap_or_else(|why| format!("(sin transcribir: {why})")));
            }
            Form::Document if papers < PAPERS && !media.path.is_empty() => {
                papers += 1;
                let said = match bruh_papers::tools::run("doc_read", path, &serde_json::json!({})) { Ok(bruh_papers::tools::Said::Text(t)) => t, Ok(_) => continue, Err(why) => format!("(sin leer: {why})") };
                told.words.insert(m.id.clone(), said);
            }
            // Of a video, the picture its app keeps of it.
            Form::Photo | Form::Video | Form::Gif | Form::Sticker if told.pictures.len() < PICTURES => {
                let whole = matches!(media.form, Form::Photo) && !media.path.is_empty() && path.metadata().is_ok_and(|d| d.len() < HEAVY);
                let shown = if whole { &media.path } else { &media.thumb };
                if !shown.is_empty() && let Some(shown) = plain(shown) { told.pictures.push((m.id.clone(), shown)); }
            }
            _ => {}
        }
    }
    told
}
/// With the name of its kind: the small pictures of WhatsApp end in `.thumb` and are JPEG inside, and who answers goes by the name.
fn plain(path: &str) -> Option<String> {
    let known = |p: &str| ["jpg", "jpeg", "png", "gif", "webp"].iter().any(|e| p.to_lowercase().ends_with(&format!(".{e}")));
    if known(path) { return Some(path.into()); }
    let mut head = [0u8; 12];
    std::io::Read::read_exact(&mut std::fs::File::open(path).ok()?, &mut head).ok()?;
    let end = match head { [0xff, 0xd8, ..] => "jpg", [0x89, b'P', b'N', b'G', ..] => "png", [b'R', b'I', b'F', b'F', .., b'W', b'E', b'B', b'P'] => "webp", _ => return None };
    let folder = std::env::temp_dir().join("bruh-bandeja");
    std::fs::create_dir_all(&folder).ok()?;
    let to = folder.join(format!("{:016x}.{end}", { use std::hash::{Hash, Hasher}; let mut h = std::hash::DefaultHasher::new(); path.hash(&mut h); h.finish() }));
    std::fs::copy(path, &to).ok()?;
    Some(to.to_string_lossy().into_owned())
}
/// The copies that were made to be seen go once they have been.
pub fn sweep(told: &Told) { let folder = std::env::temp_dir().join("bruh-bandeja"); for (_, p) in &told.pictures { if Path::new(p).starts_with(&folder) { let _ = std::fs::remove_file(p); } } }
