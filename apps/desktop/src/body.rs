//! What Bruh has besides words: hands for the computer, a voice, ears, sounds and the music. Everything works in threads of its
//! own and tells the window through one channel.
use bruh_core::{crew::ASKS, desk::{Desk, Status}, hand::Hand, model::*};
use bruh_hands::{Content, Cue, Hands, Keep, Links, Pass, Request};
use bruh_system::{awake::Awake, capture, chime::{Chime, Chimes, Speakers}, courier::{Courier, Way}, daily::{self, Daily, Question}, music::{Dj, Music, NoMinds, Parts, SpotifyAccount, players}, net::Internet, perplexity::Account, prefs::Prefs, secrets::{Secrets, vault}};
use bruh_voice::{Answers, Call, Choice, Credit, DELEGATE, Event, HINT, Heard, Keys, NAMES, Reach, Setup, VOICES, Voice};
use futures::channel::mpsc::UnboundedSender;
use serde_json::Value;
use std::{collections::HashSet, path::{Path, PathBuf}, sync::{Arc, Mutex, OnceLock, atomic::{AtomicBool, AtomicU64, Ordering}}};
mod spoken;

/// What the live conversation asks of the window, and what it is told back.
pub struct Wish { pub tool: String, pub input: Value, pub reply: std::sync::mpsc::Sender<Result<String, String>> }
pub enum News { /** Only the voice asks for these. */ Aide(Wish), Cue(Cue), Heard(Heard), Call(Event), Music, Rang(String), /** Music that a model or an order wants on. */ Tune(crate::tunes::Asked), /** Cells were proposed for that book. */ Filled(PathBuf), /** A document a model is reading for a conversation. */ Reads { chat: String, path: PathBuf, asked: crate::outputs::reading::Asked } }
/// Everything of the computer a model may ask for: the hands and the things of every day.
pub fn tools() -> Value { Value::Array(bruh_hands::tools().as_array().cloned().unwrap_or_default().into_iter().chain(bruh_system::tools::list()).chain(bruh_papers::tools::list()).chain([bruh_papers::propose::offered()]).chain(crate::tools::offered()).chain(crate::scholar::offered()).chain([crate::figures::offered(), crate::bases::offered()]).chain(crate::computer::offered()).collect()) }
/// A call belongs to a conversation, but what it may do ends with it: it has its own pass.
const CALL: &str = "llamada:";

pub struct Body {
    pub desk: Arc<Desk>, pub hands: Hands, pub vault: Arc<dyn Secrets>, /** The user's own Perplexity, signed in from here. */ pub perplexity: Account, pub prefs: Prefs, pub chimes: Chimes, pub awake: Awake,
    /// What takes the words of an automation to the phone.
    pub courier: Courier,
    /// One for the whole app: the timers that run live in it.
    daily: Daily,
    voice: OnceLock<Voice>, pub call: Mutex<Option<(String, Call)>>, calling: AtomicBool, working: AtomicBool,
    /// A phone may come in at any moment.
    pub reachable: AtomicBool, news: UnboundedSender<News>,
    /// The turns that already have their pass for the computer, and the tasks that the voice gave.
    open: Mutex<HashSet<String>>, given: Mutex<HashSet<String>>,
    /// What the call sent to a connector, to stop it when they hang up.
    errands: Mutex<Vec<Arc<Hand>>>,
    /// Counts what was said in a call that the chat answers, and whether its answer is still on its way.
    turns: AtomicU64, pending: AtomicBool,
    /// The conversation the user has before their eyes, which the live one knows of.
    front: Mutex<Option<String>>,
    /// The conversation of the call. Apart from `call`, which its own events may find taken.
    talks: Mutex<Option<String>>,
    /// Who answers the tools that need the window, for a call as for any conversation.
    door: OnceLock<bruh_core::door::Page>,
}

