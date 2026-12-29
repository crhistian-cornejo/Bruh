//! Moves a call: the connection, the devices and the clock on one side, and what [`Talk`] decides on the other.
use crate::clock::now;
use crate::credit::Credit;
use crate::line::Line;
use crate::room::{Device, Room};
use crate::ear::{Ear, Mouth, Sense};
use crate::meter::Meter;
use crate::microphone::headphones;
use crate::relay::Relay;
use crate::talk::{Answers, Cut, Do, Event, Keys, OFFLINE, Phase, Setup, Sound, Talk};
use crate::wire::{Provider, Request};
use futures_util::{SinkExt, StreamExt};
use rustls::{ClientConfig, RootCertStore};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::JoinHandle;
use tokio::time::{MissedTickBehavior, interval, sleep, timeout};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, WebSocketConfig, frame::coding::CloseCode};
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{Connector, MaybeTlsStream, WebSocketStream, connect_async_tls_with_config};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// What arrives at the thread of the call, from the app, the devices and the connections.
enum Word {
    End,
    Tell(String),
    Report(String),
    Result(String, String),
    Credit(Option<Credit>),
    /// How the microphone opened.
    Opened(Result<(), String>),
    Lost(String),
    Sound(Vec<u8>),
    /// Of a connection, with its number.
    Read(u32, Value),
    Cut(u32, Cut),
    /// For a call that the chat answers.
    Allowed(Result<(), String>),
    Sense(u32, Sense),
    Answer(String, bool),
    Announce(String),
}

/// How the ears and the mouth of a call answered by the chat are made, on the thread that uses them.
pub type Senses = Box<dyn FnOnce() -> (Box<dyn Ear>, Box<dyn Mouth>) + Send>;

/// What the relay shares with the app: that it is the one answering, and how loud the user is.
#[derive(Clone, Default)]
struct Shared {
    chat: Arc<AtomicBool>,
    meter: Arc<Meter>,
}

/// A spoken conversation in real time. It starts with Phonic while there is balance and goes on with Gemini.
/// It ends when it is dropped.
pub struct Call {
    say: UnboundedSender<Word>,
    line: Arc<Line>,
    phase: Arc<AtomicU8>,
    shared: Shared,
}

