//! The conversations on disk: one file each, written whole beside the old one and then put in its place.
use crate::{Done, model::Chat};
use serde::{Serialize, de::DeserializeOwned};
use std::{fs, path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering}};

static WRITE_SEQ: AtomicU64 = AtomicU64::new(0);

/// The folder of this app. It is not the one of the Bruh in Swift: neither of them touches what the other keeps.
pub fn home() -> PathBuf {
    if let Some(home) = std::env::var_os("BRUH_NATIVE_HOME") { return home.into(); }
    if cfg!(windows) { return PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Bruh Native"); }
    if cfg!(target_os = "macos") { return crate::process::home().join("Library/Application Support/Bruh Native"); }
    crate::process::home().join(".local/share/bruh-native")
}
pub fn write(path: &Path, bytes: &[u8]) -> Done<()> {
    let folder = path.parent().ok_or(t!("Sin carpeta."))?;
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("archivo");
    let seq = WRITE_SEQ.fetch_add(1, Ordering::Relaxed);
    // Unique per write so concurrent writers never collide, while keeping the `.nuevo` extension scanned by `snapshot::named`.
    let near = folder.join(format!(".{name}.{}.{seq}.nuevo", std::process::id()));
    let work = || -> std::io::Result<()> {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        // Only for this user.
        #[cfg(unix)]
        { use std::os::unix::fs::OpenOptionsExt; options.mode(0o600); }
        let mut file = options.open(&near)?;
        std::io::Write::write_all(&mut file, bytes)?;
        file.sync_all()?;
        fs::rename(&near, path)
    };
    work().map_err(|e| {
        let _ = fs::remove_file(&near);
        tf!("No pude guardar {}: {e}", path.display(), e = e)
    })
}
/// Removes a file from disk, treating an already-missing file as success.
pub fn remove(path: &Path) -> Done<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(tf!("No pude borrar {}: {e}", path.display(), e = e)),
    }
}
pub fn keep<T: Serialize>(path: &Path, value: &T) -> Done<()> { write(path, &serde_json::to_vec(value).map_err(|e| e.to_string())?) }
/// What cannot be read is set aside, never written over.
pub fn load<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = fs::read(path).ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(value) => Some(value),
        Err(_) => { let _ = fs::rename(path, path.with_extension(format!("ilegible-{}", crate::model::now() as u64))); None }
    }
}
pub fn chats(home: &Path) -> Vec<Chat> {
    let files: Vec<_> = fs::read_dir(home.join("chats")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    // The window waits for this: with months of conversations, one after another is what is noticed of opening.
    let each = files.len().div_ceil(std::thread::available_parallelism().map_or(4, |n| n.get().min(8))).max(1);
    let mut all: Vec<Chat> = std::thread::scope(|s| {
        let parts: Vec<_> = files.chunks(each).map(|part| s.spawn(move || part.iter().filter_map(|p| load(p)).collect::<Vec<Chat>>())).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap_or_default()).collect()
    });
    all.sort_by(|a, b| b.updated.total_cmp(&a.updated));
    all
}
