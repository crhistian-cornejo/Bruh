//! The computer's end. It listens only while there is a `Host`, answers only paired phones, and keeps the rules that a phone
//! cannot be trusted with: an approval is answered once, only while it waits, and what is written has a measure.
use crate::{
    Done, PORT,
    identity::{Gate, Identity, fingerprint, proven},
    invite::{self, Address, Code, Qr},
    now, relay, wire,
    words::{Access, Ask, Capabilities, Denied, Device, DeviceKind, LEVEL, Letter, News, Origin, Page, Patch, Reason, Reply, State, Update, WireErr, WireReply},
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    net::SocketAddr,
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
    time::Duration,
};
use tokio::{
    sync::{OnceCell, Semaphore, watch},
    time::{sleep, timeout},
};

/// The app behind the host. Both are called from a thread of the host, never from the one that draws.
pub trait Desk: Send + Sync + 'static {
    /// Answers an `Ask`, given as JSON.
    fn answer(&self, ask: Value) -> Result<Value, String>;
    /// Answers an `Ask` with the authenticated remote `Origin` so the host can enforce `linkFence` and access ceilings.
    fn answer_from(&self, _origin: &Origin, ask: Value) -> Result<Value, String> {
        self.answer(ask)
    }
    /// The list of phones changed and is to be kept.
    fn devices(&self, _devices: &[Device]) {}
    /// The list of phones changed at a strictly increasing `revision` and is to be persisted.
    fn devices_at(&self, _revision: u64, devices: &[Device]) -> Result<(), String> {
        self.devices(devices);
        Ok(())
    }
    /// A paired phone asked to raise its access level or renew an expired lease. Never grants access automatically.
    fn access_requested(&self, _device: &Device, _access: Access, _reason: &str) {}
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The name the phone shows.
    pub name: String,
    /// Zero is the usual one.
    pub port: u16,
    /// An address of the user's own, tried before the ones found.
    pub address: Option<String>,
    /// The server that passes the packets when the phone is on another network, if the user has one.
    pub relay: Option<String>,
}

/// A code to pair one phone.
#[derive(Clone, Debug)]
pub struct Invitation {
    pub code: String,
    pub qr: Qr,
    /// Seconds since 1970.
    pub until: u64,
}

const INVITED: u64 = 5 * 60;
/// Between one update and the next: about five a second, however fast the answer is being written.
const PACE: Duration = Duration::from_millis(200);
pub(crate) const BEAT: Duration = Duration::from_secs(10);
pub(crate) const REVOKED: u32 = 1;
const LONGEST: usize = 200_000;

type Heard = VecDeque<(String, Arc<OnceCell<Reply<Value>>>)>;

struct Devices {
    list: Vec<Device>,
    revision: u64,
}

struct Inner {
    identity: Identity,
    pin: [u8; 32],
    gate: Gate,
    name: String,
    port: u16,
    extra: Option<Address>,
    place: Option<relay::Place>,
    /// It is in its room, so a phone far away would find it.
    away: Arc<AtomicBool>,
    desk: Arc<dyn Desk>,
    devices: Mutex<Devices>,
    /// Serializes device mutations with their persistence callbacks so revisions always reach `Desk` in order.
    persisting: Mutex<()>,
    lines: Mutex<Vec<(String, quinn::Connection)>>,
    state: watch::Sender<Option<State>>,
    pages: Mutex<HashMap<String, watch::Sender<Option<Page>>>>,
    heard: Mutex<Heard>,
}

pub struct Host {
    inner: Arc<Inner>,
    endpoint: quinn::Endpoint,
    runtime: Option<tokio::runtime::Runtime>,
}

