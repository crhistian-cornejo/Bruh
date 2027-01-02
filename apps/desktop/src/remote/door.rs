//! What a phone asks, answered.
use super::*;

/// The host only holds a thread of it, so that both can go away.
pub(super) struct Behind {
    pub(super) remote: Weak<Remote>,
    pub(super) generation: u64,
}
impl Door for Behind {
    fn answer(&self, ask: Value) -> Result<Value, String> {
        self.handle(None, ask)
    }
    fn answer_from(&self, origin: &bruh_link::Origin, ask: Value) -> Result<Value, String> {
        self.handle(Some(origin), ask)
    }
    fn devices_at(&self, revision: u64, devices: &[Device]) -> Result<(), String> {
        let Some(me) = self.remote.upgrade() else { return Ok(()) };
        me.apply_devices(self.generation, revision, devices)
    }
    fn access_requested(&self, device: &Device, access: words::Access, reason: &str) {
        let Some(me) = self.remote.upgrade() else { return };
        me.request_from_phone(device, access, reason);
    }
}

fn access_ceiling(link: words::Access) -> bruh_core::model::Access {
    match link {
        words::Access::View => bruh_core::model::Access::Read,
        words::Access::Write => bruh_core::model::Access::Ask,
        words::Access::All => bruh_core::model::Access::Full,
    }
}

fn cap_access(a: bruh_core::model::Access, b: bruh_core::model::Access) -> bruh_core::model::Access {
    use bruh_core::model::Access as CoreAccess;
    match (a, b) {
        (CoreAccess::Read, _) | (_, CoreAccess::Read) => CoreAccess::Read,
        (CoreAccess::Ask, _) | (_, CoreAccess::Ask) => CoreAccess::Ask,
        _ => CoreAccess::Full,
    }
}

