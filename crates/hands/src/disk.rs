//! In what the disk is used, measured by groups the user knows.
use crate::files::home;
use crate::platform::Platform;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Part {
    pub name: String,
    pub bytes: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DiskReport {
    pub name: String,
    pub total: u64,
    pub free: u64,
    pub parts: Vec<Part>,
}
const LITTLE: u64 = 50_000_000;
impl DiskReport {
    /// The measured groups plus whatever they do not explain, from larger to smaller.
    pub fn make(name: &str, total: u64, free: u64, measured: Vec<Part>) -> Self {
        let used = total.saturating_sub(free);
        let mut parts: Vec<Part> = measured.into_iter().filter(|p| p.bytes > LITTLE).collect();
        let sum: u64 = parts.iter().map(|p| p.bytes).sum();
        // Copies that share their blocks count twice, so the groups can add up to more than what is used.
        if sum > used {
            parts.iter_mut().for_each(|p| p.bytes = (p.bytes as f64 * used as f64 / sum as f64) as u64);
        }
        parts.sort_by_key(|p| std::cmp::Reverse(p.bytes));
        if used.saturating_sub(sum) > LITTLE {
            parts.push(Part { name: t!("Otros datos").into(), bytes: used - sum });
        }
        Self { name: name.into(), total, free, parts }
    }
    pub(crate) fn now(os: &dyn Platform) -> Result<Self, String> {
        let (name, total, free) = os.disk().ok_or("El sistema no dio los datos del disco.")?;
        let (home, end) = (home(), Instant::now() + Duration::from_secs(25));
        let at = |paths: &[&str]| paths.iter().map(|p| home.join(p)).collect::<Vec<_>>();
        let groups: Vec<(&str, Vec<PathBuf>)> = if cfg!(windows) {
            let place = |name: &str| std::env::var_os(name).map(PathBuf::from);
            vec![
                (
                    t!("Aplicaciones"),
                    ["ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(|n| place(n)).chain(at(&["AppData/Local/Programs"])).collect(),
                ),
                (t!("Documentos"), at(&["Documents", "Desktop"])),
                (t!("Descargas"), at(&["Downloads"])),
                (t!("Música"), at(&["Music"])),
                (t!("Vídeos"), at(&["Videos"])),
                (t!("Fotos"), at(&["Pictures"])),
                ("OneDrive", place("OneDrive").into_iter().collect()),
                (t!("Temporales"), at(&["AppData/Local/Temp"])),
                ("Windows", place("SystemRoot").into_iter().collect()),
            ]
        } else {
            let mut apps = at(&["Applications"]);
            apps.push("/Applications".into());
            let mut work = at(&["Developer", "Library/Developer"]);
            work.extend(["/Library/Developer".into(), "/opt/homebrew".into()]);
            // The private folders of other apps are left out: macOS would ask for each one.
            vec![
                (t!("Aplicaciones"), apps),
                (t!("Documentos"), at(&["Documents", "Desktop"])),
                (t!("Descargas"), at(&["Downloads"])),
                (t!("Música"), at(&["Music"])),
                (t!("Vídeos"), at(&["Movies"])),
                ("iCloud Drive", at(&["Library/Mobile Documents/com~apple~CloudDocs"])),
                (t!("Desarrollo"), work),
                (t!("Cachés"), at(&["Library/Caches"])),
                (t!("Extras macOS"), vec!["/System/Library/AssetsV2".into()]),
            ]
        };
        let mut measured: Vec<Part> = std::thread::scope(|s| {
            let all: Vec<_> = groups.iter().map(|(name, places)| (name, s.spawn(move || places.iter().map(|p| measure(p, end)).sum()))).collect();
            all.into_iter().map(|(name, work)| Part { name: name.to_string(), bytes: work.join().unwrap_or(0) }).collect()
        });
        measured.push(Part { name: "macOS".into(), bytes: os.taken() });
        Ok(Self::make(&name, total, free, measured))
    }
    /// What the model reads. The user already sees the rest.
    pub fn summary(&self) -> String {
        let parts: Vec<String> = self.parts.iter().map(|p| format!("{} {}", p.name, size(p.bytes))).collect();
        format!(
            "Disco {}: {} libres de {}. {}. El usuario ya ve el gráfico con todo esto: responde en una o dos frases, sin repetir la lista.",
            self.name,
            size(self.free),
            size(self.total),
            parts.join(", ")
        )
    }
}
fn point() -> &'static str {
    if bruh_lang::now() == bruh_lang::Lang::Es { "," } else { "." }
}
pub fn size(bytes: u64) -> String {
    let gb = bytes as f64 / 1e9;
    match gb {
        _ if gb >= 1000.0 => format!("{:.2} TB", gb / 1000.0).replace('.', point()),
        _ if gb >= 10.0 => format!("{} GB", gb.round()),
        _ if gb >= 1.0 => format!("{gb:.1} GB").replace('.', point()),
        _ => format!("{} MB", (gb * 1000.0).round()),
    }
}
/// The space a folder takes on this disk. It does not enter other volumes nor follow links.
fn measure(folder: &Path, end: Instant) -> u64 {
    let Ok(root) = std::fs::symlink_metadata(folder) else { return 0 };
    let (mut bytes, mut queue) = (0, vec![folder.to_path_buf()]);
    while let Some(folder) = queue.pop() {
        if Instant::now() > end {
            break;
        }
        for item in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let Ok(facts) = item.metadata() else { continue };
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                if facts.dev() != root.dev() {
                    continue;
                }
                bytes += facts.blocks() * 512;
            }
            #[cfg(windows)]
            {
                // What only lives in OneDrive takes nothing here.
                use std::os::windows::fs::MetadataExt;
                let _ = &root;
                if facts.file_attributes() & (0x1000 | 0x40_0000) == 0 {
                    bytes += facts.len();
                }
            }
            if facts.is_dir() {
                queue.push(item.path());
            }
        }
    }
    bytes
}
