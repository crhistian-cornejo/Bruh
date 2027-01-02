//! In-place ownership ("adoption") of an existing conversation by an orchestrator ("captain"), local or on a linked peer.
//! Uses `claim_id` fencing: if the user detaches the conversation locally, subsequent captain operations carrying the old
//! `claim_id` fail with `claim_released` instead of interrupting the user's work. Single-attempt semantics: no hidden retries.
use super::*;
use crate::crew::ask::least;

/// Machine-readable error code returned when a captain acts with an outdated or released `claim_id`.
pub const CLAIM_RELEASED: &str = "claim_released";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClaimError {
    Missing(String),
    AlreadyClaimed { owner: String },
    Released(String),
    Cycle(String),
    Denied(String),
}

impl ClaimError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Missing(_) => "missing",
            Self::AlreadyClaimed { .. } => "already_claimed",
            Self::Released(_) => CLAIM_RELEASED,
            Self::Cycle(_) => "cycle",
            Self::Denied(_) => "denied",
        }
    }
}

impl std::fmt::Display for ClaimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(msg) | Self::Released(msg) | Self::Cycle(msg) | Self::Denied(msg) => f.write_str(msg),
            Self::AlreadyClaimed { owner } => write!(f, "{}", tf!("Esa conversación ya está adoptada por «{owner}».", owner = owner)),
        }
    }
}

impl From<ClaimError> for String {
    fn from(err: ClaimError) -> String {
        err.to_string()
    }
}

pub(super) fn adopt_offered() -> Value {
    json!({
        "name": "adopt_thread",
        "description": "Adopta en su sitio una conversación ya existente que el usuario enlazó en esta (o un hilo hijo) sin mover su carpeta ni su historial. Devuelve un claim_id para dirigirla con tell_thread. Se suelta sola al terminar tu tarea o con release_thread.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "thread": {"type": "string", "description": "Su nombre o su id"}
            },
            "required": ["thread"]
        }
    })
}

pub(super) fn release_offered() -> Value {
    json!({
        "name": "release_thread",
        "description": "Devuelve el control de una conversación que adoptaste antes con adopt_thread.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "thread": {"type": "string", "description": "Su nombre o su id"},
                "claim_id": {"type": "string", "description": "El claim_id recibido al adoptarla (opcional)"}
            },
            "required": ["thread"]
        }
    })
}

impl State {
    /// Local conversations currently claimed by `captain`.
    pub fn claims_of<'a>(&'a self, captain: &'a str) -> impl Iterator<Item = &'a Chat> {
        self.chats.iter().filter(move |c| c.claim.as_ref().is_some_and(|cl| cl.peer.is_none() && cl.captain == captain))
    }

    /// Whether `captain` is reachable by following claims upward from `target`, or `target` already waits for `captain`.
    pub(super) fn claim_cycle(&self, captain: &str, target: &str) -> bool {
        if captain == target {
            return true;
        }
        let mut cursor = Some(captain);
        let mut seen = HashSet::new();
        while let Some(cur) = cursor {
            if cur == target {
                return true;
            }
            if !seen.insert(cur) {
                break;
            }
            cursor = self.chat(cur).and_then(|c| c.claim.as_ref()).filter(|cl| cl.peer.is_none()).map(|cl| cl.captain.as_str());
        }
        self.waits_for(target, captain)
    }

    /// Checks that `target` is currently held under `claim_id`.
    pub fn validate_claim(&self, target: &str, claim_id: &str) -> Result<(), ClaimError> {
        let Some(c) = self.chat(target) else {
            return Err(ClaimError::Missing(t!("Esa conversación ya no está.").into()));
        };
        match &c.claim {
            Some(cl) if cl.claim_id == claim_id => Ok(()),
            _ => Err(ClaimError::Released(format!("{CLAIM_RELEASED}: {}", t!("El hilo ya fue soltado y no pertenece a este capitán.")))),
        }
    }
}

