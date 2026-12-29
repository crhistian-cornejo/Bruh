//! Small files of Bruh's own: whole or not at all, and only for the user.
use serde::{Serialize, de::DeserializeOwned};
use std::io::Write;
use std::path::Path;

pub fn read<T: DeserializeOwned + Default>(file: &Path) -> T {
    std::fs::read(file).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default()
}
pub fn whole<T: DeserializeOwned>(file: &Path) -> bool {
    std::fs::read(file).is_ok_and(|data| serde_json::from_slice::<T>(&data).is_ok())
}
/// A file that is there but cannot be read is not written over: it would forget what it had.
pub fn write<T: Serialize>(file: &Path, what: &T) -> bool {
    if file.exists() && std::fs::read(file).is_err() {
        return false;
    }
    let (Ok(data), Some(folder)) = (serde_json::to_vec_pretty(what), file.parent()) else { return false };
    let fresh = file.with_extension(format!("{}.nuevo", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let done = std::fs::create_dir_all(folder)
        .and_then(|_| options.open(&fresh))
        .and_then(|mut f| f.write_all(&data))
        .and_then(|_| std::fs::rename(&fresh, file));
    if done.is_err() {
        let _ = std::fs::remove_file(&fresh);
    }
    done.is_ok()
}