impl Host {
    pub fn start(identity: Identity, devices: Vec<Device>, options: Options, desk: Arc<dyn Desk>) -> Done<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("bruh-link")
            .enable_all()
            .build()
            .map_err(|_| t!("No se pudo abrir el enlace."))?;
        let gate = Gate::default();
        for device in &devices {
            gate.allow(device.id.clone(), None);
        }
        let port = if options.port == 0 { PORT } else { options.port };
        let extra = options.address.as_deref().map(str::trim).filter(|text| !text.is_empty()).map(|text| Address::parse_or(text, port)).transpose()?;
        let place = options.relay.as_deref().map(str::trim).filter(|text| !text.is_empty()).map(|text| relay::Place::new(text, &identity.secret()?)).transpose()?;
        let endpoint = {
            let _inside = runtime.enter();
            // A system without IPv6 still has the other.
            wire::listen(&identity, gate.clone(), SocketAddr::from(([0u16; 8], port)))
                .or_else(|_| wire::listen(&identity, gate.clone(), SocketAddr::from(([0u8; 4], port))))?
        };
        let pin = identity.fingerprint()?;
        let pin = std::array::from_fn(|i| u8::from_str_radix(&pin[i * 2..i * 2 + 2], 16).unwrap_or(0));
        let inner = Arc::new(Inner {
            identity,
            pin,
            gate,
            name: options.name,
            port,
            extra,
            place,
            away: Arc::default(),
            desk,
            devices: Mutex::new(Devices { list: devices, revision: 0 }),
            persisting: Mutex::default(),
            lines: Mutex::default(),
            state: watch::channel(None).0,
            pages: Mutex::default(),
            heard: Mutex::default(),
        });
        runtime.spawn(inner.clone().serve(endpoint.clone()));
        if let Some(place) = inner.place.clone() {
            runtime.spawn(relay::attend(place, port, inner.away.clone()));
        }
        Ok(Self { inner, endpoint, runtime: Some(runtime) })
    }

    /// A new code, good for one phone during five minutes. The one before it stops being good.
    pub fn invite(&self) -> Done<Invitation> {
        self.invite_for(INVITED)
    }
    /// The same for a phone that runs on this very computer, which reaches it by the loopback even when the firewall shuts the
    /// network. A real phone never gets this one: the address would mean the phone itself.
    pub fn invite_here(&self) -> Done<Invitation> {
        self.coded(INVITED, Some(Address { host: "127.0.0.1".into(), port: self.inner.port }))
    }
    pub(crate) fn invite_for(&self, seconds: u64) -> Done<Invitation> {
        self.coded(seconds, None)
    }
    fn coded(&self, seconds: u64, first: Option<Address>) -> Done<Invitation> {
        self.inner.coded(seconds, first)
    }
    pub fn uninvite(&self) {
        self.inner.gate.uninvite();
    }

    /// Tells the phones that are looking. What nobody looks at goes nowhere, and what did not change is not sent.
    pub fn push(&self, update: Update) {
        match update {
            Update::State(state) => {
                let state = self.inner.dressed(state);
                self.inner.state.send_if_modified(|old| {
                    let new = old.as_ref() != Some(&state);
                    *old = Some(state);
                    new
                });
            }
            Update::Page(page) => {
                let mut pages = self.inner.pages.lock().unwrap();
                pages.retain(|_, sender| sender.receiver_count() > 0);
                if let Some(sender) = pages.get(&page.id) {
                    sender.send_if_modified(|old| {
                        let new = old.as_ref() != Some(&page);
                        *old = Some(page);
                        new
                    });
                }
            }
        }
    }
    /// Whether some phone has the list in front, and which conversations are open in one: only those are worth telling.
    pub fn watching(&self) -> (bool, Vec<String>) {
        let mut pages = self.inner.pages.lock().unwrap();
        pages.retain(|_, sender| sender.receiver_count() > 0);
        (self.inner.state.receiver_count() > 0, pages.keys().cloned().collect())
    }

    pub fn devices(&self) -> Vec<Device> {
        self.inner.devices.lock().unwrap().list.clone()
    }
    pub fn connected(&self, device: &str) -> bool {
        self.inner.connected(device)
    }
    /// Takes the phone out and cuts what it had open.
    pub fn remove(&self, device: &str) -> Result<(), String> {
        self.inner.gate.take(device);
        self.inner.lines.lock().unwrap().retain(|(key, line)| {
            if key == device {
                line.close(REVOKED.into(), b"revoked");
            }
            key != device
        });
        self.inner.keep_if(|devices| {
            let before = devices.len();
            devices.retain(|known| known.id != device);
            devices.len() != before
        })
    }
    /// Changes what a phone may do and until when. It counts at once, also for what it has open.
    pub fn limit(&self, device: &str, change: impl FnOnce(&mut Device)) -> Result<(), String> {
        let saved = self.inner.keep_if(|devices| {
            let Some(known) = devices.iter_mut().find(|known| known.id == device) else { return false };
            change(known);
            true
        });
        // Who is looking at the list looks again at whether it still may.
        self.inner.state.send_modify(|_| ());
        saved
    }
    pub fn addresses(&self) -> Vec<String> {
        self.inner.addresses()
    }
    /// Whether a phone on another network would reach it now. `None` when there is no server for that.
    pub fn afar(&self) -> Option<bool> {
        self.inner.place.as_ref().map(|_| self.inner.away.load(Ordering::Relaxed))
    }
    pub fn port(&self) -> u16 {
        self.inner.port
    }
    pub fn stop(self) {}
}