impl Call {
    /// Fails with what the user has to do first: a key or the balance. `on_event` is called from the thread of the call, never
    /// from this one, and the last event is always [`Event::Ended`].
    pub fn start(setup: Setup, keys: Keys, on_event: impl FnMut(Event) + Send + 'static) -> Result<Self, String> {
        let device = system_device(&setup);
        Self::with(setup, keys, device, on_event)
    }
    /// The same with other devices.
    pub fn with(setup: Setup, keys: Keys, device: Box<dyn Device>, on_event: impl FnMut(Event) + Send + 'static) -> Result<Self, String> {
        Self::with_senses(setup, keys, device, Box::new(crate::voice::system), headphones, on_event)
    }
    /// The same with other ears and mouth too, for when the chat answers. `covered` says whether there are headphones.
    pub fn with_senses(
        setup: Setup,
        keys: Keys,
        device: Box<dyn Device>,
        senses: Senses,
        covered: fn() -> bool,
        mut on_event: impl FnMut(Event) + Send + 'static,
    ) -> Result<Self, String> {
        let (say, words) = unbounded_channel();
        let ears = say.clone();
        let line = Arc::new(Line::new(move |piece| drop(ears.send(Word::Sound(piece)))));
        let (answers, names, microphone) = (setup.answers, setup.names.clone(), setup.microphone);
        // Without a voice service the call starts with the chat at once, if it may.
        let talk = match answers {
            Answers::Chat => Err(String::new()),
            _ => match Talk::new(setup, keys, line.clone()) {
                Err(why) if answers == Answers::Live => return Err(why),
                other => other,
            },
        };
        let shared = Shared::default();
        let phase = Arc::new(AtomicU8::new(Phase::Connecting as u8));
        let (own, seen, back, mine) = (line.clone(), phase.clone(), say.clone(), shared.clone());
        let run = move || {
            let clock = tokio::runtime::Builder::new_current_thread().enable_all().build();
            match clock {
                Ok(clock) => clock.block_on(async move {
                    let mut words = words;
                    let why = match talk {
                        Ok(talk) => drive(talk, device, own.clone(), seen.clone(), back.clone(), &mut words, &mut on_event).await,
                        Err(why) => Some(why),
                    };
                    if let Some(why) = why {
                        // Only now, so that the recogniser finds the microphone free.
                        mine.chat.store(true, Relaxed);
                        on_event(Event::Chat(why));
                        let (ear, mouth) = senses();
                        let heard = back.clone();
                        let heard = Arc::new(move |generation, sense| drop(heard.send(Word::Sense(generation, sense))));
                        let relay = Relay::new(ear, mouth, mine.meter.clone(), heard, &names, microphone, covered(), now());
                        chat(relay, own, seen, back, words, &mut on_event).await;
                    }
                }),
                Err(error) => on_event(Event::Ended { reason: error.to_string() }),
            }
        };
        std::thread::Builder::new().name("bruh-call".into()).spawn(run).map_err(|error| error.to_string())?;
        Ok(Self { say, line, phase, shared })
    }
    fn word(&self, word: Word) {
        let _ = self.say.send(word);
    }
    pub fn end(&self) {
        // The voice stops now, not when the thread gets to it.
        self.line.close();
        self.word(Word::End);
    }
    pub fn mute(&self, on: bool) {
        self.line.mute(on);
    }
    pub fn muted(&self) -> bool {
        self.line.muted()
    }
    /// News of the computer that he should know or say, such as a permission that has arrived.
    pub fn tell(&self, text: impl Into<String>) {
        self.word(Word::Tell(text.into()));
    }
    /// The answer of a task that he sent to the chat. The free service only hears that it finished.
    pub fn report(&self, answer: impl Into<String>) {
        self.word(Word::Report(answer.into()));
    }
    /// What a tool answered, for the `id` of its event.
    pub fn result(&self, id: impl Into<String>, text: impl Into<String>) {
        self.word(Word::Result(id.into(), text.into()));
    }
    /// The user wrote another balance in Settings, or took it away.
    pub fn set_balance(&self, balance: Option<f64>) {
        self.word(Word::Credit(balance.map(Credit::new)));
    }
    pub fn phase(&self) -> Phase {
        [Phase::Off, Phase::Connecting, Phase::Listening, Phase::Speaking][self.phase.load(Relaxed) as usize]
    }
    /// The answer of the chat so far, each time it grows, and `done` with the last of it.
    pub fn answer(&self, text: impl Into<String>, done: bool) {
        self.word(Word::Answer(text.into(), done));
    }
    /// Something to say aloud in a call that the chat answers.
    pub fn announce(&self, text: impl Into<String>) {
        self.word(Word::Announce(text.into()));
    }
    /// Whether the model of the chat is the one answering.
    pub fn chatting(&self) -> bool {
        self.shared.chat.load(Relaxed)
    }
    /// What the figure draws now: the voice that sounds and its last levels. Nothing once it is over.
    pub fn sound(&self) -> Option<Sound> {
        let phase = self.phase();
        let relayed = self.chatting();
        (phase != Phase::Off).then(|| if relayed { voiced(&self.shared.meter, phase) } else { sound(&self.line, phase) })
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        self.end();
    }
}

#[cfg(target_os = "macos")]
fn system_device(setup: &Setup) -> Box<dyn Device> {
    Box::new(crate::mac::audio::Engine::new(setup.microphone))
}
#[cfg(not(target_os = "macos"))]
fn system_device(setup: &Setup) -> Box<dyn Device> {
    Box::new(crate::other::Speakers::new(setup.microphone))
}

fn sound(line: &Line, phase: Phase) -> Sound {
    let his = phase == Phase::Speaking;
    let bars = if his { &line.his } else { &line.mine }.five(now());
    Sound { his, level: bars[0].max(bars[1] * 0.8), bars }
}

/// The system does not say how loud its voice is, so his mouth moves by the clock while he talks.
fn voiced(meter: &Meter, phase: Phase) -> Sound {
    let at = now();
    let his = phase == Phase::Speaking;
    let bars = if his { std::array::from_fn(|i| 0.3 + 0.4 * (at * 9.0 + i as f64 * 1.7).sin().abs() as f32) } else { meter.five(at) };
    Sound { his, level: bars[0].max(bars[1] * 0.8), bars }
}

