//! One small Linux per agent, through Apple's `container`: a virtual machine each, with a kernel of its own.
use crate::Done;
use serde_json::Value;
use std::{fs, io::{BufRead, BufReader, Write}, path::Path, process::{Child, Command, Stdio}, time::{Duration, Instant}};

const FILES: [(&str, &str); 5] = [
    ("Containerfile", include_str!("../image/Containerfile")),
    ("policy.json", include_str!("../image/policy.json")),
    ("start.sh", include_str!("../image/start.sh")),
    ("desk.sh", include_str!("../image/desk.sh")),
    ("hand.py", include_str!("../image/hand.py")),
];
/// Who acts inside, with the group that opens the web to a command.
const SCREEN: &str = "1000:1000";
const TERMINAL: &str = "1001:1001";
const TERMINAL_WEB: &str = "1001:1002";

/// The same in every version of Bruh: with another one, what a computer keeps would be lost.
fn short(what: &str) -> String { format!("{:08x}", what.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))) }
/// A change in its files is another image, so the one of an older Bruh is not used by mistake.
pub fn image() -> String { format!("bruh-computer:{}", short(&FILES.map(|f| f.1).join("\n"))) }

fn tool() -> Option<&'static str> { ["/opt/homebrew/bin/container", "/usr/local/bin/container"].into_iter().find(|p| Path::new(p).exists()) }
/// Only a Mac with Apple's chip can have it.
pub fn possible() -> bool { cfg!(all(target_os = "macos", target_arch = "aarch64")) }
pub fn installed() -> bool { possible() && tool().is_some() }

fn container() -> Command { Command::new(tool().unwrap_or("container")) }
fn run(order: &mut Command) -> Done<String> {
    let out = order.stdin(Stdio::null()).output().map_err(|e| tf!("No se pudo usar container: {why}", why = e))?;
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_owned()) }
}
fn awake() -> bool { run(container().args(["system", "status"])).is_ok() }
/// The service of Apple's, which nobody starts with the Mac.
fn service() -> Done<()> {
    if awake() { return Ok(()); }
    run(container().args(["system", "start", "--enable-kernel-install"])).map(drop)
}
/// The image is made. Looking at a note is enough: asking the service would start it.
pub fn prepared(home: &Path) -> bool { fs::read_to_string(home.join("imagen")).is_ok_and(|kept| kept.trim() == image()) }
/// Makes the image. It downloads a Linux and a browser once. `tell` hears each step.
pub fn prepare(home: &Path, tell: impl Fn(&str)) -> Done<()> {
    service()?;
    let folder = home.join("image");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    for (name, text) in FILES { fs::write(folder.join(name), text).map_err(|e| e.to_string())?; }
    // By default it keeps a drawing on the screen that never ends without a terminal.
    let mut child = container().args(["build", "-t", &image(), "-m", "4G", "--progress", "plain", "-f"]).arg(folder.join("Containerfile")).arg(&folder)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let mut last = String::new();
    for line in BufReader::new(child.stderr.take().ok_or("Sin salida")?).lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()) { tell(&line); last = line; }
    if !child.wait().map_err(|e| e.to_string())?.success() { return Err(last); }
    let note = home.join("imagen");
    // The one before takes two gigabytes and nobody uses it.
    if let Ok(old) = fs::read_to_string(&note) && old.trim() != image() { let _ = run(container().args(["image", "delete", old.trim()])); }
    // What made it is not needed any more either.
    let _ = run(container().args(["builder", "delete", "--force"]));
    fs::write(note, image()).map_err(|e| e.to_string())
}