impl Desk {
    /// Adopts an existing local conversation in place under a fresh `claim_id`. Single-attempt, never steals from another owner.
    pub fn adopt_thread(&self, captain: &str, target: &str) -> Result<Claim, ClaimError> {
        if captain == target {
            return Err(ClaimError::Cycle(t!("Una conversación no puede adoptarse a sí misma.").into()));
        }
        let claim = self.read(|s| -> Result<Claim, ClaimError> {
            let me = s.chat(captain).ok_or_else(|| ClaimError::Missing(t!("La conversación principal ya no está.").into()))?;
            let to = s.chat(target).ok_or_else(|| ClaimError::Missing(t!("Esa conversación ya no está.").into()))?;
            if me.aside.is_some() || to.aside.is_some() {
                return Err(ClaimError::Denied(t!("No se puede adoptar una pregunta al margen.").into()));
            }
            if me.access.looks() || s.only_look.contains(captain) {
                return Err(ClaimError::Denied(t!("Este chat es de solo lectura: no puede adoptar otra conversación.").into()));
            }
            if least(me.access, to.access) != to.access {
                return Err(ClaimError::Denied(tf!("«{name}» puede hacer más que este chat sin preguntar, así que no puede adoptarlo.", name = to.title)));
            }
            if s.claim_cycle(captain, target) {
                return Err(ClaimError::Cycle(tf!("«{name}» ya depende de esta conversación: adoptarla crearía un ciclo.", name = to.title)));
            }
            if let Some(existing) = &to.claim {
                if existing.peer.is_none() && existing.captain == captain {
                    return Ok(existing.clone());
                }
                let owner = if !existing.captain_title.is_empty() {
                    existing.captain_title.clone()
                } else {
                    s.chat(&existing.captain).map(|c| c.title.clone()).unwrap_or_else(|| existing.captain.clone())
                };
                return Err(ClaimError::AlreadyClaimed { owner });
            }
            Ok(Claim {
                captain: captain.to_owned(),
                claim_id: id(),
                captain_title: me.title.clone(),
                peer: None,
                peer_name: String::new(),
                since: now(),
            })
        })?;
        self.edit(target, |c| {
            if c.claim.is_none() {
                c.claim = Some(claim.clone());
            }
        });
        // Re-read to ensure no race stole ownership while we were not holding the write lock.
        self.read(|s| match s.chat(target).and_then(|c| c.claim.as_ref()) {
            Some(cl) if cl.claim_id == claim.claim_id => Ok(cl.clone()),
            Some(cl) => Err(ClaimError::AlreadyClaimed { owner: cl.captain_title.clone() }),
            None => Err(ClaimError::Missing(t!("Esa conversación ya no está.").into())),
        })
    }

    /// Adopts an existing conversation on behalf of a captain running on a linked peer machine.
    pub fn adopt_thread_remote(
        &self,
        target: &str,
        captain: &str,
        captain_title: &str,
        peer: &str,
        peer_name: &str,
        claim_id: &str,
        ceiling: Access,
    ) -> Result<Claim, ClaimError> {
        if captain.trim().is_empty() || claim_id.trim().is_empty() {
            return Err(ClaimError::Denied(t!("Faltan el capitán o el claim_id para adoptar el hilo.").into()));
        }
        let claim = self.read(|s| -> Result<Claim, ClaimError> {
            let to = s.chat(target).ok_or_else(|| ClaimError::Missing(t!("Esa conversación ya no está.").into()))?;
            if to.aside.is_some() {
                return Err(ClaimError::Denied(t!("No se puede adoptar una pregunta al margen.").into()));
            }
            if ceiling.looks() {
                return Err(ClaimError::Denied(t!("El enlace remoto es de solo lectura.").into()));
            }
            if least(ceiling, to.access) != to.access {
                return Err(ClaimError::Denied(tf!("«{name}» tiene más permiso del que permite el enlace remoto.", name = to.title)));
            }
            if let Some(existing) = &to.claim {
                if existing.peer.as_deref() == Some(peer) && existing.captain == captain && existing.claim_id == claim_id {
                    return Ok(existing.clone());
                }
                let owner = if !existing.captain_title.is_empty() {
                    existing.captain_title.clone()
                } else {
                    existing.captain.clone()
                };
                return Err(ClaimError::AlreadyClaimed { owner });
            }
            Ok(Claim {
                captain: captain.to_owned(),
                claim_id: claim_id.to_owned(),
                captain_title: captain_title.to_owned(),
                peer: Some(peer.to_owned()),
                peer_name: peer_name.to_owned(),
                since: now(),
            })
        })?;
        self.edit(target, |c| {
            if c.claim.is_none() {
                c.claim = Some(claim.clone());
            }
        });
        self.read(|s| match s.chat(target).and_then(|c| c.claim.as_ref()) {
            Some(cl) if cl.claim_id == claim.claim_id => Ok(cl.clone()),
            Some(cl) => Err(ClaimError::AlreadyClaimed { owner: cl.captain_title.clone() }),
            None => Err(ClaimError::Missing(t!("Esa conversación ya no está.").into())),
        })
    }

