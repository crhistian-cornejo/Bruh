//! Archived conversations: optimized and gzip-compressed on disk so inactive threads stay out of memory and take a fraction of
//! the space, while a small index lets the UI browse and search them instantly and unarchive any of them back to full use.
use crate::{Done, model::*, store};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, fs, io::{Read, Write}, path::{Path, PathBuf}};

/// Current bundle format version.
pub const VERSION: u32 = 1;
/// Maximum characters kept from verbose tool outputs when optimizing a thread for archival.
const MAX_STEP_OUTPUT: usize = 240;
/// Maximum characters kept from step input details when optimizing a thread for archival.
const MAX_STEP_DETAIL: usize = 400;
/// Maximum characters kept in the index snippet.
const PREVIEW_CHARS: usize = 160;

/// Metadata kept in `archivadas/indice.json` for fast listing, search and space-savings reporting without decompressing threads.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Archived {
    pub id: String,
    pub title: String,
    pub project: Option<String>,
    pub client: Option<Client>,
    pub created: f64,
    pub updated: f64,
    pub archived_at: f64,
    pub messages: usize,
    pub preview: String,
    pub raw_bytes: u64,
    pub compressed_bytes: u64,
    pub optimized: bool,
    /// Snapshot tree IDs referenced by the archived conversation and its asides, kept in the index so `snapshot::tidy`
    /// never prunes them during `git prune`.
    pub snapshots: Vec<String>,
    /// The session of the terminal it was brought from (`Chat::brought`).
    pub brought: String,
}
impl Archived {
    pub fn saved_bytes(&self) -> u64 { self.raw_bytes.saturating_sub(self.compressed_bytes) }
    pub fn saved_percent(&self) -> u8 {
        if self.raw_bytes == 0 || self.compressed_bytes >= self.raw_bytes { return 0; }
        (((self.raw_bytes - self.compressed_bytes) as f64 / self.raw_bytes as f64) * 100.0).round().clamp(0.0, 99.0) as u8
    }
}

/// Totals across all archived conversations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub count: usize,
    pub raw_bytes: u64,
    pub compressed_bytes: u64,
}
impl Summary {
    pub fn of(all: &[Archived]) -> Summary {
        Summary {
            count: all.len(),
            raw_bytes: all.iter().map(|a| a.raw_bytes).sum(),
            compressed_bytes: all.iter().map(|a| a.compressed_bytes).sum(),
        }
    }
    pub fn saved_bytes(self) -> u64 { self.raw_bytes.saturating_sub(self.compressed_bytes) }
    pub fn saved_percent(self) -> u8 {
        if self.raw_bytes == 0 || self.compressed_bytes >= self.raw_bytes { return 0; }
        (((self.raw_bytes - self.compressed_bytes) as f64 / self.raw_bytes as f64) * 100.0).round().clamp(0.0, 99.0) as u8
    }
}

/// What goes inside `archivadas/<id>.json.gz`: the conversation and any aside threads that belong to it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bundle {
    pub version: u32,
    pub chat: Chat,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub asides: Vec<Chat>,
}

pub fn dir(home: &Path) -> PathBuf { home.join("archivadas") }
pub fn index_path(home: &Path) -> PathBuf { dir(home).join("indice.json") }
pub fn entry_path(home: &Path, id: &str) -> PathBuf { dir(home).join(format!("{id}.json.gz")) }

fn clip(text: &mut String, limit: usize) {
    if text.chars().count() <= limit { return; }
    let mut kept: String = text.chars().take(limit.saturating_sub(1)).collect();
    while kept.ends_with(char::is_whitespace) { kept.pop(); }
    kept.push('…');
    *text = kept;
}

fn optimize_steps(steps: &mut [Step]) {
    for step in steps {
        step.running = false;
        clip(&mut step.output, MAX_STEP_OUTPUT);
        clip(&mut step.detail, MAX_STEP_DETAIL);
    }
}

