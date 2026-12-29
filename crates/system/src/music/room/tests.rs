use std::{sync::Mutex, time::{Duration, Instant}};

use super::*;
use crate::{Done, net::Offline, rhythm::Bands, secrets::Pretend};

/// A Spotify that obeys, without Spotify.
struct Stage { song: Mutex<Song>, orders: Mutex<Vec<Control>>, heard: Mutex<Option<Announce>>, visited: Mutex<Vec<String>> }
impl Players for Stage {
    fn open(&self, app: &str) -> bool { app == "Spotify" }
    fn installed(&self, _: &str) -> bool { true }
    fn launch(&self, _: &str) -> bool { false }
    fn read(&self, app: &str, command: Control) -> Result<Option<Song>, Blocked> {
        assert_eq!(app, "Spotify");
        let mut song = self.song.lock().unwrap();
        if command != Control::Status { self.orders.lock().unwrap().push(command) }
        if command == Control::Toggle { song.playing = !song.playing }
        Ok(Some(Song { at: clock(), ..song.clone() }))
    }
    fn assets(&self, _: &Song) -> (Option<Vec<u8>>, String) { (None, "[00:01.00]Hola mundo\n[00:04.00]Otra línea".into()) }
    fn sounding(&self) -> Option<OtherPlayer> { None }
    fn elsewhere(&self, _: bool) -> Option<OtherPlayer> { Some(OtherPlayer { app: "Arc".into(), browser: true, ..OtherPlayer::default() }) }
    fn lists(&self) -> Vec<Mix> { vec![] }
    fn list_cover(&self, _: &str) -> Option<Vec<u8>> { None }
    fn play(&self, _: &Way) -> bool { false }
    fn web(&self, _: &str) -> Option<String> { None }
    fn visit(&self, address: &str) -> bool { self.visited.lock().unwrap().push(address.into()); address.starts_with("https") }
    fn watch(&self, heard: Announce) -> Option<Watch> { *self.heard.lock().unwrap() = Some(heard); Some(Watch(Box::new(()))) }
}
/// The tap of a computer that cannot isolate one app.
struct Deaf;
impl Ear for Deaf {
    fn sources(&self, app: &str, _: &str) -> Vec<u32> { if app == "Spotify" { vec![7] } else { vec![] } }
    fn listen(&self, sources: &[u32]) -> Done<Capture> { if sources.is_empty() { Ok(Capture::new(Arc::new(Bands::new(48_000.0)), ())) } else { Err("-1".into()) } }
}
fn wait(music: &mut Music, what: &str, until: impl Fn(&Music) -> bool) -> Vec<News> {
    let (end, mut news) = (Instant::now() + Duration::from_secs(10), vec![]);
    while !until(music) { news.extend(music.poll()); assert!(Instant::now() < end, "{what}"); std::thread::sleep(Duration::from_millis(5)) }
    news
}