impl Drop for Host {
    fn drop(&mut self) {
        self.endpoint.close(0u32.into(), b"bye");
        if let Some(runtime) = self.runtime.take() {
            // Long enough for the goodbye to leave, so the phone knows at once. A system out of threads would drop it right here,
            // which panics inside another runtime: then it closes without the wait.
            let kept = Arc::new(Mutex::new(Some(runtime)));
            let end = |kept: &Mutex<Option<tokio::runtime::Runtime>>| if let Some(runtime) = kept.lock().unwrap().take() { runtime.shutdown_background() };
            let late = kept.clone();
            let waits = std::thread::Builder::new().spawn(move || {
                std::thread::sleep(Duration::from_millis(150));
                end(&late);
            });
            if waits.is_err() { end(&kept); }
        }
    }
}

impl Inner {
    fn coded(&self, seconds: u64, first: Option<Address>) -> Done<Invitation> {
        let once = Identity::new()?;
        let until = now() + seconds;
        let code = Code {
            secret: once.secret()?,
            pin: self.pin,
            until: until as u32,
            addresses: first.iter().cloned().chain(self.places().into_iter().filter(|a| Some(a) != first.as_ref())).take(8).collect(),
        };
        if code.addresses.is_empty() {
            return Err(t!("Este ordenador no está en ninguna red.").into());
        }
        self.gate.uninvite();
        self.gate.allow(once.fingerprint()?, Some(until));
        let code = code.write();
        Ok(Invitation { qr: Qr::of(&code)?, code, until })
    }
    fn addresses(&self) -> Vec<String> {
        self.places().iter().map(Address::to_string).collect()
    }
    /// The server goes last: it is the long way.
    fn places(&self) -> Vec<Address> {
        invite::addresses(self.port, self.extra.as_ref()).into_iter().chain(self.place.as_ref().map(|place| place.room.address())).collect()
    }
    fn connected(&self, device: &str) -> bool {
        self.lines.lock().unwrap().iter().any(|(key, line)| key == device && line.close_reason().is_none())
    }
    fn dressed(&self, state: State) -> State {
        self.dressed_for(state, None)
    }
    fn dressed_for(&self, mut state: State, key: Option<&str>) -> State {
        state.name.clone_from(&self.name);
        state.addresses = self.addresses();
        state.level = LEVEL;
        state.capabilities = Capabilities::CURRENT;
        if let Some(key) = key {
            let connected = self.connected(key);
            state.permit = self.devices.lock().unwrap().list.iter().find(|d| d.id == key).map(|d| d.permit(connected, now()));
        }
        state
    }
    fn keep_if(&self, change: impl FnOnce(&mut Vec<Device>) -> bool) -> Result<(), String> {
        let _persist = self.persisting.lock().unwrap();
        let (revision, list) = {
            let mut devices = self.devices.lock().unwrap();
            if !change(&mut devices.list) {
                return Ok(());
            }
            devices.revision += 1;
            (devices.revision, devices.list.clone())
        };
        self.desk.devices_at(revision, &list)
    }
    fn keep(&self, change: impl FnOnce(&mut Vec<Device>)) -> Result<(), String> {
        self.keep_if(|devices| {
            change(devices);
            true
        })
    }
    fn saw(&self, key: &str) {
        if !self.gate.admits(key) {
            return;
        }
        if let Err(why) = self.keep_if(|devices| {
            if !self.gate.admits(key) {
                return false;
            }
            let Some(device) = devices.iter_mut().find(|device| device.id == key) else { return false };
            device.seen = now();
            true
        }) {
            eprintln!("bruh-link: no pude guardar los teléfonos: {why}");
        }
    }

