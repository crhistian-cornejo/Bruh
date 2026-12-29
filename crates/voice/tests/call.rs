//! Whole conversations against services that live in this test, on this computer. No microphone, no speaker, no real service.
use base64::{Engine, engine::general_purpose::STANDARD};
use bruh_voice::*;
use serde_json::{Value, json};
use std::any::Any;
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request as Knock, Response};
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, WebSocket};
use tokio_tungstenite::tungstenite::{Error, Message, accept_hdr};

enum Out {
    Row(Value),
    Close(u16),
    /// The network goes away without a word.
    Cut,
}
type Answer = Box<dyn FnMut(&Value) -> Vec<Out> + Send>;

#[derive(Default)]
struct Seen {
    rows: Vec<Value>,
    /// The address and the key of each connection.
    knocks: Vec<(String, String)>,
    goodbyes: Vec<u16>,
    line: Option<Sender<Out>>,
    refuse: Option<u16>,
}

/// Stands in for a voice service: takes JSON over a WebSocket on this computer and answers what the test says.
#[derive(Clone)]
struct Service {
    port: u16,
    seen: Arc<Mutex<Seen>>,
    answer: Arc<Mutex<Answer>>,
}

impl Service {
    fn new(answer: impl FnMut(&Value) -> Vec<Out> + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let me = Self { port: listener.local_addr().unwrap().port(), seen: Arc::default(), answer: Arc::new(Mutex::new(Box::new(answer))) };
        let own = me.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let own = own.clone();
                thread::spawn(move || own.serve(stream));
            }
        });
        me
    }
    fn serve(&self, stream: TcpStream) {
        let look = |knock: &Knock, response: Response| -> Result<Response, ErrorResponse> {
            let key = ["authorization", "x-goog-api-key"].iter().find_map(|name| knock.headers().get(*name));
            let mut seen = self.seen.lock().unwrap();
            seen.knocks.push((knock.uri().to_string(), key.map_or(String::new(), |key| key.to_str().unwrap().into())));
            match seen.refuse {
                Some(status) => Err(tokio_tungstenite::tungstenite::http::Response::builder().status(status).body(None).unwrap()),
                None => Ok(response),
            }
        };
        let Ok(mut socket) = accept_hdr(stream, look) else { return };
        socket.get_ref().set_read_timeout(Some(Duration::from_millis(4))).unwrap();
        let (say, queue) = channel();
        self.seen.lock().unwrap().line = Some(say);
        loop {
            match socket.read() {
                Ok(Message::Text(text)) => {
                    let row: Value = serde_json::from_str(text.as_str()).unwrap();
                    self.seen.lock().unwrap().rows.push(row.clone());
                    let answers = (self.answer.lock().unwrap())(&row);
                    if !answers.into_iter().all(|out| Self::send(&mut socket, out)) {
                        return;
                    }
                }
                Ok(Message::Close(frame)) => self.seen.lock().unwrap().goodbyes.push(frame.map_or(0, |f| f.code.into())),
                Ok(_) => {}
                Err(Error::Io(error)) if matches!(error.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(_) => return,
            }
            if !Self::drain(&mut socket, &queue) {
                return;
            }
        }
    }
    fn drain(socket: &mut WebSocket<TcpStream>, queue: &Receiver<Out>) -> bool {
        queue.try_iter().all(|out| Self::send(socket, out))
    }
    fn send(socket: &mut WebSocket<TcpStream>, out: Out) -> bool {
        match out {
            Out::Row(row) => socket.send(Message::text(row.to_string())).is_ok(),
            Out::Close(code) => {
                let _ = socket.close(Some(CloseFrame { code: code.into(), reason: "".into() }));
                let _ = socket.flush();
                true
            }
            Out::Cut => {
                let _ = socket.get_mut().flush();
                let _ = socket.get_mut().shutdown(std::net::Shutdown::Both);
                false
            }
        }
    }
    fn say(&self, rows: impl IntoIterator<Item = Value>) {
        let seen = self.seen.lock().unwrap();
        for row in rows {
            seen.line.as_ref().unwrap().send(Out::Row(row)).unwrap();
        }
    }
    fn out(&self, out: Out) {
        self.seen.lock().unwrap().line.as_ref().unwrap().send(out).unwrap();
    }
    fn answer(&self, answer: impl FnMut(&Value) -> Vec<Out> + Send + 'static) {
        *self.answer.lock().unwrap() = Box::new(answer);
    }
    fn rows(&self) -> Vec<Value> {
        self.seen.lock().unwrap().rows.clone()
    }
    fn count(&self, kind: &str) -> usize {
        self.rows().iter().filter(|row| row["type"] == kind).count()
    }
}