impl Body {
    pub fn new(desk: Arc<Desk>, news: UnboundedSender<News>, still: bool) -> Arc<Body> {
        let prefs = Prefs::at(desk.home.join("sistema.json"));
        bruh_system::inherit_music(&prefs, std::path::Path::new(&desk.home));
        let (asker, shower, heard, looker) = (desk.clone(), news.clone(), desk.clone(), desk.clone());
        let slot: Arc<OnceLock<Hands>> = Arc::default();
        let mine = slot.clone();
        let me: Arc<OnceLock<std::sync::Weak<Body>>> = Arc::default();
        let (tell, quiet) = (me.clone(), me.clone());
        let links = Links {
            nudge: Arc::new(move |text| if let Some(b) = tell.get().and_then(|b| b.upgrade()) { if let Some((_, call)) = &*b.call.lock().unwrap() { call.tell(text); } }),
            // Gemini, for free, may use what it receives: it does not get the words of the screen.
            discreet: Arc::new(move || quiet.get().and_then(|b| b.upgrade()).is_some_and(|b| b.prefs.text("call.provider") == "Gemini" && b.calling.load(Ordering::Relaxed))),
            heard: Arc::new(move || heard.read(|s| s.talks().next().map(|c| c.items.iter().rev().filter(|i| i.mine).take(3).map(|i| i.text.clone()).collect::<Vec<_>>().join("\n")).unwrap_or_default())),
            fix: Arc::new(|t| bruh_voice::fix(t).to_string()), hint: HINT.into(), glance: Arc::new(move |question, picture| looker.glance(question, picture)), ..Links::default()
        };
        let hands = Hands::with(system(), Arc::new(move |r| yes(&asker, &mine, r)), Arc::new(move |cue| { let _ = shower.unbounded_send(News::Cue(cue)); }), links, Some(desk.home.clone()), if still { 0.05 } else { 1.0 });
        let _ = slot.set(hands.clone());
        let busy: Arc<OnceLock<std::sync::Weak<Body>>> = me.clone();
        let chimes = Chimes::new(prefs.clone(), Arc::new(Speakers::default()), move || busy.get().and_then(|b| b.upgrade()).is_some_and(|b| b.calling.load(Ordering::Relaxed)));
        let courier = Courier { post: Arc::new(Messages(daily::desk())), prefs: prefs.clone() };
        let send = courier.clone();
        desk.delivers(move |text, way| send.send(text, match way { bruh_core::routine::Way::Notice => Way::Notice, bruh_core::routine::Way::Messages => Way::Messages }));
        let rings = news.clone();
        let daily = Daily::new(daily::desk(), players(), prefs.clone(), move |label| { let _ = rings.unbounded_send(News::Rang(label.into())); });
        // A script never looks at the account of whoever runs it.
        let scripted = cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some();
        let keys: Arc<dyn Secrets> = if scripted { Arc::new(bruh_system::secrets::Pretend::default()) } else { vault() };
        desk.instabox_with(Arc::new(bruh_system::instabox::Account::new(Arc::new(Internet), keys.clone())));
        let rings = Arc::downgrade(&desk);
        let perplexity = Account::new(Arc::new(Internet), keys, prefs.clone(), bruh_core::connectors::open, move || if let Some(desk) = rings.upgrade() { desk.connections.ring() })
            // A script takes photos with made up data: it never looks at the account of who runs it.
            .with(bruh_core::clients::perplexity::program().filter(|_| std::env::var_os("BRUH_SCRIPT").is_none()));
        desk.connections.perplexity_with(Arc::new(perplexity.clone()));
        let body = Arc::new(Body { daily, desk, courier, hands, perplexity, vault: vault(), awake: Awake::system(prefs.clone()), prefs, chimes, voice: OnceLock::new(), call: Mutex::default(), calling: AtomicBool::new(false), working: AtomicBool::new(false), reachable: AtomicBool::new(false), news, open: Mutex::default(), given: Mutex::default(), errands: Mutex::default(), turns: AtomicU64::new(0), pending: AtomicBool::new(false), front: Mutex::default(), talks: Mutex::default(), door: OnceLock::new() });
        let _ = me.set(Arc::downgrade(&body));
        // The clients ask the same memory of yeses as the hands.
        body.desk.keeper(Arc::new(Remembered(body.hands.clone())));
        body
    }

