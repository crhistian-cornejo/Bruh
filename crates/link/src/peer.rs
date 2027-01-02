//! Computer-to-computer peer client over the same QUIC + mTLS 1.3 + relay transport as `phone`.
//! Lets one Bruh desktop (or headless `dock`) inspect another Bruh machine, start threads, adopt existing threads in place
//! with `claim_id` fencing, request access elevation, and mint 1-click pairing invites when trusted (`Access::All`).
use crate::{
    identity::Identity,
    phone::{self, Computer, Fault, Line},
    words::{Access, Ask, DeviceKind, Page, State, Update},
};
use serde_json::Value;
use std::sync::{Arc, atomic::{AtomicU64, Ordering}};

/// Synchronous handle over a dedicated single-thread Tokio runtime for calling `Peer` from non-async hosts (like `apps/desktop`).
pub struct PeerPool {
    runtime: tokio::runtime::Runtime,
}

impl PeerPool {
    pub fn new() -> Result<Self, String> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("bruh-peers")
            .enable_all()
            .build()
            .map_err(|_| t!("No se pudo abrir el enlace de pares.").to_owned())?;
        Ok(Self { runtime })
    }

    pub fn pair(&self, code: &str, my_name: &str) -> Result<(Identity, Computer), Fault> {
        self.runtime.block_on(Peer::pair(code, my_name))
    }

    pub fn state_and_rtt(&self, peer: &Peer) -> Result<(State, Option<u32>), Fault> {
        self.runtime.block_on(async {
            let state = peer.state().await?;
            let rtt = peer.health().await.map(|(_, ms)| ms);
            Ok((state, rtt))
        })
    }

    pub fn page(&self, peer: &Peer, talk: &str) -> Result<Page, Fault> {
        self.runtime.block_on(peer.page(talk))
    }

    pub fn new_talk(&self, peer: &Peer, project: &str, text: &str, client: &str, model: &str, effort: &str) -> Result<String, Fault> {
        self.runtime.block_on(peer.new_talk(project, text, client, model, effort))
    }

    pub fn claim(&self, peer: &Peer, talk: &str, captain: &str, captain_title: &str, claim_id: &str) -> Result<Value, Fault> {
        self.runtime.block_on(peer.claim(talk, captain, captain_title, claim_id))
    }

    pub fn send(&self, peer: &Peer, talk: &str, text: &str, claim_id: &str) -> Result<(), Fault> {
        self.runtime.block_on(peer.send(talk, text, claim_id))
    }

    pub fn stop(&self, peer: &Peer, talk: &str, claim_id: &str) -> Result<(), Fault> {
        self.runtime.block_on(peer.stop(talk, claim_id))
    }

    pub fn release(&self, peer: &Peer, talk: &str, claim_id: &str) -> Result<(), Fault> {
        self.runtime.block_on(peer.release(talk, claim_id))
    }

    pub fn release_detached(&self, peer: Arc<Peer>, talk: String, claim_id: String) {
        self.runtime.spawn(async move {
            let _ = peer.release(&talk, &claim_id).await;
        });
    }

    pub fn hang_up_detached(&self, peer: Arc<Peer>) {
        self.runtime.spawn(async move {
            peer.hang_up().await;
        });
    }

    pub fn request_access(&self, peer: &Peer, access: Access, reason: &str) -> Result<(), Fault> {
        self.runtime.block_on(peer.request_access(access, reason))
    }

    pub fn mint_invite(&self, peer: &Peer, kind: DeviceKind, from_agent: bool) -> Result<(String, u64), Fault> {
        self.runtime.block_on(peer.mint_invite(kind, from_agent))
    }
}

pub struct Peer {
    line: Line,
    seq: AtomicU64,
}

impl Peer {
    /// Pairs with another Bruh computer/server using a single-use `bruh:...` invite code.
    pub async fn pair(code: &str, my_name: &str) -> Result<(Identity, Computer), Fault> {
        phone::pair_as(code, my_name, DeviceKind::Computer).await
    }

    pub fn new(identity: Identity, computer: Computer) -> Self {
        Self { line: Line::new(identity, computer), seq: AtomicU64::new(1) }
    }

    pub fn computer(&self) -> &Computer {
        &self.line.computer
    }

