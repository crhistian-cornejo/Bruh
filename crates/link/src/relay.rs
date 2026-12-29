//! The way round when both ends are on different networks: a server that both can call and that passes sealed packets from one to
//! the other. What travels is the same QUIC as on the direct line, with the same keys at both ends, so whoever keeps the server
//! can cut the line or count its packets, and never read it or pose as either. The server is in `relay/`.
//!
//! Neither `host` nor `phone` knows about it: at each end a small bridge takes the packets of a local port and puts them on a
//! WebSocket, which is what gets out of any network.
use crate::{Done, identity::hex, invite::Address};
use futures_util::{Sink, SinkExt, Stream, StreamExt};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    net::{Ipv4Addr, SocketAddr},
    sync::{Arc, atomic::{AtomicBool, Ordering}},
    time::{Duration, Instant},
};
use tokio::{net::UdpSocket, sync::mpsc, task::{AbortHandle, JoinSet}, time::timeout};
use tokio_tungstenite::{Connector, connect_async_tls_with_config, tungstenite::{Bytes, Error, Message, client::IntoClientRequest, protocol::WebSocketConfig}};

/// Phones at once. The server keeps the same measure.
const PHONES: usize = 8;
/// No packet of QUIC is larger on these lines.
const PACKET: usize = 1500;
/// Packets that wait for a slow network. The ones that do not fit are lost, as in any network, and QUIC slows down.
const QUEUE: usize = 256;
const PING: Duration = Duration::from_secs(25);
const PATIENCE: Duration = Duration::from_secs(8);

/// The room of a computer in a server: `r-<32 hex>` before the name of the server, so it travels as one more address and a phone of
/// before, which does not know what it is, finds nobody there and goes on with the others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Room {
    id: String,
    server: Address,
}
impl Room {
    pub fn of(address: &Address) -> Option<Self> {
        let (id, host) = address.host.strip_prefix("r-")?.split_once('.')?;
        (id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()) && !host.is_empty()).then(|| Self { id: id.into(), server: Address { host: host.into(), port: address.port } })
    }
    pub fn address(&self) -> Address {
        Address { host: format!("r-{}.{}", self.id, self.server.host), port: self.server.port }
    }
    fn url(&self, end: &str) -> String {
        // Without TLS only on this very computer, for the tests.
        let scheme = if self.server.host == "127.0.0.1" { "ws" } else { "wss" };
        format!("{scheme}://{}/r/{}/{end}", self.server, self.id)
    }
}

/// The computer's place in a server. Only who has the secret can open the room; the phones know its name, which comes from it.
#[derive(Clone)]
pub(crate) struct Place {
    pub room: Room,
    secret: String,
}
impl Place {
    /// `server` is written by the user: a name, with its port if it is not the usual one. What a browser copies is good too.
    pub fn new(server: &str, key: &[u8; 32]) -> Done<Self> {
        let text = server.trim();
        let text = text.strip_prefix("https://").or_else(|| text.strip_prefix("wss://")).unwrap_or(text).trim_end_matches('/');
        let server = Address::parse_or(text, 443)?;
        // The label goes before it in one name, which has a limit.
        if server.host.contains(':') || server.host.len() > 200 {
            return Err(t!("Escribe el nombre del servidor, como relevo.ejemplo.workers.dev.").into());
        }
        // It comes from the key, so there is nothing else to keep, and says nothing about it.
        let secret = hex(&Sha256::new().chain_update(b"bruh-relay/1").chain_update(key).finalize());
        let id = hex(&Sha256::digest(secret.as_bytes())[..16]);
        Ok(Self { room: Room { id, server }, secret })
    }
}
/// What the user wrote, as it is kept: the name of the server alone, with its port if it is not the usual one.
pub fn clean(text: &str) -> Done<String> {
    if text.trim().is_empty() { return Ok(String::new()); }
    let server = Place::new(text, &[0; 32])?.room.server;
    Ok(if server.port == 443 { server.host } else { server.to_string() })
}
/// The name of a room, which is what the server is told to let in.
pub fn room(identity: &crate::Identity) -> Done<String> {
    Ok(Place::new("x", &identity.secret()?)?.room.id)
}

type Socket = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

// As in `tls`: `ring` builds alike everywhere.
#[allow(deprecated)]
async fn call(url: &str, secret: Option<&str>) -> Result<Socket, Error> {
    let mut request = url.into_client_request()?;
    if let Some(value) = secret.and_then(|s| format!("Bearer {s}").parse().ok()) {
        request.headers_mut().insert("Authorization", value);
    }
    // Its own roots and not those of the system: the phones have no common way to ask for them.
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let tls = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| Error::Io(std::io::Error::other(e)))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let limits = WebSocketConfig::default().max_message_size(Some(PACKET + 64)).max_frame_size(Some(PACKET + 64));
    match timeout(PATIENCE, connect_async_tls_with_config(request, Some(limits), true, Some(Connector::Rustls(Arc::new(tls))))).await {
        Ok(done) => done.map(|(socket, _)| socket),
        Err(_) => Err(Error::Io(std::io::ErrorKind::TimedOut.into())),
    }
}

