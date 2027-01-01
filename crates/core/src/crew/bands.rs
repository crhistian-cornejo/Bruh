//! Groups of agents. A group is a conversation as any other, with a list of who is in it: it is kept, searched, archived and seen on
//! the phone as the rest, and each agent has in it its own place (`Seat`), as when it is called with «@».
use super::{Member, Run, ask::of_place, seat, talk_of};
use crate::{Done, desk::{Desk, New, State}, model::{Band, Chat, Item, Kind, Step, now}, ui};
use std::sync::Arc;

/// With one alone, its own chat is the group.
pub const LEAST: usize = 2;
const LONGEST: usize = 4_000;

/// What an agent of a group has in hand there, or had the last time.
#[derive(Clone, Debug, PartialEq)]
pub struct Work {
    /// Its place in the group, by which its chat there is opened.
    pub place: String,
    pub id: String, pub name: String,
    /// What it is doing now, and since when. Nothing when it rests.
    pub doing: Option<(&'static str, f64)>,
    /// What it was asked the last time.
    pub task: String,
    /// The files it is changing, or the ones of its last answer: their path, and the lines put and taken when they are known.
    pub files: Vec<(String, u64, u64)>,
    /// It asks the user for something, and stands still until they answer.
    pub asks: bool,
    /// The ones it waits for.
    pub waits: Vec<String>,
    /// For how many seconds it has said nothing, once they are many.
    pub quiet: Option<f64>,
    /// How many tasks wait behind it.
    pub queued: usize,
    /// How the last one ended: whether it could not, the seconds it took and the first words of what it said.
    pub ended: Option<(bool, f64, String)>,
}
/// The files that some steps change, each once, in the order they were first touched.
fn touched(steps: &[Step], folder: &std::path::Path) -> Vec<(String, u64, u64)> {
    let mut all: Vec<(String, u64, u64)> = vec![];
    for s in steps.iter().filter(|s| s.kind == Kind::Edit && !s.failed) {
        let paths: Vec<String> = match &s.code {
            Some(code) if !code.path.is_empty() => std::iter::once(&**code).chain(&code.also).map(|c| c.path.clone()).collect(),
            // What is kept of an edit is its title, «Editó a.rs».
            _ => s.title.split_once(' ').map(|t| t.1.to_owned()).into_iter().collect(),
        };
        for (n, path) in paths.iter().enumerate() {
            let path = std::path::Path::new(path).strip_prefix(folder).map_or_else(|_| path.clone(), |p| p.to_string_lossy().into_owned());
            // Its client counts the lines of the whole step.
            let (added, removed) = if n == 0 { (s.added as u64, s.removed as u64) } else { (0, 0) };
            match all.iter_mut().find(|f| f.0 == path) { Some(f) => { f.1 += added; f.2 += removed; } None => all.push((path, added, removed)) }
        }
    }
    all
}
fn working(run: &Run) -> Vec<(String, u64, u64)> { touched(&run.steps, run.folder()) }
fn left(items: &[Item]) -> Vec<(String, u64, u64)> {
    items.iter().rev().find(|i| !i.mine).and_then(|i| i.changes.as_ref()).filter(|c| !c.undone).map_or_else(Vec::new, |c| c.files.iter().map(|f| (f.path.clone(), f.added, f.removed)).collect())
}

impl State {
    /// The groups, the one that moved last before the rest.
    pub fn bands(&self) -> Vec<&Chat> {
        let mut all: Vec<&Chat> = self.chats.iter().filter(|c| c.band.is_some() && c.aside.is_none()).collect();
        all.sort_by(|a, b| b.updated.total_cmp(&a.updated));
        all
    }
    /// Who is in a group, in its order. Nobody when it is not one.
    pub fn band(&self, chat: &str) -> Vec<&Member> {
        self.chat(chat).and_then(|c| c.band.as_ref()).map_or_else(Vec::new, |b| b.members.iter().filter_map(|id| self.crew.member(id)).collect())
    }
    /// Whether that conversation is a group with somebody in it.
    pub fn is_band(&self, chat: &str) -> bool { !self.band(chat).is_empty() }
    /// Who answers for a group: the one it was given or the first of it. Nobody when all of them answer.
    pub fn band_lead(&self, chat: &str) -> Option<&Member> {
        let band = self.chat(chat)?.band.as_ref().filter(|b| !b.all)?;
        let all = self.band(chat);
        all.iter().find(|m| band.lead.as_ref() == Some(&m.profile.id)).or(all.first()).copied()
    }
    /// What each one of a group does there: live while it works, and else what it left.
    pub fn band_work(&self, chat: &str) -> Vec<Work> {
        self.band(chat).into_iter().map(|m| {
            let place = seat(&m.profile.id, chat);
            let (run, items) = (self.crew.live.get(&place), m.log(&place));
            let task = run.map(|r| r.task.text.clone()).or_else(|| items.iter().rev().find(|i| i.mine).map(|i| i.text.clone())).unwrap_or_default();
            Work { id: m.profile.id.clone(), name: m.profile.name.clone(), doing: run.map(|r| (r.activity(), r.started)), task, files: run.map_or_else(|| left(items), working),
                asks: self.approvals.iter().any(|a| of_place(&a.chat, &place)),
                waits: self.crew.waited(&place), quiet: run.and_then(Run::stalled), queued: self.crew.waiting.get(&place).map_or(0, |w| w.len()),
                ended: items.iter().rev().find(|i| !i.mine).filter(|_| run.is_none()).map(|i| (i.failed && !i.stopped, i.seconds, i.text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().chars().take(160).collect())), place }
        }).collect()
    }
    /// Which agents a message is for: the ones it names and, when it names nobody in a group, its lead, or all of them if it was set
    /// so. In any other conversation, naming nobody is speaking to its own model.
    pub fn addressed(&self, chat: Option<&str>, words: &str) -> Vec<String> {
        let ids = |all: Vec<&Member>| all.into_iter().map(|m| m.profile.id.clone()).collect::<Vec<_>>();
        let named = ids(self.crew.mentioned(words));
        if !named.is_empty() { return named; }
        let Some(chat) = chat else { return named };
        match self.band_lead(chat) { Some(lead) => vec![lead.profile.id.clone()], None => ids(self.band(chat)) }
    }
    /// Which agents what was touched in a card of a group is for: the one that asked and nobody else, whoever the words name. `card` is
    /// the message it is in, or a piece of it (`id:piece`). If who asked is not known, it goes as any other message there. Nobody when
    /// it is not a group.
    fn card_for(&self, chat: &str, card: &str, words: &str) -> Vec<String> {
        let Some(c) = self.chat(chat).filter(|c| c.band.is_some()) else { return vec![] };
        let asked = c.items.iter().find(|i| card.strip_prefix(i.id.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with(':')));
        asked.and_then(|i| self.asker(chat, i)).map_or_else(|| self.addressed(Some(chat), words), |id| vec![id])
    }
    /// Which agents a message from a phone is for. The phone sends what was touched in a card as plain words, so in a group they are
    /// looked for in the cards still waiting there. With the same question asked by several, who was answered is not known. `written` is
    /// what was put in the field, `reply` the message it quotes, if any, whose card is then the only one looked at, and `words` all of it.
    pub fn addressed_afar(&self, chat: &str, written: &str, reply: &str, words: &str) -> Vec<String> {
        let mut askers: Vec<String> = self.chat(chat).filter(|c| c.band.is_some()).map_or_else(Vec::new, |c| {
            ui::answered(&c.items, written).filter(|i| reply.is_empty() || i.id == reply).filter_map(|i| self.asker(chat, i)).collect()
        });
        askers.sort();
        askers.dedup();
        if askers.len() == 1 { askers } else { self.addressed(Some(chat), words) }
    }
    /// Who said that in a conversation. By its own place there, as its name may have changed since; the name is for what that place no
    /// longer keeps.
    fn asker(&self, chat: &str, item: &Item) -> Option<String> {
        let said = |m: &&Member| m.log(&seat(&m.profile.id, chat)).iter().any(|i| i.id == item.id);
        self.crew.members.iter().find(said).or_else(|| self.crew.named(&item.agent)).map(|m| m.profile.id.clone())
    }
    /// What an agent is told of the group it is asked in; `others` is how many more got the same message.
    pub(crate) fn band_told(&self, chat: &str, agent: &str, others: usize) -> Option<String> {
        let c = self.chat(chat)?;
        let band = c.band.as_ref()?;
        let trade = |m: &&Member| match m.profile.role.split(['.', '\n']).next().map(str::trim).filter(|r| !r.is_empty()) {
            Some(role) => format!("- @{}: {}", m.profile.name, role.chars().take(120).collect::<String>()),
            None => format!("- @{}", m.profile.name),
        };
        let rest: Vec<String> = self.band(chat).into_iter().filter(|m| m.profile.id != agent).map(|m| trade(&m)).collect();
        if rest.is_empty() { return None; }
        let how = if others > 0 {
            "El mensaje les llega también a otros del grupo y todos contestan a la vez. Responde corto, solo desde lo que sabes hacer, y no repitas lo que diría otro. Si no te toca nada, dilo en una línea."
        } else if self.band_lead(chat).is_some_and(|m| m.profile.id == agent) { LEADS } else { "Te lo piden a ti: contesta solo desde lo tuyo, corto y concreto. Si una parte es de otro del grupo, pídesela con ask_agent." };
        let leads = self.band_lead(chat).is_some_and(|m| m.profile.id == agent);
        Some([format!("Estás en el grupo «{}» con:\n{}\n{how}", c.title, rest.join("\n")), self.instabox.told(leads), aimed(band), remembered(band)].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n"))
    }
    /// The same for the one that another of the group asks: it works there, and only who asked reads its answer.
    pub(crate) fn band_asked(&self, chat: &str) -> Option<String> {
        let c = self.chat(chat)?;
        let band = c.band.as_ref()?;
        Some([format!("Trabajáis en el grupo «{}». Haz tu parte entera: edita, ejecuta y comprueba lo que haga falta, y lanza subagentes si se puede repartir. Tu respuesta la lee quien te lo pide, no el usuario: qué hiciste, en qué archivos y qué falta, en pocas líneas.", c.title), self.instabox.told(false), aimed(band), self.pace_told(chat), if band.memory.is_empty() { String::new() } else { format!("Memoria del grupo:\n{}", band.memory) }].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n"))
    }
}

const LEADS: &str = "Llevas el grupo: solo contestas tú, y el usuario no lee a los demás. Si lo que pide es breve o de tu oficio, hazlo tú. Si toca a otros, repártelo con ask_agent: una petición por agente, a la vez las que no dependan entre sí, con el objetivo, los archivos y qué debe devolver; dos no cambian los mismos archivos. Al repartir di en una línea quién hace qué, y no hagas tú su parte. Cierra con una sola respuesta, directa y concreta: qué quedó hecho y quién lo hizo, cómo se comprobó y qué falta. Lo que siga abierto después de este turno queda en pending, con quién lo lleva. Si hace falta un oficio que no tiene nadie aquí, mira con group a quién más tiene el usuario.";
/// What the group is for.
fn aimed(band: &Band) -> String { if band.goal.trim().is_empty() { String::new() } else { format!("Objetivo del grupo, para todos:\n{}", band.goal.trim()) } }
/// The memory of a group, and how it is kept.
fn remembered(band: &Band) -> String {
    let had = if band.memory.is_empty() { String::new() } else { format!("Memoria del grupo:\n{}\n", band.memory) };
    format!("{had}El grupo tiene su propia memoria, aparte de la vuestra. Si aquí se decide o se aprende algo que deba durar (acuerdos, decisiones, cómo lo quiere el usuario), escribe al final de tu respuesta la memoria completa y actualizada, en pocas líneas, entre <memoria> y </memoria>. Si no cambia, no la escribas ni lo menciones.")
}

impl Desk {
    /// Whether that place of an agent is in a group.
    pub(super) fn in_band(&self, who: &str) -> bool { talk_of(who).is_some_and(|talk| self.read(|s| s.chat(talk).is_some_and(|c| c.band.is_some()))) }
    /// What the group of a place keeps from now on. `told` is what it was told when it began: a line that another wrote meanwhile is
    /// not in it, and stays.
    pub(super) fn band_keeps(&self, who: &str, memory: String, told: &str) {
        let Some(talk) = talk_of(who) else { return };
        self.edit(talk, |c| if let Some(b) = &mut c.band {
            let unseen: Vec<&str> = b.memory.lines().filter(|l| !l.trim().is_empty() && !told.contains(l.trim()) && !memory.contains(l.trim())).collect();
            b.memory = std::iter::once(memory.trim()).chain(unseen).collect::<Vec<_>>().join("\n").chars().take(LONGEST).collect();
        });
    }
    /// What was touched in a card goes to who asked: in a group the agent that wrote it, and elsewhere the model of the conversation.
    pub fn answer_card(self: &Arc<Self>, chat: &str, card: &str, words: &str, workspace: Option<String>) {
        let team = self.read(|s| s.card_for(chat, card, words));
        if team.is_empty() { self.send_to(chat, words, vec![], None) } else { self.assign(chat, words, &team, vec![], workspace) }
    }
    /// Makes a group, or changes the one of `chat`. Gives its conversation.
    pub fn put_band(self: &Arc<Self>, chat: Option<&str>, name: &str, mut band: Band) -> Done<String> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() { return Err(t!("Ponle un nombre al grupo.").into()); }
        self.read(|s| { let mut seen = std::collections::HashSet::new(); band.members.retain(|id| s.crew.member(id).is_some() && seen.insert(id.clone())); });
        if band.members.len() < LEAST { return Err(t!("Elige al menos dos agentes.").into()); }
        if band.lead.as_ref().is_some_and(|l| !band.members.contains(l)) { band.lead = None; }
        (band.goal, band.beat) = (band.goal.trim().chars().take(LONGEST).collect(), crate::desk::pace::beat(band.beat));
        let id = match chat.filter(|id| self.read(|s| s.chat(id).is_some())) { Some(id) => id.to_owned(), None => self.start(New { title: name.clone(), ..New::default() }) };
        self.edit(&id, |c| { (c.title, c.named, c.band) = (name, true, Some(band)); if c.items.is_empty() { c.updated = now(); } });
        Ok(id)
    }
    /// An agent that is no more leaves its groups. What it said in them stays, and so does a group with nobody: its messages go to the
    /// model of the conversation until others are put in it.
    pub(super) fn leave_bands(&self, agent: &str) {
        let all: Vec<String> = self.read(|s| s.chats.iter().filter(|c| c.band.as_ref().is_some_and(|b| b.members.iter().any(|m| m == agent))).map(|c| c.id.clone()).collect());
        for id in all {
            self.edit(&id, |c| if let Some(b) = &mut c.band { b.members.retain(|m| m != agent); if b.lead.as_deref() == Some(agent) { b.lead = None; } });
        }
    }
    /// The agents at work in a group now, in the order of the group.
    pub fn band_busy(&self, chat: &str) -> Vec<String> {
        self.read(|s| s.band(chat).into_iter().filter(|m| s.crew.live.keys().any(|who| super::owner(who) == m.profile.id && talk_of(who) == Some(chat))).map(|m| m.profile.id.clone()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crew::Profile;
    fn desk() -> (std::path::PathBuf, Arc<Desk>) {
        let home = std::env::temp_dir().join(format!("bruh-grupos-{}", crate::model::id()));
        let desk = Desk::open(home.clone(), Default::default());
        for (id, role) in [("ana", "Revisa el código. Con calma."), ("leo", "Escribe textos"), ("mia", "")] { desk.put_agent(Profile { id: id.into(), name: id.into(), role: role.into(), ..Profile::default() }).unwrap(); }
        (home, desk)
    }
    fn of(all: &[&str]) -> Band { Band { members: all.iter().map(|m| m.to_string()).collect(), ..Band::default() } }
    #[test]
    fn a_message_goes_to_who_it_names_and_else_to_the_group() {
        let (home, desk) = desk();
        let id = desk.put_band(None, "  Equipo   web ", of(&["ana", "leo", "ana", "nadie"])).unwrap();
        let to = |words: &str| desk.read(|s| s.addressed(Some(&id), words));
        assert_eq!(desk.read(|s| s.chat(&id).unwrap().title.clone()), "Equipo web");
        // The first of it answers for all while nobody else was put to do it.
        assert_eq!(to("¿qué tal?"), ["ana"]);
        desk.put_band(Some(&id), "Equipo web", Band { all: true, ..of(&["ana", "leo"]) }).unwrap();
        assert_eq!(to("¿qué tal?"), ["ana", "leo"]);
        // Also one that is not of the group.
        assert_eq!(to("@mia mira esto"), ["mia"]);
        desk.put_band(Some(&id), "Equipo web", Band { lead: Some("leo".into()), ..of(&["ana", "leo"]) }).unwrap();
        assert_eq!(to("¿qué tal?"), ["leo"]);
        assert_eq!(to("@ana ¿qué tal?"), ["ana"]);
        // Elsewhere nobody answers for a message that names nobody.
        let other = desk.start(New::default());
        assert!(desk.read(|s| s.addressed(Some(&other), "hola").is_empty() && s.addressed(None, "hola").is_empty()));
        assert!(desk.put_band(None, "", of(&["ana", "leo"])).is_err() && desk.put_band(None, "Sola", of(&["ana"])).is_err());
        desk.close();
        let _ = std::fs::remove_dir_all(home);
    }
    /// What an agent said in a conversation, there and in its own place.
    fn says(desk: &Desk, chat: &str, agent: &str, text: &str) -> String {
        let item = Item { agent: agent.into(), ..Item::note(text, false) };
        desk.change(|s| { s.crew.member_mut(agent).unwrap().log_mut(&seat(agent, chat)).push(item.clone()); s.chat_mut(chat).unwrap().items.push(item.clone()); });
        item.id
    }
    const CARD: &str = "Listo.\n\n```ask\n{\"fields\":[{\"label\":\"¿Seguimos?\",\"options\":[\"Sí\",\"Pregunta a @ana\"]}]}\n```";
    #[test]
    fn what_is_touched_in_a_card_of_a_group_goes_only_to_who_asked() {
        let (home, desk) = desk();
        let heard = |chat: &str| ["ana", "leo", "mia"].map(|a| desk.read(|s| s.crew.items(&seat(a, chat)).unwrap().iter().filter(|i| i.mine).count()));
        // With a lead that is another, and with none: neither the lead nor the rest get it.
        for lead in [Some("ana".to_string()), None] {
            let id = desk.put_band(None, "Equipo", Band { lead, ..of(&["ana", "leo", "mia"]) }).unwrap();
            let card = says(&desk, &id, "leo", CARD);
            says(&desk, &id, "ana", "Yo, nada.");
            desk.answer_card(&id, &card, "¿Seguimos? Sí", None);
            assert_eq!(heard(&id), [0, 1, 0]);
            // Said on the way, the card is in a piece of the message, and an option may name another.
            desk.answer_card(&id, &format!("{card}:t1"), "¿Seguimos? Pregunta a @ana", None);
            assert_eq!(desk.read(|s| s.card_for(&id, &format!("{card}:t1"), "¿Seguimos? Pregunta a @ana")), ["leo"]);
            // The model of the conversation did not start, nor has it anything waiting.
            assert!(desk.read(|s| !s.live.contains_key(&id) && !s.queue.contains_key(&id) && s.chat(&id).unwrap().items.iter().all(|i| i.mine || !i.agent.is_empty())));
        }
        desk.close();
        let _ = std::fs::remove_dir_all(home);
    }
    #[test]
    fn who_asked_is_known_by_its_place_and_else_the_group_answers() {
        let (home, desk) = desk();
        let id = desk.put_band(None, "Equipo", of(&["ana", "leo"])).unwrap();
        let card = says(&desk, &id, "leo", CARD);
        let to = |card: &str| desk.read(|s| s.card_for(&id, card, "¿Seguimos? Sí"));
        let mut other = desk.read(|s| s.crew.member("leo").unwrap().profile.clone());
        other.name = "Leonardo".into();
        desk.put_agent(other).unwrap();
        assert_eq!(to(&card), ["leo"], "con otro nombre es el mismo");
        // Who asked is not known: the one who answers for the group, or all of them where all answer.
        assert_eq!(to("otra"), ["ana"]);
        desk.edit(&id, |c| c.band.as_mut().unwrap().all = true);
        assert_eq!(to("otra"), ["ana", "leo"]);
        desk.remove_agent("leo");
        assert_eq!(to(&card), ["ana"]);
        // Elsewhere it is for the model of the conversation, also when an agent asked.
        let plain = desk.start(New::default());
        let card = says(&desk, &plain, "ana", CARD);
        assert!(desk.read(|s| s.card_for(&plain, &card, "¿Seguimos? Pregunta a @ana").is_empty()));
        desk.close();
        let _ = std::fs::remove_dir_all(home);
    }
    #[test]
    fn a_group_is_kept_with_nothing_said_in_it_and_loses_who_is_gone() {
        let (home, desk) = desk();
        let id = desk.put_band(None, "Textos", Band { emblem: "compass".into(), lead: Some("leo".into()), ..of(&["leo", "mia"]) }).unwrap();
        desk.save();
        let again = crate::store::chats(&home);
        assert_eq!(again.iter().find(|c| c.id == id).and_then(|c| c.band.clone()).unwrap().emblem, "compass");
        desk.remove_agent("leo");
        assert_eq!(desk.read(|s| s.chat(&id).unwrap().band.clone()).unwrap(), Band { emblem: "compass".into(), ..of(&["mia"]) });
        // Never put away for being quiet, as no agent is.
        desk.edit(&id, |c| c.items.push(Item::mine("hola")));
        assert!(!desk.read(|s| s.can_auto_archive(&id)));
        desk.close();
        let _ = std::fs::remove_dir_all(home);
    }
    #[test]
    fn who_answers_knows_who_else_is_there() {
        let (home, desk) = desk();
        let id = desk.put_band(None, "Equipo", Band { lead: Some("leo".into()), ..of(&["ana", "leo"]) }).unwrap();
        let told = desk.read(|s| s.band_told(&id, "leo", 0)).unwrap();
        assert!(told.contains("«Equipo»") && told.contains("- @ana: Revisa el código\n") && !told.contains("@leo") && told.contains("Llevas el grupo") && told.contains("ask_agent"), "{told}");
        assert!(desk.read(|s| s.band_told(&id, "ana", 1)).unwrap().contains("a la vez"));
        // What it learnt is told to all of it.
        desk.band_keeps(&seat("leo", &id), "Los textos, en minúsculas.".into(), "");
        for told in [desk.read(|s| s.band_told(&id, "ana", 0)), desk.read(|s| s.band_asked(&id))] { assert!(told.unwrap().contains("en minúsculas")); }
        // Two that worked at once: the one that ends last had not read what the other wrote, and does not take it away.
        desk.band_keeps(&seat("ana", &id), "Se prueba en claro y en oscuro.".into(), "");
        assert_eq!(desk.read(|s| s.chat(&id).unwrap().band.clone()).unwrap().memory, "Se prueba en claro y en oscuro.\nLos textos, en minúsculas.");
        // What it did read and left out is gone.
        desk.band_keeps(&seat("ana", &id), "Se prueba en claro.".into(), "Se prueba en claro y en oscuro.\nLos textos, en minúsculas.");
        assert_eq!(desk.read(|s| s.chat(&id).unwrap().band.clone()).unwrap().memory, "Se prueba en claro.");
        // Who is asked by another reads it, and does not write it.
        assert!(!desk.read(|s| s.band_asked(&id)).unwrap().contains("<memoria>"));
        let other = desk.start(New::default());
        assert!(desk.read(|s| s.band_told(&other, "ana", 1)).is_none());
        desk.close();
        let _ = std::fs::remove_dir_all(home);
    }
    #[test]
    fn what_each_one_changes_is_told_while_it_does_it_and_after() {
        let (home, desk) = desk();
        let id = desk.put_band(None, "Equipo", of(&["ana", "leo"])).unwrap();
        let edit = |title: &str, added: u32| Step { kind: Kind::Edit, title: title.into(), added, ..Step::default() };
        let task = crate::crew::Task { text: "Arregla la entrada".into(), talk: Some(id.clone()), ..Default::default() };
        desk.stand(|s| {
            s.crew.live.insert(seat("ana", &id), Run::pretend(task, "", vec![edit("Editó a.rs", 3), edit("Editó b.rs", 1), edit("Editó a.rs", 2), Step { failed: true, ..edit("Editó c.rs", 9) }]));
            // What one has in its own chat is not of the group.
            s.crew.live.insert("leo".into(), Run::pretend(Default::default(), "", vec![edit("Editó d.rs", 1)]));
        });
        let work = desk.read(|s| s.band_work(&id));
        assert_eq!((work[0].files.clone(), work[0].doing.is_some(), work[0].task.as_str()), (vec![("a.rs".into(), 5, 0), ("b.rs".into(), 1, 0)], true, "Arregla la entrada"));
        assert_eq!((work[1].files.len(), work[1].doing), (0, None));
        // What it asks the user for is of its place, and not of another that begins the same.
        desk.stand(|s| s.approvals.push(crate::model::Approval { chat: format!("{}{}/sub", super::super::ASKS, seat("ana", &id)), ..Default::default() }));
        let work = desk.read(|s| s.band_work(&id));
        assert_eq!((work[0].asks, work[1].asks, work[0].quiet), (true, false, None));
        desk.close();
        let _ = std::fs::remove_dir_all(home);
    }
    #[test]
    fn a_conversation_of_before_is_no_group() {
        let c: Chat = serde_json::from_str(r#"{"id":"a","title":"x","group":"g"}"#).unwrap();
        assert!(c.band.is_none() && !serde_json::to_string(&c).unwrap().contains("band"));
    }
}
