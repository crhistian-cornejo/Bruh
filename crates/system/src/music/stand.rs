//! Putting something on: who can play it, one player at a time and without leaving Bruh.
use std::{sync::{Arc, atomic::{AtomicU64, Ordering::SeqCst}, mpsc}, time::Duration};

use super::{Control, Mix, Open, Pick, Players, Song, Way, WebPlayer, lead, room::{Job, Parts}, tube};

pub(super) const APPS: [&str; 3] = ["Spotify", "Music", WebPlayer::NAME];

/// What is put on.
pub(super) enum What {
    Song(Pick),
    Mix(Mix),
    /// A song of a list, with its place in it: the ones after it follow.
    Within(Mix, Pick, usize),
}
enum Order { Way(Way), At(Way, Option<String>, usize), Own(String, String) }

/// One press of play. When another one comes, this one gives up.
pub(super) struct Stand { pub parts: Arc<Parts>, pub remote: mpsc::Sender<Job>, pub open: Arc<Open>, pub turn: Arc<AtomicU64>, pub mine: u64 }

impl Stand {
    pub fn late(&self) -> bool { self.turn.load(SeqCst) != self.mine }
    /// The players are always asked from the same thread, so this waits for it.
    fn on<T: Send + 'static>(&self, work: impl FnOnce(&dyn Players) -> T + Send + 'static) -> Option<T> {
        let (tell, told) = mpsc::channel();
        let parts = self.parts.clone();
        self.remote.send(Box::new(move || { let _ = tell.send(work(&*parts.players)); })).ok()?;
        told.recv().ok()
    }
    /// Stops the others and gives the order. If it does not take it, the one that was playing goes on.
    fn order(&self, app: &str, order: Order) -> bool {
        let (turn, mine, app) = (self.turn.clone(), self.mine, app.to_string());
        self.on(move |players| {
            if turn.load(SeqCst) != mine || !players.wake(&app) { return false }
            let stopped: Vec<&str> = APPS.into_iter().filter(|a| *a != app && players.quiet(a)).collect();
            let done = match &order { Order::Way(way) => players.play(way), Order::At(way, uri, at) => players.play_at(way, uri.as_deref(), *at), Order::Own(who, what) => players.play_song(who, what) };
            if !done { for a in stopped { let _ = players.read(a, Control::Play); } }
            done
        }).unwrap_or(false)
    }
    /// The first player that takes it. `first` are the ones to try before the rest.
    pub fn put(&self, what: What, first: &[String]) -> Option<String> {
        match what {
            What::Mix(mix) => self.order(&mix.app, Order::Way(mix.way)).then_some(mix.app),
            What::Within(mix, pick, at) => {
                let uri = match &mix.way {
                    Way::Spotify(_) => pick.uri.clone(),
                    Way::Web(url) => pick.video.as_ref().map(|v| tube::address(v, tube::list_of(url).as_deref())),
                    _ => None,
                };
                let app = mix.app.clone();
                if self.order(&app, Order::At(mix.way, uri, at)) { Some(app) } else { self.song(&pick, first) }
            }
            What::Song(pick) => self.song(&pick, first),
        }
    }
    fn song(&self, pick: &Pick, first: &[String]) -> Option<String> {
        let mut apps: Vec<&str> = first.iter().map(String::as_str).collect();
        for app in APPS { if !apps.contains(&app) { apps.push(app) } }
        for (i, app) in apps.iter().enumerate() {
            if self.late() { return None }
            // With a page of his own, Bruh does not wake a player that is closed unless it is the one the user chose.
            if self.parts.players.own() && *app != WebPlayer::NAME && !first.iter().any(|a| a == app) && !self.parts.players.open(app) { continue }
            let done = match *app {
                "Spotify" => self.parts.players.installed("Spotify") && self.spotify(pick).is_some_and(|uri| self.order(app, Order::Way(Way::Spotify(uri)))),
                // Only what is in the library: the rest of its catalogue does not play from outside.
                "Music" => (self.parts.players.open("Music") || (i == 0 && !first.is_empty() || !self.parts.players.installed("Spotify") && !self.parts.players.own()) && self.parts.players.installed("Music")) && self.order(app, Order::Own(lead(&pick.artist), pick.title.clone())),
                // Nobody opens a browser that was not asked for.
                _ => (first.iter().any(|a| a == app) || self.on(|p| p.tab()).unwrap_or(false))
                    && tube::find(&*self.parts.net, pick).is_some_and(|v| self.order(app, Order::Way(Way::Web(tube::address(&v, None))))),
            };
            if done { return Some(app.to_string()) }
        }
        None
    }
    fn spotify(&self, pick: &Pick) -> Option<String> {
        self.open.find(&*self.parts.net, pick).or_else(|| self.parts.account.connected().then(|| self.parts.account.find(pick).ok().flatten()).flatten().map(|t| t.uri.clone()))
    }
    /// What plays in it once it has begun. A page or an app just opened take a moment.
    pub fn heard(&self, app: &str, before: Option<String>) -> Option<Song> {
        for i in 0..24 {
            if self.late() { return None }
            let name = app.to_string();
            if let Some(Ok(Some(song))) = self.on(move |p| p.read(&name, Control::Status)) && song.playing && (before.as_ref() != Some(&song.key()) || i > 5) { return Some(song) }
            std::thread::sleep(Duration::from_millis(120));
        }
        None
    }
}
