//! Google Flow, through the connector the user has in his folder (`~/flow-mcp`): it drives Flow's own page, in a Chrome of its
//! own where he signed in, and this only talks to it. Google gives no public way in, so it is off until the user turns it on.
pub mod chrome;
use crate::{Done, hand::Hand, process};
use serde_json::{Value, json};
use std::{ffi::OsString, io::{BufRead, BufReader, Write}, path::PathBuf, process::{Child, ChildStdin, Command, Stdio}, sync::mpsc::{self, Receiver, RecvTimeoutError}, time::{Duration, Instant}};

/// One picture or one clip.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub video: bool, pub prompt: String, pub ratio: String, pub seconds: u32, pub quality: Option<String>,
    pub first: Option<String>, pub last: Option<String>,
    /// Flow takes these or the frames, never both.
    pub looks: Vec<String>,
}
impl Scene {
    /// What it may spend. A picture costs nothing, so with zero it stops if that ever changes.
    pub fn price(&self) -> u32 { if self.video { price(self.seconds, self.quality.as_deref()) } else { 0 } }
    fn asked(&self) -> Value {
        // No second try by itself: each one is paid.
        let mut all = json!({"prompt": self.prompt, "type": if self.video { "video" } else { "image" }, "max_credits": self.price(), "variants": 1, "retries": 0});
        if !self.video || ["16:9", "9:16"].contains(&self.ratio.as_str()) { all["aspect_ratio"] = json!(self.ratio); }
        if self.video { all["duration"] = json!(long(self.seconds)); all["resolution"] = json!(size(self.quality.as_deref())); }
        if let Some(first) = &self.first { all["first_frame"] = json!(first); if let Some(last) = &self.last { all["last_frame"] = json!(last); } }
        else if !self.looks.is_empty() { all["reference_images"] = json!(self.looks); }
        all
    }
}
fn long(seconds: u32) -> u32 { seconds.clamp(3, 15) }
/// Its small one is 360p. The canvas calls the quick draft 480p, which is the one of Grok: asked as it is, it came out big and at three times the price.
fn size(quality: Option<&str>) -> &'static str { if matches!(quality, Some("360p" | "480p")) { "360p" } else { "720p" } }
/// What Flow asks for a clip: by the second, double for the ones over ten, and a third when it is small.
pub fn price(seconds: u32, quality: Option<&str>) -> u32 {
    let (each, long) = (if size(quality) == "360p" { 1 } else { 3 }, long(seconds));
    long.min(10) * each + long.saturating_sub(10) * each * 2
}

/// How the connector is started. The tests start another.
#[derive(Clone, Debug)]
pub struct Server {
    pub program: PathBuf, pub args: Vec<OsString>,
    /// Where the real one is, whose Chrome is Bruh's to start.
    pub folder: Option<PathBuf>,
}
impl Server {
    pub fn own() -> Option<Server> {
        let script = process::home().join("flow-mcp/dist/index.js");
        script.is_file().then(|| process::find("node")).flatten().map(|program| Server { program, args: vec![script.into()], folder: Some(process::home().join("flow-mcp")) })
    }
}