impl Behind {
    fn handle(&self, origin: Option<&bruh_link::Origin>, ask: Value) -> Result<Value, String> {
        let me = self.remote.upgrade().ok_or(t!("Bruh se está cerrando."))?;
        let of = |k: &str| ask[k].as_str().unwrap_or("").to_owned();
        let peer_origin = origin.filter(|o| o.kind == words::DeviceKind::Computer);
        match ask["op"].as_str().unwrap_or("") {
            "state" => serde_json::to_value(me.state()).map_err(|e| e.to_string()),
            "page" => serde_json::to_value(me.page(&of("talk")).ok_or(t!("Esa conversación ya no está."))?).map_err(|e| e.to_string()),
            "seen" => {
                me.desk.seen(&of("talk"));
                me.did(Deed::Used(of("talk")));
                Ok(Value::Null)
            }
            "send" => {
                let talk = of("talk");
                me.items(&talk).ok_or(t!("Esa conversación ya no está."))?;
                let claim_id = of("claim_id");
                if !claim_id.is_empty() {
                    me.desk.read(|s| s.validate_claim(&talk, &claim_id)).map_err(|e| e.to_string())?;
                }
                if peer_origin.is_some() {
                    me.desk.fence(&talk);
                }
                let (text, reply) = (of("text"), of("reply"));
                let words = if reply.is_empty() { text.clone() } else { me.answering(&talk, &reply, &text)? };
                // Found once, so that who gets it and who is known to be written to from a phone are the same. The chat of an agent is
                // its own: whom a quote there names is not written to.
                let team = me.desk.read(|s| s.addressed_afar(&talk, &text, &reply, if talk.starts_with(ASKS) { &text } else { &words }));
                me.heard(&talk, &text, &team);
                // An agent goes on in its own folder: the phone does not lend it the one that is open here.
                match talk.strip_prefix(ASKS) { Some(agent) => me.desk.agent_say(agent, &words, vec![], None), None => me.say(&talk, &words, &team) }
                Ok(Value::Null)
            }
            "stop" => {
                let talk = of("talk");
                me.items(&talk).ok_or(t!("Esa conversación ya no está."))?;
                let claim_id = of("claim_id");
                if !claim_id.is_empty() {
                    me.desk.stop_claimed(&talk, &claim_id).map_err(|e| e.to_string())?;
                    return Ok(Value::Null);
                }
                match talk.strip_prefix(ASKS) { // With nothing in its chat, what it is seen doing is one of its automations.
                    Some(agent) => {
                        let all: Vec<String> = me.desk.read(|s| if s.crew.live.contains_key(agent) { vec![agent.to_owned()] } else { s.crew.runs(agent).map(|r| r.0).filter(|w| crew::routine_of(w).is_some()).cloned().collect() });
                        for who in all { me.desk.cancel_agent(&who); }
                    }
                    None => me.desk.stop(&talk),
                }
                Ok(Value::Null)
            }
            "claim" => {
                let talk = of("talk");
                let captain = of("captain");
                let captain_title = of("captain_title");
                let claim_id = of("claim_id");
                let (peer_id, peer_name, ceiling) = match origin {
                    Some(o) => (o.device_id.as_str(), o.device_name.as_str(), access_ceiling(o.access)),
                    None => ("remote", "Equipo remoto", bruh_core::model::Access::Ask),
                };
                let claim = me.desk.adopt_thread_remote(&talk, &captain, &captain_title, peer_id, peer_name, &claim_id, ceiling).map_err(|e| e.to_string())?;
                me.desk.fence(&talk);
                Ok(json!({"claim_id": claim.claim_id}))
            }
            "release" => {
                let talk = of("talk");
                let claim_id = of("claim_id");
                me.desk.release_thread(&talk, Some(&claim_id)).map_err(|e| e.to_string())?;
                Ok(Value::Null)
            }
            "engine" => {
                let talk = of("talk");
                let engine = match of("client").as_str() { "" | "auto" => Engine::default(), client => me.engine(client, &of("model"), &of("effort"))? };
                match talk.strip_prefix(ASKS) {
                    // An agent always answers with something: there is no choosing none.
                    Some(agent) => {
                        let mut profile = me.desk.read(|s| s.crew.member(agent).map(|m| m.profile.clone())).ok_or(t!("Ese agente ya no está."))?;
                        if matches!(of("client").as_str(), "" | "auto") { return Err(t!("Un agente siempre tiene un cliente.").into()); }
                        (profile.client, profile.model, profile.effort) = (engine.client, engine.model, engine.effort);
                        me.desk.put_agent(profile)?;
                    }
                    None => {
                        me.desk.read(|s| s.chat(&talk).map(|_| ())).ok_or(t!("Esa conversación ya no está."))?;
                        me.desk.edit(&talk, |c| c.engine = engine);
                        me.desk.carry_on(&talk);
                    }
                }
                Ok(Value::Null)
            }
            "react" => { me.feel(&of("talk"), &of("item"), &of("emoji"))?; Ok(Value::Null) }
            "new" => {
                let prefs = me.desk.read(|s| s.prefs.clone());
                let project = if of("project").is_empty() { None } else { Some(of("project").parse::<usize>().ok().and_then(|i| prefs.projects.get(i).cloned()).ok_or(t!("Ese proyecto ya no está en Bruh."))?) };
                // A model chosen on the phone, or the one chosen here; «auto» is choosing none.
                let engine = match of("client").as_str() {
                    "" => prefs.engine,
                    "auto" => Engine::default(),
                    client => me.engine(client, &of("model"), &of("effort"))?,
                };
                // Enforce the remote link's access ceiling (`T3-Mode-Limit` equivalent) so a Write link never creates a Full chat.
                let access = match origin {
                    Some(o) => cap_access(access_ceiling(o.access), prefs.access),
                    None => prefs.access,
                };
                // From afar it always works in a copy, so what the user has open here is not touched.
                let chat = me.desk.start(New { project, engine, access, apart: true, ..New::default() });
                if peer_origin.is_some() {
                    me.desk.fence(&chat);
                }
                let team = me.desk.read(|s| s.addressed(Some(&chat), &of("text")));
                me.heard(&chat, &of("text"), &team);
                me.say(&chat, &of("text"), &team);
                Ok(json!({"talk": chat}))
            }
            "answer" => {
                let id = of("approval");
                let item = me.desk.read(|s| s.approvals.iter().find(|a| a.id == id).cloned()).ok_or(t!("Eso ya no espera respuesta."))?;
                let answer = if ask["yes"] != true { Answer::Deny } else if item.questions.is_empty() { Answer::Allow } else {
                    let all: Vec<Vec<String>> = serde_json::from_value(ask["choices"].clone()).unwrap_or_default();
                    Answer::Chosen(item.questions.iter().zip(all).map(|(q, a)| (q.id.clone(), a)).collect())
                };
                me.desk.decide(&id, answer, true)?;
                Ok(Value::Null)
            }
            "changes" => {
                let changes = me.changes(&of("talk"), &of("item"))?;
                let files = changes.files.iter().take(FILES_CHANGED).map(|f| words::Changed { path: f.path.clone(), added: f.added as u32, removed: f.removed as u32, kind: f.kind.clone() }).collect();
                serde_json::to_value(words::Files { files, more: changes.files.len().saturating_sub(FILES_CHANGED) as u32, undone: changes.undone }).map_err(|e| e.to_string())
            }
            "diff" => serde_json::to_value(me.diff(&of("talk"), &of("item"), &of("path"), ask["whole"] == true)?).map_err(|e| e.to_string()),
            "picture" => Ok(json!({"data": me.picture(&of("talk"), &of("item"), ask["index"].as_u64().unwrap_or(0) as usize)?})),
            "sight" => Ok(json!({"data": me.sight(&of("talk"), &of("item"), &of("id"), ask["side"].as_u64().unwrap_or(0) as u32)?})),
            "site" => Ok(json!({"data": me.site(&of("talk"), &of("site"))?})),
            "work" => serde_json::to_value(me.work(&of("talk"), &of("item"))?).map_err(|e| e.to_string()),
            "file" => Ok(json!({"data": me.file(&of("talk"), &of("item"), ask["index"].as_u64().unwrap_or(0) as usize)?})),
            "here" => {
                let point = (ask["lat"].as_f64().unwrap_or(f64::NAN), ask["lon"].as_f64().unwrap_or(f64::NAN), ask["accuracy"].as_f64().unwrap_or(0.0));
                let good = ask["refused"] != true && point.0.abs() <= 90.0 && point.1.abs() <= 180.0;
                // Only what was asked for, and once.
                if let Some((_, tell)) = me.place.asked.lock().unwrap().take_if(|a| a.0.id == of("id")) { let _ = tell.send(good.then_some(point)); }
                Ok(Value::Null)
            }
            "setup" => serde_json::to_value(me.setup()).map_err(|e| e.to_string()),
            "skills" => Ok(json!({"skills": me.skills()})),
            "files" => Ok(json!({"files": me.files(&of("talk"), &of("project"), &of("query"))})),
            "sheet" => serde_json::to_value(me.sheet(&of("id")).ok_or(t!("Ese agente ya no está."))?).map_err(|e| e.to_string()),
            "save" => {
                let sheet = serde_json::from_value(ask["agent"].clone()).map_err(|_| t!("No se entiende el agente."))?;
                let id = me.save(sheet)?;
                Ok(json!({"agent": id}))
            }
            "remove" => { me.remove_agent(&of("id"))?; Ok(Value::Null) }
            "erase" => Ok(json!({"kept": me.erase(&[of("talk")], ask["force"] == true)?})),
            "rename" => {
                let (talk, title) = (of("talk"), of("title").trim().chars().take(80).collect::<String>());
                me.desk.read(|s| s.chat(&talk).map(|_| ())).ok_or(t!("Esa conversación ya no está."))?;
                me.desk.edit(&talk, |c| (c.title, c.named) = (title, true));
                Ok(Value::Null)
            }
            "close" => { me.close(&of("talk"), ask["done"] == true)?; Ok(Value::Null) }
            "unlink" => Ok(json!({"kept": me.unlink(&of("project"), &of("name"), ask["erase"] == true, ask["force"] == true)?})),
            "archived" => serde_json::to_value(me.archived()).map_err(|e| e.to_string()),
            "archive" => Ok(json!({"kept": me.archive(&of("talk"), ask["force"] == true)?})),
            "restore" => Ok(json!({"talk": me.restore(&of("id"))?})),
            "promote" => {
                let (talk, id) = (of("talk"), of("id"));
                me.desk.read(|s| s.quick.get(&talk).is_some_and(|all| all.iter().any(|q| q.id == id))).then_some(()).ok_or(t!("Esa tarea ya terminó."))?;
                me.desk.promote_quick(&talk, &id);
                Ok(Value::Null)
            }
            _ => Err(t!("El teléfono pidió algo que no conozco.").into()),
        }
    }
}
