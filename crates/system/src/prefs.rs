//! What the user chose, in one small file. Several pieces share it.
use std::{collections::BTreeMap, path::{Path, PathBuf}, sync::{Arc, Mutex}};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

#[derive(Clone, Default)]
pub struct Prefs { file: Option<PathBuf>, rows: Arc<Mutex<BTreeMap<String, Value>>> }

impl Prefs {
    /// Only while the app is open.
    pub fn memory() -> Self { Self::default() }
    pub fn at(file: impl Into<PathBuf>) -> Self {
        let file = file.into();
        let rows = std::fs::read(&file).ok().and_then(|data| serde_json::from_slice(&data).ok()).unwrap_or_default();
        Self { file: Some(file), rows: Arc::new(Mutex::new(rows)) }
    }
    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        self.rows.lock().unwrap().get(key).and_then(|value| serde_json::from_value(value.clone()).ok())
    }
    pub fn on(&self, key: &str, otherwise: bool) -> bool { self.get(key).unwrap_or(otherwise) }
    pub fn number(&self, key: &str, otherwise: f64) -> f64 { self.get(key).unwrap_or(otherwise) }
    pub fn text(&self, key: &str) -> String { self.get(key).unwrap_or_default() }
    pub fn set(&self, key: &str, value: impl Serialize) {
        let value = serde_json::to_value(value).unwrap_or_default();
        let mut rows = self.rows.lock().unwrap();
        if value.is_null() { rows.remove(key); } else if rows.get(key) == Some(&value) { return } else { rows.insert(key.into(), value); }
        if let (Some(file), Ok(data)) = (&self.file, serde_json::to_vec_pretty(&*rows)) { let _ = keep(file, &data); }
    }
    pub fn forget(&self, key: &str) { self.set(key, Value::Null) }
}

/// Writes a file whole or not at all, and only this user can read it.
pub(crate) fn keep(file: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = file.parent() { std::fs::create_dir_all(folder)?; }
    let part = file.with_file_name(format!(".{}.{}", file.file_name().unwrap_or_default().to_string_lossy(), uuid::Uuid::new_v4().simple()));
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    let done = open.open(&part).and_then(|mut f| std::io::Write::write_all(&mut f, data)).and_then(|()| std::fs::rename(&part, file));
    if done.is_err() { let _ = std::fs::remove_file(&part); }
    done
}

#[cfg(test)]
pub(crate) fn place() -> PathBuf {
    let place = std::env::temp_dir().join(format!("bruh-system-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&place).unwrap();
    place
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kept() {
        let place = place();
        let prefs = Prefs::at(place.join("a/prefs.json"));
        prefs.set("uno", 3); prefs.set("dos", "x"); prefs.forget("dos");
        let again = Prefs::at(place.join("a/prefs.json"));
        assert_eq!((again.get::<i64>("uno"), again.get::<String>("dos"), again.on("nada", true)), (Some(3), None, true));
        std::fs::remove_dir_all(place).unwrap();
    }
}
