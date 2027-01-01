//! Starts what wakes by itself: the alarms one sets, and the rounds of what an agent or a group has pending. And the tools with which
//! a model keeps both, and the one of a group for who leads it. What is kept and when its time comes is decided in `crate::pace`.
use super::*;
use crate::{crew::{Task, bands::LEAST, owner, seat, talk_of}, pace::{ALONE, BEATS, Duty, On, Pace, Stage, length, list_of, moment}, routine::NOTHING};

pub(super) const TOOLS: [&str; 3] = ["wake_me", "pending", "group"];
/// The most agents there may be in a group that grows by itself.
const CROWD: usize = 8;

/// Told once in each session.
pub(crate) const HINT: &str = "Si algo tiene que seguir más tarde (esperas una revisión, una respuesta, que acabe algo de fuera), ponte una alarma con wake_me y cierra tu turno: no esperes con sleep ni dejes la tarea a medias. Lo que quede pendiente más allá de este turno apúntalo con pending, también lo que necesites del usuario, y ciérralo cuando esté. No apuntes lo que vas a hacer ahora: para eso está tasks.";

const ALARM: &str = "Es la alarma que te pusiste con wake_me. Comprueba cómo está lo que esperabas y sigue. Si aún no está, puedes ponerte otra. No empieces nada que no te hayan pedido.";

pub(super) fn offered() -> Vec<Value> {
    vec![
        json!({"name": "wake_me", "description": "Te despierta más tarde en esta misma conversación, con la nota que te dejes. Úsala cuando esperas algo que Bruh no vigila ya (una revisión, un despliegue, una respuesta) y cierra tu turno. Para un comando en marcha usa background con wake, y para algo que el usuario quiere cada día, automations. Sin argumentos, enumera tus alarmas. Despertar no te da permisos nuevos.",
            "inputSchema": {"type": "object", "properties": {
                "in": {"type": "string", "description": "Dentro de cuánto: 20m, 2h, 1d. Mínimo 5 minutos"},
                "at": {"type": "string", "description": "O a qué hora local: 18:30, o 2027-01-05 09:00"},
                "note": {"type": "string", "description": "Qué tienes que hacer al despertar, en una o dos frases. El usuario la ve"},
                "cancel": {"type": "string", "description": "El id de la alarma que quitas"}}, "required": []}}),
        json!({"name": "pending", "description": "Lo que queda pendiente de un turno a otro, a la vista del usuario. En un grupo la lista es de todos. add apunta algo; update cambia su estado: open si se puede avanzar, waiting si espera a alguien, done si está hecho, dropped si ya no vale. Lo que necesita del usuario va en waiting con on «usuario», y su título dice qué tiene que hacer él. Con every_minutes es un encargo que se repite hasta que el usuario diga otra cosa: solo si él lo pidió. Sin action, enumera la lista.",
            "inputSchema": {"type": "object", "properties": {
                "action": {"type": "string", "enum": ["list", "add", "update"]},
                "id": {"type": "string", "description": "Cuál, en update"},
                "title": {"type": "string", "description": "Qué es, en una línea"},
                "note": {"type": "string", "description": "Lo que hace falta para seguir: rutas, decisiones, qué es una vuelta entera"},
                "state": {"type": "string", "enum": ["open", "waiting", "done", "dropped"]},
                "on": {"type": "string", "description": "A quién espera: «usuario», el nombre de un agente o «fuera»"},
                "agent": {"type": "string", "description": "En un grupo, quién lo lleva"},
                "high": {"type": "boolean", "description": "true si es urgente"},
                "every_minutes": {"type": "integer", "minimum": 0, "description": "Cada cuánto se repite, desde 30. 0 es una vez"}}, "required": []}}),
        json!({"name": "group", "description": "El grupo en el que trabajas: su objetivo, quién está y qué otros agentes tiene el usuario. Solo quien lo lleva puede sumar a otro con add cuando su oficio haga falta, o sacarlo con remove cuando acabó su parte. El usuario lo aprueba.",
            "inputSchema": {"type": "object", "properties": {
                "action": {"type": "string", "enum": ["list", "add", "remove"]},
                "agent": {"type": "string", "description": "El nombre del agente"},
                "reason": {"type": "string", "description": "Para qué, en una frase que lee el usuario"}}, "required": []}}),
    ]
}