/// A room without sound: a thread asks for the voice as a speaker would, and the test speaks into it.
#[derive(Clone, Default)]
struct Silent {
    line: Arc<Mutex<Option<Arc<Line>>>>,
    /// Everything that would have been heard.
    heard: Arc<Mutex<Vec<f32>>>,
    changed: Arc<Mutex<Option<Changed>>>,
    opened: Arc<Mutex<u32>>,
    refuse: Option<String>,
}
struct Pump(Arc<AtomicBool>);
impl Drop for Pump {
    fn drop(&mut self) {
        self.0.store(false, Relaxed);
    }
}
impl Device for Silent {
    fn open(&mut self, line: &Arc<Line>, changed: Changed) -> Result<Box<dyn Any>, String> {
        if let Some(why) = &self.refuse {
            return Err(why.clone());
        }
        line.open(false);
        *self.opened.lock().unwrap() += 1;
        (*self.line.lock().unwrap(), *self.changed.lock().unwrap()) = (Some(line.clone()), Some(changed));
        let (on, line, heard) = (Arc::new(AtomicBool::new(true)), line.clone(), self.heard.clone());
        let run = on.clone();
        thread::spawn(move || {
            let mut out = [0.0; 480];
            while run.load(Relaxed) {
                line.fill(&mut out, 48_000);
                heard.lock().unwrap().extend_from_slice(&out);
                thread::sleep(Duration::from_millis(5));
            }
        });
        Ok(Box::new(Pump(on)))
    }
}

