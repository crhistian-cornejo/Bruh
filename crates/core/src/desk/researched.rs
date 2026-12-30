//! A turn that Perplexity answers itself, chosen in the picker. It starts no program: it goes through the session of the user, works in
//! its own cloud and never sees the folder of the conversation.
use super::*;
use crate::{clients::End, connectors::perplexity::Errand, hand::{Delivery, Hand}, model::{Access, Answer, Approval, Engine, Step}, webs::Web};

/// The most of the attached text that goes with a message. The rest is said to be missing.
const MOST: usize = 60_000;
/// How long it is looked at before the conversation is given back.
const LONGEST: f64 = 2.0 * 3_600.0;

impl Desk {
    /// Its effort, if that model has it. One kept from another model is not asked of this one, which would refuse it.
    pub(crate) fn offered(&self, engine: &Engine) -> String { if crate::catalog::levels(engine, &self.lists().0).contains(&engine.effort) { engine.effort.clone() } else { String::new() } }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn researched(&self, id: &str, turn: &str, engine: &Engine, asked: &str, files: &[String], thread: Option<&str>, access: Access, hand: &Hand) -> End {
        // Its server takes nothing in the middle of a task: what is added waits for the next turn.
        hand.listen(Delivery::Closed);
        let fail = |text: String| End { text, model: engine.model.clone(), stopped: hand.stopped(), session: thread.map(str::to_owned), missed: hand.missed(), ..End::default() };
        let Some(line) = self.connections.perplexity_line().filter(|p| p.connected()) else { return fail(t!("Inicia sesión en Perplexity en Ajustes → Conectores.").into()) };
        self.during(id, turn, |l| l.phase = t!("Perplexity trabaja en su nube…").into());
        let sure = |what: &str| {
            if access.looks() { return false; }
            let item = Approval { id: format!("perplexity-{}", crate::model::id()), chat: id.into(), title: t!("Perplexity pide permiso").into(), detail: what.into(),
                reason: t!("Lo hará en su nube, con las apps que conectaste allí.").into(), delicate: true, ..Approval::default() };
            matches!(self.ask(item), Answer::Allow | Answer::Always)
        };
        let (words, left) = enclosed(asked, files);
        let mut errand = Errand { task: words, thread: thread.unwrap_or_default().into(), model: engine.model.clone(), effort: self.offered(engine), folder: self.home.join("conectores-trabajo/perplexity") };
        let (began, end) = (now(), now() + LONGEST);
        let found = loop {
            hand.touch();
            let found = match line.run(&errand, hand, &sure) { Ok(found) => found, Err(why) => return fail(why) };
            if !found.working || now() > end { break found; }
            // Looking at how it goes spends nothing.
            (errand.task, errand.thread) = (String::new(), found.thread);
            for _ in 0..50 { if hand.stopped() { break; } std::thread::sleep(Duration::from_millis(100)); }
        };
        if !found.files.is_empty() { self.hand_over(id, found.files.iter().map(|f| f.to_string_lossy().into_owned()).collect()); }
        let mut text = found.text;
        if !left.is_empty() { text += &format!("\n\n{}", tf!("Perplexity no recibió estos adjuntos: {}.", left.join(", "))); }
        let webs: Vec<Web> = found.sources.iter().map(|(title, url)| Web::new(title, url)).collect();
        let steps = if webs.is_empty() { vec![] } else { vec![Step { id: crate::model::id(), title: t!("Buscó en la web").into(), tool: "websearch".into(), brought: webs.len() as u32, webs, began, ended: now(), ..Step::default() }] };
        End { ok: true, text, model: engine.model.clone(), session: Some(found.thread).filter(|t| !t.is_empty()), steps, missed: hand.missed(), ..End::default() }
    }
}
/// The message with the attached texts inside, as its server takes no files, and the names of the ones that could not go.
fn enclosed(asked: &str, files: &[String]) -> (String, Vec<String>) {
    let (mut all, mut room, mut left) = (asked.to_owned(), MOST, vec![]);
    for file in files {
        let path = Path::new(file);
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let small = std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= room as u64);
        match small.then(|| std::fs::read_to_string(path).ok()).flatten().filter(|t| !t.contains('\0')) {
            Some(text) => { room -= text.len(); all += &format!("\n\nArchivo «{name}»:\n{text}"); }
            None => left.push(name),
        }
    }
    (all, left)
}

