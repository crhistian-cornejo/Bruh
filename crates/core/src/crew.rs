//! The user's agents (`Sources/Agents`): who each one is, what was said with it and what it has in hand. Each does one task at
//! a time; different agents work at once. Their turns are in `run`, and the helpers a model launches by itself in `helpers`.
pub mod ask;
pub mod bands;
pub mod deep;
pub mod gifs;
pub mod helpers;
mod pursuit;
mod run;
use crate::{Done, connectors, desk::Desk, model::*, skills::{self, Skill}, store};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, VecDeque}, path::Path, sync::Arc};

/// How much of each conversation is kept.
pub const LIMIT: usize = 200;

/// An agent the user created: who runs it, how hard it thinks and where it works.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub id: String, pub name: String, pub client: Client, pub model: String, pub effort: String,
    /// Without a folder the agent works in the project that is active in the chat.
    pub folder: Option<String>,
    pub can_edit: bool,
    /// How much it does without asking. Nothing follows whoever calls it: the conversation, or in its own chat what the user chose for all.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access: Option<Access>,
    pub role: String,
    /// Index of the colours of its face. A free one is given to it.
    pub tone: Option<usize>,
    /// The silhouette the user chose for it, by its key, and the number of its colour. Nothing is the one that goes with its tone.
    pub shape: String, pub skin: Option<usize>,
    /// Stable portrait preset. Zero keeps the original tone-based pose.
    pub portrait: u8,
    /// Who it is and what it has learned. The user writes it and the agent rewrites it.
    pub soul: String,
    /// What the agent must never do («anti-jobs»): explicit boundaries included in every task.
    pub limits: String,
    /// The timbre heard when it ends (`chime::Timbre::key`): empty is one of its own by its colour, and `SILENT` none.
    pub sound: String,
    /// Apps it may use. Nothing until the user chooses: then its role decides.
    pub apps: Option<Vec<String>>,
    /// All of them, with the ones connected later.
    pub all_apps: bool,
    /// The skills it follows in every task, by name. Nothing until the user chooses: then its role decides.
    pub skills: Option<Vec<String>>,
    /// The tokens it may spend in a day, what it reads anew and what it writes. Past them it begins nothing else until they are free again.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cap: Option<u64>,
}
impl Default for Profile { fn default() -> Profile { Profile { id: id(), name: String::new(), client: Client::Claude, model: String::new(), effort: String::new(), folder: None, can_edit: true, access: None, role: String::new(), tone: None, shape: String::new(), skin: None, portrait: 0, soul: String::new(), limits: String::new(), sound: String::new(), apps: None, all_apps: false, cap: None, skills: None } } }
/// The same app has one name in Claude and another in ChatGPT.
pub fn app(named: &str) -> String { connectors::key(&connectors::title(named)) }
/// Whether a text names it as a word of its own, not as part of an address or of an `@name`.
fn names(text: &str, word: &str) -> bool {
    !word.is_empty() && text.match_indices(word).any(|(at, _)| {
        !text[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || "_@.".contains(c)) && !text[at + word.len()..].chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_')
    })
}
impl Profile {
    /// Whether the user said which apps, instead of leaving it to the role.
    pub fn choosy(&self) -> bool { self.all_apps || self.apps.is_some() }
    /// The skills it works with, of the ones installed: the chosen ones, or those that suit its name and its role.
    pub fn crafts<'a>(&self, installed: &'a [Skill]) -> Vec<&'a Skill> {
        match &self.skills { Some(chosen) => installed.iter().filter(|s| chosen.contains(&s.name)).collect(), None => skills::suited(&format!("{} {}", self.name, self.role), installed) }
    }
    /// The connectors of the Claude account it may look things up in. «Revisa mi Gmail» is enough to read Gmail.
    pub fn readable(&self, available: &[String]) -> Vec<String> {
        if self.client != Client::Claude { return vec![]; }
        if self.all_apps { return available.to_vec(); }
        let role = key(&self.role);
        available.iter().filter(|a| match &self.apps { Some(chosen) => chosen.iter().any(|c| app(c) == app(a)), None => names(&role, &key(&connectors::title(a))) }).cloned().collect()
    }
    /// The apps it may reach through Bruh. Nothing means any of them.
    pub fn reach(&self, reads: &[String], apart: bool) -> Option<Vec<String>> {
        if self.all_apps { return None; }
        let mut all: Vec<String> = match &self.apps { Some(chosen) => chosen.iter().chain(reads).map(|c| app(c)).collect(), None if apart => reads.iter().map(|c| app(c)).collect(), None => return None };
        all.sort(); all.dedup();
        Some(all)
    }
    /// Whether it loads only what its card says, and not everything its client has.
    pub fn apart(&self, in_project: bool) -> bool { match self.client { Client::Claude => in_project || self.choosy(), Client::Codex => self.choosy(), _ => false } }
}
/// The sound of an agent that ends in silence.
pub const SILENT: &str = "ninguno";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Member {
    pub profile: Profile, pub items: Vec<Item>,
    /// The thread its client keeps, so that the next task goes on from the last one.
    pub session: Option<Session>,
    /// What each of its last tasks spent, the oldest first.
    pub spent: Vec<Spent>,
    /// How many of its answers the user has not seen yet.
    pub news: usize,
    /// What it does in each conversation that calls it, apart from its own chat: who it is goes with it, and what is said there stays there.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub seats: Vec<Seat>,
}
/// The place of an agent in a conversation: a log and a session of its own, so it works there and in its chat at once.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Seat { pub talk: String, pub items: Vec<Item>, pub session: Option<Session> }
/// How much of each seat is kept, and how many of them: the conversation has the whole of what was answered.
const SEAT: (usize, usize) = (60, 40);
/// How the place of an agent in a conversation is called. In its own chat it goes by its id alone.
pub fn seat(agent: &str, talk: &str) -> String { format!("{agent}@{talk}") }
/// Whose place it is.
pub fn owner(who: &str) -> &str { who.split_once('@').map_or(who, |w| w.0) }
/// The conversation of that place. None in its own chat.
pub fn talk_of(who: &str) -> Option<&str> { who.split_once('@').map(|w| w.1) }
impl Member {
    /// What was said in one of its places.
    pub fn log(&self, who: &str) -> &[Item] { match talk_of(who) { None => &self.items, Some(talk) => self.seats.iter().find(|s| s.talk == talk).map_or(&[], |s| &s.items) } }
    fn place(&mut self, talk: &str) -> &mut Seat {
        let at = self.seats.iter().position(|s| s.talk == talk).unwrap_or_else(|| { self.seats.push(Seat { talk: talk.into(), ..Seat::default() }); self.seats.len() - 1 });
        &mut self.seats[at]
    }
    pub(crate) fn log_mut(&mut self, who: &str) -> &mut Vec<Item> { match talk_of(who) { None => &mut self.items, Some(talk) => &mut self.place(talk).items } }
    pub fn session_in(&self, who: &str) -> Option<&Session> { match talk_of(who) { None => self.session.as_ref(), Some(talk) => self.seats.iter().find(|s| s.talk == talk)?.session.as_ref() } }
    pub(crate) fn keep_session(&mut self, who: &str, session: Option<Session>) { match talk_of(who) { None => self.session = session, Some(talk) => self.place(talk).session = session } }
    /// Everything it said, here and in the conversations.
    pub fn everything(&self) -> impl Iterator<Item = &Item> { self.items.iter().chain(self.seats.iter().flat_map(|s| &s.items)) }
    pub(crate) fn everything_mut(&mut self) -> impl Iterator<Item = &mut Item> { self.items.iter_mut().chain(self.seats.iter_mut().flat_map(|s| &mut s.items)) }
    /// What is saved of it: the newest of each place.
    fn kept(&self) -> Member {
        let end = |items: &[Item], most: usize| items[items.len().saturating_sub(most)..].to_vec();
        let mut seats: Vec<Seat> = self.seats.iter().filter(|s| !s.items.is_empty()).map(|s| Seat { items: end(&s.items, SEAT.0), ..s.clone() }).collect();
        seats.sort_by(|a, b| a.items.last().map(|i| i.created).unwrap_or_default().total_cmp(&b.items.last().map(|i| i.created).unwrap_or_default()));
        seats.drain(..seats.len().saturating_sub(SEAT.1));
        Member { items: end(&self.items, LIMIT), seats, ..self.clone() }
    }
}
/// The tokens of a task: sent, read from the cache and written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spent { pub at: f64, pub sent: u64, pub cached: u64, pub written: u64 }
impl Spent {
    pub fn total(&self) -> u64 { self.sent + self.cached + self.written }
    /// Without what it only read again, which is most of it and costs a tenth.
    pub fn fresh(&self) -> u64 { self.sent + self.written }
}
impl Member {
    fn paid(&mut self, spent: Spent) {
        if spent.total() == 0 { return; }
        self.spent.push(spent);
        let over = self.spent.len().saturating_sub(LIMIT);
        self.spent.drain(..over);
    }
    /// What it has spent in the last day, and whether that is all it may.
    pub fn today(&self, at: f64) -> (u64, bool) {
        let spent = self.spent.iter().filter(|s| at - s.at < 86_400.0).map(Spent::fresh).sum();
        (spent, self.profile.cap.is_some_and(|cap| spent >= cap))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Task {
    pub text: String, pub folder: Option<String>, pub files: Vec<String>,
    /// Extra context that is not part of what the user wrote.
    pub hint: String,
    /// The conversation that asked for it, which also gets the result.
    pub talk: Option<String>,
    /// The automation that started it. Nobody is there to ask, so it has full access (`routine::ACCESS`).
    pub routine: Option<String>,
    /// What tells it from the others that wait: it is given one when it has to.
    pub id: String,
    /// The agent that asked for it, when it was not the user (`ask`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<ask::From>,
}

/// The task an agent goes on with, or one of its own when it is not known.
pub(crate) fn member_task(member: Option<&Member>, task: Option<Task>) -> Task {
    let task = task.unwrap_or_else(|| Task { folder: member.and_then(|m| m.profile.folder.clone()), ..Task::default() });
    // What was attached is owed with its message.
    Task { files: vec![], ..task }
}

#[derive(Default)]
pub struct Crew {
    pub members: Vec<Member>,
    pub live: HashMap<String, run::Run>,
    pub waiting: HashMap<String, VecDeque<Task>>,
    /// The task each one was stopped at, and what it was writing, to go on with it while Bruh is open.
    pub(crate) halted: HashMap<String, (Task, String)>,
    /// The helpers of each conversation's turn, and of the ones that ended while the app is open.
    pub helpers: helpers::Helpers,
    /// What the agents have asked each other in the turns that are still going on.
    pub(crate) asked: Vec<ask::Asked>,
    pub(crate) dirty: bool,
}
pub use run::{ASKS, Run};

impl Crew {
    pub fn load(home: &Path) -> Crew {
        let mut members: Vec<Member> = store::load(&file(home)).unwrap_or_default();
        paint(&mut members);
        for m in &mut members {
            for item in m.everything_mut() { run::clean_history(item); }
            crate::outputs::settle(&mut m.items);
            for seat in &mut m.seats { crate::outputs::settle(&mut seat.items); }
        }
        Crew { members, ..Crew::default() }
    }
    /// The agent of a place: its chat or a conversation it was called from.
    pub fn member(&self, who: &str) -> Option<&Member> { let id = owner(who); self.members.iter().find(|m| m.profile.id == id) }
    pub(crate) fn member_mut(&mut self, who: &str) -> Option<&mut Member> { let id = owner(who); self.dirty = true; self.members.iter_mut().find(|m| m.profile.id == id) }
    /// What was said in that place.
    pub fn items(&self, who: &str) -> Option<&[Item]> { self.member(who).map(|m| m.log(who)) }
    /// All it has in hand, wherever it is.
    pub fn runs(&self, agent: &str) -> impl Iterator<Item = (&String, &Run)> { self.live.iter().filter(move |(who, _)| owner(who) == agent) }
    /// What it is seen doing: what it has in its own chat, or else the first thing it began.
    pub fn at_work(&self, agent: &str) -> Option<&Run> { self.live.get(agent).or_else(|| self.runs(agent).map(|r| r.1).min_by(|a, b| a.started.total_cmp(&b.started))) }
    /// How many tasks wait behind it, in all its places.
    pub fn behind(&self, agent: &str) -> usize { self.waiting.iter().filter(|(who, _)| owner(who) == agent).map(|(_, q)| q.len()).sum() }
    /// A conversation is gone, and what was said in it goes with it. Who was at work for it has nobody to answer any more.
    pub(crate) fn leave(&mut self, talk: &str) {
        for m in &mut self.members { let had = m.seats.len(); m.seats.retain(|s| s.talk != talk); self.dirty |= had != m.seats.len(); }
        let there = |who: &String| talk_of(who) == Some(talk);
        for who in self.live.keys().filter(|w| there(w)).cloned().collect::<Vec<_>>() {
            if let Some(run) = self.live.remove(&who) { run.hand.stop(); }
            self.helpers.dismiss(&format!("{ASKS}{who}"));
        }
        self.waiting.retain(|who, _| !there(who));
        self.halted.retain(|who, _| !there(who));
    }
    pub fn named(&self, name: &str) -> Option<&Member> { let key = key(name); self.members.iter().find(|m| self::key(&m.profile.name) == key) }
    /// The agents written as @name anywhere in a message, in order.
    pub fn mentioned(&self, text: &str) -> Vec<&Member> {
        let mut found: Vec<&Member> = vec![];
        for word in text.split_whitespace() {
            let Some(at) = word.find('@') else { continue };
            if !word[..at].chars().all(|c| "¿¡([«\"'".contains(c)) { continue; }
            let name: String = word[at + 1..].chars().take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_').collect();
            if let Some(m) = self.named(&name) { if !found.iter().any(|f| f.profile.id == m.profile.id) { found.push(m); } }
        }
        found
    }
    pub fn problem(&self, profile: &Profile) -> Option<&'static str> {
        if profile.name.is_empty() { return Some(t!("Ponle un nombre.")); }
        self.named(&profile.name).filter(|o| o.profile.id != profile.id).map(|_| t!("Ya hay un agente con ese nombre."))
    }
    pub fn free_tone(&self) -> usize { first_free(&self.members.iter().filter_map(|m| m.profile.tone).collect::<Vec<_>>()) }
    /// Something of that conversation is still being done by an agent.
    pub fn works(&self, chat: &str) -> bool {
        let asked = |t: &Task| t.talk.as_deref() == Some(chat);
        self.live.values().any(|r| asked(&r.task)) || self.waiting.values().any(|q| q.iter().any(asked))
    }
}

fn file(home: &Path) -> std::path::PathBuf { home.join("agentes.json") }

pub fn first_free(used: &[usize]) -> usize { (0..).find(|n| !used.contains(n)).unwrap_or(0) }
/// Gives a colour to the agents without one, or with one another agent already has.
fn paint(members: &mut [Member]) {
    let mut used: Vec<usize> = vec![];
    for i in 0..members.len() {
        match members[i].profile.tone {
            Some(tone) if !used.contains(&tone) => used.push(tone),
            _ => {
                let later: Vec<usize> = members[i + 1..].iter().filter_map(|m| m.profile.tone).chain(used.iter().copied()).collect();
                let tone = first_free(&later);
                members[i].profile.tone = Some(tone);
                used.push(tone);
            }
        }
    }
}

/// Without case or accents, as names are compared.
pub fn key(text: &str) -> String {
    text.to_lowercase().chars().map(|c| match c { 'á' | 'à' | 'ä' | 'â' | 'ã' => 'a', 'é' | 'è' | 'ë' | 'ê' => 'e', 'í' | 'ì' | 'ï' | 'î' => 'i', 'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o', 'ú' | 'ù' | 'ü' | 'û' => 'u', 'ñ' => 'n', 'ç' => 'c', other => other }).collect()
}
/// Names are typed as @name inside a sentence, so they cannot hold spaces or symbols.
pub fn handle(text: &str) -> String { text.trim().replace(' ', "-").chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').take(24).collect() }

/// «Crea un agente llamado Ana con opus en alto». Fills in the form; nothing is created until it is saved.
/// `models` are the ones offered, by their short names, and `projects` the folders there are.
pub fn draft(text: &str, models: &[(Client, String)], projects: &[String]) -> Option<Profile> {
    let plain = key(text);
    let mut words = plain.split_whitespace();
    if !["crea", "creame", "nuevo", "agrega", "anade"].contains(&words.next()?) { return None; }
    let mut next = words.next()?;
    if next == "a" { next = words.next()?; if next != "un" { return None; } }
    if next == "un" { next = words.next()?; }
    if next == "nuevo" { next = words.next()?; }
    if next.trim_end_matches(|c: char| !c.is_alphanumeric()) != "agente" { return None; }
    // «Crea un agente de IA en Python» is a programming request, not a new agent here.
    if !plain.contains("llamad") && plain.split(' ').filter(|w| !w.is_empty()).count() > 4 { return None; }
    let rest = &plain[plain.find("agente").map_or(plain.len(), |i| i + "agente".len())..];
    let mut profile = Profile::default();
    let typed: Vec<&str> = text.split_whitespace().collect();
    if let Some(i) = typed.iter().position(|w| ["llamado", "llamada", "nombre"].contains(&key(w).as_str())) { if let Some(name) = typed.get(i + 1) { profile.name = handle(name); } }
    for client in Client::ALL { if [client.command(), &key(client.name()), &key(client.brand())].into_iter().chain((client == Client::Codex).then_some("gpt")).any(|n| rest.contains(n)) { profile.client = client; } }
    for (client, model) in models {
        let short = key(&nice(model)).replace("claude ", "");
        if rest.contains(&short) || rest.contains(&key(model)) { (profile.client, profile.model) = (*client, model.clone()); }
    }
    for (word, level) in [("muy alto", "xhigh"), ("maximo", "max"), ("alto", "high"), ("medio", "medium"), ("bajo", "low")] { if profile.effort.is_empty() && rest.contains(word) { profile.effort = level.into(); } }
    profile.folder = projects.iter().find(|p| Path::new(p).file_name().is_some_and(|n| rest.contains(&format!("#{}", key(&n.to_string_lossy()))))).cloned();
    Some(profile)
}

impl Desk {
    /// Saves a new agent or the changes of one, or says why it cannot.
    pub fn put_agent(self: &Arc<Self>, profile: Profile) -> Done<()> {
        let agent = profile.id.clone();
        let other = self.change(|s| {
            if let Some(why) = s.crew.problem(&profile) { return Err(why.into()); }
            let other = s.crew.member(&agent).is_some_and(|m| (m.profile.client, &m.profile.model) != (profile.client, &profile.model));
            match s.crew.member_mut(&profile.id) { Some(m) => m.profile = profile, None => s.crew.members.push(Member { profile, ..Member::default() }) }
            paint(&mut s.crew.members);
            s.crew.dirty = true;
            s.agents_access(Some(&agent));
            Ok::<_, String>(other)
        })?;
        if other { self.agent_carry_on(&agent); }
        Ok(())
    }
    /// Takes an agent away. Its own folder may hold work the user wants, so it is set aside, never erased.
    pub fn remove_agent(self: &Arc<Self>, agent: &str) {
        self.leave_routines(agent);
        for who in self.read(|s| s.crew.live.keys().chain(s.crew.waiting.keys()).filter(|w| owner(w) == agent).cloned().collect::<std::collections::HashSet<_>>()) { self.cancel_agent(&who); }
        self.change(|s| { s.crew.members.retain(|m| m.profile.id != agent); s.crew.dirty = true; });
        self.leave_bands(agent);
        let folder = self.home.join("trabajo").join(agent);
        if folder.is_dir() {
            let aside = self.home.join("papelera");
            if std::fs::create_dir_all(&aside).is_ok() { let _ = std::fs::rename(&folder, aside.join(agent)); }
        }
    }
    /// Erases what was said with it, unless it is at work.
    pub fn clear_agent(&self, agent: &str) {
        self.change(|s| if !s.crew.live.contains_key(agent) { if let Some(m) = s.crew.member_mut(agent) { m.log_mut(agent).clear(); m.keep_session(agent, None); } });
    }
    pub(crate) fn save_crew(&self) {
        let kept = self.quietly(|s| std::mem::take(&mut s.crew.dirty).then(|| s.crew.members.iter().map(Member::kept).collect::<Vec<_>>()));
        if let Some(kept) = kept { if store::keep(&file(&self.home), &kept).is_err() { self.quietly(|s| s.crew.dirty = true); } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn member(name: &str, tone: Option<usize>) -> Member { Member { profile: Profile { name: name.into(), tone, ..Profile::default() }, ..Member::default() } }
    #[test]
    fn the_apps_of_an_agent() {
        let have: Vec<String> = ["Gmail", "Google Drive", "mcp:plugin:design:figma"].map(String::from).into();
        let mut p: Profile = serde_json::from_str(r#"{"name":"a","client":"claude","role":"Revisa mi gmail, no a@google drive"}"#).unwrap();
        assert!(!p.choosy() && p.apps.is_none() && p.limits.is_empty(), "lo guardado antes se lee igual");
        assert_eq!(p.readable(&have), ["Gmail"]);
        assert_eq!((p.reach(&["Gmail".into()], false), p.reach(&["Gmail".into()], true)), (None, Some(vec!["gmail".into()])));
        p.apps = Some(vec!["Figma".into()]);
        assert_eq!((p.readable(&have), p.apart(false)), (vec!["mcp:plugin:design:figma".to_owned()], true));
        assert_eq!(p.reach(&[], false), Some(vec!["figma".into()]));
        p.apps = Some(vec![]);
        assert_eq!((p.readable(&have).len(), p.reach(&[], false)), (0, Some(vec![])));
        p.all_apps = true;
        assert_eq!((p.readable(&have).len(), p.reach(&[], true)), (3, None));
        p.client = Client::Codex;
        assert!(p.readable(&have).is_empty() && p.apart(true));
    }
    #[test]
    fn the_skills_of_an_agent() {
        let one = |name: &str, about: &str| Skill { name: name.into(), about: about.into(), enabled: true, ..Skill::default() };
        let have = [one("earshot", "Make sounds"), one("revisar", "")];
        let mut p: Profile = serde_json::from_str(r#"{"name":"a","role":"Hace sonidos"}"#).unwrap();
        let names = |p: &Profile| p.crafts(&have).iter().map(|s| s.name.clone()).collect::<Vec<_>>();
        assert_eq!((p.skills.is_none(), names(&p)), (true, vec!["earshot".to_owned()]), "lo guardado antes también las recibe");
        p.skills = Some(vec!["revisar".into(), "desinstalada".into()]);
        assert_eq!(names(&p), ["revisar"]);
        p.skills = Some(vec![]);
        assert!(names(&p).is_empty());
    }
    #[test]
    fn names_and_mentions() {
        assert_eq!((handle("  Revisor de audio! "), handle("Ana María García y unos cuantos más de la lista").chars().count()), ("Revisor-de-audio".into(), 24));
        let crew = Crew { members: vec![member("Diseño", None), member("revisor", None)], ..Crew::default() };
        let found: Vec<&str> = crew.mentioned("¿@diseno y @revisor, a ver? correo@revisor.com (@revisor) @nadie").iter().map(|m| m.profile.name.as_str()).collect();
        assert_eq!(found, ["Diseño", "revisor"]);
        assert_eq!(crew.problem(&Profile { name: "REVISOR".into(), ..Profile::default() }), Some("Ya hay un agente con ese nombre."));
        assert_eq!(crew.problem(&Profile::default()), Some("Ponle un nombre."));
        assert_eq!(crew.problem(&crew.members[1].profile), None);
    }
    #[test]
    fn colours_do_not_repeat() {
        let mut all = vec![member("a", Some(1)), member("b", None), member("c", Some(1)), member("d", Some(0))];
        paint(&mut all);
        assert_eq!(all.iter().map(|m| m.profile.tone.unwrap()).collect::<Vec<_>>(), [1, 2, 3, 0]);
    }
    #[test]
    fn an_agent_asked_for_in_words() {
        let models = [(Client::Claude, "claude-opus-5-6".to_owned()), (Client::Codex, "gpt-6.2-sol".to_owned())];
        let made = draft("Crea un agente llamado Ana con opus 5.6 en muy alto en #cometa", &models, &["/p/Cometa".into()]).unwrap();
        assert_eq!((made.name.as_str(), made.client, made.model.as_str(), made.effort.as_str(), made.folder.as_deref()), ("Ana", Client::Claude, "claude-opus-5-6", "xhigh", Some("/p/Cometa")));
        assert_eq!(draft("créame un agente gpt", &models, &[]).unwrap().client, Client::Codex);
        assert!(draft("crea un agente de IA en Python que lea correos", &models, &[]).is_none() && draft("crea un archivo", &models, &[]).is_none());
    }
}