/// What the app would have in the chat and on the card.
#[derive(Default)]
struct App {
    chat: Vec<(String, bool, String)>,
    line: String,
    mine: bool,
    phase: Option<Phase>,
    provider: Option<Provider>,
    notice: String,
    credit: Option<Credit>,
    asked: Vec<(String, String, Value)>,
    off: Vec<String>,
    levels: Vec<Sound>,
    /// Why the chat answers, what was sent to it and how many times it was talked over.
    chatting: Option<String>,
    turns: Vec<String>,
    stopped: u32,
    ended: Option<String>,
}
#[derive(Clone, Default)]
struct Watch(Arc<Mutex<App>>);
impl Watch {
    fn take(&self, event: Event) {
        let mut app = self.0.lock().unwrap();
        assert!(app.ended.is_none(), "after the end came {event:?}");
        match event {
            Event::Phase(phase) => app.phase = Some(phase),
            Event::Provider(provider) => app.provider = Some(provider),
            Event::Caption { id, mine, text, partial } => {
                if partial {
                    (app.line, app.mine) = (text, mine);
                } else if let Some(row) = app.chat.iter_mut().find(|row| row.0 == id.to_string()) {
                    row.2 = text;
                } else {
                    app.chat.push((id.to_string(), mine, text));
                }
            }
            Event::Level(sound) => app.levels.push(sound),
            Event::Tool { id, name, input } => app.asked.push((id, name, Value::Object(input))),
            Event::ToolOff(id) => app.off.push(id),
            Event::Notice(text) => app.notice = text,
            Event::Credit(credit) => app.credit = Some(credit),
            Event::Chat(why) => app.chatting = Some(why),
            Event::Turn { text } => app.turns.push(text),
            Event::Interrupted => app.stopped += 1,
            Event::Ended { reason } => app.ended = Some(reason),
        }
    }
    fn is(&self, provider: Provider, phase: Phase) -> bool {
        let app = self.0.lock().unwrap();
        app.provider == Some(provider) && app.phase == Some(phase)
    }
    fn chat(&self) -> Vec<(bool, String)> {
        self.0.lock().unwrap().chat.iter().map(|row| (row.1, row.2.clone())).collect()
    }
    fn last(&self) -> String {
        self.chat().last().map(|row| row.1.clone()).unwrap_or_default()
    }
    fn ended(&self) -> Option<String> {
        self.0.lock().unwrap().ended.clone()
    }
}

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let limit = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < limit, "{what}");
        thread::sleep(Duration::from_millis(5));
    }
}
fn coded() -> String {
    STANDARD.encode([1, 0, 2, 0])
}
fn setup(phonic: &Service, gemini: &Service, credit: f64) -> Setup {
    let tool = |name: &str| json!({"name": name, "description": "", "inputSchema": {"type": "object", "properties": {"q": {"type": "string"}}}});
    Setup {
        tools: vec![tool("search_files"), tool("open_link")],
        credit: Some(Credit::new(credit)),
        places: Places { phonic: format!("ws://127.0.0.1:{}/a", phonic.port), gemini: format!("ws://127.0.0.1:{}/b", gemini.port) },
        ..Default::default()
    }
}
fn keys(gemini: bool) -> Keys {
    Keys { phonic: Some("llave-p".into()), gemini: gemini.then(|| "llave-g".into()) }
}
fn start(setup: Setup, keys: Keys, room: &Silent) -> (Call, Watch) {
    let watch = Watch::default();
    let own = watch.clone();
    let call = Call::with(setup, keys, Box::new(room.clone()), move |event| own.take(event)).ok().unwrap();
    (call, watch)
}
fn free() -> Service {
    Service::new(|row| if row.get("setup").is_some() { vec![Out::Row(json!({"setupComplete": {}}))] } else { vec![] })
}
fn ready(row: &Value) -> Vec<Out> {
    if row["type"] == "config" { vec![Out::Row(json!({"type": "ready_to_start_conversation"}))] } else { vec![] }
}

