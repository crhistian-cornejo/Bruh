//! The user's own shell behind a terminal of its own (`Shell.swift`): a pseudo-terminal on the Mac and ConPTY on Windows.
//! Only what the user types goes into it. What it says comes in a thread of its own, one piece at a time, so a flood of
//! text waits in the shell and not in front of the user.
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[cfg(unix)]
#[path = "shell/unix.rs"]
mod os;
#[cfg(windows)]
#[path = "shell/win.rs"]
mod os;

#[derive(Debug, PartialEq)]
pub enum Heard {
    Bytes(Vec<u8>),
    /// The shell left on its own. Nothing comes after it.
    Ended,
}
/// Answers `false` when nobody listens any more.
pub type Listener = Box<dyn FnMut(Heard) -> bool + Send>;

pub struct Shell { inner: os::Shell }
impl Shell {
    /// The user's shell, in a folder. `None` when the system gave no terminal.
    pub fn start(folder: &Path, columns: u16, rows: u16, heard: impl FnMut(Heard) -> bool + Send + 'static) -> Option<Shell> {
        os::start(&program(), None, folder, columns, rows, &[], Box::new(heard)).map(|inner| Shell { inner })
    }
    /// Another program with its own words, and without what the shell is told about itself: for the tests.
    pub fn run(program: &Path, arguments: &[&str], folder: &Path, columns: u16, rows: u16, heard: impl FnMut(Heard) -> bool + Send + 'static) -> Option<Shell> {
        os::start(program, Some(arguments), folder, columns, rows, &[], Box::new(heard)).map(|inner| Shell { inner })
    }
    pub fn send(&self, bytes: &[u8]) { if !bytes.is_empty() { self.inner.send(bytes) } }
    pub fn resize(&self, columns: u16, rows: u16) { self.inner.resize(columns.max(2), rows.max(1)) }
    pub fn alive(&self) -> bool { self.inner.alive() }
    /// A command is running, not only the shell waiting for one. It asks the system: not for every frame.
    pub fn working(&self) -> bool { self.inner.working() }
    /// Closing the terminal tells the shell and what it was running to leave.
    pub fn stop(&mut self) { self.inner.stop() }
}
impl Drop for Shell { fn drop(&mut self) { self.stop() } }

/// The program that opens: the one of the user on the Mac, PowerShell on Windows.
pub fn program() -> PathBuf { os::program() }

/// The name a command is remembered by, with the answer it came in. Ten bytes of its SHA-256, in hex.
pub fn mark(words: &str) -> String { Sha256::digest(words.as_bytes())[..10].iter().map(|b| format!("{b:02x}")).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, time::{Duration, Instant}};

    /// All it says until `done` likes it, or five seconds.
    fn hear(from: &mpsc::Receiver<Heard>, done: impl Fn(&str, bool) -> bool) -> (String, bool) {
        let (mut text, mut ended, until) = (String::new(), false, Instant::now() + Duration::from_secs(5));
        while !done(&text, ended) {
            let Ok(news) = from.recv_timeout(until.saturating_duration_since(Instant::now())) else { break };
            match news { Heard::Bytes(b) => text.push_str(&String::from_utf8_lossy(&b)), Heard::Ended => ended = true }
        }
        (text, ended)
    }
    fn folder() -> PathBuf { let f = std::env::temp_dir().join(format!("bruh-shell-{}", std::process::id())); std::fs::create_dir_all(&f).unwrap(); f }
    fn teller() -> (impl FnMut(Heard) -> bool + Send + 'static, mpsc::Receiver<Heard>) { let (to, from) = mpsc::channel(); (move |news| to.send(news).is_ok(), from) }

    #[test]
    fn the_mark_is_that_of_swift() { assert_eq!(mark("abc"), "ba7816bf8f01cfea4141"); }

    #[cfg(unix)]
    #[test]
    fn a_program_runs_in_its_folder_and_on_a_terminal() {
        let folder = folder();
        let (heard, from) = teller();
        let shell = Shell::run(Path::new("/bin/sh"), &["sh", "-c", "pwd; stty size; test -t 0 && echo es-terminal; echo $TERM"], &folder, 91, 33, heard).unwrap();
        let (text, ended) = hear(&from, |_, ended| ended);
        assert!(ended, "{text:?}");
        assert!(text.contains(folder.file_name().unwrap().to_str().unwrap()) && text.contains("33 91") && text.contains("es-terminal") && text.contains("xterm-256color"), "{text:?}");
        assert!(!shell.alive() && !shell.working());
    }
    #[cfg(unix)]
    #[test]
    fn what_is_typed_arrives_and_a_running_command_shows() {
        let (heard, from) = teller();
        let mut shell = Shell::run(Path::new("/bin/sh"), &["sh", "-i"], &folder(), 80, 24, heard).unwrap();
        assert!(shell.alive());
        shell.send(b"echo ho$((40+2))la\r");
        // Not until it asks again: what is typed before that, /bin/sh sometimes answers with the size it had.
        let (text, _) = hear(&from, |t, _| t.split_once("ho42la").is_some_and(|(_, after)| after.contains("$ ")));
        assert!(text.contains("ho42la"), "{text:?}");
        shell.resize(100, 40);
        shell.send(b"stty size; sleep 30\r");
        let (text, _) = hear(&from, |t, _| t.contains("40 100"));
        assert!(text.contains("40 100"), "{text:?}");
        let until = Instant::now() + Duration::from_secs(2);
        while !shell.working() && Instant::now() < until { std::thread::sleep(Duration::from_millis(20)); }
        assert!(shell.working(), "the sleep is in front");
        shell.stop();
        assert!(!shell.alive() && !shell.working());
    }
    #[cfg(unix)]
    #[test]
    fn a_login_shell_says_how_each_command_ended() {
        let (heard, from) = teller();
        // The zsh of the system, with nobody's settings: HOME is the empty folder of the test.
        let home = folder();
        let mut shell = Shell { inner: os::start(Path::new("/bin/zsh"), None, &home, 80, 24, &[("HOME", home.to_str().unwrap())], Box::new(heard)).unwrap() };
        // It says it at its first prompt too, with whatever the settings of the system left behind.
        let (text, _) = hear(&from, |t, _| t.contains("\x1b]133;D;"));
        assert!(text.contains("\x1b]133;D;"), "{text:?}");
        shell.send(b"true\r");
        let (text, _) = hear(&from, |t, _| t.contains("\x1b]133;D;0\x07"));
        assert!(text.contains("\x1b]133;D;0\x07"), "{text:?}");
        shell.send(b"false\r");
        let (text, _) = hear(&from, |t, _| t.contains("\x1b]133;D;1\x07"));
        assert!(text.contains("\x1b]133;D;1\x07"), "{text:?}");
        shell.stop();
        assert!(!shell.alive());
    }
    #[cfg(windows)]
    #[test]
    fn what_is_typed_arrives() {
        let (heard, from) = teller();
        let mut shell = Shell::start(&folder(), 80, 24, heard).unwrap();
        shell.send(b"echo ho\"\"la\r");
        let (text, _) = hear(&from, |t, _| t.contains("hola"));
        assert!(text.contains("hola"), "{text:?}");
        shell.stop();
        assert!(!shell.alive());
    }
}
