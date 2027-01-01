//! The pull requests and issues of the project in use, for the widgets of the phone. Nothing here waits: `snapshot` gives what is
//! known and, when that is old, has it read apart. It is only read because a phone asked, so with none around it costs nothing.
use bruh_core::{model, pulls::{Trouble, waiting::{self, Topic, Waiting}}};
use bruh_link::words::{Github, Review};
use std::{collections::HashMap, path::Path, sync::{Arc, Mutex}};

/// Seconds before asking again, and when what is missing is up to the user, such as their account, or GitHub asked for a rest.
const EVERY: f64 = 300.0;
const LATER: f64 = 900.0;
/// Seconds after which what could not be read again is no longer told.
const STALE: f64 = 86_400.0;
/// The projects remembered at once.
const MOST: usize = 8;

type Read = dyn Fn(&Path) -> Result<Github, Trouble> + Send + Sync;
type Bell = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Entry { known: Option<Github>, /// When it was last read, well or not, and how long that is good for.
    read: f64, rest: f64, used: f64 }
#[derive(Default)]
struct Kept { projects: HashMap<String, Entry>, /// One at a time, of whichever project.
    reading: bool, bell: Option<Bell> }

pub(super) struct Feed { kept: Arc<Mutex<Kept>>, read: Arc<Read> }
impl Default for Feed { fn default() -> Feed { Feed::with(ask) } }

fn ask(folder: &Path) -> Result<Github, Trouble> {
    // A test or a script never reaches GitHub, nor the account of who runs it.
    if cfg!(test) || std::env::var_os("BRUH_SCRIPT").is_some() { return Err(Trouble::NoRepo); }
    waiting::waiting(folder).map(|found| told(found, model::now()))
}
fn told(found: Waiting, now: f64) -> Github {
    let review = |t: Topic| Review { number: t.number, title: t.title, asked: t.asked };
    Github { repo: found.repo.slug(), at: now as u64, pulls: found.pulls.into_iter().map(review).collect(), issues: found.issues.into_iter().map(review).collect() }
}
/// Whether `long` seconds have gone by. A clock that was put back counts as gone by.
fn past(since: f64, long: f64, now: f64) -> bool { !(0.0..long).contains(&(now - since)) }