/// Trims heavy transient payloads (raw command logs, stale cached git/PR JSON) while keeping every message, citation, file
/// reference, session, reaction, reply and diff stat intact so the thread restores cleanly.
pub fn optimize(chat: &mut Chat) {
    chat.news = false;
    chat.wake = None;
    chat.awaits.clear();
    chat.ship = Ship::default();
    for item in &mut chat.items {
        optimize_steps(&mut item.steps);
        for helper in &mut item.helpers {
            optimize_steps(&mut helper.steps);
        }
    }
}

/// Short plain-text preview from the last non-empty message, without markdown noise.
pub fn preview(chat: &Chat) -> String {
    let raw = chat.items.iter().rev().find(|i| !i.text.trim().is_empty()).map(|i| i.text.as_str()).unwrap_or("");
    let line = raw.lines().map(|l| l.trim_start_matches(['#', '>', '-', '*', ' '])).find(|l| !l.trim().is_empty() && !l.starts_with("```")).unwrap_or(raw.trim());
    let mut clean: String = line.replace(['*', '`'], "").split_whitespace().collect::<Vec<_>>().join(" ");
    clip(&mut clean, PREVIEW_CHARS);
    clean
}

/// Collects every git snapshot tree ID referenced by a conversation and its aside threads, and the pictures its agents saw
/// (`pictures::mark`): both are named with forty figures and kept while something names them.
pub fn snapshots_of(chat: &Chat, asides: &[Chat]) -> Vec<String> {
    let mut out = BTreeSet::new();
    for c in std::iter::once(chat).chain(asides.iter()) {
        for item in &c.items {
            out.extend(item.steps.iter().flat_map(|s| &s.pictures).filter_map(|p| crate::pictures::mark(&p.path)));
            if let Some(changes) = &item.changes {
                for id in [&changes.before, &changes.after] {
                    if !id.is_empty() {
                        out.insert(id.clone());
                    }
                }
            }
        }
    }
    out.into_iter().collect()
}

/// Metadata summary built from a chat and its measured sizes.
pub fn meta(chat: &Chat, raw_bytes: u64, compressed_bytes: u64, archived_at: f64, optimized: bool) -> Archived {
    let client = chat.items.iter().rev().find_map(|i| i.client).or(Some(chat.engine.client));
    Archived {
        brought: chat.brought.clone(),
        id: chat.id.clone(),
        title: if chat.title.is_empty() { t!("Conversación").into() } else { chat.title.clone() },
        project: chat.project.clone(),
        client,
        created: chat.created,
        updated: chat.updated,
        archived_at,
        messages: chat.items.len(),
        preview: preview(chat),
        raw_bytes,
        compressed_bytes,
        optimized,
        snapshots: snapshots_of(chat, &[]),
    }
}

/// Optimizes, compresses and writes `archivadas/<id>.json.gz` atomically.
pub fn pack(home: &Path, mut chat: Chat, mut asides: Vec<Chat>) -> Done<Archived> {
    let mut raw_bytes = fs::metadata(home.join("chats").join(format!("{}.json", chat.id))).map(|m| m.len()).unwrap_or(0);
    for a in &asides {
        raw_bytes += fs::metadata(home.join("chats").join(format!("{}.json", a.id))).map(|m| m.len()).unwrap_or(0);
    }
    if raw_bytes == 0 {
        let before = Bundle { version: VERSION, chat: chat.clone(), asides: asides.clone() };
        raw_bytes = serde_json::to_vec(&before).map(|b| b.len() as u64).unwrap_or(0);
    }
    optimize(&mut chat);
    for a in &mut asides { optimize(a); }
    let archived_at = now();
    let bundle = Bundle { version: VERSION, chat, asides };
    let json = serde_json::to_vec(&bundle).map_err(|_| t!("No pude comprimir la conversación.").to_owned())?;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(&json).map_err(|_| t!("No pude comprimir la conversación.").to_owned())?;
    let gz = encoder.finish().map_err(|_| t!("No pude comprimir la conversación.").to_owned())?;
    let path = entry_path(home, &bundle.chat.id);
    store::write(&path, &gz)?;
    let mut archived = meta(&bundle.chat, raw_bytes.max(json.len() as u64), gz.len() as u64, archived_at, true);
    archived.snapshots = snapshots_of(&bundle.chat, &bundle.asides);
    Ok(archived)
}