/// It talks, asks Bruh for something, tells the result and changes of service.
#[test]
fn a_whole_conversation() {
    let phonic = Service::new(|row| {
        let say = |text: &str| {
            vec![Out::Row(json!({"type": "audio_chunk", "text": text, "audio": coded()})), Out::Row(json!({"type": "assistant_finished_speaking"}))]
        };
        match row["type"].as_str().unwrap_or_default() {
            "config" => vec![
                Out::Row(json!({"type": "conversation_created", "conversation_id": "c1"})),
                Out::Row(json!({"type": "ready_to_start_conversation"})),
            ],
            "tool_call_output" => say("En marcha."),
            "generate_reply" => say("Ya está."),
            _ => vec![],
        }
    });
    let (gemini, room) = (free(), Silent::default());
    let (call, app) = start(setup(&phonic, &gemini, 55.0), keys(true), &room);
    wait("phonic listo", || app.is(Provider::Phonic, Phase::Listening));
    assert_eq!(call.phase(), Phase::Listening);
    assert_eq!(phonic.seen.lock().unwrap().knocks, [("/a".into(), "Bearer llave-p".into())]);

    // The microphone goes out in pieces of twenty milliseconds, and muted it is silence.
    let line = room.line.lock().unwrap().clone().unwrap();
    let tone: Vec<f32> = (0..960).map(|i| (i as f32 * 0.06).sin() * 0.5).collect();
    line.hear(&tone, 48_000);
    wait("audio", || phonic.count("audio_chunk") == 1);
    call.mute(true);
    line.hear(&tone, 48_000);
    wait("silencio al apagar el micrófono", || phonic.count("audio_chunk") == 2);
    let sounds: Vec<Vec<u8>> =
        phonic.rows().iter().filter(|r| r["type"] == "audio_chunk").map(|r| STANDARD.decode(r["audio"].as_str().unwrap()).unwrap()).collect();
    assert!(sounds.iter().all(|s| s.len() == 640) && sounds[0].iter().any(|b| *b != 0) && sounds[1].iter().all(|b| *b == 0));
    call.mute(false);
    // Someone who keeps talking moves the figure.
    wait("la voz se ve", || {
        line.hear(&tone, 48_000);
        app.0.lock().unwrap().levels.iter().any(|sound| !sound.his && sound.level > 0.5)
    });

    // An errand.
    phonic.say([
        json!({"type": "input_text", "text": "cuéntame algo", "language": "es"}),
        json!({"type": "tool_call", "tool_call_id": "t1", "tool_name": DELEGATE, "parameters": {"pedido": "¿Qué me cuentas?", "nada": null}}),
    ]);
    wait("el encargo", || app.0.lock().unwrap().asked == [("t1".into(), DELEGATE.into(), json!({"pedido": "¿Qué me cuentas?"}))]);
    call.result("t1", "En marcha.");
    wait("en marcha", || app.last() == "En marcha.");
    call.report("Respuesta directa");
    wait("resultado contado", || app.last() == "Ya está.");
    assert_eq!(app.chat()[0], (true, "cuéntame algo".into()));
    assert!(phonic.rows().iter().any(|r| r["type"] == "generate_reply" && r["system_message"].as_str().unwrap().contains("Respuesta directa")));

    // Speaking over the answer keeps only what was heard.
    wait("silencio", || app.is(Provider::Phonic, Phase::Listening));
    let long = STANDARD.encode([0, 64].repeat(24_000));
    phonic.say([json!({"type": "audio_chunk", "text": "Una frase larguísima", "audio": long})]);
    wait("habla", || call.phase() == Phase::Speaking && room.heard.lock().unwrap().iter().any(|x| *x > 0.4));
    assert!(call.sound().unwrap().his);
    phonic.say([json!({"type": "user_started_speaking"})]);
    wait("calla", || call.phase() == Phase::Listening && !line.playing());
    room.heard.lock().unwrap().clear();
    // Counted in what was heard and not by the clock: a busy computer hears less in the same time.
    wait("silencio", || room.heard.lock().unwrap().len() > 1920);
    assert!(room.heard.lock().unwrap()[960..].iter().all(|x| *x == 0.0), "the second that was left is gone");
    phonic.say([json!({"type": "interrupted_response", "text": "Una frase"})]);
    wait("interrupción", || app.last() == "Una frase");

    // The balance reaches the margin between phrases.
    call.set_balance(Some(Credit::RESERVE + 0.0005));
    wait("paso a gemini", || app.is(Provider::Gemini, Phase::Listening));
    let (left, hello) = (app.0.lock().unwrap().credit.unwrap(), gemini.rows()[0].to_string());
    assert!(left.left() > 1.9 && !left.usable() && app.0.lock().unwrap().notice.contains("Gemini"));
    assert!(
        !hello.contains("cuéntame algo") && !hello.contains("search_files") && hello.contains("open_link"),
        "what is private does not go to the free service"
    );
    assert_eq!(gemini.seen.lock().unwrap().knocks, [("/b".into(), "llave-g".into())]);
    wait("adiós a phonic", || phonic.seen.lock().unwrap().goodbyes == [1000]);
    let heard = |text: &str| json!({"serverContent": {"inputTranscription": {"text": text}}});
    gemini.say([
        heard("hola "),
        heard("otra vez"),
        json!({"serverContent": {"outputTranscription": {"text": "¡Hola!"}}}),
        json!({"serverContent": {"turnComplete": true}}),
    ]);
    wait("gemini responde", || app.last() == "¡Hola!");
    let chat = app.chat();
    assert_eq!(chat[chat.len() - 2], (true, "hola otra vez".into()));
    assert_eq!(app.0.lock().unwrap().credit.unwrap(), left, "Gemini costs nothing");

    // Gemini renews its connection and remembers where it was.
    gemini.say([json!({"sessionResumptionUpdate": {"newHandle": "h1", "resumable": true}}), json!({"goAway": {"timeLeft": "10s"}})]);
    let hellos = || gemini.rows().into_iter().filter(|r| r.get("setup").is_some()).collect::<Vec<_>>();
    wait("renovación", || hellos().len() == 2 && app.is(Provider::Gemini, Phase::Listening));
    assert_eq!(hellos()[1]["setup"]["sessionResumption"]["handle"], "h1");
    call.end();
    wait("fin", || app.ended() == Some(String::new()));
    assert!(call.phase() == Phase::Off && call.sound().is_none());
}