impl Feed {
    fn with(read: impl Fn(&Path) -> Result<Github, Trouble> + Send + Sync + 'static) -> Feed { Feed { kept: Arc::default(), read: Arc::new(read) } }
    /// Called, from another thread, each time a reading ends: it is when there may be something new to tell.
    pub(super) fn listen(&self, bell: impl Fn() + Send + Sync + 'static) { self.kept.lock().unwrap().bell = Some(Arc::new(bell)); }
    /// What is known of the repository of this folder, at once. Of another project, never.
    pub(super) fn snapshot(&self, project: Option<&str>) -> Option<Github> { self.at(project?, model::now()) }

    fn at(&self, project: &str, now: f64) -> Option<Github> {
        if project.is_empty() { return None; }
        let mut kept = self.kept.lock().unwrap();
        if !kept.projects.contains_key(project) && kept.projects.len() >= MOST {
            let oldest = kept.projects.iter().min_by(|a, b| a.1.used.total_cmp(&b.1.used)).map(|(name, _)| name.clone());
            if let Some(oldest) = oldest { kept.projects.remove(&oldest); }
        }
        let busy = kept.reading;
        let entry = kept.projects.entry(project.to_owned()).or_default();
        entry.used = now;
        let known = entry.known.clone().filter(|k| !past(k.at as f64, STALE, now));
        if !busy && past(entry.read, entry.rest, now) {
            kept.reading = true;
            let (shelf, read, project) = (self.kept.clone(), self.read.clone(), project.to_owned());
            std::thread::spawn(move || {
                let got = read(Path::new(&project));
                let bell = { let mut kept = shelf.lock().unwrap(); kept.settle(&project, got, now); kept.bell.clone() };
                // With the lock let go: who hears it may ask at once.
                if let Some(bell) = bell { bell(); }
            });
        }
        known
    }
}
impl Kept {
    fn settle(&mut self, project: &str, got: Result<Github, Trouble>, now: f64) {
        self.reading = false;
        // It may have been forgotten meanwhile, to make room for others.
        let Some(entry) = self.projects.get_mut(project) else { return };
        entry.read = now;
        entry.rest = match &got { Ok(_) | Err(Trouble::Other(_) | Trouble::Large) => EVERY, Err(Trouble::NoGh | Trouble::NoSession | Trouble::NoRepo | Trouble::Limit) => LATER };
        match got {
            Ok(found) => entry.known = Some(found),
            // Without a repository or an account there is nothing to tell. Without a network, what was known still stands.
            Err(Trouble::NoGh | Trouble::NoSession | Trouble::NoRepo) => entry.known = None,
            Err(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc::{Receiver, channel}, time::Duration};

    const NOW: f64 = 1_800_000_000.0;
    fn of(repo: &str, at: f64) -> Github { Github { repo: repo.into(), at: at as u64, ..Github::default() } }
    /// A feed that reads from here, and tells which folders it read and when each reading ended.
    fn feed(read: impl Fn(&str) -> Result<Github, Trouble> + Send + Sync + 'static) -> (Feed, Receiver<String>, Receiver<()>) {
        let ((asked, folders), (rung, ends)) = (channel(), channel());
        let feed = Feed::with(move |folder| { let name = folder.to_string_lossy().into_owned(); let _ = asked.send(name.clone()); read(&name) });
        feed.listen(move || { let _ = rung.send(()); });
        (feed, folders, ends)
    }
    fn end(ends: &Receiver<()>) { ends.recv_timeout(Duration::from_secs(10)).expect("the reading ends"); }

    #[test]
    fn it_is_read_apart_once_and_again_only_when_old() {
        let (feed, folders, ends) = feed(|_| Ok(of("acme/tienda", NOW)));
        assert_eq!(feed.at("/tienda", NOW), None);
        end(&ends);
        for late in [0.0, 1.0, EVERY - 1.0] { assert_eq!(feed.at("/tienda", NOW + late).unwrap().repo, "acme/tienda"); }
        assert_eq!(folders.try_iter().count(), 1);
        assert!(feed.at("/tienda", NOW + EVERY).is_some(), "what is known is told while it is read again");
        end(&ends);
        assert_eq!(folders.try_iter().count(), 1);
    }
    #[test]
    fn a_slow_answer_holds_nobody_and_projects_do_not_mix() {
        let (go, wait) = channel::<()>();
        let wait = Mutex::new(wait);
        let (feed, folders, ends) = feed(move |name| { wait.lock().unwrap().recv().unwrap(); Ok(of(&format!("acme{name}"), NOW)) });
        // While the first is read, neither it nor another one starts a second reading.
        for name in ["/uno", "/uno", "/dos"] { assert_eq!(feed.at(name, NOW), None); }
        go.send(()).unwrap();
        end(&ends);
        assert_eq!(feed.at("/dos", NOW), None);
        assert_eq!(feed.at("/uno", NOW).unwrap().repo, "acme/uno");
        go.send(()).unwrap();
        end(&ends);
        assert_eq!(feed.at("/dos", NOW).unwrap().repo, "acme/dos");
        assert_eq!(folders.try_iter().collect::<Vec<_>>(), ["/uno", "/dos"]);
    }
    #[test]
    fn without_a_network_the_known_stands_for_a_day_and_without_an_account_it_goes() {
        let mut kept = Kept::default();
        kept.projects.insert("/a".into(), Entry::default());
        let mut settle = |got| { kept.settle("/a", got, NOW); let e = &kept.projects["/a"]; (e.known.is_some(), e.rest) };
        assert_eq!(settle(Ok(of("a/b", NOW))), (true, EVERY));
        assert_eq!(settle(Err(Trouble::Other("sin red".into()))), (true, EVERY));
        assert_eq!(settle(Err(Trouble::Limit)), (true, LATER));
        assert_eq!(settle(Err(Trouble::NoSession)), (false, LATER));
        let (feed, _folders, ends) = feed(|_| Err(Trouble::Other("sin red".into())));
        feed.kept.lock().unwrap().projects.insert("/a".into(), Entry { known: Some(of("a/b", NOW)), ..Entry::default() });
        assert!(feed.at("/a", NOW + STALE - 1.0).is_some());
        end(&ends);
        assert!(feed.at("/a", NOW + STALE).is_none());
    }
    #[test]
    fn it_forgets_the_project_longest_unused() {
        let (feed, _folders, ends) = feed(|name| Ok(of(name, NOW)));
        for i in 0..MOST + 3 { feed.at(&format!("/{i}"), NOW + i as f64); end(&ends); }
        let kept = feed.kept.lock().unwrap();
        assert!(kept.projects.len() == MOST && !kept.projects.contains_key("/0") && kept.projects.contains_key(&format!("/{}", MOST + 2)));
    }
    #[test]
    fn with_no_project_nothing_is_asked_and_a_test_never_reaches_github() {
        let (feed, folders, _ends) = feed(|_| Ok(Github::default()));
        assert!(feed.snapshot(None).is_none() && feed.snapshot(Some("")).is_none());
        assert_eq!(folders.try_iter().count(), 0);
        assert_eq!(ask(&std::env::temp_dir()), Err(Trouble::NoRepo));
    }
    #[test]
    fn what_github_said_goes_as_the_phone_takes_it() {
        let repo = bruh_core::pulls::Repo { host: "github.com".into(), owner: "acme".into(), name: "tienda".into() };
        let topic = |number, asked| Topic { number, title: format!("N{number}"), asked };
        let out = told(Waiting { repo, pulls: vec![topic(1, true)], issues: vec![topic(2, false)] }, NOW + 0.7);
        assert_eq!((out.repo.as_str(), out.at), ("acme/tienda", NOW as u64));
        assert_eq!((&out.pulls[0], &out.issues[0]), (&Review { number: 1, title: "N1".into(), asked: true }, &Review { number: 2, title: "N2".into(), asked: false }));
    }
}