    // MARK: Hands

    /// A tool of the computer, asked by an agent. It waits as long as the user takes.
    pub fn act(&self, chat: &str, tool: &str, input: &Value) -> Result<Vec<Content>, String> {
        let Some((controls, asks, alone)) = self.may(chat) else { return Err("Esa tarea ya terminó.".into()) };
        if self.open.lock().unwrap().insert(chat.into()) { self.hands.open(chat, Pass::new(controls, false, alone).asking(asks).whole(alone)); }
        // An agent has a level of its own, which may change in the middle of its task.
        if let Some(access) = self.agent_level(chat).filter(|_| !alone) { self.hands.level(chat, access); }
        // What a connector brings was written by other people.
        if tool == "use_connector" { self.hands.touched(chat); return self.desk.use_connector(chat, input, None).map(|said| vec![Content::Text(said)]); }
        if tool == "read_file" || tool == "find_images" {
            return if tool == "read_file" { crate::tools::read_file(&self.desk.home, input) } else { crate::tools::find_images(&self.desk, chat, input, &Internet).map(|said| vec![Content::Text(said)]) };
        }
        if crate::scholar::NAMES.contains(&tool) { return crate::scholar::run(&self.desk, chat, tool, input, controls, asks, alone).map(|said| vec![Content::Text(said)]); }
        if tool == crate::bases::NAME { return crate::bases::run(&self.desk, input).map(|said| vec![Content::Text(said)]); }
        if tool == crate::figures::NAME { return crate::figures::run(&self.desk.home, input).map(|said| vec![Content::Text(said)]); }
        if self.everyday(tool) { return self.daily(chat, tool, input, alone, controls).map(|said| vec![Content::Text(said)]); }
        if bruh_papers::tools::NAMES.contains(&tool) {
            if let Ok(path) = crate::tools::readable(&self.desk.home, &input["path"]) { let _ = self.news.unbounded_send(News::Reads { chat: chat.into(), path, asked: crate::outputs::reading::Asked::of(tool, input) }); }
            return papers(&self.desk.home, tool, input);
        }
        if tool == bruh_papers::propose::NAME {
            let path = crate::tools::readable(&self.desk.home, &input["path"])?;
            let said = bruh_papers::propose::offer(Path::new(&self.desk.home), &path, input)?;
            let _ = self.news.unbounded_send(News::Filled(path));
            return Ok(vec![Content::Text(said)]);
        }
        self.hands.run(chat, tool, input)
    }
    /// What the one at work in that conversation may do: change things, ask first, and whether nobody is there. Nothing once
    /// its task is over. Who is alone is an automation, and they all have full access.
    pub fn may(&self, chat: &str) -> Option<(bool, bool, bool)> {
        // A conversation at work, or one of the agents, which asks in its own name.
        self.desk.read(|s| match chat.strip_prefix(ASKS) {
            Some(agent) => s.crew.live.get(agent).map(|r| { let (writes, alone) = r.may(); (writes, r.access() == Access::Ask, alone) }),
            None => s.chat(chat).filter(|_| s.live.contains_key(chat) || self.called(chat)).map(|c| (!c.access.looks(), c.access == Access::Ask, c.automation.is_some())),
        })
    }
    fn agent_level(&self, chat: &str) -> Option<bruh_hands::Access> {
        let access = self.desk.read(|s| s.crew.live.get(chat.strip_prefix(ASKS)?).map(|r| r.access()))?;
        match access { Access::Ask => Some(bruh_hands::Access::Ask), Access::Auto => Some(bruh_hands::Access::Auto), Access::Full => Some(bruh_hands::Access::Full), Access::Read | Access::Plan => None }
    }
    fn everyday(&self, tool: &str) -> bool { daily::NAMES.contains(&tool) || bruh_system::tools::MUSIC.contains(&tool) }
    /// Calendar, reminders, timers, notes, messages and music. What writes asks first where it must.
    fn daily(&self, chat: &str, tool: &str, input: &Value, alone: bool, controls: bool) -> Result<String, String> {
        if tool == "find_media" { return bruh_system::tools::find(&Internet, &*players(), &daily::region(), input); }
        if bruh_system::tools::MUSIC.contains(&tool) {
            if !controls { return Err("El usuario pidió no cambiar nada.".into()); }
            // What Bruh put on is a queue of its own: the next one is only known here.
            if tool == "media" && let Some(said) = self.tune(crate::tunes::Order::of(input["action"].as_str().unwrap_or(""))) { return said; }
            return bruh_system::tools::music(&*players(), tool, input);
        }
        if tool == "play_music" && controls { return self.play(input["query"].as_str().unwrap_or("")); }
        self.daily.perform(tool, input, controls, &|q| if alone { daily::Answer::Yes } else { self.approve(chat, tool, q) })
    }
    /// Puts on what was asked for in words, in the music of Bruh. What only the user's library has is looked for there after.
    pub fn play(&self, words: &str) -> Result<String, String> {
        match self.tune(Some(crate::tunes::Order::Play(words.into()))).unwrap_or(Err("La música de Bruh no respondió.".into())) {
            Ok(said) => Ok(said),
            Err(why) => self.daily.perform("play_music", &serde_json::json!({"query": words}), true, &|_| daily::Answer::No).map_err(|_| why),
        }
    }
    /// An order for the music, which lives in the thread that draws, and what it answers. None when it has nothing to do with it.
    fn tune(&self, order: Option<crate::tunes::Order>) -> Option<Result<String, String>> {
        let (tell, told) = std::sync::mpsc::channel();
        self.news.unbounded_send(News::Tune(crate::tunes::Asked { order: order?, tell })).ok()?;
        // Choosing for a mood takes a model some time.
        told.recv_timeout(std::time::Duration::from_secs(120)).unwrap_or(Some(Err("La música tardó demasiado en responder.".into())))
    }
    fn approve(&self, chat: &str, tool: &str, q: &Question) -> daily::Answer {
        // With full access for an agent it is already a yes, as the hands have it.
        if self.agent_level(chat) == Some(bruh_hands::Access::Full) { return daily::Answer::Yes; }
        let item = Approval { chat: chat.into(), title: q.title.clone(), reason: q.reason.clone(), yes: q.yes.into(), lasting: q.remember, delicate: tool == "send_message", ..Approval::default() };
        match self.desk.ask(item) { bruh_core::model::Answer::Allow => daily::Answer::Yes, bruh_core::model::Answer::Always => daily::Answer::Always, _ => daily::Answer::No }
    }
    /// A plan already has its yes to run: it only needs to do one of the steps.
    pub fn step(&self, chat: &str, tool: &str, input: &Value) -> Result<String, String> { self.daily(chat, tool, input, false, true) }
    /// The turns that ended lose what they were allowed, and the voice tells how its tasks went. It gives what to sound.
    pub fn settle(&self, before: &mut Vec<(String, Status)>) -> Option<Chime> {
        // Asked many times a second while an answer arrives, and nearly always nothing has changed: the list is only made when it has.
        let same = self.desk.read(|s| s.unmoved(before));
        let now = if same { std::mem::take(before) } else { self.desk.read(|s| s.statuses()) };
        let gone: Vec<String> = { let mut open = self.open.lock().unwrap(); let gone: Vec<String> = open.iter().filter(|id| !self.desk.read(|s| match id.strip_prefix(ASKS) { Some(agent) => s.crew.live.contains_key(agent), None => s.live.contains_key(*id) || self.called(id) })).cloned().collect(); open.retain(|id| !gone.contains(id)); gone };
        for id in &gone { self.hands.stop(id); }
        self.working.store(now.iter().any(|(_, s)| *s == Status::Working), Ordering::Relaxed);
        self.hold_awake();
        let mut sound = None;
        let was: std::collections::HashMap<&str, &Status> = before.iter().map(|(id, s)| (id.as_str(), s)).collect();
        for (id, status) in now.iter().filter(|_| !same) {
            let old = was.get(id.as_str()).map(|s| (*s).clone());
            if old.as_ref() == Some(status) { continue; }
            match (&old, status) {
                (_, Status::Waiting) => sound = Some(Chime::Ask),
                (Some(Status::Working | Status::Waiting), Status::Failed) => { sound = Some(Chime::Fail) }
                (Some(Status::Working | Status::Waiting), Status::Ready | Status::Idle) => {
                    // Read aloud, the answer is its own sound.
                    if !self.prefs.on("readAloud", false) { sound = sound.or(Some(Chime::Receive)); }
                    if self.given.lock().unwrap().remove(id) { if let Some((_, call)) = &*self.call.lock().unwrap() { call.report(self.desk.read(|s| s.chat(id).and_then(|c| c.items.iter().rev().find(|i| !i.mine && i.client.is_some()).map(|i| i.text.clone())).unwrap_or_default())); } }
                }
                _ => {}
            }
        }
        *before = now;
        sound
    }