/// Phonic sends the words one by one. They are one message until Bruh answers, and the ones that come late belong to it.
#[test]
fn a_turn_is_one_message() {
    let (phonic, gemini, room) = (Service::new(ready), free(), Silent::default());
    let (call, app) = start(setup(&phonic, &gemini, 55.0), keys(true), &room);
    wait("listo", || app.is(Provider::Phonic, Phase::Listening));
    let word = |text: &str| json!({"type": "input_text", "text": text});
    let only = |kind: &str| json!({"type": kind});
    let voice = |text: &str| json!({"type": "audio_chunk", "text": text, "audio": coded()});
    phonic.say([only("user_started_speaking"), word("Oye,"), word("¿dónde"), word("está"), word("el")]);
    wait("una frase a medias", || app.0.lock().unwrap().line == "Oye, ¿dónde está el");
    assert!(app.chat().is_empty() && app.0.lock().unwrap().mine, "it is not written until Bruh answers");
    phonic.say([
        only("assistant_finished_speaking"),
        word("botón"),
        only("user_finished_speaking"),
        only("assistant_started_speaking"),
        voice("Aquí"),
    ]);
    phonic.say([word("de exportar"), word("?"), voice(" está."), only("assistant_finished_speaking")]);
    wait("respuesta entera", || app.last() == "Aquí está.");
    assert_eq!(app.chat(), [(true, "Oye, ¿dónde está el botón de exportar?".into()), (false, "Aquí está.".into())]);
    phonic.say([
        only("user_started_speaking"),
        word("Y"),
        word("ahora"),
        only("user_finished_speaking"),
        voice("Listo."),
        only("assistant_finished_speaking"),
    ]);
    wait("segundo turno", || app.last() == "Listo.");
    assert!(app.chat().len() == 4 && app.chat()[2].1 == "Y ahora");
    drop(call);
    wait("al soltarla termina", || app.ended().is_some());
}

/// Phonic turns the call away in each of its ways: Gemini answers, and without its key it ends and says why.
#[test]
fn the_other_service_answers() {
    let (phonic, gemini, room) = (Service::new(|_| vec![Out::Close(4010)]), free(), Silent::default());
    let bad = |_: &Value| vec![Out::Row(json!({"type": "error", "error": {"message": "Invalid API key, should start with \"ph_\""}}))];
    let (call, app) = start(setup(&phonic, &gemini, 55.0), keys(true), &room);
    wait("relevo", || app.is(Provider::Gemini, Phase::Listening));
    drop(call);
    phonic.answer(bad);
    let (call, app) = start(setup(&phonic, &gemini, 55.0), keys(true), &room);
    wait("clave mala", || app.is(Provider::Gemini, Phase::Listening) && app.0.lock().unwrap().notice.contains("no aceptó la clave"));
    drop(call);
    let (_call, app) = start(setup(&phonic, &gemini, 55.0), keys(false), &room);
    wait("sin relevo", || {
        app.ended().is_some_and(|why| why == "Phonic no aceptó la clave. Agrega una clave de Gemini en Ajustes → En vivo para seguir.")
    });
    // It does not even open.
    for (status, why) in [(401, "no aceptó la clave"), (402, "no queda saldo")] {
        phonic.seen.lock().unwrap().refuse = Some(status);
        let (_call, app) = start(setup(&phonic, &gemini, 55.0), keys(false), &room);
        wait("rechazo", || app.ended().is_some_and(|text| text.contains(why)));
    }
}

