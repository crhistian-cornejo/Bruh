//! Other programs, run without a window, with a limit of time and without anything to read.
use std::{io::Read, path::Path, process::{Child, Command, Stdio}, sync::{Arc, Mutex}, time::Duration};

pub(crate) fn hidden(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(command, 0x0800_0000);
    command
}

/// Ends a program when its time is over or when this is dropped.
pub(crate) struct Leash(pub Arc<Mutex<Child>>);
impl Leash {
    pub fn new(child: Child, seconds: f64) -> Self {
        let child = Arc::new(Mutex::new(child));
        let weak = Arc::downgrade(&child);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs_f64(seconds));
            if let Some(child) = weak.upgrade() { let _ = child.lock().unwrap().kill(); }
        });
        Self(child)
    }
}
impl Drop for Leash { fn drop(&mut self) { let mut child = self.0.lock().unwrap(); let _ = child.kill(); let _ = child.wait(); } }

/// What it wrote, and whether it ended well.
pub(crate) fn run(program: impl AsRef<Path>, arguments: &[&str], seconds: f64) -> (bool, String) {
    let mut command = Command::new(program.as_ref());
    command.args(arguments).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let Ok(mut child) = hidden(&mut command).spawn() else { return (false, String::new()) };
    let (Some(mut out), Some(mut err)) = (child.stdout.take(), child.stderr.take()) else { return (false, String::new()) };
    let leash = Leash::new(child, seconds);
    let complaint = std::thread::spawn(move || { let mut text = vec![]; let _ = err.read_to_end(&mut text); text });
    let mut text = vec![];
    let _ = out.read_to_end(&mut text);
    text.extend(complaint.join().unwrap_or_default());
    // Its output is closed, so it is about to end. The lock is let go between looks, so its time can still run out.
    let done = loop {
        match leash.0.lock().unwrap().try_wait() { Ok(None) => {} Ok(Some(status)) => break status.success(), Err(_) => break false }
        std::thread::sleep(Duration::from_millis(5));
    };
    (done, String::from_utf8_lossy(&text).trim().into())
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(unix)]
    fn with_a_limit() {
        assert_eq!(super::run("/bin/echo", &["hola"], 5.0), (true, "hola".into()));
        let start = std::time::Instant::now();
        assert!(!super::run("/bin/sleep", &["20"], 0.2).0 && start.elapsed().as_secs() < 5);
        assert_eq!(super::run("/no/existe", &[], 1.0), (false, String::new()));
    }
}