    /// Awake while something is at work, and with the cable in while an automation waits for its hour or a phone may come in: asleep, the computer answers nobody.
    pub fn hold_awake(&self) { self.awake.hold(self.working.load(Ordering::Relaxed) || self.desk.at_work() || self.awake.on() && (self.reachable.load(Ordering::Relaxed) || self.desk.waits_for_an_hour())); }

    // MARK: Voice

    /// The ear opens the first time it is used, and not before: the system asks for the microphone then.
    pub fn voice(&self) -> &Voice {
        self.voice.get_or_init(|| { let news = self.news.clone(); let v = Voice::start(move |h| { let _ = news.unbounded_send(News::Heard(h)); }); v.use_microphone(self.microphone()); v })
    }
    pub fn awake_voice(&self) -> Option<&Voice> { self.voice.get() }
    fn microphone(&self) -> Choice { if self.prefs.on("microphone.system", false) { Choice::System } else { Choice::Auto } }
    pub fn calling(&self) -> bool { self.calling.load(Ordering::Relaxed) }
    /// The live conversation goes on in that one, so its tools may be used though no turn of it is at work.
    fn called(&self, chat: &str) -> bool { self.talks.lock().unwrap().as_deref() == Some(chat) }
    pub fn in_front(&self, chat: Option<&str>) { let mut front = self.front.lock().unwrap(); if front.as_deref() != chat { *front = chat.map(str::to_owned); } }
    pub fn answered_by(&self, page: bruh_core::door::Page) { let _ = self.door.set(page); }
    /// Begins to talk in that conversation.
    pub fn ring(self: &Arc<Self>, chat: String) -> Result<(), String> {
        if self.calling.swap(true, Ordering::SeqCst) { return Ok(()); }
        if let Some(v) = self.voice.get() { v.silence(true); }
        let me = self.clone();
        // Reading the keychain may ask the user, so it does not stop the window.
        std::thread::spawn(move || {
            // Without a key, or without a service, the model of the chat answers. It may also be chosen.
            let answers = if me.prefs.text("call.answer") == "chat" { Answers::Chat } else { Answers::Either };
            let keys = if answers == Answers::Chat { Keys::default() } else { Keys { phonic: me.vault.read("phonic"), gemini: me.vault.read("gemini") } };
            let (reach, controls, asks) = match me.desk.read(|s| s.chat(&chat).map(|c| c.access)).unwrap_or_default() { Access::Read => (Reach::Look("Solo leer"), false, false), Access::Plan => (Reach::Look("Planificar antes"), false, false), Access::Ask => (Reach::Ask, true, true), Access::Auto | Access::Full => (Reach::Autonomous, true, false) };
            *me.talks.lock().unwrap() = Some(chat.clone());
            let key = format!("{CALL}{chat}");
            me.hands.open(&key, Pass::new(controls, true, false).asking(asks));
            let voice = me.prefs.text("call.voice");
            let setup = Setup {
                voice: if VOICES.iter().any(|v| v.0 == voice) { voice } else { VOICES[0].0.into() }, tools: tools().as_array().cloned().unwrap_or_default().into_iter().chain([bruh_core::connectors::tool()]).chain(crate::aide::offered()).collect(), names: NAMES.iter().map(|n| n.to_string()).collect(),
                context: Arc::new(move || format!("Hoy es {}.{}", bruh_core::routine::today(), bruh_voice::access(reach)) + "\n" + &crate::aide::role()),
                credit: me.prefs.get::<Credit>("call.credit"), microphone: me.microphone(), memory: { let (hands, known) = (me.hands.clone(), Arc::downgrade(&me)); Arc::new(move || [hands.memory().brief(), known.upgrade().map(|b| b.brief()).unwrap_or_default()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n")) }, answers, ..Setup::default()
            };
            let (news, back) = (me.news.clone(), Arc::downgrade(&me));
            let place = chat.clone();
            let call = Call::start(setup, keys, move |event| {
                let Some(me) = back.upgrade() else { return };
                match &event {
                    Event::Provider(p) => me.prefs.set("call.provider", format!("{p:?}")),
                    Event::Chat(_) => me.prefs.set("call.provider", "Chat".to_owned()),
                    Event::Turn { text } => me.spoke(&place, text),
                    Event::Interrupted => me.talked_over(&place),
                    Event::Credit(c) => me.prefs.set("call.credit", c),
                    Event::Caption { id, mine, text, partial: false } => me.desk.spoken(&place, &id.to_string(), *mine, text),
                    Event::Tool { id, name, input } => me.serve(&place, id.clone(), name.clone(), Value::Object(input.clone())),
                    Event::Ended { .. } => me.hung(&place),
                    _ => {}
                }
                let _ = news.unbounded_send(News::Call(event));
            });
            match call {
                Ok(call) => *me.call.lock().unwrap() = Some((chat, call)),
                Err(why) => { me.hung(&chat); let _ = me.news.unbounded_send(News::Call(Event::Ended { reason: why })); }
            }
        });
        Ok(())
    }
    fn serve(self: &Arc<Self>, chat: &str, id: String, name: String, input: Value) {
        let (me, chat) = (self.clone(), chat.to_owned());
        std::thread::spawn(move || {
            let said = if name == DELEGATE {
                let what = input["pedido"].as_str().unwrap_or("").trim().to_owned();
                if what.is_empty() { "No entendí el encargo.".into() } else { me.given.lock().unwrap().insert(chat.clone()); me.desk.send(&chat, &what); "El encargo está en marcha en el chat. Te avisaré cuando termine.".into() }
            } else if name == crate::aide::SPECIALIST {
                match crate::aide::hand_over(&me.desk, &chat, &input) { Ok(said) => { me.given.lock().unwrap().insert(chat.clone()); said } Err(why) => why }
            } else if crate::aide::WINDOW.contains(&name.as_str()) {
                let (reply, answer) = std::sync::mpsc::channel();
                let _ = me.news.unbounded_send(News::Aide(Wish { tool: name, input, reply }));
                answer.recv_timeout(std::time::Duration::from_secs(15)).unwrap_or(Err("La ventana de Bruh no contestó.".into())).unwrap_or_else(|why| why)
            } else if crate::aide::shared(&name) {
                // The same way as from any conversation: these are not of the hands.
                let door = me.door.get().cloned();
                door.map_or(Err("Esa herramienta no está disponible ahora.".into()), |ask| ask(&chat, &name, &input)).map(|all| all.into_iter().filter_map(|p| match p { bruh_core::door::Part::Text(t) => Some(t), _ => None }).collect::<Vec<_>>().join("\n")).unwrap_or_else(|why| why)
            } else if name == "use_connector" {
                let hand = Arc::new(Hand::default());
                me.errands.lock().unwrap().push(hand.clone());
                me.hands.touched(&format!("{CALL}{chat}"));
                me.desk.use_connector(&chat, &input, Some((CALL, hand))).unwrap_or_else(|why| why)
            } else {
                if me.everyday(&name) { me.daily(&chat, &name, &input, false, true).unwrap_or_else(|why| why) } else { match if bruh_papers::tools::NAMES.contains(&name.as_str()) { papers(&me.desk.home, &name, &input) } else { me.hands.run(&format!("{CALL}{chat}"), &name, &input) } { Ok(all) => all.iter().map(|c| c.text()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n"), Err(why) => why } }
            };
            if let Some((_, call)) = &*me.call.lock().unwrap() { call.result(id, said); }
        });
    }
    fn hung(&self, chat: &str) {
        self.talked_over(chat);
        *self.talks.lock().unwrap() = None;
        self.hands.stop(&format!("{CALL}{chat}"));
        for errand in self.errands.lock().unwrap().drain(..) { errand.stop(); }
        self.desk.withdraw(CALL);
        self.calling.store(false, Ordering::SeqCst);
        if let Some(v) = self.voice.get() { v.silence(false); }
    }
    /// What goes on in the app, for who is told it as the conversation begins.
    pub fn brief(&self) -> String { let front = self.front.lock().unwrap().clone(); self.desk.read(|s| crate::aide::brief(s, front.as_deref())) }
    /// The name of who answers when it is the chat.
    pub fn voice_model(&self) -> String {
        let chat = self.call.lock().unwrap().as_ref().map(|c| c.0.clone()).unwrap_or_default();
        self.desk.voice_engine(&chat).name()
    }
    pub fn hang(&self) { let call = self.call.lock().unwrap().take(); if let Some((_, call)) = call { call.end(); } }

    // MARK: Music

    pub fn music(&self) -> Music {
        let net: Arc<Internet> = Arc::default();
        let news = self.news.clone();
        Music::new(Parts {
            players: players(), ear: capture::ear(), net: net.clone(), minds: Arc::new(NoMinds), dj: Arc::new(Agent { desk: self.desk.clone(), prefs: self.prefs.clone(), hand: Mutex::default() }), account: SpotifyAccount::new(net, self.vault.clone(), self.prefs.clone()), prefs: self.prefs.clone(),
            folder: PathBuf::from(&self.desk.home), country: bruh_system::country(), wake: Arc::new(move || { let _ = news.unbounded_send(News::Music); }),
        })
    }

    /// How much is done without asking, for every conversation and for the hands (`Trust.access`).
    pub fn set_access(&self, access: Access) {
        self.desk.set_access(access);
        let hands = match access { Access::Ask => bruh_hands::Access::Ask, Access::Auto => bruh_hands::Access::Auto, Access::Full => bruh_hands::Access::Full, Access::Read | Access::Plan => return };
        self.hands.trust().set_access(hands);
    }
}
/// Who chooses the songs, when the user picked one.
pub const MUSIC_ENGINE: &str = "musicEngine";
/// The agent of the user, asked for songs in a run of its own that only answers: nothing is changed and no conversation grows.
struct Agent { desk: Arc<Desk>, prefs: Prefs, hand: Mutex<Option<Arc<Hand>>> }
impl Agent {
    /// Longer than this nobody waits for a song.
    const PATIENCE: std::time::Duration = std::time::Duration::from_secs(75);
}
impl Dj for Agent {
    fn choose(&self, prompt: &str) -> Result<String, String> {
        // Turned off, or in a script: the catalogue answers with the words alone.
        if !self.prefs.on("musicAgent", true) || std::env::var_os("BRUH_SCRIPT").is_some() { return Err(String::new()) }
        let hand = Arc::new(Hand::default());
        if let Some(old) = self.hand.lock().unwrap().replace(hand.clone()) { old.stop(); }
        let late = Arc::downgrade(&hand);
        std::thread::spawn(move || { std::thread::sleep(Agent::PATIENCE); if let Some(hand) = late.upgrade() { hand.stop(); } });
        // An empty folder: what Bruh keeps, the history of what was listened to among it, is not beside him.
        let folder = std::env::temp_dir().join("bruh-musica");
        let _ = std::fs::create_dir_all(&folder);
        let end = self.desk.quick_with(self.desk.music_engine(self.prefs.get(MUSIC_ENGINE)), &folder, None, prompt.into(), &hand, &mut |_| {});
        let mut held = self.hand.lock().unwrap();
        if held.as_ref().is_some_and(|h| Arc::ptr_eq(h, &hand)) { *held = None; }
        if end.ok { return Ok(end.text) }
        Err(if end.quota.is_some() { t!("Tu plan se quedó sin cupo por ahora.").into() } else { String::new() })
    }
    fn stop(&self) { if let Some(hand) = self.hand.lock().unwrap().take() { hand.stop(); } }
}
/// What was allowed for good, as the clients ask it.
struct Remembered(Hands);
impl bruh_core::clients::Kept for Remembered {
    fn command(&self, command: &str) -> bool { self.0.trust().command(command, bruh_core::delicate::delicate(command)) }
    fn lasting(&self, command: &str) -> bool { bruh_hands::trust::lasting(command, bruh_core::delicate::delicate(command)) }
    fn keep(&self, command: &str) { self.0.keep(&Keep::Command(command.into())) }
    fn consequence(&self, command: &str) -> String { bruh_hands::trust::consequence(command) }
    fn facts(&self) -> Vec<bruh_core::recall::Fact> { self.0.memory().all().into_iter().map(|f| (f.date, f.text)).collect() }
    fn remember(&self, fact: &str) { let _ = self.0.memory().keep(fact); }
}
/// The question of the hands, as a card of the conversation. «Siempre» is remembered by the hands.
fn yes(desk: &Arc<Desk>, hands: &Arc<OnceLock<Hands>>, r: Request) -> bool {
    // What a call asks has its name, to take it away when they hang up.
    let (chat, id) = match r.chat.strip_prefix(CALL) { Some(chat) => (chat.to_owned(), format!("{CALL}{}", bruh_core::model::id())), None => (r.chat.clone(), String::new()) };
    let answer = desk.ask(Approval { id, chat, title: r.title, reason: r.reason, detail: r.detail, delicate: r.delicate || r.firm, yes: r.yes, lasting: r.keep.is_some(), ..Approval::default() });
    if let (Answer::Always, Some(keep), Some(hands)) = (&answer, &r.keep, hands.get()) { hands.keep(keep); }
    matches!(answer, Answer::Allow | Answer::Always)
}
fn system() -> Arc<dyn bruh_hands::Platform> {
    #[cfg(target_os = "macos")]
    return Arc::new(bruh_hands::mac::Mac::checking());
    #[cfg(not(target_os = "macos"))]
    bruh_hands::platform()
}
/// iMessage, through the app of the Mac.
/// A document that the user could open themself, read for a model.
fn papers(home: &Path, tool: &str, input: &Value) -> Result<Vec<Content>, String> {
    let path = crate::tools::readable(home, &input["path"])?;
    Ok(vec![match bruh_papers::tools::run_in(home, tool, &path, input)? {
        bruh_papers::tools::Said::Text(text) => Content::Text(text),
        bruh_papers::tools::Said::Page(p) => {
            let mut jpeg = vec![];
            let flat: Vec<u8> = p.rgba.chunks_exact(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 82).encode(&flat, p.width, p.height, image::ExtendedColorType::Rgb8).map_err(|_| "No pude guardar esa página.")?;
            Content::Image(jpeg)
        }
    }])
}
struct Messages(Arc<dyn daily::Desk>);
impl bruh_system::courier::Post for Messages {
    fn message(&self, words: &str, address: &str) -> bruh_system::Done<()> {
        self.0.message(words, address).map(|_| ())
    }
}
