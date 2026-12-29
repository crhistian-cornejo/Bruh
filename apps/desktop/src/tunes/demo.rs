//! For the pictures of a script only: players that pretend, with the invented songs of `Scripts/Tools/Captures.swift`.
//! Nothing here touches a real player, the sound or the network.
use bruh_system::{Done, capture::{Capture, Ear}, music::{Announce, Blocked, Control, Mix, Music, Dj, NoMinds, OtherPlayer, Parts, Players, Song, SpotifyAccount, Watch, Way}, net::{Ask, Net, Reply}, prefs::Prefs, rhythm::Bands, secrets::Pretend, words::clock};
use std::{path::PathBuf, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}};

const WORDS: &str = "[00:52.00]Las calles se encienden despacio\n[00:58.00]y la ciudad no quiere dormir\n[01:04.00]Luz de neón sobre tu cara\n[01:10.00]bailando sin mirar atrás\n[01:16.00]Cada latido marca el paso\n[01:22.00]que nos lleva hasta el final\n[01:28.00]Luz de neón";

pub struct Stage { song: Mutex<Song>, lyrics: Mutex<String>, slow: Arc<AtomicBool>, mute: AtomicBool, deaf: AtomicBool }
impl Stage {
    /// Another song, or the same one paused, as a player would say it.
    pub fn set(&self, title: &str, artist: &str, position: f64, playing: bool) {
        let mut song = self.song.lock().unwrap();
        (song.title, song.artist, song.position, song.at, song.playing) = (title.into(), artist.into(), position, clock(), playing);
    }
    /// He takes long to choose, to see him thinking.
    /// Nothing plays anywhere.
    pub fn mute(&self, on: bool) { self.mute.store(on, Ordering::Relaxed); }
    /// It has none of the songs it is asked for.
    pub fn deaf(&self, on: bool) { self.deaf.store(on, Ordering::Relaxed); }
    pub fn slow(&self, on: bool) { self.slow.store(on, Ordering::Relaxed); }
    pub fn lyrics(&self, on: bool) { *self.lyrics.lock().unwrap() = if on { WORDS.into() } else { String::new() }; }
}
impl Players for Stage {
    fn open(&self, app: &str) -> bool { app == "Music" }
    fn installed(&self, _: &str) -> bool { false }
    fn launch(&self, _: &str) -> bool { false }
    fn read(&self, app: &str, command: Control) -> Result<Option<Song>, Blocked> {
        if app != "Music" || self.mute.load(Ordering::Relaxed) { return Ok(None) }
        let mut song = self.song.lock().unwrap();
        match command {
            Control::Toggle => { (song.position, song.at, song.playing) = (song.time(), clock(), !song.playing); }
            Control::Seek(to) => { (song.position, song.at) = (to, clock()); }
            Control::Volume(level) => song.volume = Some(level),
            Control::Shuffle => song.shuffle = !song.shuffle,
            Control::Repeating => song.repeating = !song.repeating,
            _ => {}
        }
        // As a player answers: where the song is now.
        (song.position, song.at) = (song.time(), clock());
        Ok(Some(song.clone()))
    }
    fn assets(&self, _: &Song) -> (Option<Vec<u8>>, String) { (std::env::var("BRUH_COVERS").ok().and_then(|f| std::fs::read(std::path::Path::new(&f).join("c01.jpg")).ok()), self.lyrics.lock().unwrap().clone()) }
    fn sounding(&self) -> Option<OtherPlayer> { None }
    fn elsewhere(&self, _: bool) -> Option<OtherPlayer> { None }
    fn lists(&self) -> Vec<Mix> {
        [("Spotify", "Tus me gusta"), ("Music", "Correr sin parar"), ("YouTube Music", "Mi supermix"), ("Spotify", "Madrugada"), ("Music", "Domingo lento"), ("YouTube Music", "Para programar")]
            .into_iter().enumerate().map(|(i, (app, name))| Mix { art: Some(format!("https://i.scdn.co/demo/c{:02}/", i + 11)), ..Mix::new(app, name, "42 canciones", if app == "Music" { Way::Apple(format!("9F3A00B1C2D4E5F{i}")) } else { Way::Bar(name.into()) }) }).collect()
    }
    fn tracks(&self, _: &str) -> Vec<bruh_system::music::Pick> { (0..24).map(|i| { let s = SHOP[i % SHOP.len()]; bruh_system::music::Pick { seconds: 150.0 + (i * 13 % 97) as f64, ..bruh_system::music::Pick::new(s.1, s.0, s.2) } }).collect() }
    fn list_cover(&self, _: &str) -> Option<Vec<u8>> { None }
    fn play(&self, _: &Way) -> bool { true }
    fn play_song(&self, artist: &str, title: &str) -> bool { if self.deaf.load(Ordering::Relaxed) { return false } self.set(title, artist, 0.0, true); true }
    fn web(&self, _: &str) -> Option<String> { None }
    fn visit(&self, _: &str) -> bool { true }
    fn watch(&self, _: Announce) -> Option<Watch> { None }
}
/// The invented songs of the catalogue: title, who sings it, its record and why it goes here.
const SHOP: [(&str, &str, &str, &str); 10] = [
    ("Marea baja", "Lena Mora", "Costa interior", "Empieza casi en silencio, como tu tarde."),
    ("Cartas a nadie", "Los Faros", "Kilómetro cero", "La misma guitarra, un paso más lenta."),
    ("Bosque", "Ada Ruiz", "Interior noche", "Voz muy cerca y nada más."),
    ("Ventana abierta", "Lena Mora", "Costa interior", "Aquí entra un poco de luz."),
    ("Sala de espera", "Nubes", "Domingo", "Para que respire la lista."),
    ("Tren nocturno", "Los Faros", "Kilómetro cero", "Sube el pulso sin despertarte."),
    ("Papel mojado", "Ada Ruiz", "Interior noche", "La letra se queda contigo."),
    ("Última luz", "Nubes", "Domingo", "Para cerrar despacio."),
    ("Faroles", "Canción de ejemplo", "Neón", ""), ("Luz de neón", "Canción de ejemplo", "Neón", "")];