    /// Releases a claimed conversation. When `claim_id` is `Some`, enforces exact fencing (`claim_released` on mismatch).
    /// When `claim_id` is `None`, performs an unconditional local detach so the user never depends on the captain.
    pub fn release_thread(&self, target: &str, claim_id: Option<&str>) -> Result<Option<Claim>, ClaimError> {
        let current = self.read(|s| -> Result<Option<Claim>, ClaimError> {
            let Some(c) = s.chat(target) else {
                return Err(ClaimError::Missing(t!("Esa conversación ya no está.").into()));
            };
            if let Some(expected) = claim_id {
                match &c.claim {
                    Some(cl) if cl.claim_id == expected => Ok(Some(cl.clone())),
                    _ => Err(ClaimError::Released(format!("{CLAIM_RELEASED}: {}", t!("El hilo ya fue soltado y no pertenece a este capitán.")))),
                }
            } else {
                Ok(c.claim.clone())
            }
        })?;
        if current.is_some() {
            self.edit(target, |c| {
                if claim_id.is_none() || c.claim.as_ref().is_some_and(|cl| Some(cl.claim_id.as_str()) == claim_id) {
                    c.claim = None;
                }
            });
        }
        Ok(current)
    }

    /// Releases all local conversations currently claimed by `captain`. Called when `captain` finishes, is archived, or deleted.
    pub fn release_claims_of(&self, captain: &str) -> Vec<String> {
        let ids: Vec<String> = self.read(|s| s.claims_of(captain).map(|c| c.id.clone()).collect());
        for id in &ids {
            self.edit(id, |c| {
                if c.claim.as_ref().is_some_and(|cl| cl.peer.is_none() && cl.captain == captain) {
                    c.claim = None;
                }
            });
        }
        ids
    }

    /// Auto-release reactor: releases local claims whose local captain is no longer active (`over().is_some()`).
    pub(super) fn settle_claims(&self) {
        let stale: Vec<String> = self.read(|s| {
            s.chats
                .iter()
                .filter_map(|c| {
                    let cl = c.claim.as_ref()?;
                    if cl.peer.is_some() {
                        return None;
                    }
                    s.over(&cl.captain).is_some().then(|| c.id.clone())
                })
                .collect()
        });
        for id in stale {
            self.edit(&id, |c| {
                if c.claim.as_ref().is_some_and(|cl| cl.peer.is_none()) {
                    c.claim = None;
                }
            });
        }
    }

    /// Fenced stop: only stops `target` if it still holds `claim_id`, so a captain cannot interrupt a thread the user released.
    pub fn stop_claimed(self: &Arc<Self>, target: &str, claim_id: &str) -> Result<(), ClaimError> {
        self.read(|s| s.validate_claim(target, claim_id))?;
        self.stop(target);
        Ok(())
    }

