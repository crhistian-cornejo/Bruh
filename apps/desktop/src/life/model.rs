//! One question to a small model without tools, so nothing written in it can make it act.
use std::{io::{Read, Write}, process::{Command, Stdio}, sync::mpsc, time::Duration};

/// Runs `claude` in an empty folder, with nothing of the environment but who the user is, and gives what it wrote.
pub fn claude(arguments: &[&str], input: &[u8], seconds: u64) -> Option<String> {
    let program = bruh_core::process::find("claude")?;
    struct Place(std::path::PathBuf);
    impl Drop for Place { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
    let place = Place(std::env::temp_dir().join(format!("bruh-{}", bruh_core::model::id())));
    std::fs::create_dir(&place.0).ok()?;
    let mut order: Command = bruh_core::process::order(program);
    order.args(arguments).current_dir(&place.0).env_clear().stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).env("PATH", bruh_core::process::path()).env("NO_COLOR", "1");
    for name in ["HOME", "USER", "USERPROFILE", "USERNAME", "APPDATA", "LOCALAPPDATA", "SystemRoot", "SystemDrive", "ComSpec", "TEMP", "TMP", "PATHEXT"] { if let Some(value) = std::env::var_os(name) { order.env(name, value); } }
    let mut child = order.spawn().ok()?;
    let (mut stdin, mut stdout) = (child.stdin.take()?, child.stdout.take()?);
    let (input, (done, wait)) = (input.to_vec(), mpsc::channel());
    std::thread::spawn(move || { let _ = stdin.write_all(&input); });
    std::thread::spawn(move || { let mut all = String::new(); let _ = stdout.read_to_string(&mut all); let _ = done.send(all); });
    let said = wait.recv_timeout(Duration::from_secs(seconds)).ok();
    let _ = child.kill();
    let _ = child.wait();
    said
}