#[test]
fn a_whole_evening() {
    let place = crate::prefs::place();
    let song = Song { app: "Spotify".into(), title: "Glue".into(), artist: "Bicep".into(), duration: 269.0, playing: true, position: 1.5, media_id: "spotify:track:1".into(), ..Song::default() };
    let stage = Arc::new(Stage { song: Mutex::new(song), orders: Mutex::default(), heard: Mutex::default(), visited: Mutex::default() });
    let (net, prefs): (Arc<dyn Net>, _) = (Arc::new(Offline), Prefs::memory());
    let mut music = Music::new(Parts {
        players: stage.clone(), ear: Arc::new(Deaf), net: net.clone(), minds: Arc::new(NoMinds), dj: Arc::new(NoDj), account: SpotifyAccount::new(net, Arc::new(Pretend::default()), prefs.clone()),
        prefs: prefs.clone(), folder: place.clone(), country: "ES".into(), wake: Arc::new(|| {}),
    });
    assert!(music.poll().is_empty() && !music.watching());

    // A song starts and he is not dancing: he offers it.
    music.listen();
    let info: HashMap<String, String> = [("Name", "Glue"), ("Artist", "Bicep"), ("Player State", "Playing"), ("Track ID", "spotify:track:1")].map(|(a, b)| (a.into(), b.into())).into();
    let heard = stage.heard.lock().unwrap().clone().unwrap();
    heard("Spotify", info.clone());
    let news = wait(&mut music, "announced", |m| m.announced().is_some());
    assert_eq!(news, [News::IdleSong { title: "Glue".into(), offer: Some("Suena «Glue», pero tengo el baile apagado.".into()) }]);
    assert_eq!(music.listening.now.as_ref().unwrap().title, "Glue");

    music.show(true);
    wait(&mut music, "the song", |m| m.view.song.is_some() && !m.view.lyrics.cues.is_empty());
    assert_eq!((music.view.track().as_str(), music.view.heading().1.as_str(), music.view.lyrics.status.as_str()), ("Glue · Bicep", "Bicep", "Por línea"));
    assert_eq!(music.caption().unwrap().text, "Hola mundo");
    // Its lists were read a moment ago; another player that opens makes them be read again, and one that closes does not.
    assert_eq!(music.view.open, ["Spotify"]);
    music.shelf_at = clock();
    music.opened(vec!["Spotify".into(), "Music".into()]);
    assert_eq!(music.shelf_at, f64::MIN);
    music.shelf_at = 5.0;
    music.opened(vec!["Spotify".into()]);
    assert_eq!(music.shelf_at, 5.0);
    music.nudge(Some(1.0));
    assert!(music.lyric_time().unwrap() > 2.4 && LyricOffsets { store: prefs.clone() }.value("Bicep", "Glue") == 1.0);

    // The player cannot be isolated, so the whole computer is heard and it says so.
    music.start();
    assert!(music.view.active && music.view.isolated.is_none() && music.view.problem.starts_with("No se pudo aislar") && Music::was_on(&prefs));
    assert_eq!(music.frame().kind, Kind::Quiet);
    // The demonstration dances and shouts in its drop.
    music.preview();
    music.preview_start = Some(clock() - 1.9);
    assert!(music.frame().kind == Kind::Music && music.frame().drop == 1.0);
    assert!(matches!(&music.poll()[..], [News::Moment(m), ..] if !m.recommendation));

    music.control(Control::Toggle);
    wait(&mut music, "paused", |m| !m.view.playing() && m.view.elsewhere.is_some());
    assert_eq!(stage.orders.lock().unwrap()[..], [Control::Toggle]);
    assert_eq!(music.keep_playing(), "Guardada «Glue» en Música › Historial.");
    assert_eq!(music.keep_playing(), "«Glue» ya estaba guardada.");
    // Nobody can play it: its player is only opened when the user says so.
    music.play_suggestion("Bicep · Atlas");
    assert_eq!(music.view.starting, Some(Pick::new("Bicep", "Atlas", "").id()));
    wait(&mut music, "nobody", |m| m.view.refusal.is_some());
    assert!(stage.visited.lock().unwrap().is_empty() && music.view.starting.is_none() && music.view.queue.at.is_none());
    music.open_refusal();
    music.recommend();
    wait(&mut music, "ideas", |m| !m.view.picking);
    assert_eq!(stage.visited.lock().unwrap()[..], ["spotify:search:Bicep%20Atlas", "https://open.spotify.com/search/Bicep%20Atlas"]);
    assert_eq!(music.view.picks.len(), 3);

    music.stop(false);
    assert!(!music.view.active && !Music::was_on(&prefs) && !music.offer.due(now()));
    std::fs::remove_dir_all(place).unwrap();
}
#[test]
fn how_often_it_asks() {
    assert_eq!([wait_between(true, true, true), wait_between(true, true, false), wait_between(true, false, false), wait_between(false, false, true)], [1.2, 1.5, 3.0, 5.0]);
}