/// Writes what comes and asks now and then whether there is still somebody. It ends with the first thing that fails.
async fn write(mut to: impl Sink<Message, Error = Error> + Unpin, mut from: mpsc::Receiver<Bytes>) {
    let mut beat = tokio::time::interval_at(tokio::time::Instant::now() + PING, PING);
    loop {
        let next = tokio::select! {
            packet = from.recv() => match packet { Some(packet) => Message::Binary(packet), None => return },
            // The server answers these without waking up, so an idle computer costs nothing.
            _ = beat.tick() => Message::Ping(Bytes::new()),
        };
        // A network that swallows everything must not hold the line for ever.
        if !matches!(timeout(PATIENCE, to.send(next)).await, Ok(Ok(()))) {
            return;
        }
    }
}
/// The next packet. Nothing at all in two beats means that the line died without a word, as when a laptop changes network.
async fn read(from: &mut (impl Stream<Item = Result<Message, Error>> + Unpin)) -> Option<Bytes> {
    loop {
        match timeout(PING * 2 + PATIENCE, from.next()).await {
            Ok(Some(Ok(Message::Binary(packet)))) => return Some(packet),
            Ok(Some(Ok(Message::Close(_)) | Err(_)) | None) | Err(_) => return None,
            Ok(Some(Ok(_))) => {}
        }
    }
}

/// Stops with whoever holds it.
pub(crate) struct Bridge(AbortHandle);
impl Drop for Bridge {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// The phone's side: a port of this same device behind which the computer is.
pub(crate) async fn cross(room: &Room) -> Option<(SocketAddr, Bridge)> {
    let (sink, mut stream) = call(&room.url("phone"), None).await.ok()?.split();
    let local = Arc::new(UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.ok()?);
    let at = local.local_addr().ok()?;
    let task = tokio::spawn(async move {
        let (queue, waiting) = mpsc::channel(QUEUE);
        let peer = std::sync::Mutex::new(None::<SocketAddr>);
        let out = async {
            let mut packet = [0; PACKET];
            // Windows tells here of a packet sent before to nobody. It is not the end of anything.
            loop {
                let Ok((size, from)) = local.recv_from(&mut packet).await else { continue };
                // Only the first that speaks, which is ours: any program of the device could write to this port.
                if *peer.lock().unwrap().get_or_insert(from) == from {
                    let _ = queue.try_send(Bytes::copy_from_slice(&packet[..size]));
                }
            }
        };
        let back = async {
            while let Some(packet) = read(&mut stream).await {
                let to = *peer.lock().unwrap();
                if let Some(to) = to {
                    let _ = local.send_to(&packet, to).await;
                }
            }
        };
        tokio::select! { () = out => {}, () = back => {}, () = write(sink, waiting) => {} }
    });
    Some((at, Bridge(task.abort_handle())))
}

/// The computer's side: it waits in its room for as long as the host is open, and comes back when the line falls. `here` says
/// whether it is in.
pub(crate) async fn attend(place: Place, port: u16, here: Arc<AtomicBool>) {
    let mut wait = Duration::from_secs(1);
    loop {
        if let Ok(socket) = call(&place.room.url("host"), Some(&place.secret)).await {
            here.store(true, Ordering::Relaxed);
            let since = Instant::now();
            serve(socket, port).await;
            here.store(false, Ordering::Relaxed);
            // One that lasted was a good one: the next is tried at once.
            if since.elapsed() > Duration::from_secs(60) {
                wait = Duration::from_secs(1);
            }
        }
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(Duration::from_secs(60));
    }
}
/// Each packet carries before it, in four bytes, which phone it is of. With nothing behind, that phone has gone.
async fn serve(socket: Socket, port: u16) {
    let (sink, mut stream) = socket.split();
    let (queue, waiting) = mpsc::channel::<Bytes>(QUEUE);
    // For the host each phone is one more port of this computer.
    let mut phones: HashMap<[u8; 4], (Arc<UdpSocket>, AbortHandle)> = HashMap::new();
    let mut tasks = JoinSet::new();
    let hear = async {
        while let Some(packet) = read(&mut stream).await {
            let Some((phone, packet)) = packet.split_first_chunk::<4>() else { continue };
            if packet.is_empty() {
                if let Some((_, task)) = phones.remove(phone) { task.abort(); }
                continue;
            }
            while tasks.try_join_next().is_some() {}
            if !phones.contains_key(phone) {
                if phones.len() >= PHONES { continue; }
                let Ok(local) = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await else { continue };
                if local.connect((Ipv4Addr::LOCALHOST, port)).await.is_err() { continue; }
                let (local, queue, phone) = (Arc::new(local), queue.clone(), *phone);
                let back = local.clone();
                let task = tasks.spawn(async move {
                    let mut packet = [0; PACKET + 4];
                    packet[..4].copy_from_slice(&phone);
                    loop {
                        match back.recv(&mut packet[4..]).await {
                            Ok(size) => { let _ = queue.try_send(Bytes::copy_from_slice(&packet[..size + 4])); }
                            // Nobody at the port for a moment. It must not spin.
                            Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
                        }
                    }
                });
                phones.insert(phone, (local, task));
            }
            if let Some((local, _)) = phones.get(phone) { let _ = local.send(packet).await; }
        }
    };
    tokio::select! { () = hear => {}, () = write(sink, waiting) => {} }
}