/// A call that the chat answers, until it ends.
async fn chat(
    mut relay: Relay,
    line: Arc<Line>,
    phase: Arc<AtomicU8>,
    say: UnboundedSender<Word>,
    mut words: UnboundedReceiver<Word>,
    on_event: &mut dyn FnMut(Event),
) {
    phase.store(Phase::Connecting as u8, Relaxed);
    on_event(Event::Phase(Phase::Connecting));
    let allowed = say.clone();
    relay.ask(Box::new(move |how| drop(allowed.send(Word::Allowed(how)))));
    let mut beat = interval(Duration::from_millis(50));
    beat.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut last = Sound::default();
    loop {
        for event in relay.take() {
            if let Event::Phase(now) = event {
                phase.store(now as u8, Relaxed);
            }
            on_event(event);
        }
        if relay.phase == Phase::Off {
            return;
        }
        tokio::select! {
            word = words.recv() => match word {
                None | Some(Word::End) => relay.end(""),
                Some(Word::Allowed(how)) => relay.allowed(how, now()),
                Some(Word::Sense(generation, sense)) => relay.sense(generation, sense, now()),
                Some(Word::Answer(text, done)) => relay.answer(&text, done, now()),
                Some(Word::Announce(text)) => relay.announce(&text, now()),
                _ => {}
            },
            _ = beat.tick() => {
                relay.tick(now(), line.muted());
                let sound = voiced(&relay.meter, relay.phase);
                if sound != last {
                    on_event(Event::Level(sound));
                    last = sound;
                }
            }
        }
    }
}

async fn drive(
    mut talk: Talk,
    device: Box<dyn Device>,
    line: Arc<Line>,
    phase: Arc<AtomicU8>,
    say: UnboundedSender<Word>,
    words: &mut UnboundedReceiver<Word>,
    on_event: &mut dyn FnMut(Event),
) -> Option<String> {
    let (opened, lost) = (say.clone(), say.clone());
    let room = Room::new(device, line.clone(), move |how| drop(opened.send(Word::Opened(how))), move |why| drop(lost.send(Word::Lost(why))));
    let mut room = Some(room);
    let mut link: Option<Link> = None;
    let mut leaving = Vec::new();
    let mut beat = interval(Duration::from_millis(50));
    beat.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let (mut beats, mut last, mut started) = (0u32, Sound::default(), false);
    loop {
        let mut over = None;
        for next in talk.take() {
            match next {
                Do::Shut => leaving.extend(link.take().and_then(Link::close)),
                Do::Open { round, wait, request, hello } => link = Some(Link::open(round, wait, request, hello, talk.provider, say.clone())),
                Do::Post(row) => {
                    if let Some(link) = &link {
                        link.post(row);
                    }
                }
                // The chat takes over once the service has let go.
                Do::Tell(Event::Chat(why)) => over = Some(why),
                Do::Tell(event) => {
                    match &event {
                        Event::Phase(now) => phase.store(*now as u8, Relaxed),
                        // The microphone is free by the time the app knows, so it can listen for «Hey Bro» again.
                        Event::Ended { .. } => drop(room.take()),
                        _ => {}
                    }
                    on_event(event);
                }
            }
        }
        if talk.phase == Phase::Off {
            // A moment to say goodbye, so that the service stops counting.
            for task in leaving {
                let _ = timeout(Duration::from_millis(400), task).await;
            }
            drop(room.take());
            return over;
        }
        tokio::select! {
            word = words.recv() => match word {
                None | Some(Word::End) => talk.end(""),
                Some(Word::Opened(Ok(()))) => { started = true; talk.begin() }
                Some(Word::Opened(Err(why))) => talk.end(&why),
                Some(Word::Lost(why)) => talk.end(&tf!("Perdí el micrófono. {why}", why = why)),
                Some(Word::Sound(piece)) => talk.send(&piece),
                Some(Word::Tell(text)) => talk.nudge(&text),
                Some(Word::Report(text)) => talk.report(&text),
                Some(Word::Result(id, text)) => talk.result(&id, &text),
                Some(Word::Credit(credit)) => talk.set_credit(credit),
                Some(Word::Read(round, row)) => talk.read(round, &row),
                Some(Word::Cut(round, cut)) => talk.broken(round, cut),
                Some(Word::Allowed(_) | Word::Sense(..) | Word::Answer(..) | Word::Announce(_)) => {}
            },
            _ = beat.tick() => {
                beats += 1;
                let now = sound(&line, talk.phase);
                if now != last {
                    on_event(Event::Level(now));
                    last = now;
                }
                if started && beats % 5 == 0 {
                    talk.beat();
                }
            }
        }
    }
}

/// One connection.
struct Link {
    rows: UnboundedSender<String>,
    /// Rows that have not left yet.
    waiting: Arc<AtomicUsize>,
    joined: Arc<AtomicBool>,
    task: JoinHandle<()>,
}