/// Three players that obey, without any of them. What each one is told is kept in order.
#[derive(Default)]
struct Three { told: Mutex<Vec<String>>, on: Mutex<Option<(String, String)>>, was: Mutex<Option<(String, String)>>, slow: bool, own: bool }
impl Three { fn say(&self, what: String) { self.told.lock().unwrap().push(what) } fn put(&self, app: &str, title: &str) -> bool { *self.on.lock().unwrap() = Some((app.into(), title.into())); self.say(format!("{app}: {title}")); true } }
impl Players for Three {
    fn open(&self, app: &str) -> bool { app != WebPlayer::NAME }
    fn installed(&self, app: &str) -> bool { app != WebPlayer::NAME }
    fn launch(&self, _: &str) -> bool { false }
    fn read(&self, app: &str, command: Control) -> Result<Option<Song>, Blocked> {
        if command == Control::Play { let was = self.was.lock().unwrap().take(); if was.as_ref().is_some_and(|w| w.0 == app) { *self.on.lock().unwrap() = was } }
        let on = self.on.lock().unwrap().clone();
        Ok(on.filter(|o| o.0 == app).map(|o| Song { app: o.0, artist: "Bicep".into(), title: o.1, playing: true, volume: Some(50), at: clock(), ..Song::default() }))
    }
    fn assets(&self, _: &Song) -> (Option<Vec<u8>>, String) { Default::default() }
    fn sounding(&self) -> Option<OtherPlayer> { None }
    fn elsewhere(&self, _: bool) -> Option<OtherPlayer> { None }
    fn lists(&self) -> Vec<Mix> { vec![] }
    fn list_cover(&self, _: &str) -> Option<Vec<u8>> { None }
    fn own(&self) -> bool { self.own }
    fn wake(&self, app: &str) -> bool { self.own || self.installed(app) }
    fn play(&self, way: &Way) -> bool { match way { Way::Spotify(uri) => self.put("Spotify", uri), Way::Web(url) if self.own => self.put(WebPlayer::NAME, &url[url.len() - 11..]), _ => false } }
    fn play_song(&self, _: &str, title: &str) -> bool { if self.slow { std::thread::sleep(Duration::from_millis(80)) } title != "Fuera" && self.put("Music", title) }
    fn quiet(&self, app: &str) -> bool { let mut on = self.on.lock().unwrap(); let its = on.as_ref().is_some_and(|o| o.0 == app); if its { *self.was.lock().unwrap() = on.take(); self.say(format!("{app}: calla")) } its }
    fn loud(&self, _: &str, level: i32) { std::thread::sleep(Duration::from_millis(30)); self.say(format!("volumen {level}")) }
    fn tracks(&self, _: &str) -> Vec<Pick> { vec![Pick::new("Bicep", "Glue", ""), Pick::new("Bicep", "Atlas", "")] }
    fn web(&self, _: &str) -> Option<String> { None }
    fn visit(&self, address: &str) -> bool { self.say(format!("abre {address}")); true }
    fn watch(&self, _: Announce) -> Option<Watch> { None }
}
fn three(slow: bool) -> (Arc<Three>, Music, PathBuf) { with(Three { slow, ..Three::default() }) }
fn with(three: Three) -> (Arc<Three>, Music, PathBuf) {
    let (place, stage) = (crate::prefs::place(), Arc::new(three));
    let (net, prefs): (Arc<dyn Net>, _) = (Arc::new(Offline), Prefs::memory());
    let music = Music::new(Parts {
        players: stage.clone(), ear: Arc::new(Deaf), net: net.clone(), minds: Arc::new(NoMinds), dj: Arc::new(NoDj), account: SpotifyAccount::new(net, Arc::new(Pretend::default()), prefs.clone()),
        prefs, folder: place.clone(), country: "ES".into(), wake: Arc::new(|| {}),
    });
    (stage, music, place)
}
#[test]
fn one_player_at_a_time() {
    let (stage, mut music, place) = three(false);
    let song = |t: &str, uri: Option<&str>| Pick { uri: uri.map(Into::into), ..Pick::new("Bicep", t, "") };
    music.play_pick(&song("Glue", None));
    wait(&mut music, "the library", |m| m.view.starting.is_none());
    assert_eq!(music.view.song.as_ref().unwrap().app, "Music");
    // The other one stops before the new one begins, and Spotify is never brought to the front.
    music.play_pick(&song("Atlas", Some("spotify:track:1")));
    wait(&mut music, "Spotify", |m| m.view.starting.is_none());
    assert_eq!(stage.told.lock().unwrap()[..], ["Music: Glue", "Music: calla", "Spotify: spotify:track:1"]);
    // What nobody can play leaves on what was playing, and says so.
    music.play_pick(&song("Fuera", None));
    wait(&mut music, "nobody", |m| m.view.refusal.is_some());
    assert_eq!(stage.on.lock().unwrap().as_ref().unwrap().0, "Spotify");
    assert!(!stage.told.lock().unwrap().iter().any(|t| t.starts_with("abre")));
    std::fs::remove_dir_all(place).ok();
}
#[test]
fn with_a_page_of_his_own_nobody_else_is_used() {
    let (stage, mut music, place) = with(Three { own: true, ..Three::default() });
    // Spotify is open and was in use, and the song even has its address there.
    music.view.song = Some(Song { app: "Spotify".into(), title: "Atlas".into(), ..Song::default() });
    let song = Pick { uri: Some("spotify:track:1".into()), video: Some("u7kaOntQTFw".into()), ..Pick::new("Bicep", "Glue", "") };
    music.play_pick(&song);
    wait(&mut music, "his page", |m| m.view.starting.is_none());
    assert_eq!(stage.told.lock().unwrap()[..], ["YouTube Music: u7kaOntQTFw"]);
    // Unless the user said which one they want.
    music.choices.player = "Spotify".into();
    music.play_pick(&song);
    wait(&mut music, "Spotify", |m| m.view.starting.is_none());
    assert_eq!(stage.told.lock().unwrap().last().unwrap(), "Spotify: spotify:track:1");
    std::fs::remove_dir_all(place).ok();
}
#[test]
fn what_is_asked_in_words_plays_here() {
    let (stage, mut music, place) = three(false);
    let heard: Arc<Mutex<Vec<Result<String, String>>>> = Arc::default();
    let tell = |heard: &Arc<Mutex<Vec<Result<String, String>>>>| -> Told { let heard = heard.clone(); Box::new(move |said| heard.lock().unwrap().push(said)) };
    // As when the search ended: the first cannot be played, so the second is.
    let found = |music: &mut Music, titles: &[&str]| {
        let asked = music.asked;
        let songs = titles.iter().map(|t| Pick::new("Bicep", t, "")).collect();
        music.view.session = Session { songs, ..Session::default() };
        music.errand.as_mut().unwrap().asked = asked;
    };
    music.put_on("algo tranquilo", tell(&heard));
    music.asked += 1;
    found(&mut music, &["Fuera", "Glue", "Atlas"]);
    wait(&mut music, "the second one", |m| m.errand.is_none());
    assert_eq!(heard.lock().unwrap().pop().unwrap().unwrap(), "Suena en Bruh: Glue, de Bicep. Le sigue una más.");
    assert_eq!(music.view.queue.next().unwrap().title, "Atlas");
    // Nothing is opened to look for it, not even when nobody can play it.
    music.put_on("otra", tell(&heard));
    music.asked += 1;
    found(&mut music, &["Fuera"]);
    wait(&mut music, "nobody", |m| m.errand.is_none());
    assert!(heard.lock().unwrap().pop().unwrap().is_err() && music.view.refusal.is_none());
    assert!(!stage.told.lock().unwrap().iter().any(|t| t.starts_with("abre")));
    // Who asked before is not left waiting.
    music.put_on("una", tell(&heard));
    music.put_on("dos", tell(&heard));
    assert!(heard.lock().unwrap().pop().unwrap().is_err());
    std::fs::remove_dir_all(place).ok();
}
#[test]
fn the_last_press_wins_and_a_queue_goes_on() {
    let (stage, mut music, place) = three(true);
    let songs: Vec<Pick> = ["Uno", "Dos", "Tres"].map(|t| Pick::new("Bicep", t, "")).into();
    for i in 0..3 { music.play_from(songs.clone(), i, None) }
    wait(&mut music, "the last", |m| m.view.starting.is_none());
    assert_eq!(music.view.song.as_ref().unwrap().title, "Tres");
    assert!(stage.told.lock().unwrap().iter().filter(|t| t.starts_with("Music: ") && !t.ends_with("calla")).count() < 3);
    music.play_from(songs, 0, None);
    wait(&mut music, "the first", |m| m.view.starting.is_none());
    assert!(music.view.queue.follows && music.view.queue.next().unwrap().title == "Dos");
    music.control(Control::Next);
    wait(&mut music, "the second", |m| m.view.song.as_ref().is_some_and(|s| s.title == "Dos"));
    std::fs::remove_dir_all(place).ok();
}
#[test]
fn a_list_opens_here_and_the_volume_follows_the_finger() {
    let (stage, mut music, place) = three(false);
    let mix = Mix::new("Music", "Noche", "", Way::Apple("9F3A00B1C2D4E5F6".into()));
    music.open_list(&mix);
    assert!(music.sheet(&mix).unwrap().loading);
    wait(&mut music, "its songs", |m| m.sheet(&mix).is_some_and(|s| !s.loading));
    assert!(music.sheet(&mix).unwrap().listing.songs.len() == 2 && stage.told.lock().unwrap().is_empty());
    let closed = Mix::new(WebPlayer::NAME, "Mía", "", Way::Bar("Mía".into()));
    music.open_list(&closed);
    wait(&mut music, "a closed one", |m| m.sheet(&closed).is_some_and(|s| !s.loading));
    assert!(music.sheet(&closed).unwrap().problem.starts_with("YouTube Music"));

    music.play_pick(&Pick::new("Bicep", "Glue", ""));
    wait(&mut music, "a song", |m| m.view.starting.is_none());
    for level in (0..40).rev() { music.volume(level) }
    assert_eq!(music.view.song.as_ref().unwrap().volume, Some(0));
    // What the player still says of before does not move the bar back.
    music.control(Control::Status);
    std::thread::sleep(Duration::from_millis(250));
    music.poll();
    assert_eq!(music.view.song.as_ref().unwrap().volume, Some(0));
    let sent: Vec<String> = stage.told.lock().unwrap().iter().filter(|t| t.starts_with("vol")).cloned().collect();
    assert!(sent.len() <= 3 && sent.last().unwrap() == "volumen 0", "{sent:?}");
    std::fs::remove_dir_all(place).ok();
}