/// A day and an hour as they are said to a model and seen in a list.
fn at(time: f64) -> String { use chrono::TimeZone; chrono::Local.timestamp_opt(time as i64, 0).single().map_or_else(String::new, |t| t.format("%Y-%m-%d %H:%M").to_string()) }

impl State {
    fn name_of(&self, agent: &str) -> String { self.crew.member(agent).map_or_else(|| "nadie".into(), |m| m.profile.name.clone()) }
    fn listed(&self, list: &str) -> String { self.pace.told(list, now(), |a| self.name_of(a)) }
    /// When the user last said something there.
    fn spoke(&self, list: &str) -> f64 { self.said_there(list).iter().rev().find(|i| i.mine && !i.auto && (i.agent.is_empty() || !list.starts_with(ASKS))).map_or(0.0, |i| i.created) }
    pub(super) fn said_there(&self, list: &str) -> &[Item] { match list.strip_prefix(ASKS) { Some(agent) => self.crew.items(agent).unwrap_or_default(), None => self.chat(list).map_or(&[], |c| &c.items) } }
    /// Something is being done there, or waits for the user.
    pub(super) fn occupied(&self, list: &str) -> bool {
        if self.approvals.iter().any(|a| a.chat == list) { return true; }
        match list.strip_prefix(ASKS) {
            Some(agent) => self.crew.live.contains_key(agent) || self.crew.waiting.get(agent).is_some_and(|w| !w.is_empty()),
            None => self.live.contains_key(list) || self.between.contains(list) || self.joining.contains(list) || self.crew.works(list),
        }
    }
    /// Who makes the rounds of a list and every how many minutes: an agent in its chat, or who leads a group.
    fn rounds_of(&self, list: &str) -> Option<(String, u32)> {
        if let Some(agent) = list.strip_prefix(ASKS) { return self.crew.member(agent).map(|m| (agent.to_owned(), m.profile.beat)); }
        let band = self.chat(list)?.band.as_ref()?;
        // With all of them answering there is no leader, and only one makes the round.
        let lead = self.band_lead(list).or_else(|| self.band(list).first().copied())?;
        Some((seat(&lead.profile.id, list), band.beat))
    }
    /// Where a group works: the project of its conversation, or its copy.
    pub(super) fn ground(&self, chat: &str) -> Option<String> { self.chat(chat).and_then(|c| c.copy.as_ref().map(|k| k.root.clone()).or_else(|| c.project.clone())) }
    /// What is told of it with each message: the list is short, and who begins with it does not have to ask.
    pub(crate) fn pace_told(&self, who: &str) -> String {
        let list = list_of(who);
        let (all, alarms) = (self.listed(&list), self.pace.wakes.iter().filter(|w| w.who == who).map(|w| format!("- {} (id {}): {}", at(w.at), w.id, w.note)).collect::<Vec<_>>());
        let mut parts = vec![];
        if !all.is_empty() { parts.push(format!("Pendiente aquí, de otros turnos. No lo empieces si el usuario pide otra cosa; cambia con pending lo que deje de ser cierto:\n{all}")); }
        if !alarms.is_empty() { parts.push(format!("Alarmas que te pusiste:\n{}", alarms.join("\n"))); }
        parts.join("\n\n")
    }
}

impl Desk {
    fn pace<R>(&self, make: impl FnOnce(&mut Pace) -> R) -> R { self.change(|s| { s.touched += 1; make(&mut s.pace) }) }
    pub(super) fn save_pace(&self) {
        let kept = self.quietly(|s| std::mem::take(&mut s.pace.dirty).then(|| s.pace.clone()));
        if let Some(kept) = kept && store::keep(&self.home.join("ritmo.json"), &kept).is_err() { self.quietly(|s| s.pace.dirty = true); }
    }
    /// The user stopped it: it does not come back by itself.
    pub(crate) fn silence(&self, who: &str) { if self.read(|s| s.pace.wakes.iter().any(|w| w.who == who)) { self.pace(|p| { p.wakes.retain(|w| w.who != who); p.dirty = true; }); } }