    fn next_id(&self, tag: &str) -> String {
        let n = self.seq.fetch_add(1, Ordering::Relaxed);
        format!("peer-{tag}-{n}")
    }

    pub async fn health(&self) -> Option<(String, u32)> {
        self.line.health().await
    }

    pub async fn hang_up(&self) {
        self.line.hang_up().await;
    }

    pub async fn ask(&self, id: &str, ask: Ask) -> Result<Value, Fault> {
        self.line.ask(id, ask).await
    }

    pub async fn state(&self) -> Result<State, Fault> {
        let value = self.line.ask(&self.next_id("state"), Ask::State).await?;
        serde_json::from_value(value).map_err(|e| Fault::from(e.to_string()))
    }

    pub async fn page(&self, talk: &str) -> Result<Page, Fault> {
        let value = self.line.ask(&self.next_id("page"), Ask::Page { talk: talk.into() }).await?;
        serde_json::from_value(value).map_err(|e| Fault::from(e.to_string()))
    }

    pub async fn new_talk(&self, project: &str, text: &str, client: &str, model: &str, effort: &str) -> Result<String, Fault> {
        let value = self
            .line
            .ask(
                &self.next_id("new"),
                Ask::New {
                    project: project.into(),
                    text: text.into(),
                    client: client.into(),
                    model: model.into(),
                    effort: effort.into(),
                },
            )
            .await?;
        value["talk"].as_str().map(str::to_owned).ok_or_else(|| Fault::from(String::from(t!("El otro equipo no devolvió la conversación."))))
    }

    /// Sends a message to a remote conversation, optionally fenced by `claim_id`.
    pub async fn send(&self, talk: &str, text: &str, claim_id: &str) -> Result<(), Fault> {
        self.line
            .ask(
                &self.next_id("send"),
                Ask::Send {
                    talk: talk.into(),
                    text: text.into(),
                    reply: String::new(),
                    claim_id: claim_id.into(),
                },
            )
            .await?;
        Ok(())
    }

    /// Stops a remote conversation, optionally fenced by `claim_id` so a locally detached thread is never interrupted.
    pub async fn stop(&self, talk: &str, claim_id: &str) -> Result<(), Fault> {
        self.line
            .ask(
                &self.next_id("stop"),
                Ask::Stop { talk: talk.into(), claim_id: claim_id.into() },
            )
            .await?;
        Ok(())
    }

    /// Adopts an existing remote conversation in place under `claim_id`. Single-attempt, never queued.
    pub async fn claim(&self, talk: &str, captain: &str, captain_title: &str, claim_id: &str) -> Result<Value, Fault> {
        self.line
            .ask(
                &self.next_id("claim"),
                Ask::Claim {
                    talk: talk.into(),
                    captain: captain.into(),
                    captain_title: captain_title.into(),
                    claim_id: claim_id.into(),
                },
            )
            .await
    }

    /// Releases a claimed remote conversation, fenced by `claim_id`.
    pub async fn release(&self, talk: &str, claim_id: &str) -> Result<(), Fault> {
        self.line
            .ask(
                &self.next_id("release"),
                Ask::Release { talk: talk.into(), claim_id: claim_id.into() },
            )
            .await?;
        Ok(())
    }

    /// Asks the remote host to surface a one-click renewal or access-elevation prompt to its user.
    pub async fn request_access(&self, access: Access, reason: &str) -> Result<(), Fault> {
        self.line
            .ask(
                &self.next_id("req"),
                Ask::RequestAccess { access, reason: reason.into() },
            )
            .await?;
        Ok(())
    }

    /// Mints a single-use pairing code on the remote host (requires `Access::All` computer link and user initiation).
    pub async fn mint_invite(&self, kind: DeviceKind, from_agent: bool) -> Result<(String, u64), Fault> {
        let value = self
            .line
            .ask(&self.next_id("mint"), Ask::MintInvite { kind, from_agent })
            .await?;
        let code = value["code"].as_str().map(str::to_owned).ok_or_else(|| Fault::from(String::from(t!("El otro equipo no devolvió ningún código."))))?;
        let until = value["until"].as_u64().unwrap_or(0);
        Ok((code, until))
    }

    pub async fn watch(&self, talk: Option<String>, tell: impl FnMut(Update)) -> Fault {
        self.line.watch(talk, tell).await
    }
}