/// The network goes away in the middle: it goes back to the same conversation, with its number and without greeting again.
#[test]
fn it_comes_back_after_a_cut() {
    let phonic = Service::new(|row| match row["type"].as_str() {
        Some("config") => vec![
            Out::Row(json!({"type": "conversation_created", "conversation_id": "c 1"})),
            Out::Row(json!({"type": "ready_to_start_conversation"})),
        ],
        _ => vec![],
    });
    let (gemini, room) = (free(), Silent::default());
    let (_call, app) = start(setup(&phonic, &gemini, 55.0), keys(true), &room);
    wait("listo", || app.is(Provider::Phonic, Phase::Listening));
    phonic.say([json!({"type": "input_text", "text": "a medias"})]);
    wait("oído", || app.0.lock().unwrap().line == "a medias");
    phonic.out(Out::Cut);
    wait("de vuelta", || phonic.seen.lock().unwrap().knocks.len() == 2);
    wait("la nueva conexión", || app.0.lock().unwrap().phase == Some(Phase::Connecting));
    assert!(phonic.seen.lock().unwrap().knocks[1].0 == "/a?reconnect_conv_id=c%201" && phonic.count("config") == 1);
    thread::sleep(Duration::from_millis(50));
    phonic.say([json!({"type": "conversation_reconnected"})]);
    wait("sigue", || app.is(Provider::Phonic, Phase::Listening));
    assert_eq!(app.chat(), [(true, "a medias".into())]);
    // The service says that it is over.
    phonic.say([json!({"type": "assistant_ended_conversation"})]);
    wait("fin", || app.ended() == Some(String::new()));
}

#[test]
fn the_microphone_decides_too() {
    let (phonic, gemini) = (Service::new(ready), free());
    let shut = Silent { refuse: Some("Autoriza el micrófono en Ajustes → Permisos.".into()), ..Default::default() };
    let (_call, app) = start(setup(&phonic, &gemini, 55.0), keys(true), &shut);
    wait("sin permiso", || app.ended().is_some_and(|why| why.contains("Autoriza")));
    assert!(phonic.seen.lock().unwrap().knocks.is_empty(), "without a microphone nobody is called");
    // Other headphones: it opens them again and the conversation goes on.
    let room = Silent::default();
    let (_call, app) = start(setup(&phonic, &gemini, 55.0), keys(true), &room);
    wait("listo", || app.is(Provider::Phonic, Phase::Listening));
    let changed = room.changed.lock().unwrap().clone().unwrap();
    changed();
    changed();
    wait("otros audífonos", || *room.opened.lock().unwrap() == 2);
    thread::sleep(Duration::from_millis(350));
    assert!(*room.opened.lock().unwrap() == 2 && app.ended().is_none());
}

#[test]
fn it_says_what_is_missing() {
    let (phonic, gemini) = (Service::new(ready), free());
    let ask = |setup: Setup, keys: Keys| Call::with(setup, keys, Box::new(Silent::default()), |_| ()).err().unwrap();
    assert!(ask(setup(&phonic, &gemini, 55.0), Keys::default()).contains("clave"));
    assert!(ask(Setup { credit: None, ..setup(&phonic, &gemini, 0.0) }, keys(false)).contains("saldo"));
}