    /// Looks at the clock: who has an alarm wakes, and who has something pending makes its round.
    pub(super) fn keep_pace(self: &Arc<Self>, time: f64) {
        let lost = self.read(|s| { let lives = |l: &str| match l.strip_prefix(ASKS) { Some(a) => s.crew.member(a).is_some(), None => s.chat(l).is_some() || s.archived.iter().any(|a| a.id == l) }; s.pace.wakes.iter().map(|w| list_of(&w.who)).chain(s.pace.duties.iter().map(|d| d.list.clone())).chain(s.pace.rounds.keys().cloned()).chain(s.pace.alone.keys().cloned()).any(|l| !lives(&l)) || s.pace.wakes.iter().any(|w| w.who.strip_prefix(ASKS).is_some_and(|p| s.crew.member(p).is_none())) });
        if lost {
            self.change(|s| {
                let there: HashSet<String> = s.chats.iter().map(|c| c.id.clone()).chain(s.archived.iter().map(|a| a.id.clone())).chain(s.crew.members.iter().map(|m| format!("{ASKS}{}", m.profile.id))).collect();
                s.pace.forget(|l| there.contains(l));
            });
        }
        // One of each place at a time: the others find it busy, and wait.
        let due = self.read(|s| {
            let mut seen = HashSet::new();
            s.pace.wakes.iter().filter(|w| w.at <= time && s.may_wake(&w.who) && seen.insert(list_of(&w.who))).cloned().collect::<Vec<_>>()
        });
        for w in due {
            if self.out_of_quota(&w.who) { continue; }
            let list = list_of(&w.who);
            // Taken first: if it could not begin it does not ring again at each look.
            if self.change(|s| { let spoke = s.spoke(&list); let had = s.pace.cancel(&w.id); if had { s.pace.started(&list, spoke, time); } had }) { self.wake(&w.who, &w.note, ALARM); }
        }
        let lists: Vec<(String, String)> = self.read(|s| s.pace.duties.iter().filter(|d| d.state == Stage::Open).map(|d| d.list.as_str()).collect::<HashSet<_>>().into_iter().filter_map(|list| {
            let (who, beat) = s.rounds_of(list)?;
            let moved = s.said_there(list).last().map_or(0.0, |i| i.created);
            (beat > 0 && !s.occupied(list) && s.crew.member(&who).is_some_and(|m| !m.today(time).1) && s.pace.calls(list, beat, moved, s.spoke(list), time)).then(|| (list.to_owned(), who))
        }).collect());
        for (list, who) in lists { if !self.out_of_quota(&format!("{ASKS}{who}")) { self.round(&list, &who, time); } }
    }
    fn out_of_quota(&self, who: &str) -> bool {
        let client = self.read(|s| match who.strip_prefix(ASKS) { Some(p) => s.crew.member(p).map(|m| m.profile.client), None => s.chat(who).map(|c| c.engine.client) });
        client.is_some_and(|c| self.spent(c))
    }
    /// Goes back to something in the place where it was left. `why` tells the model who brings it back.
    fn wake(self: &Arc<Self>, who: &str, note: &str, why: &str) {
        let words = tf!("Retomo lo que dejé: {note}", note = note);
        let Some(place) = who.strip_prefix(ASKS) else {
            self.brief(who, &words, format!("Este mensaje no lo escribe el usuario. {why}"));
            self.start_turn(who, Extra::new(&words, vec![]), true, false);
            return;
        };
        let told = self.read(|s| s.pace_told(who));
        self.start_alone(place, words, format!("{told}\n\n{why}").trim().into());
    }
    fn round(self: &Arc<Self>, list: &str, who: &str, time: f64) {
        let (told, band) = self.change(|s| { let (told, spoke) = (s.listed(list), s.spoke(list)); s.pace.round(list, spoke, time); (told, s.is_band(list)) });
        let share = if band { " Lo que lleva otro del grupo, pídeselo con ask_agent, a la vez lo que no dependa entre sí." } else { "" };
        let hint = format!("Es tu ronda de lo pendiente. La lista:\n{told}\n\nHaz una vuelta entera de cada encargo al que le toca y avanza lo abierto que no dependa de nadie, con los permisos que ya tienes.{share} No empieces trabajos nuevos, ni envíes, publiques, borres o gastes nada que el usuario no haya pedido. Deja la lista al día con pending: lo que necesite al usuario va en waiting con on «usuario». Cuenta solo lo que cambió, en pocas líneas. Si no hay nada que contar, responde exactamente {NOTHING}.");
        self.start_alone(who, if band { t!("Ronda del grupo") } else { t!("Ronda de pendientes") }.into(), hint);
    }
    /// An agent begins with nobody asking, in its chat or in its place of a conversation.
    fn start_alone(self: &Arc<Self>, place: &str, text: String, hint: String) {
        let talk = talk_of(place).map(str::to_owned);
        let Some((folder, more)) = self.read(|s| {
            let own = s.crew.member(place)?.profile.folder.clone();
            let Some(talk) = &talk else { return Some((own, None)) };
            Some(if s.is_band(talk) { (s.ground(talk).or(own), s.band_told(talk, owner(place), 0)) } else { (own.or_else(|| s.ground(talk)), None) })
        }) else { return };
        let hint = more.into_iter().chain([hint]).collect::<Vec<_>>().join("\n\n");
        self.agent_send(place, Task { text, folder, hint, talk, auto: true, ..Task::default() });
    }