struct Line<'a> { child: Child, input: ChildStdin, told: Receiver<Value>, count: u64, hand: &'a Hand }
impl Drop for Line<'_> { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }
fn broken() -> String { t!("El conector de Flow no respondió. Vuelve a intentarlo.").into() }
fn stopped() -> String { t!("Cancelado").into() }
impl Line<'_> {
    fn open<'a>(server: &Server, hand: &'a Hand) -> Done<Line<'a>> {
        let mut command = Command::new(&server.program);
        command.args(&server.args).env("PATH", process::path()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        // Nothing of Bruh's own goes to it.
        for (key, _) in std::env::vars_os() { let name = key.to_string_lossy().to_uppercase(); if name.ends_with("_API_KEY") || name.ends_with("_TOKEN") || name.ends_with("_SECRET") { command.env_remove(&key); } }
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        let mut child = command.spawn().map_err(|_| broken())?;
        let (input, output) = (child.stdin.take().ok_or_else(broken)?, child.stdout.take().ok_or_else(broken)?);
        let (tell, told) = mpsc::channel();
        std::thread::spawn(move || for line in BufReader::new(output).lines() {
            let Ok(line) = line else { break };
            if let Ok(value) = serde_json::from_str::<Value>(&line) { if tell.send(value).is_err() { break; } }
        });
        let mut line = Line { child, input, told, count: 0, hand };
        line.ask("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "Bruh", "version": env!("CARGO_PKG_VERSION")}}), 90)?;
        line.write(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        Ok(line)
    }
    fn write(&mut self, packet: &Value) -> Done<()> { writeln!(self.input, "{packet}").and_then(|_| self.input.flush()).map_err(|_| broken()) }
    fn send(&mut self, method: &str, params: Value) -> Done<u64> { self.count += 1; let id = self.count; self.write(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?; Ok(id) }
    fn ask(&mut self, method: &str, params: Value, limit: u64) -> Done<Value> {
        let id = self.send(method, params)?;
        let end = Instant::now() + Duration::from_secs(limit);
        loop {
            if self.hand.stopped() { return Err(stopped()); }
            match self.told.recv_timeout(Duration::from_millis(200)) {
                Ok(mut said) if said["id"] == id => return if said["result"].is_object() { Ok(said["result"].take()) } else { Err(broken()) },
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) if Instant::now() < end => {}
                Err(_) => return Err(broken()),
            }
        }
    }
    fn tool(&mut self, name: &str, with: Value) -> Done<Value> {
        let said = self.ask("tools/call", json!({"name": name, "arguments": with}), 90)?;
        let words = said["content"][0]["text"].as_str().unwrap_or("");
        let data: Value = serde_json::from_str(words).unwrap_or(Value::Null);
        if let Some(why) = data["error"].as_str() { return Err(refused(why)); }
        // Its own checks of what it is given answer in plain words.
        if said["isError"] == true || !data.is_object() { return Err(refused(words)); }
        Ok(data)
    }
    fn state(&mut self, whole: bool) -> Done<Value> { Ok(self.tool("flow_status", json!({"detailed": whole}))?["flow"].take()) }
}
/// Why it did not go, in words the user can act on.
fn refused(why: &str) -> String {
    let link = regex::Regex::new(r"https?://\S+").unwrap().replace_all(why, "").trim().to_owned();
    let price = regex::Regex::new(r"quotes (\d+) credits.*max_credits=(\d+)").unwrap();
    if let Some(c) = price.captures(&link) { return tf!("Flow pide {n} créditos y el límite era {most}. No se generó nada.", n = &c[1], most = &c[2]); }
    if link.contains("Chrome not found") { return t!("Flow necesita Google Chrome instalado.").into(); }
    if link.contains("Timeout") && (link.contains("exceeded") || link.contains("Call log")) { return t!("La página de Flow no respondió. Vuelve a intentarlo.").into(); }
    if link.is_empty() { broken() } else { tf!("Flow no pudo terminar: {why}", why = link.chars().take(240).collect::<String>()) }
}
/// Without a session its window is shown, the one time it is needed: nobody signs in for the user.
fn signed(state: &Value, server: &Server) -> Done<()> {
    if state["signedIn"] == true { return Ok(()); }
    if server.folder.is_some() && !chrome::show() { return Err(t!("Flow perdió su sesión y otro programa tiene abierto su navegador. Ciérralo y vuelve a intentarlo.").into()); }
    Err(t!("Inicia sesión en Google en la ventana que se abrió y vuelve a intentarlo: después Flow trabaja sin ventana.").into())
}
/// Flow only makes things inside a project: the tab the connector will drive is left in Bruh's. With no title it only looks whether
/// there is a session, and opens the window to begin one when there is none.
fn project(title: &str, server: &Server, hand: &Hand) -> Done<()> {
    let Some(folder) = &server.folder else { return Ok(()) };
    let (program, folder, port) = (server.program.to_string_lossy(), folder.to_string_lossy(), chrome::port().to_string());
    let ran = process::watched(&program, &["--input-type=module", "-", &folder, &port, title], std::path::Path::new(folder.as_ref()), 110, Some(include_bytes!("flow/project.mjs")), &[], &|| hand.stopped())?;
    if hand.stopped() { return Err(stopped()); }
    let said: Value = serde_json::from_str(ran.text().lines().last().unwrap_or("")).unwrap_or(Value::Null);
    if said["signed"] == false { return signed(&json!({"signedIn": false}), server); }
    if said["project"].is_string() || title.is_empty() && said["signed"] == true { return Ok(()); }
    Err(said["error"].as_str().map_or_else(|| t!("Flow no abrió un proyecto. Vuelve a intentarlo.").into(), refused))
}

/// Whether it is ready, with the credits left when it says them.
pub fn check(server: &Server) -> Done<Option<u64>> {
    let hand = Hand::default();
    let _using = chrome::Using::new();
    if server.folder.is_some() { chrome::ready()?; }
    project("", server, &hand)?;
    let state = Line::open(server, &hand)?.state(true)?;
    signed(&state, server)?;
    Ok(state["credits_remaining"].as_u64())
}
/// Makes it and gives the file. It waits for as long as Flow takes, up to a quarter of an hour.
pub fn make(scene: &Scene, server: &Server, hand: &Hand) -> Done<PathBuf> {
    let _using = chrome::Using::new();
    if server.folder.is_some() { chrome::ready()?; }
    project("Bruh", server, hand)?;
    let mut line = Line::open(server, hand)?;
    let mut state = line.state(false)?;
    signed(&state, server)?;
    if state["inProject"] != true {
        // The connector's own way, for when it knows Flow's page better than this.
        line.tool("flow_new_project", json!({"title": "Bruh"}))?;
        for _ in 0..8 { state = line.state(false)?; if state["inProject"] == true { break; } std::thread::sleep(Duration::from_secs(2)); }
        if state["inProject"] != true { return Err(t!("Flow no abrió un proyecto. Vuelve a intentarlo.").into()); }
    }
    let job = line.tool("flow_generate", json!({"project": "Bruh", "scenes": [scene.asked()]}))?["jobs"][0]["id"].as_str().map(str::to_owned).ok_or_else(broken)?;
    let end = Instant::now() + Duration::from_secs(960);
    while Instant::now() < end {
        let mut said = match line.tool("flow_wait", json!({"job_ids": [job], "timeout_seconds": 35})) {
            Ok(said) => said,
            Err(why) => {
                // The queue may live in another program: what has not begun is taken out of it, so that nothing is spent.
                if hand.stopped() { let _ = line.send("tools/call", json!({"name": "flow_cancel", "arguments": {"job_id": job}})); let _ = line.told.recv_timeout(Duration::from_secs(2)); }
                return Err(why);
            }
        };
        if said["finished"] != true { continue; }
        let one = said["jobs"].as_array_mut().and_then(|all| all.iter_mut().find(|j| j["id"] == job.as_str()).map(Value::take)).ok_or_else(broken)?;
        if let Some(why) = one["error"].as_str().filter(|w| !w.is_empty()) { return Err(refused(why)); }
        return one["files"][0].as_str().map(PathBuf::from).filter(|f| one["status"] == "done" && f.is_file()).ok_or_else(|| t!("Flow no entregó el archivo. Míralo en su página antes de repetirlo.").into());
    }
    Err(t!("Tardó demasiado").into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_clip_costs_by_the_second() {
        assert_eq!([(10, None), (15, None), (6, Some("360p")), (1, None), (12, Some("480p"))].map(|(s, q)| price(s, q)), [30, 60, 6, 9, 14]);
        let clip = Scene { video: true, seconds: 10, ratio: "16:9".into(), first: Some("/a.png".into()), looks: vec!["/b.png".into()], ..Scene::default() };
        let asked = clip.asked();
        assert_eq!((asked["max_credits"].as_u64(), asked["first_frame"].as_str(), asked["reference_images"].is_null(), asked["retries"].as_u64()), (Some(30), Some("/a.png"), true, Some(0)));
        assert_eq!(Scene { video: false, ratio: "4:5".into(), ..clip }.asked()["max_credits"], 0);
    }
    #[test]
    fn why_not_is_said_in_plain_words() {
        assert!(refused("Flow quotes 60 credits, over max_credits=30").contains("60") && refused("").contains("conector"));
        assert!(!refused("Failed: see https://flow.google.com/x now").contains("http"));
    }
}