impl Link {
    fn open(round: u32, wait: f64, request: Request, hello: Option<Value>, provider: Provider, say: UnboundedSender<Word>) -> Self {
        let (rows, mut queue) = unbounded_channel::<String>();
        let waiting = Arc::new(AtomicUsize::new(0));
        if let Some(hello) = hello {
            waiting.fetch_add(1, Relaxed);
            let _ = rows.send(hello.to_string());
        }
        let joined = Arc::new(AtomicBool::new(false));
        let (left, inside) = (waiting.clone(), joined.clone());
        let task = tokio::spawn(async move {
            if wait > 0.0 {
                sleep(Duration::from_secs_f64(wait)).await;
            }
            let socket = match timeout(Duration::from_secs(15), knock(request)).await {
                Ok(Ok(socket)) => socket,
                Ok(Err(cut)) => return drop(say.send(Word::Cut(round, cut))),
                Err(_) => return drop(say.send(Word::Cut(round, Cut { code: 0, reason: tf!("{} no responde", provider.name()), status: 0 }))),
            };
            inside.store(true, Relaxed);
            let (mut write, mut read) = socket.split();
            // Two halves, so that a slow network going out does not stop what comes in.
            let send = async {
                while let Some(row) = queue.recv().await {
                    left.fetch_sub(1, Relaxed);
                    if write.send(Message::text(row)).await.is_err() {
                        break;
                    }
                }
                // The call let go of this connection.
                let _ = timeout(Duration::from_secs(1), write.send(Message::Close(Some(CloseFrame { code: CloseCode::Normal, reason: "".into() }))))
                    .await;
            };
            let receive = async {
                let cut = loop {
                    let data = match read.next().await {
                        Some(Ok(Message::Text(text))) => serde_json::from_str(text.as_str()).ok(),
                        Some(Ok(Message::Binary(raw))) => serde_json::from_slice(&raw).ok(),
                        Some(Ok(Message::Close(frame))) => {
                            break frame.map_or(Cut { code: 1005, ..Default::default() }, |f| Cut {
                                code: f.code.into(),
                                reason: f.reason.to_string(),
                                status: 0,
                            });
                        }
                        Some(Ok(_)) => None,
                        Some(Err(_)) => break Cut { code: 1006, ..Default::default() },
                        None => break Cut::default(),
                    };
                    if let Some(row) = data {
                        let _ = say.send(Word::Read(round, row));
                    }
                };
                let _ = say.send(Word::Cut(round, cut));
            };
            tokio::select! { _ = send => {}, _ = receive => {} }
        });
        Self { rows, waiting, joined, task }
    }
    fn post(&self, row: Value) {
        // Two seconds of sound that did not get out are old: only what is not sound still matters.
        let old = self.waiting.load(Relaxed) > 100 && (row["type"] == "audio_chunk" || row["realtimeInput"]["audio"].is_object());
        if !old {
            self.waiting.fetch_add(1, Relaxed);
            let _ = self.rows.send(row.to_string());
        }
    }
    /// What is left of it, while it says goodbye. If it was still knocking there is nothing to say.
    fn close(self) -> Option<JoinHandle<()>> {
        if !self.joined.load(Relaxed) {
            self.task.abort();
            return None;
        }
        Some(self.task)
    }
}

/// The certificates of the system, so that a company's own work too.
static TLS: LazyLock<Result<Arc<ClientConfig>, String>> = LazyLock::new(|| {
    let mut roots = RootCertStore::empty();
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    // The one that `link` uses too. The other brings a C compiler and CMake to Windows for an exchange these services do not need.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().map_err(|error| error.to_string())?;
    Ok(Arc::new(config.with_root_certificates(roots).with_no_client_auth()))
});

async fn knock(request: Request) -> Result<Socket, Cut> {
    // The address and the key stay out of what is said: only the reason of the network goes.
    let failed = |reason: String| Cut { reason, ..Default::default() };
    let mut shape = request.url.as_str().into_client_request().map_err(|_| failed(t!("dirección no válida").into()))?;
    let mut key = HeaderValue::from_str(&request.header.1).map_err(|_| Cut { status: 401, ..Default::default() })?;
    key.set_sensitive(true);
    shape.headers_mut().insert(request.header.0, key);
    let secure = request.url.starts_with("wss:");
    let connector = if secure { Connector::Rustls(TLS.clone().map_err(failed)?) } else { Connector::Plain };
    let room = WebSocketConfig::default().max_message_size(Some(16 << 20)).max_frame_size(Some(16 << 20));
    match connect_async_tls_with_config(shape, Some(room), true, Some(connector)).await {
        Ok((socket, _)) => Ok(socket),
        Err(Error::Http(answer)) => Err(Cut { status: answer.status().as_u16(), ..Default::default() }),
        // The words of the system are in English and say little to anyone.
        Err(Error::Io(_)) => Err(failed(OFFLINE.into())),
        Err(error) => Err(failed(error.to_string())),
    }
}
