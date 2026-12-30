//! Runs a program and waits for it, with a limit and without ever asking on a terminal.
use crate::Done;
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub struct Ran {
    pub ok: bool,
    pub code: i32,
    pub out: Vec<u8>,
    pub err: String,
}
impl Ran {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.out).trim().to_owned()
    }
    /// What went wrong, in one short piece.
    pub fn why(&self) -> String {
        let all = if self.err.trim().is_empty() { self.text() } else { self.err.trim().to_owned() };
        tail(&all, 600)
    }
}

/// The end of a long text, cut at a character.
pub fn tail(text: &str, most: usize) -> String {
    let count = text.chars().count();
    if count <= most { text.to_owned() } else { format!("…{}", text.chars().skip(count - most).collect::<String>()) }
}

/// Where programs may be when the app does not get the PATH of the shell.
pub fn folders() -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let home = home();
    let own: &[&str] = if cfg!(windows) {
        // Where npm, pnpm, Volta, Scoop and WinGet leave them: an app that was open before does not know the PATH they changed.
        &[".local/bin", "AppData/Roaming/npm", ".bun/bin", ".cargo/bin", "AppData/Local/Programs/OpenAI/Codex/bin", "AppData/Local/pnpm", "AppData/Local/Volta/bin", "scoop/shims", "AppData/Local/Microsoft/WinGet/Links"]
    } else {
        &[".local/bin", ".opencode/bin", ".cursor/bin", ".grok/bin", ".bun/bin", ".npm-global/bin", ".volta/bin", ".asdf/shims", ".local/share/mise/shims", "Library/pnpm", ".local/share/pnpm", ".cargo/bin", "bin"]
    };
    all.extend(own.iter().map(|p| home.join(p)));
    if cfg!(target_os = "macos") {
        all.extend(["/opt/homebrew/bin", "/usr/local/bin", "/Applications/ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS", "/Applications/Codex.app/Contents/Resources", "/usr/bin", "/bin", "/usr/sbin", "/sbin", "/opt/local/bin"].map(PathBuf::from));
    }
    // What was installed with npm under a version manager, the newest first.
    for (base, tail) in [(".nvm/versions/node", "bin"), ("Library/Application Support/fnm/node-versions", "installation/bin"), (".local/share/fnm/node-versions", "installation/bin"),
        // On Windows they are in the folder of the version itself.
        ("AppData/Roaming/nvm", ""), ("AppData/Roaming/fnm/node-versions", "installation")] {
        let Ok(found) = std::fs::read_dir(home.join(base)) else { continue };
        let mut versions: Vec<PathBuf> = found.flatten().map(|e| e.path()).collect();
        versions.sort_by_key(|p| std::cmp::Reverse(p.file_name().and_then(|n| n.to_str()).unwrap_or("").trim_start_matches('v').split('.').map(|n| n.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>()));
        all.extend(versions.into_iter().map(|v| v.join(tail)));
    }
    let mut seen = std::collections::HashSet::new();
    all.retain(|p| !p.as_os_str().is_empty() && seen.insert(p.clone()));
    all
}
pub fn path() -> std::ffi::OsString { std::env::join_paths(folders()).unwrap_or_default() }
pub fn home() -> PathBuf { PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default()) }
/// The program with that name, where it is.
pub fn find(name: &str) -> Option<PathBuf> {
    let ends: &[&str] = if cfg!(windows) { &[".exe", ".cmd"] } else { &[""] };
    folders().into_iter().flat_map(|f| ends.iter().map(move |e| f.join(format!("{name}{e}")))).find(|p| p.is_file())
}
/// One of Bruh's own programs: it goes beside him.
pub fn beside(name: &str) -> Option<PathBuf> {
    let place = std::env::current_exe().ok()?;
    Some(place.parent()?.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))).filter(|p| p.is_file())
}
/// Windows writes a resolved path as `\\\\?\\C:\\…`, and neither git nor most programs take it. Here it goes as everyone writes it.
pub fn plain(path: &Path) -> PathBuf {
    match path.to_str().and_then(|p| p.strip_prefix(r"\\?\")) { Some(p) if p.as_bytes().get(1) == Some(&b':') => PathBuf::from(p), _ => path.to_path_buf() }
}
/// Under a test or a script the real program of a model does not start, wherever it was found: only the made up ones,
/// which are in `fingidos` or in the temporary folder.
pub fn sealed(program: &Path) -> bool {
    use std::sync::OnceLock;
    static SEALED: OnceLock<bool> = OnceLock::new();
    // Cargo names the tests, and only them, with sixteen letters of a hash: `crew-b4d8a3a73134dea8`.
    let test = |p: PathBuf| p.file_stem().and_then(|n| n.to_str()).and_then(|n| n.rsplit_once('-')).is_some_and(|(_, h)| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()));
    *SEALED.get_or_init(|| std::env::var_os("BRUH_SCRIPT").is_some() || std::env::current_exe().is_ok_and(test))
        && program.file_stem().and_then(|n| n.to_str()).is_some_and(|n| n == "agent" || crate::model::Client::ALL.iter().any(|c| c.program() == n))
        && !program.components().any(|c| c.as_os_str() == "fingidos") && !program.starts_with(std::env::temp_dir())
}
/// A program without a window of its own: on Windows each one would open a black console.
pub fn order(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut order = Command::new(if sealed(Path::new(program.as_ref())) { "cerrado-en-pruebas".as_ref() } else { program.as_ref() });
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; order.creation_flags(0x0800_0000); }
    crate::people::dress(Path::new(program.as_ref()), &mut order);
    order
}