    /// The user makes it do its round now. Nothing when there is nobody to do it, or it is at something.
    pub fn round_now(self: &Arc<Self>, list: &str) -> bool {
        let who = self.read(|s| s.rounds_of(list).map(|r| r.0).filter(|_| s.can_round(list)));
        if let Some(who) = &who { self.round(list, who, now()); }
        who.is_some()
    }
    /// The user takes an alarm away.
    pub fn drop_alarm(&self, key: &str) { self.pace(|p| p.cancel(key)); }
    /// The user closes something pending, or opens it again.
    pub fn settle_duty(&self, list: &str, key: &str, state: Stage) { self.pace(|p| p.touch(list, key, now(), |d| d.state = state)); }
    /// The user did what something waited for: it is open again, and who had it goes on now if it is free.
    pub fn resume_duty(self: &Arc<Self>, list: &str, key: &str) {
        self.settle_duty(list, key, Stage::Open);
        let Some(title) = self.read(|s| s.pace.of(list).find(|d| d.id == key).map(|d| d.title.clone())) else { return };
        // A conversation makes no rounds: it goes back to that alone.
        if !self.round_now(list) && self.read(|s| s.rounds_of(list).is_none() && s.may_wake(list)) { self.wake(list, &title, "El usuario dice que ya hizo lo que esperabas de él en ese pendiente. Compruébalo y sigue con ello, y con nada más."); }
    }
    /// The user writes down something pending himself.
    pub fn note_duty(&self, list: &str, title: &str) -> Done<()> { self.pace(|p| p.add(Duty { list: list.into(), title: title.into(), ..Duty::default() }, now())).map(drop) }

