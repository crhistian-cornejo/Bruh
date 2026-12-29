//! A program of Bruh's that does not come with the installer: who wants what it does has it brought then, once. Which one it is goes
//! written inside Bruh when he is built (its address, its weight and its SHA-256), so what comes is that and nothing else.
use std::path::{Path, PathBuf};

pub struct Extra {
    pub name: &'static str,
    /// Where it is, packed with gzip; the sum and the bytes are those of the packed one. Without them this Bruh cannot bring it.
    pub url: Option<&'static str>, pub sum: Option<&'static str>, pub size: Option<&'static str>,
}
/// The line to WhatsApp (`bridges/whatsapp/`). `scripts/extra.sh` packs it and tells these three.
pub const WHATSAPP: Extra = Extra { name: "bruh-whatsapp", url: option_env!("BRUH_WHATSAPP_URL"), sum: option_env!("BRUH_WHATSAPP_SHA256"), size: option_env!("BRUH_WHATSAPP_SIZE") };

impl Extra {
    pub fn folder(home: &Path) -> PathBuf { home.join("programas") }
    /// The one this Bruh wants has its sum in its name: a new Bruh brings a new one, and never takes one for the other.
    pub fn own(&self, home: &Path) -> Option<PathBuf> { self.sum.filter(|s| s.len() == 64).map(|s| Self::folder(home).join(format!("{}-{}{}", self.name, &s[..16], std::env::consts::EXE_SUFFIX))) }
    /// The one to run: beside Bruh as he is built to work on him, the one he wants, or else the last that was brought, which serves
    /// until the new one is here.
    pub fn here(&self, home: &Path) -> Option<PathBuf> { crate::process::beside(self.name).or_else(|| self.brought(home)) }
    fn brought(&self, home: &Path) -> Option<PathBuf> { self.own(home).filter(|p| p.is_file()).or_else(|| self.older(home).into_iter().next()) }
    /// The others there are, the newest first.
    pub fn older(&self, home: &Path) -> Vec<PathBuf> {
        let own = self.own(home);
        let is = |p: &Path| p.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(std::env::consts::EXE_SUFFIX)).and_then(|n| n.strip_prefix(self.name)?.strip_prefix('-')).is_some_and(|sum| sum.len() == 16 && sum.bytes().all(|b| b.is_ascii_hexdigit()));
        let mut all: Vec<PathBuf> = std::fs::read_dir(Self::folder(home)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && is(p) && Some(p) != own.as_ref()).collect();
        all.sort_by_key(|p| std::cmp::Reverse(p.metadata().and_then(|m| m.modified()).ok()));
        all
    }
    /// Whether there is nothing to bring.
    pub fn current(&self, home: &Path) -> bool { crate::process::beside(self.name).is_some() || self.own(home).is_some_and(|p| p.is_file()) || !self.can() }
    /// Whether this Bruh knows where to bring it from.
    pub fn can(&self) -> bool { self.url.is_some_and(|u| u.starts_with("https://")) && self.sum.is_some_and(|s| s.len() == 64) }
    /// What it weighs on its way, in megabytes.
    pub fn megas(&self) -> Option<u64> { self.size?.parse::<u64>().ok().map(|b| b.div_ceil(1_000_000)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SUM: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    #[test]
    fn the_wanted_one_goes_first_and_an_older_one_serves_meanwhile() {
        let home = std::env::temp_dir().join(format!("bruh-extra-{}", std::process::id()));
        let folder = Extra::folder(&home);
        std::fs::create_dir_all(&folder).unwrap();
        let one = Extra { name: "linea", url: Some("https://ejemplo.test/linea.gz"), sum: Some(SUM), size: Some("4200001") };
        assert_eq!((one.here(&home), one.current(&home), one.can(), one.megas()), (None, false, true, Some(5)));
        let named = |sum: &str| folder.join(format!("linea-{sum}{}", std::env::consts::EXE_SUFFIX));
        for other in ["linea-corta", "otra-ffffffffffffffff"] { std::fs::write(folder.join(other), "").unwrap(); }
        assert_eq!(one.here(&home), None);
        std::fs::write(named("ffffffffffffffff"), "").unwrap();
        assert_eq!((one.here(&home), one.current(&home)), (Some(named("ffffffffffffffff")), false));
        std::fs::write(named(&SUM[..16]), "").unwrap();
        assert_eq!((one.here(&home), one.current(&home), one.older(&home).len()), (Some(named(&SUM[..16])), true, 1));
        assert!(!Extra { url: Some("http://ejemplo.test/linea.gz"), ..one }.can());
        let _ = std::fs::remove_dir_all(home);
    }
}