/// The ears and the mouth of a call that the chat answers: the test is the one who speaks.
#[derive(Clone, Default)]
struct Senses(Arc<Mutex<Stage>>);
#[derive(Default)]
struct Stage {
    hear: Option<Hear>,
    opens: u32,
    closed: u32,
    said: Vec<String>,
    stops: u32,
    speaking: bool,
}
impl Ear for Senses {
    fn allow(&mut self, done: Box<dyn FnOnce(Result<(), String>) + Send>) {
        done(Ok(()));
    }
    fn open(&mut self, _: Want, hear: Hear) -> Result<(), String> {
        let mut stage = self.0.lock().unwrap();
        stage.opens += 1;
        stage.hear = Some(hear);
        Ok(())
    }
    fn finish(&mut self) {}
    fn close(&mut self) {
        let mut stage = self.0.lock().unwrap();
        stage.closed += u32::from(stage.hear.take().is_some());
    }
}
impl Mouth for Senses {
    fn say(&mut self, text: &str) -> Result<(), String> {
        let mut stage = self.0.lock().unwrap();
        stage.said.push(text.into());
        stage.speaking = true;
        Ok(())
    }
    fn stop(&mut self) {
        let mut stage = self.0.lock().unwrap();
        stage.stops += 1;
        stage.speaking = false;
    }
    fn speaking(&mut self) -> bool {
        self.0.lock().unwrap().speaking
    }
}
impl Senses {
    fn listening(&self) -> bool {
        self.0.lock().unwrap().hear.is_some()
    }
    fn phrase(&self, text: &str) {
        wait("escucha", || self.listening());
        let hear = self.0.lock().unwrap().hear.clone().unwrap();
        hear(Sense::Text { text: text.into(), last: true });
    }
    /// He finishes the sentence that was sounding.
    fn quiet(&self) {
        self.0.lock().unwrap().speaking = false;
    }
    fn said(&self) -> Vec<String> {
        self.0.lock().unwrap().said.clone()
    }
}
fn chatting(setup: Setup, keys: Keys, room: &Silent, covered: fn() -> bool) -> (Call, Watch, Senses) {
    let (watch, senses) = (Watch::default(), Senses::default());
    let (own, stage) = (watch.clone(), senses.clone());
    let make: bruh_voice::Senses = Box::new(move || (Box::new(stage.clone()), Box::new(stage)));
    let call = Call::with_senses(setup, keys, Box::new(room.clone()), make, covered, move |event| own.take(event)).ok().unwrap();
    (call, watch, senses)
}

/// Without a key the chat answers, reading each sentence as it arrives and without hearing itself.
#[test]
fn the_chat_answers_sentence_by_sentence() {
    let room = Silent::default();
    let setup = Setup { answers: Answers::Either, ..Default::default() };
    let (call, app, senses) = chatting(setup, Keys::default(), &room, || false);
    wait("el chat contesta", || call.chatting() && call.phase() == Phase::Listening);
    assert_eq!(*room.opened.lock().unwrap(), 0, "no live microphone is opened");
    senses.phrase("qué hora es");
    wait("el turno", || app.0.lock().unwrap().turns == ["qué hora es"]);
    call.answer("Son las **tres**. Y si qui", false);
    wait("la primera frase", || senses.said() == ["Son las tres."]);
    wait("no se oye a sí mismo", || !senses.listening() && call.phase() == Phase::Speaking);
    assert!(call.sound().unwrap().his);
    call.answer("Son las **tres**. Y si quieres, te aviso luego", true);
    thread::sleep(Duration::from_millis(80));
    assert_eq!(senses.said().len(), 1, "the next one waits for its turn");
    senses.quiet();
    wait("la segunda", || senses.said().last().is_some_and(|s| s == "Y si quieres, te aviso luego"));
    senses.quiet();
    wait("vuelve a escuchar", || call.phase() == Phase::Listening && senses.listening());
    assert!(app.chat().is_empty(), "what goes to the chat is written by the chat");
    call.end();
    wait("colgado", || app.ended().is_some() && !senses.listening());
}

