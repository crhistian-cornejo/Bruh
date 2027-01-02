//! The phone's end: one connection to its computer, opened when it is needed and shared by everything.
use crate::{
    host::{BEAT, REVOKED},
    identity::Identity,
    invite::{Address, Code},
    relay::{self, Room},
    tls, wire,
    words::{Access, Ask, DeviceKind, Letter, News, Page, Reason, Update, WireErr, WireReply},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::time::Duration;
use tokio::{sync::Mutex, task::JoinSet, time::timeout};

/// The computer, as the phone remembers it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Computer {
    pub pin: String,
    pub name: String,
    pub addresses: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// It did not answer: asleep, off or on another network.
    Away,
    /// It answered that it does not know this phone.
    Stranger,
    /// It answered no, and why.
    Refused,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Fault {
    pub kind: Kind,
    pub error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<Reason>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needed: Option<Access>,
}
impl Fault {
    fn away() -> Self {
        Self { kind: Kind::Away, error: t!("No encuentro el ordenador. Comprueba que está despierto y que los dos tienen conexión.").into(), code: None, needed: None }
    }
    fn stranger() -> Self {
        Self { kind: Kind::Stranger, error: t!("El ordenador ya no reconoce este teléfono. Empareja otra vez.").into(), code: Some(Reason::LinkMissing), needed: None }
    }
}
impl From<String> for Fault {
    fn from(error: String) -> Self {
        Self { kind: Kind::Refused, error, code: None, needed: None }
    }
}
impl From<WireErr> for Fault {
    fn from(err: WireErr) -> Self {
        match err {
            WireErr::Typed { error, code, needed } => Self {
                kind: if code == Reason::LinkMissing { Kind::Stranger } else { Kind::Refused },
                error,
                code: Some(code),
                needed,
            },
            WireErr::Plain(error) => Self::from(error),
        }
    }
}

/// Enrols this phone with what the code says, and forgets the code.
pub async fn pair(code: &str, name: &str) -> Result<(Identity, Computer), Fault> {
    pair_as(code, name, DeviceKind::Phone).await
}

/// Enrols a client (`DeviceKind::Phone` or `DeviceKind::Computer`) with a single-use pairing code.
pub async fn pair_as(code: &str, name: &str, kind: DeviceKind) -> Result<(Identity, Computer), Fault> {
    let code = Code::read(code)?;
    let old = || Fault::from(String::from(t!("El código ya no sirve. Pide otro en el ordenador.")));
    if code.over() {
        return Err(old());
    }
    let once = Identity::from_secret(&code.secret)?;
    let mine = Identity::new()?;
    let letter = Letter::Pair { certificate: mine.certificate().into(), proof: mine.proof(&once.fingerprint()?)?, name: name.into(), kind };
    let (_endpoint, line, _) = connect(&once, &code.pin(), &code.addresses).await?;
    let told: Computer = exchange(&line, &letter).await.map_err(|fault| if fault.kind == Kind::Stranger { old() } else { fault })?;
    line.close(0u32.into(), b"paired");
    // A code made for a phone on the computer itself carries the loopback, which the computer does not tell afterwards.
    let mut addresses: Vec<String> = code.addresses.iter().filter(|address| address.host == "127.0.0.1").map(Address::to_string).collect();
    addresses.extend(told.addresses.iter().filter(|text| !addresses.contains(text)).cloned().collect::<Vec<_>>());
    Ok((mine, Computer { pin: code.pin(), name: told.name, addresses }))
}

/// The head start of the first address, which is the one that answered last: the others only join if it takes longer.
const HEAD: Duration = Duration::from_millis(250);
/// And that of all of them over the server, which is only for when nothing nearer answers.
const DETOUR: Duration = Duration::from_millis(500);

async fn connect(identity: &Identity, pin: &str, addresses: &[Address]) -> Result<(quinn::Endpoint, quinn::Connection, Address), Fault> {
    let config = tls::client(identity, pin)?;
    let mut tries = JoinSet::new();
    for (place, address) in addresses.iter().take(8).cloned().enumerate() {
        let config = config.clone();
        tries.spawn(async move {
            if let Some(room) = Room::of(&address) {
                tokio::time::sleep(DETOUR).await;
                let (remote, bridge) = relay::cross(&room).await?;
                let mut endpoint = quinn::Endpoint::client("127.0.0.1:0".parse().ok()?).ok()?;
                endpoint.set_default_client_config(config);
                let line = timeout(Duration::from_secs(6), endpoint.connect(remote, crate::NAME).ok()?).await.ok()?.ok()?;
                let open = line.clone();
                tokio::spawn(async move {
                    open.closed().await;
                    // The goodbye still has to go through.
                    tokio::time::sleep(HEAD).await;
                    drop(bridge);
                });
                return Some((endpoint, line, address));
            }
            if place > 0 {
                tokio::time::sleep(HEAD).await;
            }
            let found: Vec<_> = timeout(Duration::from_secs(4), tokio::net::lookup_host((address.host.as_str(), address.port))).await.ok()?.ok()?.take(4).collect();
            for remote in found {
                let here = if remote.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
                let Ok(mut endpoint) = quinn::Endpoint::client(here.parse().ok()?) else { continue };
                endpoint.set_default_client_config(config.clone());
                let Ok(going) = endpoint.connect(remote, crate::NAME) else { continue };
                if let Ok(Ok(line)) = timeout(Duration::from_secs(4), going).await {
                    return Some((endpoint, line, address));
                }
            }
            None
        });
    }
    // The first that answers is the computer: its key was checked, whatever the address.
    timeout(Duration::from_secs(12), async {
        while let Some(tried) = tries.join_next().await {
            if let Ok(Some(line)) = tried {
                return Some(line);
            }
        }
        None
    })
    .await
    .ok()
    .flatten()
    .ok_or_else(Fault::away)
}

/// Why a line failed. With TLS 1.3 the phone believes it is in before the computer has looked at its key, so a stranger finds out
/// on the first message.
fn fault(line: &quinn::Connection) -> Fault {
    match line.close_reason() {
        Some(quinn::ConnectionError::ApplicationClosed(close)) if close.error_code == REVOKED.into() => Fault::stranger(),
        // A crypto error of QUIC is 0x100 and the alert of TLS.
        Some(quinn::ConnectionError::ConnectionClosed(close)) if (0x100..0x200).contains(&u64::from(close.error_code)) => Fault::stranger(),
        _ => Fault::away(),
    }
}

async fn exchange<T: DeserializeOwned>(line: &quinn::Connection, letter: &Letter) -> Result<T, Fault> {
    let talk = async {
        let (mut send, mut receive) = line.open_bi().await.map_err(|_| String::new())?;
        wire::write(&mut send, letter, wire::ASK).await?;
        let _ = send.finish();
        wire::read::<WireReply<T>>(&mut receive, wire::REPLY).await
    };
    match timeout(Duration::from_secs(40), talk).await {
        Ok(Ok(reply)) => reply.map_err(Fault::from),
        Ok(Err(_)) => {
            // The reason of the goodbye may still be on its way.
            let _ = timeout(Duration::from_millis(300), line.closed()).await;
            Err(fault(line))
        }
        Err(_) => Err(Fault::away()),
    }
}

pub struct Line {
    identity: Identity,
    pub computer: Computer,
    open: Mutex<Option<(quinn::Endpoint, quinn::Connection, Address)>>,
    /// Where it answered the last time, tried first the next one.
    last: std::sync::Mutex<Option<Address>>,
}
impl Line {
    pub fn new(identity: Identity, computer: Computer) -> Self {
        Self { identity, computer, open: Mutex::default(), last: Default::default() }
    }
    /// By which address the open connection goes and how long the trip there and back takes, in milliseconds.
    pub async fn health(&self) -> Option<(String, u32)> {
        let open = self.open.lock().await;
        let (_, line, address) = open.as_ref().filter(|(_, line, _)| line.close_reason().is_none())?;
        Some((address.to_string(), line.rtt().as_millis() as u32))
    }
    /// The open connection, or a new one. The second says it was not new.
    async fn line(&self) -> Result<(quinn::Connection, bool), Fault> {
        let mut open = self.open.lock().await;
        if let Some((_, line, _)) = open.as_ref().filter(|(_, line, _)| line.close_reason().is_none()) {
            return Ok((line.clone(), true));
        }
        let mut addresses: Vec<Address> = self.computer.addresses.iter().filter_map(|text| Address::parse(text).ok()).collect();
        let last = self.last.lock().unwrap().clone();
        if let Some(place) = last.and_then(|last| addresses.iter().position(|address| *address == last)) {
            addresses[..=place].rotate_right(1);
        }
        let (endpoint, line, address) = connect(&self.identity, &self.computer.pin, &addresses).await?;
        *self.last.lock().unwrap() = Some(address.clone());
        *open = Some((endpoint, line.clone(), address));
        Ok((line, false))
    }
    /// Lets the connection go, as when the app leaves the screen.
    pub async fn hang_up(&self) {
        if let Some((_, line, _)) = self.open.lock().await.take() {
            line.close(0u32.into(), b"bye");
        }
    }

    /// `id` names this request: sent twice with the same one, it is done once.
    pub async fn ask(&self, id: &str, ask: Ask) -> Result<Value, Fault> {
        let letter = Letter::Ask { id: id.into(), ask, typed: true };
        let (line, used) = self.line().await?;
        match exchange(&line, &letter).await {
            // One that was open may have died while the phone slept. A new one tells.
            Err(fault) if fault.kind == Kind::Away && used => {
                line.close(0u32.into(), b"stale");
                exchange(&self.line().await?.0, &letter).await
            }
            done => done,
        }
    }

    /// Tells each change until it fails, and returns why. Dropping it stops looking.
    pub async fn watch(&self, talk: Option<String>, tell: impl FnMut(Update)) -> Fault {
        self.watch_with_notices(talk, None, tell).await
    }
    pub(crate) async fn watch_with_notices(&self, talk: Option<String>, notices: Option<bool>, mut tell: impl FnMut(Update)) -> Fault {
        let look = async {
            let (line, _) = self.line().await?;
            let lost = async |line: &quinn::Connection| {
                let _ = timeout(Duration::from_millis(300), line.closed()).await;
                fault(line)
            };
            let Ok((mut send, mut receive)) = line.open_bi().await else { return Err(lost(&line).await) };
            if wire::write(&mut send, &Letter::Watch { talk, notices, typed: true }, wire::ASK).await.is_err() {
                return Err(lost(&line).await);
            }
            let mut page = Page::default();
            loop {
                match timeout(BEAT * 3, wire::read::<WireReply<News>>(&mut receive, wire::REPLY)).await {
                    Ok(Ok(Ok(News::State(state)))) => tell(Update::State(state)),
                    Ok(Ok(Ok(News::Page(patch)))) => {
                        patch.apply(&mut page);
                        tell(Update::Page(page.clone()));
                    }
                    Ok(Ok(Ok(News::Beat))) => {}
                    Ok(Ok(Err(why))) => return Err::<(), Fault>(why.into()),
                    Ok(Err(_)) => return Err(lost(&line).await),
                    Err(_) => return Err(Fault::away()),
                }
            }
        };
        look.await.err().unwrap_or_else(Fault::away)
    }
}
