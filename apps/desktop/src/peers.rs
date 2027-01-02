//! Outbound computer-to-computer peer links (`maquinas.json`) over `bruh_link::Peer`.
//! Handles pairing with other Bruh desktops/headless `dock` servers, caching peer health & capabilities,
//! single-attempt remote thread adoption (`claim_id` fencing), automatic release when a local captain ends,
//! one-click link recovery prompts, and `linkFence` anti-escalation for agent tools.
use bruh_core::{desk::Desk, model::id, store};
use bruh_link::{
    Identity, Peer, PeerPool, State,
    phone::{Computer, Fault, Kind},
    words::{Access, Capabilities, DeviceKind, Health, Permit, Reason},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct KeptPeers {
    peers: Vec<PeerRecord>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PeerRecord {
    pub id: String,
    pub name: String,
    pub computer: Computer,
    pub identity: Identity,
    pub since: u64,
}

impl Default for PeerRecord {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            computer: Computer::default(),
            identity: Identity::new().expect("generate default identity"),
            since: 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PeerSnapshot {
    pub state: Option<State>,
    pub rtt_ms: Option<u32>,
    pub last_error: Option<String>,
    pub last_reason: Option<Reason>,
    pub updated: u64,
}

#[derive(Clone, Debug)]
pub struct PeerSummary {
    pub id: String,
    pub name: String,
    pub health: Health,
    pub access: Option<Access>,
    pub capabilities: Capabilities,
    pub talks: usize,
    pub rtt_ms: Option<u32>,
    pub last_error: Option<String>,
}

/// Pending one-click recovery prompt for an outbound peer machine link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeerPrompt {
    pub peer_id: String,
    pub peer_name: String,
    pub reason: Reason,
    pub needed: Option<Access>,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RemoteClaim {
    captain: String,
    peer_id: String,
    talk: String,
    claim_id: String,
}

pub struct Peers {
    desk: Arc<Desk>,
    my_name: String,
    pool: PeerPool,
    records: Mutex<Vec<PeerRecord>>,
    clients: Mutex<HashMap<String, Arc<Peer>>>,
    snapshots: Mutex<HashMap<String, PeerSnapshot>>,
    claims: Mutex<Vec<RemoteClaim>>,
    prompt: Mutex<Option<PeerPrompt>>,
    saving: Mutex<()>,
}

impl Peers {
    pub fn open(desk: Arc<Desk>, my_name: String) -> Arc<Self> {
        let kept: KeptPeers = store::load(&desk.home.join("maquinas.json")).unwrap_or_default();
        let pool = PeerPool::new().expect("peer pool runtime");
        let mut clients = HashMap::new();
        for rec in &kept.peers {
            clients.insert(rec.id.clone(), Arc::new(Peer::new(rec.identity.clone(), rec.computer.clone())));
        }
        let me = Arc::new(Self {
            desk: desk.clone(),
            my_name,
            pool,
            records: Mutex::new(kept.peers),
            clients: Mutex::new(clients),
            snapshots: Mutex::default(),
            claims: Mutex::default(),
            prompt: Mutex::default(),
            saving: Mutex::default(),
        });
        // Auto-release reactor: when a local captain holding remote claims ends, release them in a single attempt.
        let weak = Arc::downgrade(&me);
        desk.listen(move || {
            if let Some(me) = weak.upgrade() {
                me.settle_remote_claims();
            }
        });
        me
    }

    fn save(&self) -> Result<(), String> {
        let _guard = self.saving.lock().unwrap();
        let kept = KeptPeers { peers: self.records.lock().unwrap().clone() };
        store::keep(&self.desk.home.join("maquinas.json"), &kept)
    }

    pub fn prompt(&self) -> Option<PeerPrompt> {
        self.prompt.lock().unwrap().clone()
    }

    pub fn dismiss_prompt(&self) {
        *self.prompt.lock().unwrap() = None;
        self.desk.prefer(|_| {});
    }

    fn set_prompt(&self, peer_id: &str, peer_name: &str, fault: &Fault) {
        let Some(reason) = fault.code else { return };
        if !matches!(reason, Reason::LinkMissing | Reason::LinkExpired | Reason::LinkAccess) {
            return;
        }
        *self.prompt.lock().unwrap() = Some(PeerPrompt {
            peer_id: peer_id.to_owned(),
            peer_name: peer_name.to_owned(),
            reason,
            needed: fault.needed,
            detail: fault.error.clone(),
        });
        self.desk.prefer(|_| {});
    }

    /// Resolves a peer by exact id, exact name (case-insensitive) or unique substring match.
    pub fn find(&self, query: &str) -> Option<PeerRecord> {
        let q = query.trim();
        if q.is_empty() {
            return None;
        }
        let lower = q.to_lowercase();
        let list = self.records.lock().unwrap();
        list.iter()
            .find(|p| p.id == q)
            .or_else(|| list.iter().find(|p| p.name.to_lowercase() == lower))
            .or_else(|| {
                let mut matches = list.iter().filter(|p| p.name.to_lowercase().contains(&lower));
                matches.next().filter(|_| matches.next().is_none())
            })
            .cloned()
    }

    pub fn list(&self) -> Vec<PeerSummary> {
        let records = self.records.lock().unwrap().clone();
        let snaps = self.snapshots.lock().unwrap().clone();
        records
            .into_iter()
            .map(|r| {
                let snap = snaps.get(&r.id);
                let state = snap.and_then(|s| s.state.as_ref());
                let permit: Option<Permit> = state.and_then(|s| s.permit);
                let health = match (permit, snap.and_then(|s| s.last_reason)) {
                    (_, Some(Reason::LinkExpired)) => Health::Expired,
                    (Some(p), _) => p.health,
                    (None, None) if state.is_some() => Health::Online,
                    _ => Health::Idle,
                };
                PeerSummary {
                    id: r.id,
                    name: state.map(|s| s.name.clone()).filter(|n| !n.is_empty()).unwrap_or(r.name),
                    health,
                    access: permit.map(|p| p.access),
                    capabilities: state.map(|s| s.capabilities).unwrap_or_default(),
                    talks: state.map(|s| s.talks.len()).unwrap_or(0),
                    rtt_ms: snap.and_then(|s| s.rtt_ms),
                    last_error: snap.and_then(|s| s.last_error.clone()),
                }
            })
            .collect()
    }

    pub fn snapshot(&self, peer_id: &str) -> Option<PeerSnapshot> {
        self.snapshots.lock().unwrap().get(peer_id).cloned()
    }

    /// Pairs this machine with another Bruh computer/server using its single-use `bruh:...` invite code.
    pub fn pair(&self, code: &str) -> Result<PeerSummary, String> {
        let code = code.trim().to_owned();
        if code.is_empty() {
            return Err(t!("Pega el código del otro equipo.").into());
        }
        let my_name = self.my_name.clone();
        let (identity, computer) = self.pool.pair(&code, &my_name).map_err(|f| f.error)?;
        let peer_id = computer.pin.clone();
        let name = if computer.name.trim().is_empty() { t!("Ordenador").into() } else { computer.name.clone() };
        let record = PeerRecord {
            id: peer_id.clone(),
            name: name.clone(),
            computer: computer.clone(),
            identity: identity.clone(),
            since: bruh_link::now(),
        };
        let client = Arc::new(Peer::new(identity, computer));
        {
            let mut records = self.records.lock().unwrap();
            records.retain(|r| r.id != peer_id);
            records.push(record);
        }
        self.clients.lock().unwrap().insert(peer_id.clone(), client);
        self.save()?;
        let _ = self.refresh(&peer_id);
        self.desk.prefer(|_| {});
        Ok(self.list().into_iter().find(|p| p.id == peer_id).unwrap_or(PeerSummary {
            id: peer_id,
            name,
            health: Health::Online,
            access: Some(Access::Write),
            capabilities: Capabilities::default(),
            talks: 0,
            rtt_ms: None,
            last_error: None,
        }))
    }

    /// Removes a linked peer machine locally and closes its connection.
    pub fn remove(&self, peer_id: &str) -> Result<(), String> {
        let client = self.clients.lock().unwrap().remove(peer_id);
        if let Some(client) = client {
            self.pool.hang_up_detached(client);
        }
        self.records.lock().unwrap().retain(|r| r.id != peer_id);
        self.snapshots.lock().unwrap().remove(peer_id);
        self.claims.lock().unwrap().retain(|c| c.peer_id != peer_id);
        if self.prompt.lock().unwrap().as_ref().is_some_and(|p| p.peer_id == peer_id) {
            *self.prompt.lock().unwrap() = None;
        }
        self.save()?;
        self.desk.prefer(|_| {});
        Ok(())
    }

    fn client(&self, peer_id: &str) -> Result<(Arc<Peer>, String), Fault> {
        let client = self.clients.lock().unwrap().get(peer_id).cloned().ok_or_else(|| Fault {
            kind: Kind::Stranger,
            error: t!("Ese equipo no está enlazado.").into(),
            code: Some(Reason::LinkMissing),
            needed: None,
        })?;
        let name = self.records.lock().unwrap().iter().find(|r| r.id == peer_id).map(|r| r.name.clone()).unwrap_or_else(|| peer_id.to_owned());
        Ok((client, name))
    }

    fn record_fault(&self, peer_id: &str, peer_name: &str, fault: &Fault, surface_prompt: bool) {
        let mut snaps = self.snapshots.lock().unwrap();
        let entry = snaps.entry(peer_id.to_owned()).or_default();
        entry.last_error = Some(fault.error.clone());
        entry.last_reason = fault.code;
        entry.updated = bruh_link::now();
        drop(snaps);
        if surface_prompt {
            self.set_prompt(peer_id, peer_name, fault);
        }
    }

    pub fn refresh(&self, peer_id: &str) -> Result<PeerSnapshot, Fault> {
        let (client, name) = self.client(peer_id)?;
        let res = self.pool.state_and_rtt(&client);
        match res {
            Ok((state, rtt_ms)) => {
                // Keep latest peer name and addresses in sync.
                let mut changed = false;
                {
                    let mut recs = self.records.lock().unwrap();
                    if let Some(rec) = recs.iter_mut().find(|r| r.id == peer_id) {
                        if !state.name.is_empty() && rec.name != state.name {
                            rec.name = state.name.clone();
                            changed = true;
                        }
                        if !state.addresses.is_empty() && rec.computer.addresses != state.addresses {
                            let mut merged: Vec<String> = rec.computer.addresses.iter().filter(|a| a.starts_with("127.0.0.1:")).cloned().collect();
                            for a in &state.addresses {
                                if !merged.contains(a) {
                                    merged.push(a.clone());
                                }
                            }
                            if rec.computer.addresses != merged {
                                rec.computer.addresses = merged;
                                changed = true;
                            }
                        }
                    }
                }
                if changed {
                    let _ = self.save();
                }
                let snap = PeerSnapshot { state: Some(state), rtt_ms, last_error: None, last_reason: None, updated: bruh_link::now() };
                self.snapshots.lock().unwrap().insert(peer_id.to_owned(), snap.clone());
                self.desk.prefer(|_| {});
                Ok(snap)
            }
            Err(fault) => {
                self.record_fault(peer_id, &name, &fault, false);
                Err(fault)
            }
        }
    }

    /// One-click user action: asks the peer host to show its local renewal/elevation card.
    pub fn request_access(&self, peer_id: &str, access: Access, reason: &str) -> Result<(), Fault> {
        let (client, name) = self.client(peer_id)?;
        let res = self.pool.request_access(&client, access, reason);
        if let Err(ref fault) = res {
            self.record_fault(peer_id, &name, fault, false);
        } else {
            self.dismiss_prompt();
        }
        res
    }

    /// User-initiated 1-click invite minting on an already-trusted `Access::All` peer computer.
    pub fn mint_invite(&self, peer_id: &str, kind: DeviceKind) -> Result<(String, u64), Fault> {
        let (client, name) = self.client(peer_id)?;
        let res = self.pool.mint_invite(&client, kind, false);
        if let Err(ref fault) = res {
            self.record_fault(peer_id, &name, fault, true);
        }
        res
    }

    pub fn new_talk(&self, peer_id: &str, project: &str, text: &str, client_name: &str, model: &str, effort: &str, surface_prompt: bool) -> Result<String, Fault> {
        let (client, name) = self.client(peer_id)?;
        let res = self.pool.new_talk(&client, project, text, client_name, model, effort);
        if let Err(ref fault) = res {
            self.record_fault(peer_id, &name, fault, surface_prompt);
        }
        res
    }

    pub fn page(&self, peer_id: &str, talk: &str, surface_prompt: bool) -> Result<bruh_link::Page, Fault> {
        let (client, name) = self.client(peer_id)?;
        let res = self.pool.page(&client, talk);
        if let Err(ref fault) = res {
            self.record_fault(peer_id, &name, fault, surface_prompt);
        }
        res
    }

    /// Adopts an existing remote conversation in place under a fresh `claim_id` (single-attempt, no hidden retry queue).
    pub fn claim(&self, peer_id: &str, talk: &str, captain: &str, captain_title: &str, surface_prompt: bool) -> Result<String, Fault> {
        let (client, name) = self.client(peer_id)?;
        let claim_id = id();
        let res = self.pool.claim(&client, talk, captain, captain_title, &claim_id);
        match res {
            Ok(_) => {
                self.claims.lock().unwrap().push(RemoteClaim {
                    captain: captain.to_owned(),
                    peer_id: peer_id.to_owned(),
                    talk: talk.to_owned(),
                    claim_id: claim_id.clone(),
                });
                Ok(claim_id)
            }
            Err(fault) => {
                self.record_fault(peer_id, &name, &fault, surface_prompt);
                Err(fault)
            }
        }
    }

    pub fn send(&self, peer_id: &str, talk: &str, text: &str, claim_id: &str, surface_prompt: bool) -> Result<(), Fault> {
        let (client, name) = self.client(peer_id)?;
        let res = self.pool.send(&client, talk, text, claim_id);
        if let Err(ref fault) = res {
            if fault.code == Some(Reason::ClaimReleased) {
                self.claims.lock().unwrap().retain(|c| !(c.peer_id == peer_id && c.talk == talk && c.claim_id == claim_id));
            }
            self.record_fault(peer_id, &name, fault, surface_prompt);
        }
        res
    }

    pub fn stop(&self, peer_id: &str, talk: &str, claim_id: &str, surface_prompt: bool) -> Result<(), Fault> {
        let (client, name) = self.client(peer_id)?;
        let res = self.pool.stop(&client, talk, claim_id);
        if let Err(ref fault) = res {
            if fault.code == Some(Reason::ClaimReleased) {
                self.claims.lock().unwrap().retain(|c| !(c.peer_id == peer_id && c.talk == talk && c.claim_id == claim_id));
            }
            self.record_fault(peer_id, &name, fault, surface_prompt);
        }
        res
    }

    pub fn release(&self, peer_id: &str, talk: &str, claim_id: &str, surface_prompt: bool) -> Result<(), Fault> {
        let (client, name) = self.client(peer_id)?;
        self.claims.lock().unwrap().retain(|c| !(c.peer_id == peer_id && c.talk == talk && c.claim_id == claim_id));
        let res = self.pool.release(&client, talk, claim_id);
        if let Err(ref fault) = res {
            self.record_fault(peer_id, &name, fault, surface_prompt);
        }
        res
    }

    /// Auto-release reactor: whenever a local captain ends (`over().is_some()`), releases all its remote claims once in background.
    fn settle_remote_claims(&self) {
        let to_release: Vec<RemoteClaim> = {
            let mut claims = self.claims.lock().unwrap();
            if claims.is_empty() {
                return;
            }
            let (done, keep): (Vec<_>, Vec<_>) = claims.drain(..).partition(|c| self.desk.read(|s| s.over(&c.captain).is_some()));
            *claims = keep;
            done
        };
        for claim in to_release {
            let Some(client) = self.clients.lock().unwrap().get(&claim.peer_id).cloned() else { continue };
            self.pool.release_detached(client, claim.talk, claim.claim_id);
        }
    }

    /// Agent tool dispatcher for `list_peers` and `remote_thread`, strictly enforcing `linkFence` anti-escalation.
    pub fn agent_tool(&self, chat: &str, tool: &str, input: &Value) -> Result<Vec<bruh_core::door::Part>, String> {
        // Anti-escalation (`linkOrigin` / `linkFence`): a turn arriving via a peer link may never pivot to outbound peer links.
        if self.desk.is_fenced(chat) {
            return Err(format!(
                "capability_denied: {}",
                t!("Este turno llegó por un enlace remoto y no puede usar los enlaces propios de este equipo.")
            ));
        }
        match tool {
            "list_peers" => {
                if input["refresh"] == true {
                    let ids: Vec<String> = self.records.lock().unwrap().iter().map(|r| r.id.clone()).collect();
                    for id in ids {
                        let _ = self.refresh(&id);
                    }
                }
                let list: Vec<Value> = self
                    .list()
                    .into_iter()
                    .map(|p| {
                        let talks: Vec<Value> = self
                            .snapshot(&p.id)
                            .and_then(|s| s.state)
                            .map(|st| {
                                st.talks
                                    .into_iter()
                                    .take(15)
                                    .map(|t| {
                                        json!({
                                            "id": t.id,
                                            "title": t.title,
                                            "project": t.project,
                                            "status": t.status,
                                            "claim": t.claim,
                                        })
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        json!({
                            "id": p.id,
                            "name": p.name,
                            "health": p.health,
                            "access": p.access.map(|a| a.key()),
                            "capabilities": p.capabilities,
                            "rtt_ms": p.rtt_ms,
                            "last_error": p.last_error,
                            "talks": talks,
                        })
                    })
                    .collect();
                Ok(vec![bruh_core::door::Part::Text(json!({"peers": list}).to_string())])
            }
            "remote_thread" => {
                let peer_q = input["peer"].as_str().unwrap_or("").trim();
                let Some(peer) = self.find(peer_q) else {
                    return Ok(vec![bruh_core::door::Part::Text(
                        json!({
                            "status": "link_missing",
                            "message": format!("No hay ningún equipo enlazado llamado «{peer_q}». Enlázalo en Ajustes → Acceso remoto.")
                        })
                        .to_string(),
                    )]);
                };
                let action = input["action"].as_str().unwrap_or("");
                let talk = input["talk"].as_str().unwrap_or("").trim();
                let text = input["text"].as_str().unwrap_or("").trim();
                let project = input["project"].as_str().unwrap_or("").trim();
                let claim_id = input["claim_id"].as_str().unwrap_or("").trim();
                let captain_title = self.desk.read(|s| s.chat(chat).map(|c| c.title.clone()).unwrap_or_default());
                let format_fault = |f: Fault| {
                    let code = f.code.map(|r| serde_json::to_value(r).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default());
                    json!({
                        "status": code.unwrap_or_else(|| "error".into()),
                        "needed": f.needed.map(|a| a.key()),
                        "message": f.error,
                    })
                    .to_string()
                };
                let out = match action {
                    "new" => match self.new_talk(&peer.id, project, text, "", "", "", true) {
                        Ok(talk_id) => json!({"status": "ok", "peer": peer.name, "talk": talk_id}).to_string(),
                        Err(f) => format_fault(f),
                    },
                    "read" => match self.page(&peer.id, talk, true) {
                        Ok(page) => {
                            let items: Vec<Value> = page
                                .items
                                .into_iter()
                                .rev()
                                .take(8)
                                .map(|i| json!({"mine": i.mine, "text": i.text.chars().take(2000).collect::<String>()}))
                                .collect();
                            json!({"status": "ok", "peer": peer.name, "talk": page.id, "draft": page.draft, "items": items}).to_string()
                        }
                        Err(f) => format_fault(f),
                    },
                    "adopt" => match self.claim(&peer.id, talk, chat, &captain_title, true) {
                        Ok(cid) => json!({"status": "claimed", "peer": peer.name, "talk": talk, "claim_id": cid}).to_string(),
                        Err(f) => format_fault(f),
                    },
                    "send" => match self.send(&peer.id, talk, text, claim_id, true) {
                        Ok(()) => json!({"status": "ok", "peer": peer.name, "talk": talk}).to_string(),
                        Err(f) => format_fault(f),
                    },
                    "stop" => match self.stop(&peer.id, talk, claim_id, true) {
                        Ok(()) => json!({"status": "ok", "peer": peer.name, "talk": talk}).to_string(),
                        Err(f) => format_fault(f),
                    },
                    "release" => match self.release(&peer.id, talk, claim_id, true) {
                        Ok(()) => json!({"status": "released", "peer": peer.name, "talk": talk}).to_string(),
                        Err(f) => format_fault(f),
                    },
                    _ => return Err("Acción no válida en remote_thread. Usa new, read, adopt, send, stop o release.".into()),
                };
                Ok(vec![bruh_core::door::Part::Text(out)])
            }
            _ => Err("Herramienta de pares desconocida.".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::Remote;
    use bruh_core::{desk::{Live, New}, model::Access as CoreAccess};

    fn isolated_desk(tag: &str) -> Arc<Desk> {
        let dir = std::env::temp_dir().join(format!("bruh-peers-{tag}-{}", id()));
        std::fs::create_dir_all(&dir).unwrap();
        Desk::open(dir, HashMap::new())
    }

    #[test]
    fn peer_to_peer_adopt_fence_auto_release_and_anti_escalation() {
        // Machine B: runs Remote host on an ephemeral loopback port with an existing conversation.
        let desk_b = isolated_desk("b");
        let worker_b = desk_b.start(New { access: CoreAccess::Ask, ..New::default() });
        desk_b.edit(&worker_b, |c| c.title = "Repo remoto".into());
        let port = std::net::UdpSocket::bind("[::]:0").unwrap().local_addr().unwrap().port();
        let remote_b = Remote::new(desk_b.clone(), "Mac Mini".into(), None);
        remote_b.turn_at(port, None).unwrap();
        let invite = remote_b.host.lock().unwrap().as_ref().unwrap().invite_here().unwrap();

        // Machine A: pairs as a peer computer to Machine B.
        let desk_a = isolated_desk("a");
        let captain_a = desk_a.start(New { access: CoreAccess::Full, ..New::default() });
        desk_a.edit(&captain_a, |c| c.title = "Capitán local".into());
        desk_a.stand(|s| { s.live.insert(captain_a.clone(), Live::pretend("", vec![])); });
        let peers_a = Peers::open(desk_a.clone(), "MacBook Pro".into());
        let summary = peers_a.pair(&invite.code).expect("pair peer");
        assert_eq!(summary.name, "Mac Mini");
        assert!(summary.capabilities.captain_claims);
        assert!(summary.capabilities.link_fence);

        // Adopt worker_b in place from Machine A.
        let claim_id = peers_a.claim(&summary.id, &worker_b, &captain_a, "Capitán local", true).expect("remote claim");
        assert!(desk_b.read(|s| s.chat(&worker_b).unwrap().claim.as_ref().is_some_and(|cl| cl.claim_id == claim_id)));
        // Machine B automatically fenced worker_b!
        assert!(desk_b.is_fenced(&worker_b));

        // Anti-escalation (`linkFence`): a fenced thread on Machine B cannot call `list_peers` or `remote_thread`.
        let peers_b = Peers::open(desk_b.clone(), "Mac Mini".into());
        let denied = match peers_b.agent_tool(&worker_b, "list_peers", &json!({})) {
            Err(why) => why,
            Ok(_) => panic!("fenced thread must not access list_peers"),
        };
        assert!(denied.starts_with("capability_denied:"), "got {denied}");

        // User detaches locally on Machine B -> Machine A gets `Reason::ClaimReleased` on fenced stop.
        desk_b.release_thread(&worker_b, None).unwrap();
        let err = peers_a.stop(&summary.id, &worker_b, &claim_id, false).unwrap_err();
        assert_eq!(err.code, Some(Reason::ClaimReleased));

        // Re-adopt and finish captain_a -> auto-release reactor releases worker_b automatically.
        let claim_id2 = peers_a.claim(&summary.id, &worker_b, &captain_a, "Capitán local", true).expect("re-claim");
        assert!(desk_b.read(|s| s.chat(&worker_b).unwrap().claim.as_ref().is_some_and(|cl| cl.claim_id == claim_id2)));
        desk_a.stand(|s| { s.live.remove(&captain_a); });
        desk_a.edit(&captain_a, |c| c.news = false); // triggers desk.listen -> settle_remote_claims
        for _ in 0..40 {
            if desk_b.read(|s| s.chat(&worker_b).unwrap().claim.is_none()) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert!(desk_b.read(|s| s.chat(&worker_b).unwrap().claim.is_none()), "remote claim auto-released");
    }
}
