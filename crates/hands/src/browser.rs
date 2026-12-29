//! A single policy for the browser in Bruh and the ones the system controls.
use crate::{Hands, keep, platform::App};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{Arc, Mutex},
};

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Rules {
    off: bool,
    blocked: BTreeSet<String>,
}

#[derive(Clone)]
pub struct Browser {
    file: Option<PathBuf>,
    rules: Arc<Mutex<Rules>>,
}

/// Parse as a browser would, including IDN, alternate IPv4 spellings and IPv6.
pub fn domain(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() || raw.contains('\\') || raw.contains(char::is_whitespace) {
        return None;
    }
    let url = url::Url::parse(&if raw.contains("://") { raw.to_owned() } else { format!("https://{raw}") }).ok()?;
    if !url.username().is_empty() || url.password().is_some() || !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.trim_end_matches('.');
    if !host.starts_with('[')
        && (host.len() > 253
            || host.split('.').any(|label| {
                label.is_empty()
                    || label.len() > 63
                    || label.starts_with('-')
                    || label.ends_with('-')
                    || !label.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
            }))
    {
        return None;
    }
    Some(host.to_owned())
}

impl Browser {
    pub fn new(file: Option<PathBuf>) -> Self {
        let mut rules: Rules = file.as_deref().map(keep::read).unwrap_or_default();
        if file.as_deref().is_some_and(|f| f.exists() && !keep::whole::<Rules>(f)) {
            rules.off = true;
        }
        Self { file, rules: Arc::new(Mutex::new(rules)) }
    }
    fn change(&self, update: impl FnOnce(&mut Rules)) -> bool {
        let mut rules = self.rules.lock().unwrap();
        let mut next = rules.clone();
        update(&mut next);
        if let Some(file) = &self.file
            && ((file.exists() && !keep::whole::<Rules>(file)) || !keep::write(file, &next))
        {
            return false;
        }
        *rules = next;
        true
    }
    pub fn enabled(&self) -> bool {
        !self.rules.lock().unwrap().off
    }
    pub fn enable(&self, on: bool) -> bool {
        self.change(|r| r.off = !on)
    }
    pub fn blocked(&self) -> Vec<String> {
        self.rules.lock().unwrap().blocked.iter().cloned().collect()
    }
    pub fn block(&self, site: &str, block: bool) -> bool {
        let Some(host) = domain(site) else { return false };
        self.change(|r| {
            if block {
                r.blocked.insert(host);
            } else {
                r.blocked.remove(&host);
            }
        })
    }
    pub fn allows(&self, url: &str) -> bool {
        let rules = self.rules.lock().unwrap();
        if rules.off {
            return false;
        }
        if rules.blocked.is_empty() {
            return true;
        }
        let Some(host) = domain(url) else { return false };
        !rules.blocked.iter().any(|site| host == *site || host.strip_suffix(site).is_some_and(|prefix| prefix.ends_with('.')))
    }
}

impl Hands {
    pub fn browser(&self) -> &Browser {
        &self.0.browser
    }
    pub fn browsers(&self) -> Vec<(String, String)> {
        let mut names: Vec<_> = self.0.os.installed().into_iter().filter(|app| self.0.os.browser(&app.id)).map(|app| (app.name, app.id)).collect();
        names.sort_unstable();
        names.dedup();
        names
    }
    pub(crate) fn browser_on(&self) -> bool {
        self.browser().enabled()
    }
    pub(crate) fn browser_url(&self, url: &str) -> bool {
        self.browser().allows(url)
    }
    pub fn browser_app(&self, app: &App) -> bool {
        if !self.0.os.browser(&app.id) {
            return true;
        }
        if !self.browser_on() {
            return false;
        }
        // If the active address cannot be verified, do not expose an unknown tab.
        let unrestricted = self.browser().rules.lock().unwrap().blocked.is_empty();
        unrestricted || self.0.os.page(app).is_some_and(|p| self.browser_url(&p.url))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_rules_match_domains_and_subdomains_at_label_boundaries() {
        let browser = Browser::new(None);
        assert!(browser.block("https://Tést.Example.:8000/path", true));
        assert!(!browser.allows("https://a.b.xn--tst-bma.example/"));
        assert!(!browser.allows("tést.example"));
        assert!(browser.allows("https://not-tést.example/@profile"));
        assert!(browser.allows("https://tést.example.test/"));
        assert!(browser.block("localhost", true));
        assert!(!browser.allows("http://a.localhost:3000/path"));
        assert!(browser.block("127.0.0.1", true));
        assert!(!browser.allows("http://127.1:3333/"));
        assert!(browser.block("[::1]", true));
        assert!(!browser.allows("http://[::1]:8000"));
        for bad in ["", "foo bar", "data://x.test", "https://a@b", ".example", "*.com", "a..b", "https://"] {
            assert_eq!(domain(bad), None);
        }
    }

    #[test]
    fn preferences_survive_restart_and_take_effect_in_live_views() {
        let file = std::env::temp_dir().join(format!("bruh-browser-{}.json", std::process::id()));
        let browser = Browser::new(Some(file.clone()));
        let view = browser.clone();
        assert!(browser.block("localhost", true));
        assert!(!view.allows("http://localhost:8080"));
        assert!(browser.enable(false));
        assert!(!view.allows("https://example.com"));
        let restored = Browser::new(Some(file.clone()));
        assert!(!restored.enabled() && restored.enable(true));
        assert!(!restored.allows("http://localhost:3000"));
        assert!(restored.block("localhost", false));
        assert!(restored.allows("http://localhost:3000"));
        std::fs::remove_file(file).unwrap();
    }
}