/// Whoever is in the invented catalogue.
const WHO: [&str; 12] = ["Lena Mora", "Los Faros", "Ada Ruiz", "Nubes", "Lena Brandt", "Elías Monte", "Noche Faro", "Marea Alta y la Orquesta del Puerto", "Iris Vega", "Kilómetro", "Canción de ejemplo", "Bruma"];
/// What the invented records are called and how many days ago each came out.
const RECORDS: [(&str, i64, bool); 9] = [("Hasta que amanezca", 6, true), ("Casi verano", 27, true), ("Dos vasos en la mesa de la cocina (con la Orquesta del Puerto)", 62, true), ("Costa interior", 140, false), ("Interior noche", 420, false), ("Kilómetro cero", 900, false), ("Domingo", 1500, false), ("Neón", 2200, false), ("Primeras luces", 3100, false)];
fn cover(n: usize) -> String { format!("https://is1-ssl.mzstatic.com/demo/c{:02}/100x100bb.jpg", n % 18 + 1) }
struct Shop;
impl Net for Shop {
    fn ask(&self, ask: Ask) -> Done<Reply> {
        let url = simple(&ask.url.replace("%20", " ").replace('+', " "));
        let ok = |body: String| Ok(Reply { status: 200, body: body.into_bytes() });
        // The page of an artist: their portrait and who is like them.
        if let Some(n) = url.split("music.apple.com/pe/artist/").nth(1).and_then(|n| n.parse::<usize>().ok()) {
            let near: Vec<_> = (1..11).map(|i| (n + i) % WHO.len()).map(|i| serde_json::json!({ "title": WHO[i], "artwork": { "dictionary": { "url": format!("https://is1-ssl.mzstatic.com/demo/p{:02}/{{w}}x{{h}}{{c}}.{{f}}", i % 6 + 1) } } })).collect();
            return ok(format!(r#"<meta property="og:image" content="https://is1-ssl.mzstatic.com/image/thumb/demo/p{:02}/1200x630cw.png"><script id="serialized-server-data">{}</script>"#, n % 6 + 1, serde_json::json!({ "data": [{ "data": { "sections": [{ "id": "x SimilarArtists", "items": near }] } }] })));
        }
        if !url.contains("itunes.apple.com") { return Err("sin red".into()) }
        let named = WHO.iter().position(|w| url.contains(&simple(w)));
        let today = chrono::Local::now().date_naive();
        let song = |i: usize, who: &str| { let s = SHOP[i % SHOP.len()]; serde_json::json!({ "wrapperType": "track", "artistName": who, "trackName": s.0, "collectionName": s.2, "releaseDate": format!("20{:02}-01-01T00:00:00Z", 26 - i % 9), "trackTimeMillis": 164_000 + i * 9_700, "artworkUrl100": cover(i), "trackViewUrl": "https://music.apple.com/pe/song/1", "collectionViewUrl": "https://music.apple.com/pe/album/1" }) };
        let rows: Vec<_> = if url.contains("entity=musicartist") {
            named.filter(|n| url.contains(&format!("term={}&", simple(WHO[*n])))).map(|n| serde_json::json!({ "wrapperType": "artist", "artistId": n + 1, "artistName": WHO[n], "artistLinkUrl": format!("https://music.apple.com/pe/artist/{n}") })).into_iter().collect()
        } else if url.contains("/lookup") && url.contains("entity=album") {
            let n = url.split("id=").nth(1).and_then(|r| r.split('&').next()).and_then(|r| r.parse::<usize>().ok()).unwrap_or(1) - 1;
            RECORDS.iter().enumerate().map(|(i, r)| serde_json::json!({ "wrapperType": "collection", "artistName": WHO[n % WHO.len()], "collectionId": 100 + i, "collectionName": if r.2 { format!("{} - Single", r.0) } else { r.0.into() }, "releaseDate": format!("{}T00:00:00Z", today - chrono::Days::new(r.1 as u64)), "artworkUrl100": cover(n + i * 2), "collectionViewUrl": "https://music.apple.com/pe/album/1" })).collect()
        } else if url.contains("/lookup") { (0..10).map(|i| song(i, SHOP[i].1)).collect() }
        else if let Some(n) = named.filter(|_| url.contains("artistterm")) { (0..10).map(|i| song(i, WHO[n])).collect() }
        else { let one: Vec<_> = (0..SHOP.len()).filter(|i| url.contains(&simple(SHOP[*i].0))).map(|i| song(i, SHOP[i].1)).collect(); if one.is_empty() { (0..5).map(|i| song(i, SHOP[i].1)).collect() } else { one } };
        ok(serde_json::json!({ "results": rows }).to_string())
    }
}
/// The letters alone, so that an address and a title are compared.
fn simple(text: &str) -> String {
    let text = ["%C3%A1", "%C3%A9", "%C3%AD", "%C3%B3", "%C3%BA"].iter().zip("áéíóú".chars()).fold(text.to_owned(), |t, (code, letter)| t.replace(code, &letter.to_string()));
    text.to_lowercase().chars().map(|c| match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' => 'u', c => c }).collect()
}
struct Pretends(Arc<AtomicBool>);
impl Dj for Pretends {
    fn choose(&self, _: &str) -> Done<String> {
        std::thread::sleep(std::time::Duration::from_millis(if self.0.load(Ordering::Relaxed) { 9000 } else { 300 }));
        let songs: Vec<_> = SHOP[..8].iter().map(|s| serde_json::json!({ "cancion": s.0, "artista": s.1, "motivo": s.3 })).collect();
        Ok(serde_json::json!({ "dice": "Empiezo suave y te voy subiendo. Avísame si corro.", "canciones": songs }).to_string())
    }
}
struct Deaf;
impl Ear for Deaf {
    fn sources(&self, _: &str, _: &str) -> Vec<u32> { vec![] }
    fn listen(&self, _: &[u32]) -> Done<Capture> { Ok(Capture::new(Arc::new(Bands::new(48_000.0)), ())) }
}

pub fn music(home: PathBuf, wake: Arc<dyn Fn() + Send + Sync>) -> (Music, Arc<Stage>) {
    let song = Song { app: "Music".into(), title: "Marea baja".into(), artist: "Lena Brandt".into(), media_id: "song".into(), duration: 202.0, playing: true, position: 64.0, volume: Some(50), ..Song::default() };
    let stage = Arc::new(Stage { song: Mutex::new(song), lyrics: Mutex::default(), slow: Arc::default(), mute: AtomicBool::default(), deaf: AtomicBool::default() });
    let (net, prefs): (Arc<dyn Net>, _) = (if std::env::var_os("BRUH_CATALOGUE").is_some() { Arc::new(bruh_system::net::Internet) } else { Arc::new(Shop) }, Prefs::memory());
    let folder = home.join("casa-musica");
    let _ = std::fs::create_dir_all(&folder);
    // What has been heard these weeks, as the players would have told it.
    let at = bruh_system::words::now();
    let heard: Vec<_> = (0..90usize).map(|i| { let s = SHOP[(i * 7 + i / 5) % 8]; let who = if i % 6 == 5 { WHO[4 + i % 6] } else { s.1 }; serde_json::json!({ "app": "Music", "title": s.0, "artist": who, "album": s.2, "duration": 200.0, "start": at - (90 - i) as f64 * 9_000.0, "seconds": 120.0 + (i % 5) as f64 * 16.0, "bpm": 96 + i % 20 }) }).collect();
    if std::env::var_os("BRUH_EMPTY").is_none() { let _ = std::fs::write(folder.join("escuchas.json"), serde_json::json!(heard).to_string()); }
    let music = Music::new(Parts {
        players: stage.clone(), ear: Arc::new(Deaf), net: net.clone(), minds: Arc::new(NoMinds), dj: Arc::new(Pretends(stage.slow.clone())), account: SpotifyAccount::new(net, Arc::new(Pretend::default()), prefs.clone()),
        prefs, folder, country: "PE".into(), wake,
    });
    (music, stage)
}