    async fn serve(self: Arc<Self>, endpoint: quinn::Endpoint) {
        let slots = Arc::new(Semaphore::new(24));
        while let Some(incoming) = endpoint.accept().await {
            let Ok(slot) = slots.clone().try_acquire_owned() else {
                incoming.refuse();
                continue;
            };
            let inner = self.clone();
            tokio::spawn(async move {
                let _slot = slot;
                if let Ok(Ok(line)) = timeout(Duration::from_secs(10), incoming).await {
                    inner.attend(line).await;
                }
            });
        }
    }

    async fn attend(self: Arc<Self>, line: quinn::Connection) {
        let key = line
            .peer_identity()
            .and_then(|identity| identity.downcast::<Vec<rustls::pki_types::CertificateDer<'static>>>().ok())
            .and_then(|chain| fingerprint(chain.first()?.as_ref()).ok());
        let Some(key) = key else { return line.close(REVOKED.into(), b"who") };
        let invited = self.gate.invited(&key);
        self.lines.lock().unwrap().push((key.clone(), line.clone()));
        // `remove` could have run between the greeting and the line above.
        if !self.gate.admits(&key) {
            line.close(REVOKED.into(), b"revoked");
        }
        if !invited {
            self.saw(&key);
        }
        while let Ok((send, receive)) = line.accept_bi().await {
            if !self.gate.admits(&key) {
                line.close(REVOKED.into(), b"revoked");
                break;
            }
            let (inner, key) = (self.clone(), key.clone());
            tokio::spawn(async move { inner.letter(key, invited, send, receive).await });
        }
        self.lines.lock().unwrap().retain(|(_, other)| other.stable_id() != line.stable_id());
        if !invited && self.gate.admits(&key) {
            self.saw(&key);
        }
    }

    async fn letter(self: Arc<Self>, key: String, invited: bool, mut send: quinn::SendStream, mut receive: quinn::RecvStream) {
        let letter = timeout(Duration::from_secs(60), wire::read::<Letter>(&mut receive, wire::ASK))
            .await
            .unwrap_or_else(|_| Err(t!("El mensaje no llegó entero.").into()));
        let typed = letter.as_ref().is_ok_and(Letter::typed);
        // The one door of everything a paired phone asks for. Here and not when it connects, because a line stays open for days; once
        // the letter is whole, because it may take a minute; and before `once`, so that nothing answered earlier is told again.
        let reply: WireReply<Value> = match letter {
            Ok(Letter::Pair { certificate, proof, name, kind }) if invited => self.pair(&key, &certificate, &proof, &name, kind).map_err(WireErr::Plain),
            Ok(Letter::Pair { .. }) => Err(WireErr::Plain(t!("Este teléfono ya está emparejado.").into())),
            Ok(_) if invited => Err(WireErr::Plain(t!("Este código solo sirve para emparejar.").into())),
            Ok(Letter::Ask { ask: Ask::RequestAccess { access, reason }, .. }) => {
                // Even an expired paired phone may ask the computer to show the one-click renewal/elevation card.
                self.request_access(&key, access, &reason).await.map_err(|d| d.into_wire(typed))
            }
            Ok(letter) => match self.check(&key, letter.needs()) {
                Err(denied) => Err(denied.into_wire(typed)),
                Ok(()) => match letter {
                    Letter::Watch { talk, notices, typed } => {
                        if talk.is_none() && let Err(why) = self.keep_if(|devices| {
                            let Some(device) = devices.iter_mut().find(|d| d.id == key && d.notices != notices) else { return false };
                            device.notices = notices;
                            true
                        }) {
                            eprintln!("bruh-link: no pude guardar el estado de los avisos: {why}");
                        }
                        return self.watch(&key, talk, typed, send, receive).await;
                    }
                    Letter::Ask { ask: Ask::MintInvite { kind, from_agent }, .. } => {
                        self.mint_invite(&key, kind, from_agent).map_err(|d| d.into_wire(typed))
                    }
                    Letter::Ask { id, ask, .. } => self.once(&key, format!("{key}/{id}"), ask).await.map_err(|why| wire_err(why, typed)),
                    Letter::Pair { .. } => unreachable!(),
                },
            },
            Err(why) => Err(WireErr::Plain(why)),
        };
        if timeout(Duration::from_secs(20), wire::write(&mut send, &reply, wire::REPLY)).await.is_ok_and(|sent| sent.is_ok()) {
            let _ = send.finish();
        }
    }

    /// By the list of the computer, whatever the phone believes of itself.
    fn check(&self, key: &str, needs: Option<Access>) -> Result<(), Denied> {
        match self.devices.lock().unwrap().list.iter().find(|device| device.id == key) {
            Some(device) => device.check(needs, now()),
            None => Err(Denied::missing()),
        }
    }

    async fn request_access(&self, key: &str, access: Access, reason: &str) -> Result<Value, Denied> {
        let device = self.devices.lock().unwrap().list.iter().find(|d| d.id == key).cloned().ok_or_else(Denied::missing)?;
        let clean: String = reason.chars().filter(|c| !c.is_control()).take(200).collect();
        let clean = clean.trim().to_string();
        let desk = self.desk.clone();
        let _ = tokio::task::spawn_blocking(move || desk.access_requested(&device, access, &clean)).await;
        Ok(Value::Null)
    }

    fn mint_invite(&self, key: &str, _kind: DeviceKind, from_agent: bool) -> Result<Value, Denied> {
        let device = self.devices.lock().unwrap().list.iter().find(|d| d.id == key).cloned().ok_or_else(Denied::missing)?;
        // Anti-escalation (`linkFence`): only a user-initiated `Access::All` peer computer may mint a 1-click pairing code.
        if from_agent || device.kind != DeviceKind::Computer || device.access < Access::All {
            return Err(Denied {
                code: Reason::CapabilityDenied,
                error: t!("Este enlace no puede emitir códigos de emparejamiento.").into(),
                needed: (device.access < Access::All).then_some(Access::All),
            });
        }
        let inv = self.coded(INVITED, None).map_err(|error| Denied { code: Reason::CapabilityDenied, error, needed: None })?;
        Ok(json!({"code": inv.code, "until": inv.until}))
    }

    fn pair(&self, invitation: &str, certificate: &str, proof: &str, name: &str, kind: DeviceKind) -> Reply<Value> {
        let id = proven(certificate, invitation, proof)?;
        if !self.gate.take(invitation) {
            return Err(t!("El código ya no sirve. Pide otro en el ordenador.").into());
        }
        let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
        let fallback = if kind == DeviceKind::Computer { t!("Ordenador") } else { t!("Teléfono") };
        let name = if name.trim().is_empty() { fallback.into() } else { name.trim().to_string() };
        self.gate.allow(id.clone(), None);
        if let Err(why) = self.keep(|devices| {
            // To approve is for the user to give, on the computer: a code that somebody else read is not enough. One that was
            // already here keeps what it had.
            let access = devices.iter().find(|device| device.id == id).map_or(Access::Write, |device| device.access);
            devices.retain(|device| device.id != id);
            devices.push(Device { id: id.clone(), name, kind, since: now(), seen: now(), access, ..Device::default() });
        }) {
            self.gate.take(&id);
            self.devices.lock().unwrap().list.retain(|device| device.id != id);
            return Err(why);
        }
        Ok(json!({"name": self.name, "addresses": self.addresses()}))
    }

    /// The same letter twice, because the first answer got lost on the way, is done once.
    async fn once(self: &Arc<Self>, key: &str, id: String, ask: Ask) -> Reply<Value> {
        if ask.heavy() {
            return self.clone().ask(Some(key.into()), ask).await;
        }
        let cell = {
            let mut heard = self.heard.lock().unwrap();
            match heard.iter().find(|(known, _)| *known == id) {
                Some((_, cell)) => cell.clone(),
                None => {
                    let cell = Arc::new(OnceCell::new());
                    heard.push_back((id, cell.clone()));
                    if heard.len() > 128 {
                        heard.pop_front();
                    }
                    cell
                }
            }
        };
        cell.get_or_init(|| self.clone().ask(Some(key.into()), ask)).await.clone()
    }

    async fn ask(self: Arc<Self>, key: Option<String>, ask: Ask) -> Reply<Value> {
        tokio::task::spawn_blocking(move || {
            self.allowed(&ask)?;
            let state = ask == Ask::State;
            let payload = serde_json::to_value(ask).map_err(|_| t!("No se entiende la petición."))?;
            let origin = key.as_deref().and_then(|id| {
                self.devices.lock().unwrap().list.iter().find(|d| d.id == id).map(|d| Origin {
                    device_id: d.id.clone(),
                    device_name: d.name.clone(),
                    kind: d.kind,
                    access: d.access,
                    fenced: true,
                })
            });
            let value = match origin {
                Some(ref origin) => self.desk.answer_from(origin, payload)?,
                None => self.desk.answer(payload)?,
            };
            if state {
                serde_json::to_value(self.dressed_for(serde_json::from_value(value).map_err(|_| bruh_lang::tr(BROKEN))?, key.as_deref()))
                    .map_err(|_| bruh_lang::tr(BROKEN).into())
            } else {
                Ok(value)
            }
        })
        .await
        .unwrap_or_else(|_| Err(bruh_lang::tr(BROKEN).into()))
    }

    /// The rules of the house. They look at what the computer says now, not at what the phone believes.
    fn allowed(&self, ask: &Ask) -> Done<()> {
        let state = || -> Done<State> { serde_json::from_value(self.desk.answer(json!({"op": "state"}))?).map_err(|_| bruh_lang::tr(BROKEN).into()) };
        let written = |text: &str| match text.trim().is_empty() {
            true => Err(t!("Escribe algo primero.").to_string()),
            false if text.len() > LONGEST => Err(t!("El mensaje es demasiado largo.").into()),
            false => Ok(()),
        };
        let known = |project: &str| -> Done<()> {
            match project.is_empty() || state()?.projects.iter().any(|known| known.id == project) {
                true => Ok(()),
                false => Err(t!("Ese proyecto ya no está en el ordenador.").into()),
            }
        };
        match ask {
            Ask::Send { text, .. } => written(text),
            // One emoji and nothing a sentence could be made of; which ones there are is for the desk to say.
            Ask::React { emoji, .. } => match emoji.chars().count() <= 8 && !emoji.chars().any(|c| c.is_ascii() || c.is_whitespace()) {
                true => Ok(()),
                false => Err(t!("Eso no es una reacción.").into()),
            },
            Ask::New { project, text, client, model, effort } => {
                written(text)?;
                if [client, model, effort].iter().any(|word| word.len() > 120) {
                    return Err(t!("Ese modelo no está en el ordenador.").into());
                }
                known(project)
            }
            Ask::Here { lat, lon, accuracy, refused, .. } => match *refused || (lat.abs() <= 90.0 && lon.abs() <= 180.0 && *accuracy >= 0.0) {
                true => Ok(()),
                false => Err(t!("Eso no es un lugar.").into()),
            },
            Ask::Engine { client, model, effort, .. } => match [client, model, effort].iter().any(|word| word.len() > 120) {
                true => Err(t!("Ese modelo no está en el ordenador.").into()),
                false => Ok(()),
            },
            Ask::Files { project, query, .. } => {
                if query.len() > 200 {
                    return Err(t!("La búsqueda es demasiado larga.").into());
                }
                known(project)
            }
            Ask::Save { agent } => {
                if agent.name.trim().is_empty() {
                    return Err(t!("Ponle un nombre.").into());
                }
                let short = [&agent.name, &agent.client, &agent.model, &agent.effort, &agent.folder, &agent.sound];
                if short.iter().any(|word| word.len() > 200) || agent.role.len() + agent.soul.len() > LONGEST || agent.apps.as_ref().is_some_and(|apps| apps.len() > 100) {
                    return Err(t!("El agente tiene demasiado texto.").into());
                }
                Ok(())
            }
            Ask::Answer { approval, yes, choices } => {
                let state = state()?;
                let waiting = state.approvals.iter().find(|known| known.id == *approval).ok_or(t!("Eso ya no espera respuesta."))?;
                if *yes && !waiting.questions.is_empty() && (choices.len() != waiting.questions.len() || choices.iter().any(Vec::is_empty)) {
                    return Err(t!("Falta responder alguna pregunta.").into());
                }
                Ok(())
            }
            // Which files and pictures there are is for the desk to say: here only that nothing huge comes in.
            Ask::Changes { talk, item } | Ask::Picture { talk, item, .. } | Ask::Work { talk, item } | Ask::File { talk, item, .. } => match talk.len() + item.len() > 400 {
                true => Err(t!("Esa conversación ya no está.").into()),
                false => Ok(()),
            },
            Ask::Sight { talk, item, id, .. } => match talk.len() + item.len() + id.len() > 800 {
                true => Err(t!("Esa conversación ya no está.").into()),
                false => Ok(()),
            },
            Ask::Site { talk, site } => match talk.len() + site.len() > 800 {
                true => Err(t!("Esa conversación ya no está.").into()),
                false => Ok(()),
            },
            Ask::Diff { talk, item, path, .. } => match talk.len() + item.len() > 400 || path.len() > 4096 {
                true => Err(t!("Ese archivo no está entre los cambios.").into()),
                false => Ok(()),
            },
            Ask::Rename { title, .. } => match title.trim().is_empty() || title.len() > 400 {
                true => Err(t!("Ponle un nombre.").into()),
                false => Ok(()),
            },
            Ask::Unlink { project, name, .. } => match state()?.projects.iter().any(|known| known.id == *project && known.name == *name) {
                true => Ok(()),
                false => Err(t!("Ese proyecto ya no está en el ordenador.").into()),
            },
            Ask::Claim { talk, captain, captain_title, claim_id } => {
                if talk.trim().is_empty() || captain.trim().is_empty() || claim_id.trim().is_empty() {
                    return Err(t!("Faltan datos para adoptar la conversación.").into());
                }
                if talk.len() > 200 || captain.len() > 200 || captain_title.len() > 200 || claim_id.len() > 200 {
                    return Err(t!("Esa conversación ya no está.").into());
                }
                Ok(())
            }
            Ask::Release { talk, claim_id } => {
                if talk.trim().is_empty() || claim_id.trim().is_empty() || talk.len() > 200 || claim_id.len() > 200 {
                    return Err(t!("Faltan datos para soltar la conversación.").into());
                }
                Ok(())
            }
            Ask::MintInvite { .. } | Ask::Erase { .. } | Ask::Close { .. } | Ask::Archived | Ask::Archive { .. } | Ask::Restore { .. } | Ask::Promote { .. } | Ask::State | Ask::Page { .. } | Ask::Seen { .. } | Ask::Stop { .. } | Ask::Setup | Ask::Skills | Ask::Sheet { .. } | Ask::Remove { .. } | Ask::RequestAccess { .. } => Ok(()),
        }
    }

    async fn watch(self: Arc<Self>, key: &str, talk: Option<String>, typed: bool, mut send: quinn::SendStream, mut receive: quinn::RecvStream) {
        // The phone closes its side to stop looking.
        let left = async { while receive.read_chunk(256, true).await.is_ok_and(|chunk| chunk.is_some()) {} };
        let told = async {
            match talk {
                None => {
                    let mut news = self.state.subscribe();
                    news.mark_unchanged();
                    let first = self.clone().ask(Some(key.into()), Ask::State).await.and_then(|value| serde_json::from_value::<State>(value).map_err(|_| bruh_lang::tr(BROKEN).into()));
                    self.tell(key, typed, &mut send, first, &mut news, |state, _| News::State(self.dressed_for(state.clone(), Some(key)))).await;
                }
                Some(talk) => {
                    let mut news = self.pages.lock().unwrap().entry(talk.clone()).or_insert_with(|| watch::channel(None).0).subscribe();
                    news.mark_unchanged();
                    let first = self.clone().ask(Some(key.into()), Ask::Page { talk }).await.and_then(|value| serde_json::from_value::<Page>(value).map_err(|_| bruh_lang::tr(BROKEN).into()));
                    self.tell(key, typed, &mut send, first, &mut news, |page, old| News::Page(Patch::between(old, page))).await;
                }
            }
            let _ = send.finish();
        };
        tokio::select! { _ = left => {}, _ = told => {} }
    }

    /// The first picture and then each change, never faster than `PACE` and always the last one.
    async fn tell<T: Clone>(&self, key: &str, typed: bool, send: &mut quinn::SendStream, first: Reply<T>, news: &mut watch::Receiver<Option<T>>, words: impl Fn(&T, Option<&T>) -> News) {
        let mut old: Option<T> = None;
        let mut next: WireReply<Option<T>> = first.map(Some).map_err(WireErr::Plain);
        loop {
            let frame: WireReply<News> = match &next {
                Ok(Some(value)) => Ok(words(value, old.as_ref())),
                Ok(None) => Ok(News::Beat),
                Err(why) => Err(why.clone()),
            };
            let sent = timeout(Duration::from_secs(20), wire::write(send, &frame, wire::REPLY)).await;
            if !matches!(sent, Ok(Ok(()))) || frame.is_err() {
                return;
            }
            if let Ok(Some(value)) = next {
                old = Some(value);
                sleep(PACE).await;
            }
            next = Ok(match timeout(BEAT, news.changed()).await {
                Ok(Ok(())) => news.borrow_and_update().clone(),
                Ok(Err(_)) => return,
                Err(_) => None,
            });
            if !self.gate.admits(key) {
                return;
            }
            // It ran out while it looked: it is told why in place of the news, and that ends it.
            if let Err(denied) = self.check(key, Some(Access::View)) {
                next = Err(denied.into_wire(typed));
            }
        }
    }
}

const BROKEN: &str = mark!("Bruh no pudo responder.");

/// Converts known machine-readable error prefixes from `Desk` into structured `WireErr::Typed` when the client opted in.
fn wire_err(error: String, typed: bool) -> WireErr {
    if !typed {
        return WireErr::Plain(error);
    }
    if let Some(rest) = error.strip_prefix("claim_released:") {
        return WireErr::Typed { error: rest.trim().to_owned(), code: Reason::ClaimReleased, needed: None };
    }
    if let Some(rest) = error.strip_prefix("capability_denied:") {
        return WireErr::Typed { error: rest.trim().to_owned(), code: Reason::CapabilityDenied, needed: None };
    }
    WireErr::Plain(error)
}

impl Host {
    pub fn identity(&self) -> &Identity {
        &self.inner.identity
    }
}