#[test]
fn one_may_talk_over_the_chat_with_headphones() {
    let setup = Setup { answers: Answers::Chat, ..Default::default() };
    let (call, app, senses) = chatting(setup, keys(true), &Silent::default(), || true);
    senses.phrase("cuéntame algo largo");
    wait("el turno", || app.0.lock().unwrap().turns.len() == 1);
    call.answer("Había una vez un gato muy curioso. ", false);
    wait("habla", || senses.said().len() == 1);
    // His own words, heard back, are not the user's.
    senses.phrase("un gato muy");
    thread::sleep(Duration::from_millis(60));
    assert_eq!(app.0.lock().unwrap().stopped, 0);
    senses.phrase("espera mejor otra cosa");
    wait("callado y turno nuevo", || app.0.lock().unwrap().stopped == 1 && app.0.lock().unwrap().turns.len() == 2);
    assert!(!senses.0.lock().unwrap().speaking);
    // «Para» stops him and is not a request.
    call.answer("Vale, te cuento otra. ", false);
    wait("habla otra vez", || senses.said().len() == 2);
    senses.phrase("para");
    wait("callado", || app.0.lock().unwrap().stopped == 2);
    thread::sleep(Duration::from_millis(120));
    assert_eq!(app.0.lock().unwrap().turns.len(), 2);
    // What was left of the old answer is not read.
    call.answer("Había una vez un gato muy curioso. Que salía de noche.", true);
    thread::sleep(Duration::from_millis(80));
    senses.quiet();
    call.end();
    wait("colgado", || app.ended().is_some());
    assert!(senses.0.lock().unwrap().stops > 0);
}

#[test]
fn a_service_that_is_down_leaves_the_call_to_the_chat() {
    let down = Service::new(|_| vec![Out::Close(1011)]);
    let room = Silent::default();
    let setup = Setup { answers: Answers::Either, ..setup(&down, &down, 55.0) };
    let (call, app, senses) = chatting(setup, Keys { phonic: None, gemini: Some("g".into()) }, &room, || false);
    wait("pasa al chat", || app.0.lock().unwrap().chatting.as_ref().is_some_and(|why| why.contains("límite")) && senses.listening());
    assert_eq!(call.phase(), Phase::Listening);
    drop(call);
    wait("colgar lo suelta todo", || app.ended().is_some() && !senses.listening());
}

/// The network goes away in the middle and one attempt to come back fails too: there are three.
#[test]
fn it_insists_after_a_cut_and_then_hands_over() {
    let phonic = Service::new(ready);
    let (gemini, room) = (free(), Silent::default());
    let (call, app) = start(setup(&phonic, &gemini, 55.0), keys(false), &room);
    wait("listo", || app.is(Provider::Phonic, Phase::Listening));
    phonic.answer(|_| vec![Out::Cut]);
    phonic.out(Out::Cut);
    wait("tres intentos", || app.ended().is_some());
    assert_eq!(phonic.seen.lock().unwrap().knocks.len(), 4);
    drop(call);
}

/// Two tools at once: each answer goes to its own, in any order, and hanging up in the middle takes away the rest.
#[test]
fn two_tools_at_once_and_hanging_up_in_the_middle() {
    let phonic = Service::new(ready);
    let (gemini, room) = (free(), Silent::default());
    let (call, app) = start(setup(&phonic, &gemini, 55.0), keys(false), &room);
    wait("listo", || app.is(Provider::Phonic, Phase::Listening));
    let tool = |id: &str| json!({"type": "tool_call", "tool_call_id": id, "tool_name": "open_link", "parameters": {}});
    phonic.say([tool("a"), tool("b")]);
    wait("las dos", || app.0.lock().unwrap().asked.len() == 2);
    // The microphone keeps going out while they work.
    let line = room.line.lock().unwrap().clone().unwrap();
    line.hear(&[0.2; 960], 48_000);
    wait("audio mientras trabajan", || phonic.count("audio_chunk") == 1);
    call.result("b", "Listo b");
    wait("la segunda primero", || phonic.rows().iter().any(|r| r["type"] == "tool_call_output" && r["tool_call_id"] == "b"));
    assert_eq!(phonic.count("tool_call_output"), 1);
    call.end();
    wait("colgado", || app.ended().is_some());
    assert_eq!(app.0.lock().unwrap().off, ["a"]);
}
