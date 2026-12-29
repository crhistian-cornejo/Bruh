//! A file on its way to a conversation: a paper that is downloaded, a document that is copied or that iCloud brings. The window
//! looks at how much has come each time it draws, so what arrives is counted without waking it.
use std::{path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicU64, Ordering::Relaxed}}};

/// Every clone is the same file.
#[derive(Clone, Debug)]
pub struct Coming { path: Arc<PathBuf>, had: Arc<AtomicU64>, all: Arc<AtomicU64> }
impl Coming {
    /// It will be left there, or beside it if that name is taken.
    pub fn new(path: PathBuf) -> Coming { Coming { path: path.into(), had: Default::default(), all: Default::default() } }
    pub fn path(&self) -> &Path { &self.path }
    pub fn is(&self, other: &Coming) -> bool { Arc::ptr_eq(&self.path, &other.path) }
    /// What has come up to now and what it weighs, when whoever sends it says so.
    pub fn at(&self, had: u64, all: Option<u64>) { self.all.store(all.unwrap_or(0), Relaxed); self.had.store(had, Relaxed); }
    pub fn had(&self) -> u64 { self.had.load(Relaxed) }
    pub fn weighs(&self) -> Option<u64> { Some(self.all.load(Relaxed)).filter(|n| *n > 0) }
    /// From 0 to 1. Nothing when it is not known: it is never made up.
    pub fn part(&self) -> Option<f32> { self.weighs().map(|all| (self.had() as f64 / all as f64).min(1.0) as f32) }
}

/// Why a file did not come, without the address some reasons end with.
pub fn reason(why: &str) -> String {
    let Some(at) = why.find("http") else { return why.to_owned() };
    match why[..at].rfind(['.', '。']) { Some(end) => { let dot = why[end..].chars().next().map_or(1, char::len_utf8); why[..end + dot].to_owned() } None => why[..at].trim_end_matches([' ', ':', '：']).to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn how_much_has_come_is_only_said_when_it_is_known() {
        let c = Coming::new("/a.pdf".into());
        assert_eq!(c.part(), None);
        c.clone().at(500, None);
        assert_eq!((c.had(), c.part()), (500, None));
        c.at(500, Some(2000));
        assert_eq!(c.part(), Some(0.25));
        c.at(3000, Some(2000));
        assert_eq!(c.part(), Some(1.0), "a weight that was wrong never goes past the end");
        assert!(c.is(&c.clone()) && !c.is(&Coming::new("/a.pdf".into())));
    }
    #[test]
    fn a_reason_is_said_without_its_address() {
        assert_eq!(reason("El PDF pesa más de 80 MB. Queda el enlace: https://a.es/x.pdf"), "El PDF pesa más de 80 MB.");
        assert_eq!(reason("PDF 超过 80 MB。链接：https://a.es"), "PDF 超过 80 MB。");
        assert_eq!(reason("Sin permiso"), "Sin permiso");
    }
}