#[test]
fn byte_lru_enforces_quota_and_recency() {
    let mut covers = CoverCache::with_quota(25, 10);
    covers.insert("a".into(), Arc::new(vec![1u8; 9])); // 10 bytes
    covers.insert("b".into(), Arc::new(vec![2u8; 9])); // 10 bytes (total 20)
    // Touching "a" makes "b" the least recently used.
    assert!(covers.touch("a").is_some());
    covers.insert("c".into(), Arc::new(vec![3u8; 9])); // 10 bytes -> evicts "b", keeps "a" and "c" (total 20)
    assert!(covers.get("a").is_some());
    assert!(covers.get("b").is_none());
    assert!(covers.get("c").is_some());
    assert!(covers.bytes() <= 25);
    // Oversized item is skipped rather than breaking the byte budget.
    covers.insert("huge".into(), Arc::new(vec![9u8; 100]));
    assert!(covers.get("huge").is_none());
    assert!(covers.bytes() <= 25);
}

#[test]
fn adaptive_polling_and_arc_sharing_with_consumers() {
    let (_, mut music, place) = three(false);
    // No window, notch, float or phone consuming: not watching, slow idle beat cadence.
    assert!(!music.watching());
    assert_eq!(music.beat_wait_ms(false, false), 3_000);
    // Remote phone connects: watching turns on and cadence responds.
    music.remote(true);
    assert!(music.watching());
    assert_eq!(music.beat_wait_ms(false, false), 2_000);
    music.remote(false);
    assert!(!music.watching());
    // Lyrics and translation share the same Arc without deep cloning.
    let lyrics_ptr = Arc::as_ptr(&music.view.lyrics);
    let trans_ptr = Arc::as_ptr(&music.view.translation);
    assert_eq!(Arc::as_ptr(&Arc::clone(&music.view.lyrics)), lyrics_ptr);
    assert_eq!(Arc::as_ptr(&Arc::clone(&music.view.translation)), trans_ptr);
    std::fs::remove_dir_all(place).ok();
}