pub fn run(program: &str, args: &[&str], folder: &Path, limit: u64) -> Done<Ran> {
    feed(program, args, folder, limit, None, &[])
}

pub fn feed(program: &str, args: &[&str], folder: &Path, limit: u64, input: Option<&[u8]>, env: &[(&str, &str)]) -> Done<Ran> {
    watched(program, args, folder, limit, input, env, &|| false)
}
/// The same, and it ends with all it started as soon as `stop` says so.
pub fn watched(program: &str, args: &[&str], folder: &Path, limit: u64, input: Option<&[u8]>, env: &[(&str, &str)], stop: &dyn Fn() -> bool) -> Done<Ran> {
    overheard(program, args, folder, limit, input, env, stop, |_| {})
}
/// The same, and `hear` is told what it complains of as it comes, in pieces: where git says how far it is.
#[allow(clippy::too_many_arguments)]
pub fn overheard(program: &str, args: &[&str], folder: &Path, limit: u64, input: Option<&[u8]>, env: &[(&str, &str)], stop: &dyn Fn() -> bool, mut hear: impl FnMut(&[u8]) + Send + 'static) -> Done<Ran> {
    let found = if program.contains(['/', '\\']) { None } else { find(program) };
    let mut order = order(found.as_deref().unwrap_or(Path::new(program)));
    // What goes after `cmd /C` is a line as it was written: the usual quoting would break the quotes in it.
    #[cfg(windows)]
    if program == "cmd" { use std::os::windows::process::CommandExt; for arg in args { order.raw_arg(arg); } }
    if !(cfg!(windows) && program == "cmd") { order.args(args.iter().map(|a| plain(Path::new(a)))); }
    order
        .current_dir(plain(folder))
        .env("PATH", path())
        .env("LC_ALL", "C.UTF-8")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1")
        .envs(env.iter().copied())
        .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // A repository that called us must not say where this one is.
    for key in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        if !env.iter().any(|(name, _)| *name == key) {
            order.env_remove(key);
        }
    }
    #[cfg(unix)]
    { use std::os::unix::process::CommandExt; order.process_group(0); }
    let mut child = order.spawn().map_err(|e| tf!("No pude abrir {program}: {e}", program = program, e = e))?;
    if let (Some(mut pipe), Some(input)) = (child.stdin.take(), input) {
        let input = input.to_vec();
        thread::spawn(move || pipe.write_all(&input));
    }
    let (mut out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let reading = thread::spawn(move || { let mut all = Vec::new(); let _ = out.read_to_end(&mut all); all });
    let wrong = thread::spawn(move || {
        let (mut all, mut piece) = (Vec::new(), [0; 4096]);
        loop {
            match err.read(&mut piece) {
                Ok(0) => break,
                Ok(n) => { hear(&piece[..n]); all.extend_from_slice(&piece[..n]); }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        all
    });
    let end = Instant::now() + Duration::from_secs(limit);
    let mut pause = 2;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? { break status; }
        let late = Instant::now() > end;
        if late || stop() {
            crate::hand::end(child.id());
            let _ = child.wait();
            return Err(if late { tf!("{} tardó más de {limit} s y lo detuve.", program.rsplit('/').next().unwrap_or(program), limit = limit) } else { t!("Detenido.").into() });
        }
        thread::sleep(Duration::from_millis(pause));
        pause = (pause * 2).min(40);
    };
    Ok(Ran {
        ok: status.success(),
        code: status.code().unwrap_or(-1),
        out: reading.join().unwrap_or_default(),
        err: String::from_utf8_lossy(&wrong.join().unwrap_or_default()).into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_long_path_of_windows_goes_as_everyone_writes_it() {
        assert_eq!(plain(Path::new(r"\\?\C:\Users\ana")), Path::new(r"C:\Users\ana"));
        assert_eq!(plain(Path::new(r"\\?\UNC\casa\fotos")), Path::new(r"\\?\UNC\casa\fotos"));
        assert_eq!(plain(Path::new("/Users/ana")), Path::new("/Users/ana"));
    }
    #[test]
    fn the_quotes_of_a_check_arrive_whole() {
        let (shell, flag, line) = if cfg!(windows) { ("cmd", "/C", r#"echo "dos palabras"& exit 0"#) } else { ("/bin/sh", "-c", r#"echo '"dos palabras"'"#) };
        assert_eq!(run(shell, &[flag, line], &std::env::temp_dir(), 20).unwrap().text(), r#""dos palabras""#);
    }
}
