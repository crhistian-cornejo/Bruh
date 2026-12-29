//! Bruh's own line to WhatsApp: a small program beside him holds it open, as one more linked device, and nothing of WhatsApp's app or of
//! a browser is opened. It talks in lines of JSON; the messages stay in a folder of Bruh's, with the shape the inbox already reads.
//! Without a link made by the user nothing starts and nothing is asked of WhatsApp.
use bruh_core::{extra::WHATSAPP, inbox::local, process};
use serde_json::{Value, json};
use std::{collections::HashMap, io::{BufRead, BufReader, Write}, path::{Path, PathBuf}, process::{Child, ChildStdin, Stdio}, sync::{Arc, Mutex, MutexGuard, OnceLock, mpsc}, time::{Duration, Instant}};

use crate::Done;

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// The program of the line on its way, in hundredths.
    Bringing(u64),
    /// The squares to read with the phone, and how many seconds they are good for.
    Code(String, u64),
    /// Nobody read them in time.
    Late,
    Linked,
    Online,
    Offline,
    /// The history on its way, in hundredths.
    Loading(u64),
    /// Something of the messages is new.
    Changed,
    /// A file that WhatsApp no longer has: the chat and the message.
    Missing(String, String),
    /// One of those being sent is among the messages, and then whether it left.
    Kept(u64, usize), Sent(u64, Done<()>),
    /// What was asked to be done with some chats, and whether WhatsApp did it.
    Acted(u64, Done<()>),
    /// The link is over, from here or from the phone.
    Out,
    Failed(String),
}

#[derive(Default)]
struct State {
    child: Option<Child>, input: Option<ChildStdin>,
    /// Whether it has to be there, and which start this is: what an older one says at its end counts for nothing.
    wanted: bool, turn: u64,
    online: bool, tries: u32, sent: u64,
    waits: HashMap<u64, mpsc::Sender<Done<()>>>,
    /// The conversations in sight, told again to one that has just started.
    open: Vec<String>,
}
/// Where its program is, and how to bring it when it is not here.
pub struct Place { pub here: Box<dyn Fn() -> Option<PathBuf> + Send + Sync>, pub bring: Box<dyn Fn(&dyn Fn(u64)) -> Done<()> + Send + Sync> }
pub struct Line { program: Place, folder: PathBuf, hear: Box<dyn Fn(News) + Send + Sync>, state: Mutex<State> }

impl Line {
    pub fn new(program: Place, folder: PathBuf, hear: impl Fn(News) + Send + Sync + 'static) -> Arc<Line> {
        let line = Arc::new(Line { program, folder, hear: Box::new(hear), state: Mutex::default() });
        line.known();
        line
    }
    fn keep(&self) -> MutexGuard<'_, State> { self.state.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn linked(&self) -> bool { self.folder.join("vinculado").exists() }
    fn known(&self) { local::line(self.linked().then(|| self.folder.join("ChatStorage.sqlite"))); }
    pub fn online(&self) -> bool { self.keep().online }

