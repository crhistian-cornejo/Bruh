use std::{io::{Read, Write}, net::TcpListener, sync::{Arc, Mutex, atomic::{AtomicU64, Ordering::SeqCst}}, time::{Duration, Instant}};

use base64::Engine;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};

use super::Pick;
use crate::{Done, net::{Ask, Net}, prefs::Prefs, secrets::Secrets, words::{address, now, quoted, rule}};

const SLOT: &str = "spotify.session";
const NO: &str = mark!("No se dio el permiso en Spotify.");

/// The user's own Spotify, for their lists and what they play most. The app of Spotify does not say them to other programs, so it takes
/// an identifier the user makes once in Spotify's panel. The session stays with the secrets, and only Spotify gets it.
#[derive(Clone)]
pub struct SpotifyAccount(Arc<Inner>);
struct Inner { net: Arc<dyn Net>, secrets: Arc<dyn Secrets>, prefs: Prefs, session: Mutex<Option<Session>>, state: Mutex<State>, turn: AtomicU64 }
#[derive(Clone, Default)]
struct State { connected: bool, waiting: bool, problem: String }
#[derive(Clone, Serialize, Deserialize)]
struct Session { access: String, refresh: String, until: f64 }

#[derive(Deserialize)]
struct Page<T> { items: Vec<Option<T>> }
#[derive(Clone, Debug, Deserialize)]
struct Image { url: String }
#[derive(Clone, Debug, Deserialize)]
struct Count { total: Option<u32> }
#[derive(Clone, Debug, Deserialize)]
struct Named { name: String }
#[derive(Clone, Debug, Deserialize)]
struct Album { images: Option<Vec<Image>> }
#[derive(Clone, Debug, Deserialize)]
pub struct List { pub name: String, pub uri: String, images: Option<Vec<Image>>, items: Option<Count>, tracks: Option<Count> }
#[derive(Clone, Debug, Deserialize)]
pub struct Track { pub name: String, pub uri: String, artists: Vec<Named>, album: Option<Album>, #[serde(default)] duration_ms: Option<f64> }

impl List {
    pub fn total(&self) -> Option<u32> { self.items.as_ref().and_then(|c| c.total).or_else(|| self.tracks.as_ref().and_then(|c| c.total)) }
    pub fn art(&self) -> Option<String> { self.images.as_ref()?.first().map(|i| i.url.clone()) }
}
impl Track {
    pub fn who(&self) -> String { self.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ") }
    pub fn art(&self) -> Option<String> { self.album.as_ref()?.images.as_ref()?.first().map(|i| i.url.clone()) }
}

impl SpotifyAccount {
    pub const PORT: u16 = 8917;
    pub const CALLBACK: &str = "http://127.0.0.1:8917/callback";
    /// Where the user makes the identifier.
    pub const PANEL: &str = "https://developer.spotify.com/dashboard/create";
    /// Only to read. What plays is still told to the app of Spotify.
    pub const SCOPES: &str = "playlist-read-private playlist-read-collaborative user-top-read";

    pub fn new(net: Arc<dyn Net>, secrets: Arc<dyn Secrets>, prefs: Prefs) -> Self {
        let state = State { connected: secrets.has(SLOT), ..State::default() };
        Self(Arc::new(Inner { net, secrets, prefs, session: Mutex::default(), state: Mutex::new(state), turn: AtomicU64::new(0) }))
    }
    fn state(&self) -> std::sync::MutexGuard<'_, State> { self.0.state.lock().unwrap() }
    pub fn connected(&self) -> bool { self.state().connected }
    pub fn waiting(&self) -> bool { self.state().waiting }
    pub fn problem(&self) -> String { self.state().problem.clone() }
    pub fn client(&self) -> String { self.0.prefs.text("spotifyClient") }

    pub fn valid(client: &str) -> bool { rule!(r"^[0-9a-f]{32}$").is_match(client) }
    pub fn challenge(verifier: &str) -> String { plain(&Sha256::digest(verifier)) }
    pub fn authorize(client: &str, verifier: &str, state: &str) -> String {
        address("https://accounts.spotify.com/authorize", &[("client_id", client), ("response_type", "code"), ("redirect_uri", Self::CALLBACK), ("scope", Self::SCOPES), ("state", state),
            ("code_challenge_method", "S256"), ("code_challenge", &Self::challenge(verifier))])
    }
    /// The code in the first line of what the browser brings back, only if it answers to this request.
    pub fn code(request: &str, state: &str) -> Option<Done<String>> {
        let line = request.split("\r\n").next()?.strip_prefix("GET ")?;
        if !line.starts_with("/callback?") { return None }
        let url = url::Url::parse(&format!("http://127.0.0.1{}", line.split(' ').next()?)).ok()?;
        let field = |name: &str| url.query_pairs().find(|(n, _)| n == name).map(|(_, v)| v.into_owned());
        if field("state")? != state { return None }
        Some(field("code").filter(|c| !c.is_empty()).ok_or(bruh_lang::tr(NO).into()))
    }