/// The names of the system are of the whole Mac: those of another home of Bruh, as the one of the tests, are others.
fn family(home: &Path) -> String { format!("bruh-{}-", short(&home.to_string_lossy())) }
/// Turns off what was left on, without waiting: it goes on when Bruh has closed.
pub fn leave(home: &Path) {
    if !installed() || !prepared(home) || !awake() { return; }
    let family = family(home);
    let on: Vec<String> = run(container().args(["list", "--quiet"])).unwrap_or_default().lines().map(|l| l.trim().to_owned()).filter(|l| l.starts_with(&family)).collect();
    if on.is_empty() { return; }
    let _ = container().args(["stop", "--time", "8"]).args(on).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

#[derive(Clone, Debug)]
pub struct Machine { id: String }
impl Machine {
    pub fn new(home: &Path, name: &str) -> Machine {
        // Names come from ids of Bruh, and go in orders: only the plainest letters, and never two for one.
        let plain = (1..=40).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
        Machine { id: format!("{}{}", family(home), if plain { name.to_owned() } else { format!("x{}", short(name)) }) }
    }
    pub fn id(&self) -> &str { &self.id }
    pub fn running(&self) -> bool { run(container().args(["list", "--quiet"])).is_ok_and(|all| all.lines().any(|l| l.trim() == self.id)) }
    /// On, with its screen and browser ready. The files and sessions are in a volume, so the machine itself can be thrown away.
    pub fn up(&self) -> Done<()> {
        service()?;
        if self.running() { return self.ready(); }
        let id = &self.id;
        let _ = run(container().args(["delete", "--force", id]));
        if !run(container().args(["volume", "list", "--quiet"]))?.lines().any(|l| l.trim() == id) { run(container().args(["volume", "create", id]))?; }
        let mut order = container();
        order.args(["run", "--detach", "--name", id, "--cpus", "2", "--memory", "2G", "--shm-size", "512M", "--cap-drop", "ALL"]);
        for cap in ["NET_ADMIN", "SETUID", "SETGID", "SETPCAP", "CHOWN", "DAC_OVERRIDE", "FOWNER"] { order.args(["--cap-add", &format!("CAP_{cap}")]); }
        // No port is published: its screen comes through `container` itself.
        run(order.args(["--volume", &format!("{id}:/home/bruh"), &image()]))?;
        self.ready()
    }
    fn ready(&self) -> Done<()> {
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            let said = self.inside(SCREEN, "/", &["curl", "-sf", "--max-time", "2", "http://127.0.0.1:9222/json/version"], None);
            if said.is_ok() { return Ok(()); }
            if Instant::now() > end { return Err(tf!("La computadora no terminó de encender: {why}", why = said.unwrap_err())); }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    /// Off. What it saved stays.
    pub fn down(&self) -> Done<()> { run(container().args(["stop", "--time", "8", &self.id])).map(drop) }
    /// Its sessions and files too.
    pub fn erase(&self) -> Done<()> {
        service()?;
        let _ = run(container().args(["delete", "--force", &self.id]));
        if !run(container().args(["volume", "list", "--quiet"]))?.lines().any(|l| l.trim() == self.id) { return Ok(()); }
        run(container().args(["volume", "delete", &self.id])).map(drop)
    }

    /// An order for the inside: without privileges, and never with a shell of the Mac in between.
    fn order(&self, who: &str, folder: &str, words: &[&str]) -> Command {
        let mut order = container();
        order.args(["exec", "--interactive", "--user", who, "--workdir", folder]);
        if who == SCREEN { order.args(["--env", "HOME=/home/bruh/browser", "--env", "DISPLAY=:1", "--env", "XAUTHORITY=/run/bruh/xauth"]); } else { order.args(["--env", "HOME=/home/bruh/files"]); }
        order.args([&self.id, "setpriv", "--no-new-privs"]).args(words);
        order
    }
    fn inside(&self, who: &str, folder: &str, words: &[&str], input: Option<&str>) -> Done<String> {
        let mut child = self.order(who, folder, words).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        if let Some(mut pipe) = child.stdin.take() { let _ = pipe.write_all(input.unwrap_or("").as_bytes()); }
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        let (said, wrong) = (String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned());
        if out.status.success() { Ok(said + &wrong) } else { Err(format!("{said}{wrong}(código {})", out.status.code().unwrap_or(-1))) }
    }
    pub fn hand(&self, order: &Value) -> Done<Value> {
        let said = self.inside(SCREEN, "/", &["timeout", "60", "/usr/local/lib/bruh/hand.py"], Some(&order.to_string()))?;
        let answer: Value = serde_json::from_str(said.trim()).map_err(|_| "La computadora no contestó bien".to_owned())?;
        match answer["error"].as_str() { Some(wrong) => Err(wrong.into()), None => Ok(answer) }
    }
    /// A command in its terminal. Only with `web` it reaches the internet, and what it left running there ends with it.
    pub fn shell(&self, command: &str, web: bool) -> Done<String> {
        let who = if web { TERMINAL_WEB } else { TERMINAL };
        let said = self.inside(who, "/home/bruh/files", &["timeout", "--kill-after=5", if web { "300" } else { "120" }, "bash", "-c", command], None);
        if web { let _ = self.inside(who, "/", &["pkill", "-KILL", "-G", "1002"], None); }
        said
    }
    /// The line to its screen.
    pub fn line(&self) -> Done<Child> {
        self.order(SCREEN, "/", &["socat", "-", "TCP:127.0.0.1:5900"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_are_plain_and_of_their_home() {
        let (a, b) = (Path::new("/a"), Path::new("/b"));
        for bad in ["", "-rf", "Ana", "a b", "../x", "a;b", "ñ"] { assert!(Machine::new(a, bad).id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'), "{bad}"); }
        assert_ne!(Machine::new(a, "Ana").id, Machine::new(a, "ana").id);
        assert_ne!(Machine::new(a, "ana").id, Machine::new(b, "ana").id);
        assert!(Machine::new(a, "ana").id.starts_with(&family(a)));
    }
}
