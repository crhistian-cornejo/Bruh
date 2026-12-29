//! Keys of services: in the Keychain of the Mac or in the credentials of Windows, never in a file.
use std::{collections::HashMap, sync::{Arc, Mutex}};

use crate::Done;

/// The name they are kept under. The Mac app uses another one, so neither reads what the other keeps.
pub const SERVICE: &str = "pe.corx.BruhNative";

pub trait Secrets: Send + Sync {
    /// Asks only whether it exists, which never shows a dialog.
    fn has(&self, name: &str) -> bool;
    /// The Mac may ask the user first, so it is called away from the thread that draws.
    fn read(&self, name: &str) -> Option<String>;
    /// The same, asked of the system even when it is known: whoever is about to erase another copy wants to see what was kept.
    fn read_again(&self, name: &str) -> Option<String> { self.read(name) }
    /// `None` removes it.
    fn save(&self, name: &str, value: Option<&str>) -> Done<()>;
}

/// The ones of this computer. Each one is read once per launch.
pub struct Vault { service: String, known: Mutex<HashMap<String, String>> }
impl Default for Vault { fn default() -> Self { Self::new(SERVICE) } }
impl Vault { pub fn new(service: &str) -> Self { Self { service: service.into(), known: Mutex::default() } } }

impl Secrets for Vault {
    fn has(&self, name: &str) -> bool { crate::os::secrets::has(&self.service, name) }
    fn read(&self, name: &str) -> Option<String> {
        let mut known = self.known.lock().unwrap();
        if let Some(value) = known.get(name) { return Some(value.clone()) }
        let value = crate::os::secrets::read(&self.service, name)?;
        known.insert(name.into(), value.clone());
        Some(value)
    }
    fn read_again(&self, name: &str) -> Option<String> {
        self.known.lock().unwrap().remove(name);
        self.read(name)
    }
    fn save(&self, name: &str, value: Option<&str>) -> Done<()> {
        let mut known = self.known.lock().unwrap();
        known.remove(name);
        crate::os::secrets::save(&self.service, name, value)?;
        if let Some(value) = value { known.insert(name.into(), value.into()); }
        Ok(())
    }
}
/// The vault of this computer.
pub fn vault() -> Arc<dyn Secrets> { Arc::new(Vault::default()) }

/// In memory, for tests.
#[derive(Default)]
pub struct Pretend(Mutex<HashMap<String, String>>);
impl Secrets for Pretend {
    fn has(&self, name: &str) -> bool { self.0.lock().unwrap().contains_key(name) }
    fn read(&self, name: &str) -> Option<String> { self.0.lock().unwrap().get(name).cloned() }
    fn save(&self, name: &str, value: Option<&str>) -> Done<()> {
        let mut rows = self.0.lock().unwrap();
        match value { Some(value) => rows.insert(name.into(), value.into()), None => rows.remove(name) };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// With a service of its own, and gone at the end whatever happens.
    #[test]
    fn kept_and_gone() {
        struct Clean(String);
        impl Drop for Clean { fn drop(&mut self) { let _ = Vault::new(&self.0).save("prueba", None); } }
        let service = Clean(format!("pe.corx.BruhNative.prueba.{}", uuid::Uuid::new_v4().simple()));
        let vault = Vault::new(&service.0);
        assert!(!vault.has("prueba") && vault.read("prueba").is_none());
        vault.save("prueba", Some("ñ valor inventado")).unwrap();
        // Another launch reads it from the system.
        let again = Vault::new(&service.0);
        assert!(again.has("prueba") && again.read("prueba").as_deref() == Some("ñ valor inventado"));
        again.save("prueba", Some("otro")).unwrap();
        assert_eq!(Vault::new(&service.0).read("prueba").as_deref(), Some("otro"));
        // What another one wrote meanwhile is only seen by asking the system.
        assert_eq!((vault.read("prueba").as_deref(), vault.read_again("prueba").as_deref()), (Some("ñ valor inventado"), Some("otro")));
        again.save("prueba", None).unwrap();
        assert!(!again.has("prueba") && again.read("prueba").is_none() && again.save("prueba", None).is_ok());
    }
}