/// Decompresses and reads `archivadas/<id>.json.gz` back into a validated `Bundle`.
pub fn unpack(home: &Path, id: &str) -> Done<Bundle> {
    let path = entry_path(home, id);
    let gz = fs::read(&path).map_err(|_| t!("Esa conversación no está archivada.").to_owned())?;
    let mut decoder = GzDecoder::new(&gz[..]);
    let mut bytes = Vec::new();
    decoder.read_to_end(&mut bytes).map_err(|_| t!("No pude abrir la conversación archivada.").to_owned())?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| t!("No pude abrir la conversación archivada.").to_owned())?;
    let Some(obj) = value.as_object() else {
        return Err(t!("No pude abrir la conversación archivada.").into());
    };
    if obj.contains_key("chat") {
        // When the bundle envelope is present, never fall back to `Chat` (which has `#[serde(default)]` and would silently
        // produce an empty chat and risk deleting the original `.json.gz`).
        let bundle: Bundle = serde_json::from_value(value).map_err(|_| t!("No pude abrir la conversación archivada.").to_owned())?;
        if bundle.version == 0 || bundle.version > VERSION || bundle.chat.id.is_empty() || bundle.chat.id != id {
            return Err(t!("No pude abrir la conversación archivada.").into());
        }
        return Ok(bundle);
    }
    let chat: Chat = serde_json::from_value(value).map_err(|_| t!("No pude abrir la conversación archivada.").to_owned())?;
    if chat.id.is_empty() || chat.id != id {
        return Err(t!("No pude abrir la conversación archivada.").into());
    }
    Ok(Bundle { version: VERSION, chat, asides: vec![] })
}

/// Removes the compressed archive file from disk. Missing files are treated as already removed.
pub fn remove(home: &Path, id: &str) -> Done<()> {
    store::remove(&entry_path(home, id))
}

