//! The key of this computer for the link: in the keychain, and in `movil.json` only while the keychain does not take it.
use super::*;
use bruh_core::Done;
use bruh_system::secrets::{Secrets, vault};

/// Its name in the keychain.
pub(super) const KEY: &str = "enlace-telefono";

/// The keychain of this computer. A home of its own, as that of a test or of a second copy, keeps the key in its file: there is
/// one keychain for all of them, and they would take the key of each other.
pub fn keychain() -> Option<Arc<dyn Secrets>> { std::env::var_os("BRUH_NATIVE_HOME").is_none().then(vault) }

/// Puts it there and looks at what the system gives back: only then may the other copy go.
fn lock_up(secrets: &dyn Secrets, identity: &Identity) -> Done<()> {
    let text = serde_json::to_string(identity).map_err(|e| e.to_string())?;
    secrets.save(KEY, Some(&text))?;
    // On the Mac reading it writes it again, so it is also asked whether it is still there.
    if secrets.read_again(KEY).as_deref() != Some(&text) || !secrets.has(KEY) { return Err(t!("El llavero no devolvió la misma clave.").into()); }
    Ok(())
}

impl Remote {
    /// The key, from wherever it is; made if there was none. The keychain may stop to ask the user, so this is not for the thread
    /// that draws, and it holds neither `kept` nor `saving` meanwhile: the window waits for those.
    pub(super) fn identity(&self) -> Result<Identity, String> {
        let (known, filed, used) = { let s = self.kept.lock().unwrap(); (s.identity.clone(), s.data.identity.clone(), !s.data.devices.is_empty() || !s.data.relay.is_empty()) };
        if let Some(known) = known { return Ok(known); }
        let identity = match (filed, &self.secrets) {
            // The one of the file goes first: it is there because it was never moved, or because the keychain did not take it.
            (Some(filed), Some(secrets)) => { self.settle_key(&**secrets, &filed); filed }
            (Some(filed), None) => filed,
            (None, None) => { let new = Identity::new()?; self.kept.lock().unwrap().data.identity = Some(new.clone()); new }
            (None, Some(secrets)) => match secrets.read(KEY).map(|text| serde_json::from_str::<Identity>(&text).ok().filter(|i| i.fingerprint().is_ok())) {
                Some(Some(kept)) => { if !secrets.has(KEY) { self.settle_key(&**secrets, &kept); } kept }
                // It is there and was not given: another one in its place would leave every phone out.
                None if secrets.has(KEY) => return Err(t!("El llavero no dejó leer la clave del enlace con el teléfono. Enciende el acceso otra vez y permite que Bruh la use.").into()),
                // It is not there, though phones know it. That is said before a new one is made, which cannot be undone.
                _ if used && !std::mem::replace(&mut self.kept.lock().unwrap().lost, true) => return Err(t!("La clave del enlace con el teléfono ya no está en el llavero. Si enciendes el acceso otra vez se crea una nueva, y tendrás que emparejar de nuevo tus teléfonos.").into()),
                _ => { let new = Identity::new()?; self.settle_key(&**secrets, &new); new }
            },
        };
        self.kept.lock().unwrap().identity = Some(identity.clone());
        Ok(identity)
    }
    /// Leaves the key in the keychain and out of the file; if that fails, in the file, and the user is told.
    fn settle_key(&self, secrets: &dyn Secrets, identity: &Identity) {
        let locked = lock_up(secrets, identity);
        self.kept.lock().unwrap().data.identity = locked.is_err().then(|| identity.clone());
        let saved = self.keep();
        if let Err(why) = locked.and(saved) { self.warn(tf!("La clave del enlace con el teléfono sigue en un archivo, no en el llavero. {why}", why = why)); }
    }
    /// What the first moment of the app does, away from the thread that draws: the key of before goes to the keychain, also with the
    /// access off, and the access is turned on if it was.
    pub(super) fn wake(self: &Arc<Self>) {
        self.settle();
        let _one = self.turning.lock().unwrap();
        let waits = { let s = self.kept.lock().unwrap(); s.data.identity.is_some() && s.identity.is_none() };
        if waits && let Err(why) = self.identity() { self.warn(why); }
    }
    /// What the window wants of the access. It is done by `settle`, which may have to wait for the user.
    pub fn wish(&self, on: bool) { self.wished.store(on, Ordering::Relaxed); }
    pub fn wished(&self) -> bool { self.wished.load(Ordering::Relaxed) }
    /// Does the last thing the window wanted, whatever was wanted before. Not for the thread that draws.
    pub fn settle(self: &Arc<Self>) {
        {
            let _one = self.turning.lock().unwrap();
            let on = self.wished();
            if on == self.on() && on == self.kept.lock().unwrap().data.on { return; }
            *self.trouble.lock().unwrap() = None;
            if let Err(why) = self.flip(on) { self.warn(why); self.wish(self.on()); }
        }
        self.desk.prefer(|_| {});
    }
    fn warn(&self, why: String) {
        eprintln!("bruh: {why}");
        *self.trouble.lock().unwrap() = Some(why);
        self.untold.store(true, Ordering::Relaxed);
        self.desk.prefer(|_| {});
    }
    /// What is wrong with the access, for its page.
    pub fn trouble(&self) -> Option<String> { self.trouble.lock().unwrap().clone() }
    /// The same, once, for wherever the user is.
    pub fn untold(&self) -> Option<String> { self.untold.swap(false, Ordering::Relaxed).then(|| self.trouble()).flatten() }
}
