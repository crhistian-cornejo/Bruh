//! User exclusions apply before task permissions, even for agents with full access.
use crate::{Hands, keep, platform::App};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf, sync::{Arc, RwLock}};

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct Rules {
    disabled: bool,
    blocked: BTreeMap<String, String>,
}

#[derive(Clone)]
pub struct Policy {
    file: Option<PathBuf>,
    rules: Arc<RwLock<Rules>>,
}

pub const PROTECTED: &[(&str, &str)] = if cfg!(windows) {
    &[("credwiz.exe", mark!("Administrador de credenciales")), ("credentialuibroker.exe", mark!("Credenciales de Windows"))]
} else {
    &[("com.apple.keychainaccess", mark!("Acceso a Llaveros")), ("com.apple.passwords", mark!("Contraseñas"))]
};

impl Policy {
    pub(crate) fn new(file: Option<PathBuf>) -> Self {
        let rules = match file.as_ref() {
            Some(path) if path.exists() => std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_else(|| Rules { disabled: true, ..Rules::default() }),
            _ => Rules::default(),
        };
        Self { file, rules: Arc::new(RwLock::new(rules)) }
    }
    pub fn enabled(&self) -> bool { !self.rules.read().unwrap().disabled }
    pub fn blocked(&self) -> BTreeMap<String, String> { self.rules.read().unwrap().blocked.clone() }
    pub fn excluded(&self, id: &str) -> bool {
        PROTECTED.iter().any(|(fixed, _)| id.eq_ignore_ascii_case(fixed)) || self.rules.read().unwrap().blocked.contains_key(&id.to_lowercase())
    }
    pub fn allows(&self, id: &str) -> bool { self.enabled() && !self.excluded(id) }
    fn change(&self, edit: impl FnOnce(&mut Rules)) -> Result<(), String> {
        let mut current = self.rules.write().unwrap();
        let mut next = current.clone();
        edit(&mut next);
        if let Some(path) = &self.file
            && ((path.exists() && !keep::whole::<Rules>(path)) || !keep::write(path, &next))
        {
            return Err(t!("No pude guardar los permisos de las aplicaciones.").into());
        }
        *current = next;
        Ok(())
    }
    pub fn enable(&self, on: bool) -> Result<(), String> { self.change(|r| r.disabled = !on) }
    pub fn block(&self, id: &str, name: &str) -> Result<(), String> {
        if id.trim().is_empty() { return Err(t!("Esta aplicación no tiene identificador.").into()); }
        self.change(|r| { r.blocked.insert(id.to_lowercase(), name.to_owned()); })
    }
    pub fn unblock(&self, id: &str) -> Result<(), String> { self.change(|r| { r.blocked.remove(&id.to_lowercase()); }) }
}

impl Hands {
    pub fn computer(&self) -> &Policy { &self.0.computer }
    pub(crate) fn check_app(&self, id: &str) -> Result<(), String> {
        if !self.computer().allows(id) || (self.0.os.browser(id) && !self.browser_on()) {
            return Err(t!("El acceso a esta aplicación está bloqueado en Ajustes.").into());
        }
        Ok(())
    }
    pub(crate) fn check_window(&self, app: &App) -> Result<(), String> {
        self.check_app(&app.id)?;
        if !self.browser_app(app) { return Err(t!("El acceso a este sitio está bloqueado en Ajustes.").into()); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_exclusions_survive_a_restart_and_the_global_switch() {
        let folder = std::env::temp_dir().join(format!("bruh-computer-{}", std::process::id()));
        let path = folder.join("permisos.json");
        let policy = Policy::new(Some(path.clone()));
        assert!(policy.enabled());
        for (id, _) in PROTECTED { assert!(!policy.allows(&id.to_uppercase())); }
        policy.block("com.app.TEST", "Test").unwrap();
        policy.enable(false).unwrap();
        let loaded = Policy::new(Some(path.clone()));
        assert!(!loaded.allows("other"));
        loaded.enable(true).unwrap();
        assert!(!loaded.allows("com.app.test"));
        assert!(loaded.allows("com.app.test.other"));
        loaded.unblock("com.app.test").unwrap();
        assert!(Policy::new(Some(path.clone())).allows("com.app.test"));
        std::fs::write(&path, b"{").unwrap();
        let broken = Policy::new(Some(path.clone()));
        assert!(!broken.enabled() && broken.enable(true).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"{");
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(folder).unwrap();
    }
}