    /// Fenced send: only sends to `target` if it still holds `claim_id`.
    pub fn send_claimed(self: &Arc<Self>, target: &str, claim_id: &str, words: &str) -> Result<(), ClaimError> {
        let title = self.read(|s| {
            s.validate_claim(target, claim_id)?;
            let cl = s.chat(target).and_then(|c| c.claim.as_ref()).unwrap();
            Ok::<_, ClaimError>((cl.captain.clone(), cl.captain_title.clone()))
        })?;
        let one = Extra { threads: vec![Linked::new(&title.0, &title.1, Role::From)], ..Extra::new(words, vec![]) };
        if let Some(one) = self.add(target, one, false) {
            self.start_turn(target, one, true, false);
        }
        Ok(())
    }

    /// Agent tool `adopt_thread`.
    pub fn adopt_thread_tool(&self, who: &str, input: &Value) -> Done<String> {
        super::wait::mine(who)?;
        let wanted = text(input, "thread").trim();
        if wanted.is_empty() {
            return Err("Falta qué conversación adoptar, en thread.".into());
        }
        let target = self.found(who, wanted)?;
        let claim = self.adopt_thread(who, &target).map_err(|e| format!("{}: {e}", e.code()))?;
        let title = self.read(|s| s.chat(&target).map(|c| c.title.clone()).unwrap_or_else(|| target.clone()));
        Ok(json!({
            "status": "claimed",
            "thread": target,
            "title": title,
            "claim_id": claim.claim_id,
            "message": format!("Adoptaste «{title}» en su sitio (claim_id: {}). Puedes dirigirla con tell_thread pasando ese claim_id y soltarla con release_thread.", claim.claim_id)
        })
        .to_string())
    }