/// Collects snapshot tree IDs protected by archived conversations, using `indice.json` when up to date and falling back
/// to reading legacy or unindexed `.json.gz` files so `snapshot::tidy` never prunes them.
pub(crate) fn snapshot_ids(home: &Path) -> Done<BTreeSet<String>> {
    let folder = dir(home);
    if !folder.is_dir() { return Ok(BTreeSet::new()); }
    let mut out = BTreeSet::new();
    let mut indexed = std::collections::HashMap::<String, bool>::new();
    let index_file = index_path(home);
    if let Ok(bytes) = fs::read(&index_file) {
        if let Ok(Value::Array(entries)) = serde_json::from_slice::<Value>(&bytes) {
            for entry in entries {
                let Some(obj) = entry.as_object() else { continue };
                let Some(id) = obj.get("id").and_then(Value::as_str) else { continue };
                let has_snapshots = obj.contains_key("snapshots");
                if let Some(list) = obj.get("snapshots").and_then(Value::as_array) {
                    for s in list.iter().filter_map(Value::as_str) {
                        if !s.is_empty() { out.insert(s.to_owned()); }
                    }
                }
                indexed.insert(id.to_owned(), has_snapshots);
            }
        }
    }
    for entry in fs::read_dir(&folder).map_err(|e| format!("{}: {e}", folder.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        let Some(id) = name.strip_suffix(".json.gz") else { continue };
        if indexed.get(id) == Some(&true) { continue; }
        match unpack(home, id) {
            Ok(bundle) => out.extend(snapshots_of(&bundle.chat, &bundle.asides)),
            Err(_) => {
                // Best-effort scan of raw decompressed text for legacy/corrupt files, while still failing on permission errors.
                match fs::File::open(&path) {
                    Ok(file) => {
                        let mut decoder = GzDecoder::new(file);
                        let mut raw = String::new();
                        if decoder.read_to_string(&mut raw).is_ok() {
                            let mut run = String::with_capacity(41);
                            for b in raw.bytes() {
                                if b.is_ascii_digit() || (b'a'..=b'f').contains(&b) {
                                    if run.len() <= 40 { run.push(b as char); }
                                } else {
                                    if run.len() == 40 { out.insert(run.clone()); }
                                    run.clear();
                                }
                            }
                            if run.len() == 40 { out.insert(run); }
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(format!("{}: {e}", path.display())),
                }
            }
        }
    }
    Ok(out)
}

/// Loads `archivadas/indice.json` and reconciles it with `archivadas/*.json.gz` so nothing is ever lost or orphaned.
pub fn load_index(home: &Path) -> Vec<Archived> {
    let folder = dir(home);
    if !folder.is_dir() { return vec![]; }
    // Track which entries in an existing `indice.json` lacked the `snapshots` field so we backfill them once.
    let mut needs_snapshots = BTreeSet::new();
    if let Ok(bytes) = fs::read(index_path(home)) {
        if let Ok(Value::Array(entries)) = serde_json::from_slice::<Value>(&bytes) {
            for entry in entries {
                if let Some(obj) = entry.as_object() {
                    if !obj.contains_key("snapshots") {
                        if let Some(id) = obj.get("id").and_then(Value::as_str) {
                            needs_snapshots.insert(id.to_owned());
                        }
                    }
                }
            }
        }
    }
    let mut all: Vec<Archived> = store::load(&index_path(home)).unwrap_or_default();
    // Drop stale entries whose compressed file is gone.
    let before = all.len();
    all.retain(|a| entry_path(home, &a.id).is_file());
    let mut dirty = all.len() != before;
    for entry in &mut all {
        if needs_snapshots.contains(&entry.id) {
            if let Ok(bundle) = unpack(home, &entry.id) {
                entry.snapshots = snapshots_of(&bundle.chat, &bundle.asides);
                dirty = true;
            }
        }
    }
    // Recover any `.json.gz` file missing from the index.
    for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        let Some(id) = name.strip_suffix(".json.gz") else { continue };
        if all.iter().any(|a| a.id == id) { continue; }
        let compressed = entry.metadata().map(|m| m.len()).unwrap_or(0);
        if let Ok(bundle) = unpack(home, id) {
            let raw = serde_json::to_vec(&bundle).map(|b| b.len() as u64).unwrap_or(compressed);
            let when = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(bundle.chat.updated, |d| d.as_secs_f64());
            let mut item = meta(&bundle.chat, raw, compressed, when, true);
            item.snapshots = snapshots_of(&bundle.chat, &bundle.asides);
            all.push(item);
            dirty = true;
        }
    }
    all.sort_by(|a, b| b.archived_at.total_cmp(&a.archived_at));
    if dirty { let _ = save_index(home, &all); }
    all
}

pub fn save_index(home: &Path, all: &[Archived]) -> Done<()> {
    store::keep(&index_path(home), &all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_home(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("bruh-archive-{tag}-{}", id()));
        fs::create_dir_all(p.join("chats")).unwrap();
        p
    }

    fn heavy_chat(title: &str) -> Chat {
        let mut chat = Chat {
            id: id(),
            title: title.into(),
            project: Some("/tmp/demo".into()),
            engine: Engine::new(Client::Claude, "opus", "medium"),
            created: 100.0,
            updated: 200.0,
            news: true,
            wake: Some(999.0),
            ship: Ship { git: serde_json::json!({"branch": "main", "files": vec!["a.rs"; 200]}), pull: serde_json::json!({"body": "x".repeat(5000)}), problem: "old".into(), ..Ship::default() },
            ..Chat::default()
        };
        chat.items.push(Item::mine("Optimiza este servicio y ejecuta las pruebas"));
        let mut reply = Item::note("Listo, el servicio quedó optimizado y todas las pruebas pasan.", false);
        reply.client = Some(Client::Claude);
        reply.model = "opus".into();
        for n in 0..8 {
            reply.steps.push(Step {
                id: format!("s{n}"),
                kind: Kind::Command,
                title: format!("cargo test #{n}"),
                detail: "a".repeat(1200),
                output: format!("running test {n}\n{}", "ok line output payload\n".repeat(400)),
                running: true,
                failed: false,
                tool: "bash".into(),
                ..Step::default()
            });
        }
        chat.items.push(reply);
        chat
    }

    #[test]
    fn pack_optimizes_compresses_and_restores_cleanly() {
        let home = temp_home("roundtrip");
        let chat = heavy_chat("Optimización del backend");
        let aside = Chat { id: id(), title: "Duda".into(), aside: Some(Aside { of: chat.id.clone(), from: 1 }), items: vec![Item::mine("¿Qué hace esto?")], ..Chat::default() };
        store::keep(&home.join("chats").join(format!("{}.json", chat.id)), &chat).unwrap();
        store::keep(&home.join("chats").join(format!("{}.json", aside.id)), &aside).unwrap();

        let archived = pack(&home, chat.clone(), vec![aside.clone()]).unwrap();
        assert!(archived.compressed_bytes < archived.raw_bytes / 10, "expected >90% reduction: raw={} gz={}", archived.raw_bytes, archived.compressed_bytes);
        assert!(archived.saved_percent() >= 90);
        assert_eq!(archived.messages, 2);
        assert!(archived.preview.contains("optimizado"));
        assert!(entry_path(&home, &chat.id).is_file());

        let bundle = unpack(&home, &chat.id).unwrap();
        assert_eq!(bundle.chat.id, chat.id);
        assert_eq!(bundle.chat.title, chat.title);
        assert_eq!(bundle.chat.items.len(), 2);
        assert_eq!(bundle.chat.items[1].text, chat.items[1].text);
        assert!(!bundle.chat.news && bundle.chat.wake.is_none());
        assert!(bundle.chat.ship.git.is_null());
        assert!(bundle.chat.items[1].steps.iter().all(|s| !s.running && s.output.chars().count() <= MAX_STEP_OUTPUT && s.detail.chars().count() <= MAX_STEP_DETAIL));
        assert_eq!(bundle.asides.len(), 1);
        assert_eq!(bundle.asides[0].id, aside.id);

        let _ = fs::remove_dir_all(home);
    }

    #[test]
    fn index_recovers_orphaned_archives_and_prunes_missing() {
        let home = temp_home("index");
        let chat = heavy_chat("Hilo recuperado");
        let archived = pack(&home, chat.clone(), vec![]).unwrap();
        // Without indice.json, load_index reconstructs from .json.gz files.
        let loaded = load_index(&home);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].id, archived.id);
        assert_eq!(loaded[0].title, "Hilo recuperado");
        assert!(index_path(&home).is_file());

        // Removing the .json.gz prunes the stale index entry on next load.
        remove(&home, &chat.id).unwrap();
        assert!(load_index(&home).is_empty());

        let _ = fs::remove_dir_all(home);
    }

    fn write_gz_json(home: &Path, id: &str, raw: &str) {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(raw.as_bytes()).unwrap();
        let gz = encoder.finish().unwrap();
        store::write(&entry_path(home, id), &gz).unwrap();
    }

    #[test]
    fn unpack_rejects_corrupt_bundle_version_or_id_mismatch_without_default_fallback() {
        let home = temp_home("strict-unpack");
        let target = id();

        // Malformed `chat` field inside a Bundle envelope must fail instead of falling back to `Chat::default()`.
        write_gz_json(&home, &target, r#"{"version":1,"chat":"corrupt"}"#);
        assert!(unpack(&home, &target).is_err());

        // Missing or zero version with a `chat` envelope must fail.
        write_gz_json(&home, &target, &format!(r#"{{"chat":{{"id":"{target}","title":"x"}}}}"#));
        assert!(unpack(&home, &target).is_err());
        write_gz_json(&home, &target, &format!(r#"{{"version":0,"chat":{{"id":"{target}","title":"x"}}}}"#));
        assert!(unpack(&home, &target).is_err());

        // Unsupported future version must fail.
        write_gz_json(&home, &target, &format!(r#"{{"version":99,"chat":{{"id":"{target}","title":"x"}}}}"#));
        assert!(unpack(&home, &target).is_err());

        // Mismatched chat ID must fail.
        write_gz_json(&home, &target, r#"{"version":1,"chat":{"id":"otro-id","title":"x"}}"#);
        assert!(unpack(&home, &target).is_err());

        // Legacy raw JSON without `chat` key still rejects empty or mismatched IDs, and accepts a matching ID.
        write_gz_json(&home, &target, r#"{}"#);
        assert!(unpack(&home, &target).is_err());
        write_gz_json(&home, &target, r#"{"id":"otro-id","title":"legacy"}"#);
        assert!(unpack(&home, &target).is_err());
        write_gz_json(&home, &target, &format!(r#"{{"id":"{target}","title":"legacy"}}"#));
        let legacy = unpack(&home, &target).unwrap();
        assert_eq!(legacy.chat.id, target);
        assert_eq!(legacy.chat.title, "legacy");

        let _ = fs::remove_dir_all(home);
    }

    #[test]
    fn remove_ignores_not_found_and_propagates_other_errors() {
        let home = temp_home("remove-err");
        // Missing file succeeds (NotFound is ignored).
        assert!(remove(&home, "no-existe").is_ok());

        // Non-empty directory at the archive path causes `remove_file` to fail with a non-NotFound error.
        let blocker = "bloqueado";
        let dir_path = entry_path(&home, blocker);
        fs::create_dir_all(&dir_path).unwrap();
        fs::write(dir_path.join("dentro"), b"x").unwrap();
        assert!(remove(&home, blocker).is_err());

        let _ = fs::remove_dir_all(home);
    }

    #[test]
    fn pack_and_load_index_persist_and_backfill_snapshot_ids() {
        let home = temp_home("snapshots-index");
        let mut chat = heavy_chat("Con instantáneas");
        let main_before = "1111111111111111111111111111111111111111".to_owned();
        let main_after = "2222222222222222222222222222222222222222".to_owned();
        let aside_before = "3333333333333333333333333333333333333333".to_owned();
        let aside_after = "4444444444444444444444444444444444444444".to_owned();
        chat.items[1].changes = Some(Changes { before: main_before.clone(), after: main_after.clone(), ..Changes::default() });
        let mut aside = Chat { id: id(), title: "Al margen".into(), aside: Some(Aside { of: chat.id.clone(), from: 1 }), ..Chat::default() };
        let mut aside_reply = Item::note("cambio al margen", false);
        aside_reply.changes = Some(Changes { before: aside_before.clone(), after: aside_after.clone(), ..Changes::default() });
        aside.items.push(aside_reply);

        let archived = pack(&home, chat.clone(), vec![aside]).unwrap();
        assert_eq!(archived.snapshots, vec![main_before.clone(), main_after.clone(), aside_before.clone(), aside_after.clone()]);

        // Simulate a legacy `indice.json` without the `snapshots` field: `load_index` backfills it from `.json.gz`.
        let mut legacy_val = serde_json::to_value(vec![&archived]).unwrap();
        legacy_val[0].as_object_mut().unwrap().remove("snapshots");
        store::write(&index_path(&home), &serde_json::to_vec(&legacy_val).unwrap()).unwrap();

        let reloaded = load_index(&home);
        assert_eq!(reloaded.len(), 1);
        assert_eq!(reloaded[0].snapshots, vec![main_before, main_after, aside_before, aside_after]);

        let _ = fs::remove_dir_all(home);
    }
}