    /// Opens it if there is a link; with `link`, to make one.
    pub fn start(self: &Arc<Self>, link: bool) -> Done<()> {
        if !link && !self.linked() { return Ok(()); }
        let turn = { let mut s = self.keep(); s.wanted = true; s.turn };
        if link && (self.program.here)().is_none() {
            // Who links it is looking at how much is left.
            let same = || { let s = self.keep(); s.wanted && s.turn == turn };
            let brought = (self.program.bring)(&|part| if same() { (self.hear)(News::Bringing(part)) });
            // Nobody is waiting for the one that was given up, nor for why it failed.
            if !same() { return Ok(()); }
            brought.inspect_err(|_| self.keep().wanted = false)?;
        } else if !link { self.freshen(turn); if (self.program.here)().is_none() { return Ok(()); } }
        let mut s = self.keep();
        // Who changed their mind while it came has it for the next time.
        if !s.wanted || s.turn != turn { return Ok(()); }
        if s.child.is_none() { self.spawn(&mut s)?; }
        drop(s);
        if link { self.tell(&json!({"do": "link"}))?; }
        Ok(())
    }
    /// Who was linked before goes on being it: what a new Bruh wants comes by itself, and with nothing here the line opens when it comes.
    fn freshen(self: &Arc<Self>, turn: u64) {
        let me = self.clone();
        std::thread::spawn(move || {
            let missing = (me.program.here)().is_none();
            let mut pause = 4;
            while (me.program.bring)(&|_| {}).is_err() {
                // One that is here already is brought up to date another day.
                if !missing { return; }
                std::thread::sleep(Duration::from_secs(pause));
                pause = (pause * 2).min(300);
                let s = me.keep();
                if !s.wanted || s.turn != turn { return; }
            }
            let mut s = me.keep();
            if missing && s.wanted && s.turn == turn && s.child.is_none() && let Err(why) = me.spawn(&mut s) { drop(s); (me.hear)(News::Failed(why)); }
        });
    }
    fn spawn(self: &Arc<Self>, s: &mut State) -> Done<()> {
        let missing = || t!("No encontré el programa de WhatsApp de Bruh. Vuelve a instalar Bruh.").to_owned();
        let mut child = process::order(&(self.program.here)().ok_or_else(missing)?).arg(&self.folder).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| missing())?;
        s.input = child.stdin.take();
        let out = child.stdout.take();
        s.child = Some(child);
        s.turn += 1;
        let (turn, me) = (s.turn, self.clone());
        std::thread::spawn(move || {
            for line in BufReader::new(out.expect("piped")).lines() { let Ok(line) = line else { break }; if let Ok(said) = serde_json::from_str::<Value>(&line) { me.heard(&said); } }
            me.ended(turn);
        });
        if !s.open.is_empty() { let open = json!({"do": "open", "chats": s.open}); if let Some(i) = s.input.as_mut() { let _ = writeln!(i, "{open}"); } }
        Ok(())
    }
    /// It closed: with a link it is opened again, each time a little later, up to a minute.
    fn ended(self: &Arc<Self>, turn: u64) {
        let mut s = self.keep();
        if s.turn != turn { return; }
        if let Some(mut child) = s.child.take() { let _ = child.wait(); }
        (s.input, s.online) = (None, false);
        for (_, wait) in s.waits.drain() { let _ = wait.send(Err(t!("Se cortó la conexión con WhatsApp.").into())); }
        let again = s.wanted && self.linked();
        if !again { s.wanted = false; return; }
        s.tries += 1;
        let pause = Duration::from_secs(1 << s.tries.min(6)).min(Duration::from_secs(60));
        drop(s);
        (self.hear)(News::Offline);
        std::thread::sleep(pause);
        let mut s = self.keep();
        if s.wanted && s.turn == turn && s.child.is_none() && let Err(why) = self.spawn(&mut s) { drop(s); (self.hear)(News::Failed(why)); }
    }
    fn heard(&self, said: &Value) {
        let text = |key: &str| said[key].as_str().unwrap_or("").to_owned();
        let news = match said["is"].as_str().unwrap_or("") {
            "code" => News::Code(text("code"), said["seconds"].as_u64().unwrap_or(20)),
            "late" => News::Late,
            "linked" => { self.known(); News::Linked }
            "online" => { let mut s = self.keep(); (s.online, s.tries) = (true, 0); News::Online }
            "offline" => { self.keep().online = false; News::Offline }
            "loading" => News::Loading(said["part"].as_u64().unwrap_or(0).min(100)),
            "changed" => News::Changed,
            "missing" => News::Missing(text("chat"), text("id")),
            "kept" => News::Kept(said["ref"].as_u64().unwrap_or(0), said["n"].as_u64().unwrap_or(0) as usize),
            "sent" => {
                let (of, done) = (said["ref"].as_u64().unwrap_or(0), if said["ok"] == true { Ok(()) } else { Err(tf!("WhatsApp no lo envió: {why}", why = text("why"))) });
                if let Some(wait) = self.keep().waits.remove(&of) { let _ = wait.send(done.clone()); }
                News::Sent(of, done)
            }
            "acted" => {
                let (of, done) = (said["ref"].as_u64().unwrap_or(0), if said["ok"] == true { Ok(()) } else { Err(tf!("WhatsApp no pudo hacerlo: {why}", why = text("why"))) });
                if let Some(wait) = self.keep().waits.remove(&of) { let _ = wait.send(done.clone()); }
                News::Acted(of, done)
            }
            "out" => { self.keep().wanted = false; self.known(); News::Out }
            // Trying again would only make it worse.
            "old" => { self.keep().wanted = false; News::Failed(t!("WhatsApp pide una versión más nueva de Bruh.").into()) }
            "banned" => { self.keep().wanted = false; News::Failed(t!("WhatsApp bloqueó tu cuenta por un tiempo. Míralo en el teléfono.").into()) }
            "failed" => News::Failed(text("why")),
            _ => return,
        };
        (self.hear)(news);
    }
    fn tell(&self, what: &Value) -> Done<()> {
        let mut s = self.keep();
        let input = s.input.as_mut().ok_or(t!("WhatsApp no está conectado."))?;
        writeln!(input, "{what}").and_then(|_| input.flush()).map_err(|_| t!("WhatsApp no está conectado.").to_owned())
    }

    /// The conversations in sight: what comes to them is read, and their files are brought.
    pub fn look(&self, chats: Vec<String>) {
        { let mut s = self.keep(); if s.open == chats { return; } s.open = chats.clone(); }
        let _ = self.tell(&json!({"do": "open", "chats": chats}));
    }
    pub fn fetch(&self, chat: &str, id: &str) -> Done<()> { self.tell(&json!({"do": "fetch", "chats": [chat], "id": id})) }
    /// Sends it and gives the number its news will carry.
    /// `reply`: the message it answers.
    pub fn send(&self, chat: &str, words: &str, files: &[PathBuf], reply: Option<&str>) -> Done<u64> { self.go(chat, words, files, reply, None) }
    fn go(&self, chat: &str, words: &str, files: &[PathBuf], reply: Option<&str>, wait: Option<mpsc::Sender<Done<()>>>) -> Done<u64> {
        let of = { let mut s = self.keep(); s.sent += 1; let of = s.sent; if let Some(wait) = wait { s.waits.insert(of, wait); } of };
        let files: Vec<_> = files.iter().map(|f| f.to_string_lossy()).collect();
        self.tell(&json!({"do": "send", "chats": [chat], "text": words, "files": files, "reply": reply, "ref": of})).inspect_err(|_| { self.keep().waits.remove(&of); })?;
        Ok(of)
    }
    /// Sends it and waits until it is known that it left.
    pub fn deliver(&self, number: &str, words: &str) -> Done<()> {
        let (tell, told) = mpsc::channel();
        self.go(&format!("{number}@s.whatsapp.net"), words, &[], None, Some(tell))?;
        told.recv_timeout(Duration::from_secs(40)).unwrap_or_else(|_| Err(t!("No pude comprobar que WhatsApp lo enviara.").into()))
    }
    /// Puts chats in the archive, or takes them out. This and the three below wait until WhatsApp answers.
    pub fn archive(&self, chats: &[String], archived: bool) -> Done<()> { self.act("archive", chats, Some(("archived", json!(archived)))) }
    /// Deletes them in every device of the user, with their files.
    pub fn delete_chat(&self, chats: &[String]) -> Done<()> { self.act("delete", chats, None) }
    pub fn mute(&self, chats: &[String], muted: bool) -> Done<()> { self.act("mute", chats, Some(("muted", json!(muted)))) }
    pub fn block(&self, chats: &[String]) -> Done<()> { self.act("block", chats, None) }
    fn act(&self, command: &str, chats: &[String], extra: Option<(&str, Value)>) -> Done<()> {
        let (tell, told) = mpsc::channel();
        let of = { let mut s = self.keep(); s.sent += 1; let of = s.sent; s.waits.insert(of, tell); of };
        let mut what = json!({"do": command, "chats": chats, "ref": of});
        if let Some((key, value)) = extra { what[key] = value; }
        self.tell(&what).inspect_err(|_| { self.keep().waits.remove(&of); })?;
        told.recv_timeout(Duration::from_secs(25)).unwrap_or_else(|_| { self.keep().waits.remove(&of); Err(t!("No pude comprobar que WhatsApp lo hiciera.").into()) })
    }
    /// Ends the link: Bruh leaves the devices of the phone.
    pub fn leave(self: &Arc<Self>) -> Done<()> { self.keep().wanted = false; if self.keep().child.is_none() { self.spawn(&mut self.keep())?; } self.tell(&json!({"do": "leave"})) }
    /// Closes it, with time to save what it had in hand.
    pub fn stop(&self) {
        let child = { let mut s = self.keep(); (s.wanted, s.online) = (false, false); s.turn += 1; if let Some(i) = s.input.as_mut() { let _ = writeln!(i, "{}", json!({"do": "end"})); } s.input = None; s.child.take() };
        let Some(mut child) = child else { return };
        let end = Instant::now() + Duration::from_secs(3);
        while Instant::now() < end { if matches!(child.try_wait(), Ok(Some(_))) { return; } std::thread::sleep(Duration::from_millis(30)); }
        let _ = child.kill();
        let _ = child.wait();
    }
}