#[cfg(test)]
mod tests {
    use super::{enclosed, Desk, Duration, Engine, Errand, Hand, Arc, PathBuf};
    use crate::{connectors::{Found, Perplexity}, desk::New, model::Client};
    #[test]
    fn texts_go_inside_and_the_rest_is_told() {
        let at = std::env::temp_dir().join(format!("bruh-researched-{}", crate::model::id()));
        std::fs::create_dir_all(&at).unwrap();
        let put = |name: &str, data: &[u8]| { let p = at.join(name); std::fs::write(&p, data).unwrap(); p.to_string_lossy().into_owned() };
        let (text, left) = enclosed("mira", &[put("a.txt", b"uno"), put("b.png", &[0x89, 0, 0xff]), put("c.txt", &vec![b'x'; super::MOST])]);
        assert!(text == "mira\n\nArchivo «a.txt»:\nuno" && left == ["b.png", "c.txt"], "{text} {left:?}");
        let _ = std::fs::remove_dir_all(at);
    }
    /// One that is still at work the first time it is asked, and remembers what it was asked.
    #[derive(Default)]
    struct Pretend(std::sync::Mutex<Vec<Errand>>);
    impl Perplexity for Pretend {
        fn connected(&self) -> bool { true }
        fn waiting(&self) -> bool { false }
        fn problem(&self) -> String { String::new() }
        fn sign_in(&self) {}
        fn cancel(&self) {}
        fn asked(&self, _: &str) -> bool { false }
        fn about(&self) -> crate::Done<String> { Ok(String::new()) }
        fn run(&self, errand: &Errand, _: &Hand, _: &dyn Fn(&str) -> bool) -> crate::Done<Found> {
            let mut all = self.0.lock().unwrap();
            all.push(errand.clone());
            let working = all.len() == 1;
            Ok(Found { text: if working { "Sigue".into() } else { format!("Respuesta {}", all.len()) }, thread: "t1".into(), working, open: working, sources: vec![("Uno".into(), "https://a.com".into())], ..Found::default() })
        }
    }
    #[test]
    fn a_turn_of_its_own_goes_on_in_its_thread() {
        let home = std::env::temp_dir().join(format!("bruh-researched-{}", crate::model::id()));
        let desk = Desk::open(home.clone(), Client::ALL.into_iter().map(|c| (c, PathBuf::from("/usr/bin/false"))).collect());
        let line = Arc::new(Pretend::default());
        desk.connections.perplexity_with(line.clone());
        let chat = desk.start(New { engine: Engine::new(Client::Perplexity, "m1", "max"), ..New::default() });
        for (words, answer) in [("hola", "Respuesta 2"), ("sigue", "Respuesta 3")] {
            desk.send(&chat, words);
            let end = std::time::Instant::now() + Duration::from_secs(20);
            while !desk.read(|s| s.live.is_empty() && s.chat(&chat).is_some_and(|c| c.items.last().is_some_and(|i| i.text == answer))) { assert!(std::time::Instant::now() < end, "{:?}", desk.read(|s| s.chat(&chat).map(|c| c.items.clone()))); std::thread::sleep(Duration::from_millis(20)); }
        }
        let last = desk.read(|s| s.chat(&chat).unwrap().items.last().unwrap().clone());
        assert_eq!((last.client, last.steps[0].webs[0].url.as_str()), (Some(Client::Perplexity), "https://a.com"));
        let all = line.0.lock().unwrap();
        // Only the words of the user go out, an effort it does not have is not asked for, and the thread already knows the rest.
        assert_eq!(all.iter().map(|e| (e.task.as_str(), e.thread.as_str(), e.effort.as_str())).collect::<Vec<_>>(), [("hola", "", ""), ("", "t1", ""), ("sigue", "t1", "")]);
        let _ = std::fs::remove_dir_all(home);
    }
}