    /// `wake_me`, `pending` and `group`. `who` is who calls: a conversation or an agent at work.
    pub fn pace_tool(self: &Arc<Self>, who: &str, tool: &str, input: &Value) -> Done<String> {
        if who.starts_with(helpers::PASS) { return Err("Eso lo lleva la conversación principal. Dilo en tu respuesta.".into()); }
        let caller = self.read(|s| helpers::caller(s, who)).ok_or("Esa tarea ya terminó.")?;
        match tool {
            "wake_me" => {
                // Each one already comes back at its hour.
                if caller.alone || self.read(|s| s.chat(who).is_some_and(|c| c.automation.is_some())) { return Err("Una automatización ya vuelve a su hora: no se pone alarmas.".into()); }
                self.wake_me(who, input)
            }
            "pending" => self.pending(who, &caller, input),
            _ => self.group(who, &caller, input),
        }
    }
    fn wake_me(&self, who: &str, input: &Value) -> Done<String> {
        let cancel = text(input, "cancel").trim();
        if !cancel.is_empty() { return if self.read(|s| s.pace.wakes.iter().any(|w| w.id == cancel && w.who == who)) && self.pace(|p| p.cancel(cancel)) { Ok("Alarma quitada.".into()) } else { Err("No tienes ninguna alarma con ese id.".into()) }; }
        if text(input, "in").trim().is_empty() && text(input, "at").trim().is_empty() && text(input, "note").trim().is_empty() {
            let all: Vec<String> = self.read(|s| s.pace.wakes.iter().filter(|w| w.who == who).map(|w| format!("- {} (id {}): {}", at(w.at), w.id, w.note)).collect());
            return Ok(if all.is_empty() { "No tienes alarmas puestas.".into() } else { all.join("\n") });
        }
        let when = moment(input, now())?;
        let one = self.change(|s| { s.touched += 1; let spoke = s.spoke(&list_of(who)); s.pace.set_alarm(who, when, text(input, "note"), spoke) })?;
        Ok(format!("Te despierto el {} (id {}). Hace falta que Bruh esté abierto; si el equipo duerme, será al despertar. Cierra tu turno y di al usuario cuándo vuelves.", at(one.at), one.id))
    }
    /// The one that is named, by its id: of the group when it is one.
    fn named_there(&self, list: &str, name: &str) -> Done<String> {
        let name = name.trim().trim_start_matches('@');
        self.read(|s| s.crew.named(name).filter(|m| !s.is_band(list) || s.band(list).iter().any(|b| b.profile.id == m.profile.id)).map(|m| m.profile.id.clone())).ok_or_else(|| format!("No hay ningún agente «{name}» aquí."))
    }
    fn pending(self: &Arc<Self>, who: &str, caller: &helpers::Caller, input: &Value) -> Done<String> {
        let list = list_of(who);
        let all = || { let all = self.read(|s| s.listed(&list)); if all.is_empty() { "No hay nada pendiente.".to_owned() } else { all } };
        let action = text(input, "action");
        if matches!(action, "" | "list") { return Ok(all()); }
        let state = match text(input, "state") { "" => None, "open" => Some(Stage::Open), "waiting" => Some(Stage::Waiting), "done" => Some(Stage::Done), "dropped" => Some(Stage::Dropped), other => return Err(format!("No conozco el estado «{other}». Son: open, waiting, done, dropped.")) };
        let on = match text(input, "on").trim() { "" => None, "usuario" | "user" => Some(On::User), "fuera" | "outside" => Some(On::Outside), name => Some(On::Agent(self.named_there(&list, name)?)) };
        // To say whom it waits for is to say that it waits.
        let state = state.or(on.is_some().then_some(Stage::Waiting));
        let agent = match text(input, "agent").trim() { "" => None, name => Some(self.named_there(&list, name)?) };
        let every = input["every_minutes"].as_u64().map(|n| n.min(43_200) as u32);
        // What comes back for ever is asked by the user. After reading what others wrote, it could be them who ask.
        if every.is_some_and(|e| e > 0) && caller.hand.foreign() {
            let item = Approval { id: format!("{who}/encargo-{}", id()), chat: who.into(), title: t!("¿Repito este encargo por mi cuenta?").into(), detail: format!("{}\n{}", text(input, "title"), text(input, "note")).trim().into(), ..Approval::default() };
            self.consented(&caller.hand, caller.engine.client, item)?;
        }
        let fill = |d: &mut Duty| {
            if !text(input, "title").trim().is_empty() { d.title = text(input, "title").into(); }
            if input["note"].is_string() { d.note = text(input, "note").trim().chars().take(2_000).collect(); }
            if let Some(state) = state { d.state = state; }
            if let Some(on) = on.clone() { d.on = on; }
            if let Some(agent) = agent.clone() { d.agent = agent; }
            if let Some(high) = input["high"].as_bool() { d.high = high; }
            if let Some(every) = every { d.every = every; }
        };
        match action {
            "add" => {
                let mut one = Duty { list: list.clone(), ..Duty::default() };
                fill(&mut one);
                let one = self.pace(|p| p.add(one, now()))?;
                let beat = self.read(|s| s.rounds_of(&list).map_or(0, |r| r.1));
                let when = match (one.every, beat) {
                    (0, _) => String::new(),
                    (_, 0) if list.starts_with(ASKS) => " Las rondas de este agente están apagadas, así que no se repetirá solo: dile al usuario que las active en su ficha.".into(),
                    (_, 0) if self.read(|s| s.is_band(&list)) => " Las rondas del grupo están apagadas, así que no se repetirá solo: dile al usuario que las active al editar el grupo.".into(),
                    (_, 0) => " Una conversación no hace rondas: para que se repita, usa automations.".into(),
                    (every, _) => format!(" Se repite cada {}.", length(every)),
                };
                Ok(format!("Apuntado (id {}).{when}", one.id))
            }
            "update" => {
                let key = text(input, "id").trim();
                let one = self.pace(|p| p.touch(&list, key, now(), fill)).ok_or_else(|| format!("No hay nada pendiente con el id «{key}».\n{}", all()))?;
                if one.needs_user() && !self.read(|s| s.occupied(&list)) { self.say(&list, &one.title); }
                Ok(format!("Cambiado.\n{}", all()))
            }
            other => Err(format!("No conozco «{other}». Son: list, add, update.")),
        }
    }
    fn group(self: &Arc<Self>, who: &str, caller: &helpers::Caller, input: &Value) -> Done<String> {
        let (me, chat) = who.strip_prefix(ASKS).and_then(|p| Some((owner(p).to_owned(), talk_of(p)?.to_owned()))).filter(|(_, chat)| self.read(|s| s.chat(chat).is_some_and(|c| c.band.is_some()))).ok_or("No estás en ningún grupo.")?;
        let (action, name) = (text(input, "action"), text(input, "agent").trim().trim_start_matches('@').to_owned());
        if matches!(action, "" | "list") {
            return Ok(self.read(|s| {
                let band = s.chat(&chat).and_then(|c| c.band.clone()).unwrap_or_default();
                let lead = s.band_lead(&chat).map(|m| m.profile.id.clone());
                let row = |p: &crate::crew::Profile| format!("- @{}{}{}", p.name, if lead.as_ref() == Some(&p.id) { " (lo lleva)" } else { "" }, p.role.lines().next().filter(|r| !r.trim().is_empty()).map(|r| format!(": {}", r.chars().take(160).collect::<String>())).unwrap_or_default());
                let (inside, outside): (Vec<_>, Vec<_>) = s.crew.members.iter().map(|m| &m.profile).partition(|p| band.members.contains(&p.id));
                let many = |all: Vec<&crate::crew::Profile>| all.into_iter().map(row).collect::<Vec<_>>().join("\n");
                [if band.goal.is_empty() { String::new() } else { format!("Objetivo: {}", band.goal) }, format!("En el grupo:\n{}", many(inside)), if outside.is_empty() { String::new() } else { format!("Fuera de él:\n{}", many(outside)) }].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n")
            }));
        }
        if !matches!(action, "add" | "remove") { return Err(format!("No conozco «{action}». Son: list, add, remove.")); }
        let add = action == "add";
        let (to, now_named) = self.read(|s| {
            if s.band_lead(&chat).is_none_or(|l| l.profile.id != me) { return Err("Solo quien lleva el grupo cambia quién está en él. Pídeselo.".to_owned()); }
            let to = s.crew.named(&name).ok_or_else(|| format!("No hay ningún agente «{name}»."))?;
            let all = s.band(&chat);
            let inside = all.iter().any(|m| m.profile.id == to.profile.id);
            if add && inside { return Err(format!("@{} ya está en el grupo.", to.profile.name)); }
            if add && all.len() >= CROWD { return Err(format!("Ya sois {CROWD}: saca antes a quien acabó su parte.")); }
            if !add && !inside { return Err(format!("@{} no está en el grupo.", to.profile.name)); }
            if !add && to.profile.id == me { return Err("Tú llevas el grupo: no puedes salir de él.".into()); }
            if !add && all.len() <= LEAST { return Err(format!("En un grupo quedan siempre al menos {LEAST}.")); }
            if !add && s.crew.live.contains_key(&seat(&to.profile.id, &chat)) { return Err(format!("@{} está trabajando. Espera a que acabe.", to.profile.name)); }
            Ok((to.profile.id.clone(), to.profile.name.clone()))
        })?;
        // Who comes in brings its own permissions and reads what was said here: with no full access, or after reading what others
        // wrote, the user says it.
        if caller.access != Access::Full || caller.hand.foreign() {
            let title = if add { tf!("¿Sumo a @{name} al grupo?", name = now_named) } else { tf!("¿Saco a @{name} del grupo?", name = now_named) };
            self.consented(&caller.hand, caller.engine.client, Approval { id: format!("{who}/grupo-{}", id()), chat: who.into(), title, detail: text(input, "reason").trim().into(), ..Approval::default() })?;
        }
        // Who leads it stays, though it was only the first of them.
        self.edit(&chat, |c| if let Some(b) = &mut c.band { b.lead.get_or_insert(me.clone()); if add { if !b.members.contains(&to) { b.members.push(to.clone()); } } else { b.members.retain(|m| *m != to); } });
        Ok(if add { format!("@{now_named} ya está en el grupo. Dile con ask_agent qué quieres de él: no ha leído nada de lo anterior.") } else { format!("@{now_named} salió del grupo.") })
    }
}
impl State {
    /// Nothing stands in the way of waking there.
    fn may_wake(&self, who: &str) -> bool {
        match who.strip_prefix(ASKS) {
            Some(place) => self.crew.member(place).is_some_and(|m| !m.today(now()).1) && !self.occupied(&list_of(who)) && talk_of(place).is_none_or(|t| self.chat(t).is_some()),
            None => self.chat(who).is_some_and(|c| self.may_go_on(c)) && !self.occupied(who),
        }
    }
    /// What a list shows: how it is called, whether it has a pace of its own and when it stopped because nobody says anything.
    pub fn paused(&self, list: &str) -> bool { self.pace.in_a_row(list, self.spoke(list)) >= ALONE }
    /// Whose computer one at work uses: its own, or the one of its group when they share it. The conversations have another.
    pub fn machine_of(&self, who: &str) -> Option<String> {
        let place = who.strip_prefix(ASKS)?;
        Some(talk_of(place).filter(|talk| self.shares_machine(talk)).unwrap_or(owner(place)).to_owned())
    }
    /// The agents of that group have one computer for all.
    pub fn shares_machine(&self, chat: &str) -> bool { self.chat(chat).and_then(|c| c.band.as_ref()).is_some_and(|b| b.machine) }
    /// It stands still until others answer it: what it had taken is free meanwhile.
    pub fn awaits_others(&self, who: &str) -> bool { who.strip_prefix(ASKS).is_some_and(|place| !self.crew.waited(place).is_empty()) }
    /// There is who makes a round there, with something to do in it and nothing else in its hands.
    pub fn can_round(&self, list: &str) -> bool { self.rounds_of(list).is_some() && !self.occupied(list) && self.pace.of(list).any(|d| d.state == Stage::Open) }
    /// Every how many minutes that list has its round.
    pub fn beat_of(&self, list: &str) -> u32 { self.rounds_of(list).map_or(0, |r| r.1) }
    /// What waits for the user there, the urgent first.
    pub fn awaits_user(&self, list: &str) -> Option<&Duty> { self.pace.of(list).filter(|d| d.needs_user()).max_by(|a, b| a.high.cmp(&b.high).then(a.updated.total_cmp(&b.updated))) }
}
/// A round every so often, as it is chosen: one that is not offered takes the next that is.
pub(crate) fn beat(minutes: u32) -> u32 { BEATS.into_iter().find(|b| *b >= minutes).unwrap_or(BEATS[BEATS.len() - 1]) }