static LINE: OnceLock<Arc<Line>> = OnceLock::new();
/// The one of this Bruh, with its folder in his. It is opened by whoever draws, once.
pub fn open(home: &Path, hear: impl Fn(News) + Send + Sync + 'static) -> Option<Arc<Line>> {
    if WHATSAPP.here(home).is_none() && !WHATSAPP.can() { return None; }
    let (a, b) = (home.to_path_buf(), home.to_path_buf());
    let program = Place { here: Box::new(move || WHATSAPP.here(&a)), bring: Box::new(move |hear| if WHATSAPP.current(&b) { Ok(()) } else { crate::extra::bring(&WHATSAPP, &b, hear).map(|_| ()) }) };
    Some(LINE.get_or_init(|| Line::new(program, home.join("whatsapp"), hear)).clone())
}
pub fn line() -> Option<Arc<Line>> { LINE.get().cloned() }
pub fn linked() -> bool { line().is_some_and(|l| l.linked()) }
pub fn deliver(number: &str, words: &str) -> Done<()> { line().ok_or(t!("WhatsApp no está conectado."))?.deliver(number, words) }

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A line made up with the shell: it says what it is told to, and nothing leaves this computer.
    fn made(name: &str, script: &str, linked: bool) -> (Arc<Line>, mpsc::Receiver<News>) {
        let folder = std::env::temp_dir().join(format!("bruh-waline-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        if linked { std::fs::write(folder.join("vinculado"), "").unwrap(); }
        let program = folder.join("linea.sh");
        std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let (tell, told) = mpsc::channel();
        let tell = Mutex::new(tell);
        (Line::new(Place { here: Box::new(move || Some(program.clone())), bring: Box::new(|_| Ok(())) }, folder, move |news| { let _ = tell.lock().unwrap().send(news); }), told)
    }
    const WAIT: Duration = Duration::from_secs(10);

    #[test]
    fn it_says_what_happens_and_comes_back_when_it_falls() {
        let (line, told) = made("vuelve", r#"echo '{"is":"online"}'
read a; echo '{"is":"kept","ref":1,"n":0}'; echo '{"is":"sent","ref":1,"ok":true}'
read b; echo '{"is":"sent","ref":2,"ok":false,"why":"sin red"}'"#, true);
        line.start(false).unwrap();
        assert_eq!(told.recv_timeout(WAIT).unwrap(), News::Online);
        assert_eq!(line.send("1@g.us", "hola", &[], None).unwrap(), 1);
        assert_eq!((told.recv_timeout(WAIT).unwrap(), told.recv_timeout(WAIT).unwrap()), (News::Kept(1, 0), News::Sent(1, Ok(()))));
        assert!(line.deliver("51999", "hola").unwrap_err().contains("sin red"));
        assert!(matches!(told.recv_timeout(WAIT).unwrap(), News::Sent(2, Err(_))));
        // The script is over: it falls, and starts again by itself.
        assert_eq!((told.recv_timeout(WAIT).unwrap(), told.recv_timeout(WAIT).unwrap()), (News::Offline, News::Online));
        line.stop();
        assert!(!line.online() && line.send("1@g.us", "hola", &[], None).is_err());
        let _ = std::fs::remove_dir_all(&line.folder);
    }

    #[test]
    fn what_is_done_with_a_chat_is_known_to_have_been_done() {
        // The script keeps what it was told, to look at it after.
        let (line, told) = made("actos", r#"cd "$1"; echo '{"is":"online"}'
read a; echo "$a" > oido; echo '{"is":"acted","ref":1,"ok":true}'
read b; echo "$b" >> oido; echo '{"is":"acted","ref":2,"ok":true}'
read c; echo "$c" >> oido; echo '{"is":"acted","ref":3,"ok":false,"why":"sin red"}'
read d; echo "$d" >> oido; echo '{"is":"acted","ref":4,"ok":true}'
read e"#, true);
        line.start(false).unwrap();
        assert_eq!(told.recv_timeout(WAIT).unwrap(), News::Online);
        let chats = ["1@g.us".to_owned()];
        assert_eq!(line.archive(&chats, true), Ok(()));
        assert_eq!(line.delete_chat(&chats), Ok(()));
        assert!(line.mute(&chats, false).unwrap_err().contains("sin red"));
        assert_eq!(line.block(&chats), Ok(()));
        assert_eq!(told.recv_timeout(WAIT).unwrap(), News::Acted(1, Ok(())));
        assert!(matches!((told.recv_timeout(WAIT).unwrap(), told.recv_timeout(WAIT).unwrap(), told.recv_timeout(WAIT).unwrap()), (News::Acted(2, Ok(())), News::Acted(3, Err(_)), News::Acted(4, Ok(())))));
        let heard: Vec<Value> = std::fs::read_to_string(line.folder.join("oido")).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(heard, [json!({"do": "archive", "chats": chats, "archived": true, "ref": 1}), json!({"do": "delete", "chats": chats, "ref": 2}),
            json!({"do": "mute", "chats": chats, "muted": false, "ref": 3}), json!({"do": "block", "chats": chats, "ref": 4})]);
        line.stop();
        assert!(line.delete_chat(&chats).is_err() && line.keep().waits.is_empty());
        let _ = std::fs::remove_dir_all(&line.folder);
    }

    #[test]
    fn without_a_link_nothing_starts_and_a_ban_is_not_insisted_on() {
        let (line, told) = made("sola", r#"read a; echo '{"is":"code","code":"2@abc","seconds":60}'; echo '{"is":"banned"}'"#, false);
        line.start(false).unwrap();
        assert!(line.keep().child.is_none() && !line.linked());
        line.start(true).unwrap();
        assert_eq!(told.recv_timeout(WAIT).unwrap(), News::Code("2@abc".into(), 60));
        assert!(matches!(told.recv_timeout(WAIT).unwrap(), News::Failed(_)));
        assert!(told.recv_timeout(Duration::from_millis(400)).is_err());
        let _ = std::fs::remove_dir_all(&line.folder);
    }

    /// It is not here: it is brought when it is linked, telling how much is left, and then it opens.
    #[test]
    #[allow(clippy::type_complexity)]
    fn what_is_not_here_is_brought_first() {
        let folder = std::env::temp_dir().join(format!("bruh-waline-trae-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("linea.sh");
        let (tell, told) = mpsc::channel();
        let (a, b, tell, tries) = (program.clone(), program.clone(), Mutex::new(tell), Arc::new(Mutex::new(0)));
        let bring: Box<dyn Fn(&dyn Fn(u64)) -> Done<()> + Send + Sync> = Box::new(move |hear| {
            let mut tries = tries.lock().unwrap();
            *tries += 1;
            if *tries == 1 { return Err("sin red".into()); }
            hear(40); hear(100);
            std::fs::write(&b, "#!/bin/sh\nread a; echo '{\"is\":\"code\",\"code\":\"2@abc\",\"seconds\":60}'; read b\n").unwrap();
            std::fs::set_permissions(&b, std::fs::Permissions::from_mode(0o755)).unwrap();
            Ok(())
        });
        let line = Line::new(Place { here: Box::new(move || Some(a.clone()).filter(|p| p.is_file())), bring }, folder.clone(), move |news| { let _ = tell.lock().unwrap().send(news); });
        // Nobody linked it: nothing is brought.
        line.start(false).unwrap();
        assert!(told.recv_timeout(Duration::from_millis(200)).is_err());
        assert_eq!(line.start(true), Err("sin red".into()));
        line.start(true).unwrap();
        let heard: Vec<News> = (0..3).map(|_| told.recv_timeout(WAIT).unwrap()).collect();
        assert_eq!(heard, [News::Bringing(40), News::Bringing(100), News::Code("2@abc".into(), 60)]);
        line.stop();
        let _ = std::fs::remove_dir_all(folder);
    }
}
