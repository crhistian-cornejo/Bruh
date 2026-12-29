use std::sync::{Arc, Mutex};

use windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::TypedEventHandler,
    UI::Notifications::{NotificationSetting, ToastNotification, ToastNotificationManager},
    Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID,
    core::{HSTRING, Result},
};

use crate::notify::{Board, Open, Otherwise};

/// Whoever signs the notices.
const NAME: &str = "pe.corx.BruhNative";

pub fn board(open: Open) -> Arc<dyn Board> {
    // Without this name in the registry Windows shows nothing.
    super::register(&format!("Software\\Classes\\AppUserModelId\\{NAME}"), "DisplayName", "Bruh");
    unsafe { let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(NAME)); }
    Arc::new(Toasts { open, kept: Mutex::default() })
}

/// The last notices are kept: one that is let go forgets who to call.
struct Toasts { open: Open, kept: Mutex<Vec<ToastNotification>> }
impl Board for Toasts {
    fn post(&self, title: &str, text: &str, talk: Option<&str>, otherwise: Otherwise) { if self.show(title, text, talk).is_err() { otherwise() } }
}
impl Toasts {
    fn show(&self, title: &str, text: &str, talk: Option<&str>) -> Result<()> {
        super::enter();
        let page = XmlDocument::new()?;
        page.LoadXml(&HSTRING::from(xml(title, text)))?;
        let toast = ToastNotification::CreateToastNotification(&page)?;
        // The same label takes the place of the one before.
        if let Some(talk) = talk { toast.SetTag(&HSTRING::from(talk.chars().take(64).collect::<String>()))? }
        let (open, talk) = (self.open.clone(), talk.map(String::from));
        toast.Activated(&TypedEventHandler::new(move |_, _| { open(talk.clone()); Ok(()) }))?;
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(NAME))?;
        // Before the first one Windows may not know the answer, and that is not a no.
        if notifier.Setting().is_ok_and(|s| s != NotificationSetting::Enabled) { return Err(windows::core::Error::from(windows::core::HRESULT(-1))) }
        notifier.Show(&toast)?;
        let mut kept = self.kept.lock().unwrap();
        kept.push(toast);
        let extra = kept.len().saturating_sub(20);
        kept.drain(..extra);
        Ok(())
    }
}
fn xml(title: &str, text: &str) -> String {
    // What XML does not allow at all is left out.
    let safe = |s: &str| s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!("<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual><audio silent=\"true\"/></toast>", safe(title), safe(text))
}