    /// Agent tool `release_thread`.
    pub fn release_thread_tool(&self, who: &str, input: &Value) -> Done<String> {
        super::wait::mine(who)?;
        let wanted = text(input, "thread").trim();
        if wanted.is_empty() {
            return Err("Falta qué conversación soltar, en thread.".into());
        }
        let target = self.found(who, wanted)?;
        let given_id = text(input, "claim_id").trim().to_owned();
        let expected = if given_id.is_empty() {
            self.read(|s| {
                s.chat(&target)
                    .and_then(|c| c.claim.as_ref())
                    .filter(|cl| cl.peer.is_none() && cl.captain == who)
                    .map(|cl| cl.claim_id.clone())
            })
            .ok_or_else(|| format!("{CLAIM_RELEASED}: {}", t!("Este hilo no está adoptado por esta conversación.")))?
        } else {
            given_id
        };
        let released = self.release_thread(&target, Some(&expected)).map_err(|e| e.to_string())?;
        let title = self.read(|s| s.chat(&target).map(|c| c.title.clone()).unwrap_or_else(|| target.clone()));
        Ok(json!({
            "status": "released",
            "thread": target,
            "title": title,
            "claim_id": released.map(|c| c.claim_id),
            "message": format!("Soltaste «{title}».")
        })
        .to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::Live;

    fn test_desk() -> Arc<Desk> {
        let dir = std::env::temp_dir().join(format!("bruh-claims-{}", id()));
        std::fs::create_dir_all(&dir).unwrap();
        Desk::open(dir, HashMap::new())
    }

    #[test]
    fn adopt_fence_and_local_detach() {
        let desk = test_desk();
        let captain = desk.start(New { access: Access::Full, ..New::default() });
        let worker = desk.start(New { access: Access::Ask, ..New::default() });
        desk.edit(&captain, |c| { c.title = "Capitán".into(); c.items.push(Item { threads: vec![Linked::new(&worker, "Trabajador", Role::Read)], ..Item::mine("coordina") }); });
        desk.edit(&worker, |c| c.title = "Trabajador".into());

        // Adopt locally
        let claim = desk.adopt_thread(&captain, &worker).expect("adopt succeeds");
        assert_eq!(claim.captain, captain);
        assert!(!claim.claim_id.is_empty());

        // Another captain cannot steal an already-claimed thread
        let intruder = desk.start(New { access: Access::Full, ..New::default() });
        let err = desk.adopt_thread(&intruder, &worker).unwrap_err();
        assert_eq!(err.code(), "already_claimed");

        // User detaches locally without needing the captain
        let detached = desk.release_thread(&worker, None).expect("local detach succeeds");
        assert!(detached.is_some());
        assert!(desk.read(|s| s.chat(&worker).unwrap().claim.is_none()));

        // Subsequent captain operations with the stale claim_id fail with claim_released
        let stop_err = desk.stop_claimed(&worker, &claim.claim_id).unwrap_err();
        assert_eq!(stop_err.code(), CLAIM_RELEASED);
        let send_err = desk.send_claimed(&worker, &claim.claim_id, "sigue").unwrap_err();
        assert_eq!(send_err.code(), CLAIM_RELEASED);
        let release_err = desk.release_thread(&worker, Some(&claim.claim_id)).unwrap_err();
        assert_eq!(release_err.code(), CLAIM_RELEASED);
    }

    #[test]
    fn cycle_and_privilege_guards_hold() {
        let desk = test_desk();
        let readonly = desk.start(New { access: Access::Read, ..New::default() });
        let full = desk.start(New { access: Access::Full, ..New::default() });
        let ask = desk.start(New { access: Access::Ask, ..New::default() });

        // Read-only captain cannot adopt
        assert_eq!(desk.adopt_thread(&readonly, &ask).unwrap_err().code(), "denied");
        // Lower-privilege captain cannot adopt higher-privilege worker
        assert_eq!(desk.adopt_thread(&ask, &full).unwrap_err().code(), "denied");

        // A adopts B -> B cannot adopt A (cycle)
        let _ = desk.adopt_thread(&full, &ask).unwrap();
        assert_eq!(desk.adopt_thread(&ask, &full).unwrap_err().code(), "denied");
        let full2 = desk.start(New { access: Access::Full, ..New::default() });
        let _ = desk.adopt_thread(&full, &full2).unwrap();
        assert_eq!(desk.adopt_thread(&full2, &full).unwrap_err().code(), "cycle");
    }

    #[test]
    fn auto_releases_when_captain_ends_or_is_deleted() {
        let desk = test_desk();
        let captain = desk.start(New { access: Access::Full, ..New::default() });
        let worker = desk.start(New { access: Access::Ask, ..New::default() });
        desk.edit(&captain, |c| c.items.push(Item::mine("go")));
        // While captain is live, settle_claims keeps the claim.
        desk.stand(|s| { s.live.insert(captain.clone(), Live::pretend("", vec![])); });
        let _ = desk.adopt_thread(&captain, &worker).unwrap();
        desk.settle_claims();
        assert!(desk.read(|s| s.chat(&worker).unwrap().claim.is_some()));

        // Once captain is idle (`over().is_some()`), settle_claims releases it automatically.
        desk.stand(|s| { s.live.remove(&captain); });
        desk.settle_claims();
        assert!(desk.read(|s| s.chat(&worker).unwrap().claim.is_none()));

        // Deleting captain also releases claims immediately.
        let _ = desk.adopt_thread(&captain, &worker).unwrap();
        desk.delete(&captain, true).unwrap();
        assert!(desk.read(|s| s.chat(&worker).unwrap().claim.is_none()));
    }

    #[test]
    fn remote_adopt_and_legacy_chat_deserialization() {
        // Old chats without `claim` deserialize cleanly.
        let old: Chat = serde_json::from_str(r#"{"id":"x","title":"Viejo"}"#).unwrap();
        assert!(old.claim.is_none());

        let desk = test_desk();
        let worker = desk.start(New { access: Access::Ask, ..New::default() });
        let claim = desk
            .adopt_thread_remote(&worker, "cap-1", "Mac Studio", "peer-fp-1", "Studio", "clm-42", Access::Full)
            .expect("remote adopt succeeds");
        assert_eq!(claim.peer.as_deref(), Some("peer-fp-1"));
        assert_eq!(claim.claim_id, "clm-42");

        // Remote claims are NOT cleared by local settle_claims.
        desk.settle_claims();
        assert!(desk.read(|s| s.chat(&worker).unwrap().claim.is_some()));

        // Local user can still detach immediately without the peer.
        desk.release_thread(&worker, None).unwrap();
        assert!(desk.read(|s| s.chat(&worker).unwrap().claim.is_none()));
    }
}