    /// Opens Spotify's page with `open` and waits for the browser to come back, five minutes at most.
    pub fn connect(&self, client: &str, open: impl FnOnce(&str) + Send + 'static) {
        let client = client.trim().to_lowercase();
        if !Self::valid(&client) { self.state().problem = t!("El Client ID son 32 letras y números. Cópialo del panel de Spotify.").into(); return }
        self.0.prefs.set("spotifyClient", &client);
        self.cancel();
        let turn = self.0.turn.load(SeqCst);
        *self.state() = State { waiting: true, problem: String::new(), connected: self.connected() };
        let me = self.clone();
        std::thread::spawn(move || {
            let result = me.wait(&client, turn, open);
            if me.0.turn.load(SeqCst) != turn { return }
            let mut state = me.state();
            state.waiting = false;
            match result { Ok(true) => state.connected = true, Ok(false) => {} Err(why) => state.problem = why }
        });
    }
    /// False when nobody came back.
    fn wait(&self, client: &str, turn: u64, open: impl FnOnce(&str)) -> Done<bool> {
        let (verifier, state) = (random(), random());
        let busy = |_| tf!("Otro programa usa el puerto {}.", Self::PORT);
        // One that was just cancelled takes a moment to let go of the door.
        let listener = (0..10).find_map(|i| { if i > 0 { std::thread::sleep(Duration::from_millis(60)) } TcpListener::bind(("127.0.0.1", Self::PORT)).ok() }).ok_or(()).map_err(busy)?;
        listener.set_nonblocking(true).map_err(|_| busy(()))?;
        open(&Self::authorize(client, &verifier, &state));
        let end = Instant::now() + Duration::from_secs(300);
        while Instant::now() < end && self.0.turn.load(SeqCst) == turn {
            let Ok((mut line, _)) = listener.accept() else { std::thread::sleep(Duration::from_millis(100)); continue };
            let _ = (line.set_nonblocking(false), line.set_read_timeout(Some(Duration::from_secs(3))), line.set_write_timeout(Some(Duration::from_secs(3))));
            let mut data = [0; 8192];
let read = line.read(&mut data).unwrap_or(0);
            let answer = Self::code(&String::from_utf8_lossy(&data[..read]), &state);
            let (code, words) = if answer.is_none() { ("404 Not Found", t!("Esta página es de Bruh.")) } else { ("200 OK", t!("Listo. Ya puedes volver a Bruh.")) };
            let page = format!("<!doctype html><meta charset=utf-8><title>Bruh</title><body style=\"font:17px system-ui;display:grid;place-items:center;height:90vh;background:#111;color:#eee\">{words}");
            let _ = write!(line, "HTTP/1.1 {code}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
            let Some(answer) = answer else { continue };
            let session = self.trade(&[("grant_type", "authorization_code"), ("code", &answer?), ("redirect_uri", Self::CALLBACK), ("client_id", client), ("code_verifier", &verifier)], None)?;
            *self.0.session.lock().unwrap() = Some(session);
            return Ok(true);
        }
        Ok(false)
    }
    pub fn cancel(&self) { self.0.turn.fetch_add(1, SeqCst); self.state().waiting = false; }
    pub fn leave(&self) { *self.0.session.lock().unwrap() = None; self.forget() }
    fn forget(&self) { self.cancel(); self.state().connected = false; let _ = self.0.secrets.save(SLOT, None); }

    fn trade(&self, fields: &[(&str, &str)], old: Option<&str>) -> Done<Session> {
        #[derive(Deserialize)]
        struct Answer { access_token: String, refresh_token: Option<String>, expires_in: f64 }
        let form = fields.iter().map(|(name, value)| format!("{name}={}", quoted(value))).collect::<Vec<_>>().join("&");
        let reply = self.0.net.ask(Ask::post("https://accounts.spotify.com/api/token", "application/x-www-form-urlencoded", form.into(), 15.0))?;
        let good = (reply.status == 200).then(|| serde_json::from_slice::<Answer>(&reply.body).ok()).flatten();
        let good = good.and_then(|a| Some(Session { refresh: a.refresh_token.or(old.map(Into::into))?, access: a.access_token, until: now() + a.expires_in - 60.0 }));
        let Some(session) = good else {
            // Only a session that Spotify says is over is forgotten. Anything else may be the network.
            if reply.text().contains("invalid_grant") { self.forget(); return Err(t!("La sesión de Spotify caducó. Conéctala otra vez.").into()) }
            return Err(t!("Spotify no aceptó la conexión. Revisa el Client ID y la dirección de vuelta.").into());
        };
        if let Ok(kept) = serde_json::to_string(&session) { let _ = self.0.secrets.save(SLOT, Some(&kept)); }
        Ok(session)
    }
    /// Two questions at once do not spend the same renewal: the second one waits here.
    fn token(&self) -> Done<String> {
        let mut kept = self.0.session.lock().unwrap();
        if kept.is_none() { *kept = self.0.secrets.read(SLOT).and_then(|text| serde_json::from_str(&text).ok()) }
        let Some(session) = kept.clone() else { self.state().connected = false; return Err(t!("Conecta tu cuenta de Spotify.").into()) };
        if session.until > now() { return Ok(session.access) }
        let fresh = self.trade(&[("grant_type", "refresh_token"), ("refresh_token", &session.refresh), ("client_id", &self.client())], Some(&session.refresh));
        *kept = match &fresh { Ok(new) => Some(new.clone()), Err(_) if !self.connected() => None, Err(_) => Some(session) };
        fresh.map(|s| s.access)
    }
    fn get<T: DeserializeOwned>(&self, path: &str, query: &[(&str, &str)]) -> Done<T> {
        let ask = Ask::get(address(&format!("https://api.spotify.com/v1/{path}"), query), 12.0).head("Authorization", &format!("Bearer {}", self.token()?));
        let reply = self.0.net.ask(ask)?;
        Err(match reply.status {
            200 => return serde_json::from_slice(&reply.body).map_err(|_| t!("Spotify no respondió bien.").into()),
            401 => {
                if let Some(session) = self.0.session.lock().unwrap().as_mut() { session.until = 0.0 }
                t!("Spotify pidió renovar la sesión. Vuelve a intentarlo.")
            }
            403 => t!("Spotify no lo permite con esta cuenta. La app de su panel necesita Premium."),
            429 => t!("Spotify pide esperar un poco antes de volver a preguntar."),
            _ => t!("Spotify no respondió bien."),
        }.into())
    }

    pub fn lists(&self) -> Done<Vec<List>> { Ok(self.get::<Page<List>>("me/playlists", &[("limit", "50")])?.items.into_iter().flatten().collect()) }
    pub fn most(&self) -> Done<Vec<Track>> { Ok(self.get::<Page<Track>>("me/top/tracks", &[("limit", "12"), ("time_range", "short_term")])?.items.into_iter().flatten().collect()) }
    /// The picture of an artist, only when the name is the same.
    pub fn portrait(&self, name: &str) -> Done<Option<String>> {
        #[derive(Deserialize)]
        struct One { name: String, images: Option<Vec<Image>> }
        #[derive(Deserialize)]
        struct Found { artists: Page<One> }
        let all = self.get::<Found>("search", &[("type", "artist"), ("limit", "5"), ("q", name)])?.artists.items;
        Ok(all.into_iter().flatten().find(|a| crate::words::fold(&a.name) == crate::words::fold(name)).and_then(|a| a.images?.into_iter().next()).map(|i| i.url))
    }
    pub fn find(&self, pick: &Pick) -> Done<Option<Track>> {
        #[derive(Deserialize)]
        struct Found { tracks: Page<Track> }
        let words = format!("track:{} artist:{}", pick.title, pick.artist);
        Ok(self.get::<Found>("search", &[("type", "track"), ("limit", "5"), ("q", &words)])?.tracks.items.into_iter().flatten().find(|t| super::matches(&Pick { artist: super::lead(&pick.artist), ..pick.clone() }, &[(t.who(), t.name.clone())]).is_some()))
    }
    /// The songs of a list that only its owner sees.
    pub fn tracks(&self, uri: &str) -> Done<Vec<Pick>> {
        #[derive(Deserialize)]
        struct Row { item: Option<Track>, track: Option<Track> }
        let id = uri.strip_prefix("spotify:playlist:").filter(|i| rule!(r"^[A-Za-z0-9]{10,40}$").is_match(i)).ok_or_else(|| t!("Spotify no respondió bien.").to_string())?;
        // It was called one way and now is called the other.
        let rows = self.get::<Page<Row>>(&format!("playlists/{id}/items"), &[("limit", "100")]).or_else(|_| self.get::<Page<Row>>(&format!("playlists/{id}/tracks"), &[("limit", "100")]))?;
        Ok(rows.items.into_iter().flatten().filter_map(|r| r.item.or(r.track)).map(|t| Pick { art: t.art(), uri: Some(t.uri.clone()), seconds: t.duration_ms.unwrap_or(0.0) / 1000.0, ..Pick::new(&t.who(), &t.name, "") }).collect())
    }
}

fn plain(data: &[u8]) -> String { base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(data) }
/// 48 bytes from the system's own generator.
fn random() -> String { plain(&(0..3).flat_map(|_| uuid::Uuid::new_v4().into_bytes()).collect::<Vec<_>>()) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{net::Reply, secrets::Pretend};

    #[test]
    fn only_the_answer_to_this_request() {
        // The example of RFC 7636.
        assert_eq!(SpotifyAccount::challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert!(SpotifyAccount::valid(&"a1".repeat(16)) && !SpotifyAccount::valid("abc"));
        let back = |line: &str| SpotifyAccount::code(&format!("{line} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"), "s1");
        assert_eq!(back("GET /callback?code=abc&state=s1"), Some(Ok("abc".into())));
        assert_eq!(back("GET /callback?error=access_denied&state=s1"), Some(Err(NO.into())));
        for line in ["GET /callback?code=abc&state=otro", "GET /favicon.ico", "GET /callback?code=abc"] { assert_eq!(back(line), None) }
        let link = SpotifyAccount::authorize("c", "v", "s1");
        assert!(link.contains("code_challenge_method=S256") && !link.contains("code_verifier") && !link.contains("modify"));
        let list = r#"{"items":[null,{"name":"Madrugada","uri":"spotify:playlist:1","images":null,"items":{"total":42}}]}"#;
        assert_eq!(serde_json::from_str::<Page<List>>(list).unwrap().items[1].as_ref().unwrap().total(), Some(42));
        assert_eq!(random().len(), 64);
    }

    /// Spotify, with a session that has to be renewed and then ends.
    struct Service(Mutex<Vec<String>>);
    impl Net for Service {
        fn ask(&self, ask: Ask) -> Done<Reply> {
            let mut seen = self.0.lock().unwrap();
            seen.push(ask.url.clone());
            let (status, body) = if ask.url.ends_with("/token") {
                let form = String::from_utf8(ask.body.unwrap()).unwrap();
                if form.contains("refresh_token=viejo") { (200, r#"{"access_token":"nuevo","expires_in":3600}"#) } else { (400, r#"{"error":"invalid_grant"}"#) }
            } else {
                assert!(ask.heads.iter().any(|h| h.1 == "Bearer nuevo"));
                (200, r#"{"items":[{"name":"Lista","uri":"spotify:playlist:1","images":[{"url":"https://i.scdn.co/a"}],"tracks":{"total":3}}]}"#)
            };
            Ok(Reply { status, body: body.into() })
        }
    }
    #[test]
    fn it_renews_and_forgets_only_what_is_over() {
        let secrets = Arc::new(Pretend::default());
        let session = |refresh: &str| serde_json::to_string(&Session { access: "a".into(), refresh: refresh.into(), until: 0.0 }).unwrap();
        secrets.save(SLOT, Some(&session("viejo"))).unwrap();
        let net = Arc::new(Service(Mutex::default()));
        let account = SpotifyAccount::new(net.clone(), secrets.clone(), Prefs::memory());
        assert!(account.connected());
        assert_eq!(account.lists().unwrap()[0].total(), Some(3));
        account.lists().unwrap();
        assert_eq!(net.0.lock().unwrap().iter().filter(|u| u.ends_with("/token")).count(), 1);
        assert!(secrets.read(SLOT).unwrap().contains("viejo"));
        secrets.save(SLOT, Some(&session("acabado"))).unwrap();
        let account = SpotifyAccount::new(net, secrets.clone(), Prefs::memory());
        assert!(account.lists().unwrap_err().contains("caducó") && !account.connected() && !secrets.has(SLOT));
        account.connect("abc", |_| panic!("the page must not open"));
        assert!(account.problem().starts_with("El Client ID"));
    }
}
