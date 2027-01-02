//! What `⌘ K` offers: each thing with its group, and the pages of the card, which keep some of the groups.
use crate::{crew::mention, hotkeys::{self, Act, INSIDE}, room::{Room, settings::{self, automations}}, sides::list};
use bruh_core::{desk::Status, model::now, pulls::Repo};
use gpui::Context;
use std::path::PathBuf;

/// How many are drawn of everything at once, and of one page.
const MOST: usize = 30;
const WHOLE: usize = 120;
/// How many agents and conversations there are before anything is written.
const MATES: usize = 5;
const LAST: usize = 6;

/// The pages of the card, in the order the arrows go through them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab { #[default] All, Agents, Threads, Pulls, Automations, Files, Actions, Settings }
impl Tab {
    pub const ALL: [Tab; 8] = [Tab::All, Tab::Agents, Tab::Threads, Tab::Pulls, Tab::Automations, Tab::Files, Tab::Actions, Tab::Settings];
    pub fn title(self) -> &'static str {
        match self {
            Tab::All => t!("Todo"), Tab::Agents => t!("Agentes"), Tab::Threads => t!("Hilos"), Tab::Pulls => t!("Pull requests"), Tab::Automations => t!("Automatizaciones"),
            Tab::Files => t!("Archivos"), Tab::Actions => t!("Acciones"), Tab::Settings => t!("Ajustes"),
        }
    }
    /// The one after it, or before; the ends meet.
    pub fn next(self, back: bool) -> Tab {
        let (at, many) = (Tab::ALL.iter().position(|t| *t == self).unwrap_or(0), Tab::ALL.len());
        Tab::ALL[(at + if back { many - 1 } else { 1 }) % many]
    }
    fn holds(self, group: Group) -> bool {
        match self { Tab::All => true, Tab::Actions => matches!(group, Group::This | Group::Actions), _ => group.home() == self }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group { Agents, This, Threads, Pulls, Automations, Files, Actions, Settings }
impl Group {
    fn home(self) -> Tab {
        match self { Group::Agents => Tab::Agents, Group::Threads => Tab::Threads, Group::Pulls => Tab::Pulls, Group::Automations => Tab::Automations, Group::Files => Tab::Files, Group::This | Group::Actions => Tab::Actions, Group::Settings => Tab::Settings }
    }
    pub fn title(self) -> &'static str { match self { Group::This => t!("Este hilo"), Group::Threads => t!("Recientes"), other => other.home().title() } }
}
/// What is done with the conversation in front.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Here { Pin, Rename, Link, News, Title, Settle, Archive }
#[derive(Clone, Debug, PartialEq)]
pub enum Go { Agent(String), Chat(String), /** One that was put away: it comes back and opens. */ Kept(String), This(Here), Do(Act), Page(settings::Page), Part(settings::Page, &'static str), Project(String), File(PathBuf), Pull(Repo, u64), Routine(String), NewRoutine, Wrap, Archived, Automations, Pulls, Usage }
/// `note` goes beside the name, and `end` at the right: when it was, or its keys.
#[derive(Clone, Debug, PartialEq)]
pub struct Row { pub group: Group, pub go: Go, pub icon: &'static str, /** The face of an agent. */ pub tone: Option<usize>, pub words: String, pub note: String, pub end: String }
impl Row {
    pub fn new(group: Group, go: Go, icon: &'static str, words: impl Into<String>) -> Row { Row { group, go, icon, tone: None, words: words.into(), note: String::new(), end: String::new() } }
    fn note(mut self, words: impl Into<String>) -> Row { self.note = words.into(); self }
    fn end(mut self, words: impl Into<String>) -> Row { self.end = words.into(); self }
}

/// How well a name answers to what was written: it begins so, one of its words does, it has it inside.
fn rank(wanted: &str, name: &str) -> Option<u8> {
    let name = list::fold(name);
    if wanted.is_empty() || name.starts_with(wanted) { return Some(0); }
    if name.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(wanted)) { return Some(1); }
    name.contains(wanted).then_some(2)
}
/// What is named so goes before what only says it, and each group keeps its order.
fn found(wanted: &str, named: Vec<Row>, said: Vec<Row>, most: usize) -> Vec<Row> {
    let mut all: Vec<(u8, Row)> = named.into_iter().filter_map(|r| rank(wanted, &r.words).map(|n| (n, r))).collect();
    all.sort_by_key(|(n, _)| *n);
    let mut all: Vec<Row> = all.into_iter().map(|(_, r)| r).collect();
    for row in said { if !all.iter().any(|r| r.go == row.go) { all.push(row); } }
    all.truncate(most);
    all
}
/// What is said over the row at `i`, when it is the first of its group. One group alone is already named by its page.
pub fn heading(rows: &[Row], i: usize) -> Option<&'static str> {
    let now = rows.get(i)?.group;
    (rows.iter().any(|r| r.group != now) && (i == 0 || rows[i - 1].group != now)).then(|| now.title())
}

pub fn rows(room: &mut Room, query: &str, tab: Tab, cx: &mut Context<Room>) -> Vec<Row> {
    let wanted = list::fold(query.trim());
    let bare = wanted.is_empty();
    let time = now();
    // With nothing written, everything at once shows what is at hand and leaves the rest to its page.
    let wants = |g: Group| tab.holds(g) && !(tab == Tab::All && bare && matches!(g, Group::Pulls | Group::Automations | Group::Files | Group::Settings));
    let mut named: Vec<Row> = vec![];
    let mut said: Vec<Row> = vec![];

    if wants(Group::Agents) {
        let mates = crate::crew::rail::mates(room);
        named.extend(mates.into_iter().take(if bare && tab == Tab::All { MATES } else { WHOLE }).map(|m| {
            let end = m.last.map(|at| list::ago(at, time)).unwrap_or_default();
            Row { tone: Some(m.tone), ..Row::new(Group::Agents, Go::Agent(m.id), "users", m.name).note(m.says).end(end) }
        }));
    }
    if wants(Group::This) { named.extend(this(room)); }
    if wants(Group::Threads) {
        let mut chats = room.entries(query);
        chats.sort_by(|a, b| b.updated.total_cmp(&a.updated));
        // The open one is already in front.
        let chats: Vec<Row> = chats.into_iter().filter(|e| !bare || room.chat.as_ref() != Some(&e.id)).take(if bare && tab == Tab::All { LAST } else { WHOLE })
            .map(|e| Row::new(Group::Threads, Go::Chat(e.id), "message-circle", e.title).note(e.project.as_deref().map(crate::remote::name_of).unwrap_or_default()).end(list::ago(e.updated, time))).collect();
        named.extend(chats.iter().cloned());
        if !bare {
            said = chats;
            named.extend(room.desk.read(|s| s.archived.clone()).iter().take(WHOLE * 4).map(|a| Row::new(Group::Threads, Go::Kept(a.id.clone()), "archive", if a.title.is_empty() { t!("Conversación").to_owned() } else { a.title.clone() }).note(t!("Archivada")).end(list::ago(a.updated, time))));
        }
    }
    if wants(Group::Pulls) {
        named.extend(crate::pulls::open_previews(room, cx).into_iter().map(|p| {
            let note = format!("#{} · {}", p.number, if p.draft { t!("Borrador") } else if p.failing { t!("Con comprobaciones en rojo") } else { t!("Abierta") });
            Row::new(Group::Pulls, Go::Pull(p.repo, p.number), "git-pull-request", p.title).note(note).end(list::ago(p.updated, time))
        }));
        if tab == Tab::Pulls { named.push(Row::new(Group::Pulls, Go::Pulls, "list", t!("Ver todas las pull requests"))); }
    }
    if wants(Group::Automations) {
        named.push(Row::new(Group::Automations, Go::NewRoutine, "plus", t!("Automatización nueva")));
        named.extend(room.desk.read(|s| s.routines.clone()).into_iter().map(|r| {
            let working = room.desk.running(&r.id);
            Row::new(Group::Automations, Go::Routine(r.id.clone()), "calendar-clock", r.title()).note(if r.project.is_empty() { String::new() } else { crate::remote::name_of(&r.project) }).end(automations::soon(&r, working, time).unwrap_or_default())
        }));
    }
    if wants(Group::Actions) { named.extend(actions(room, bare)); }
    if wants(Group::Files) {
        let mine: Vec<PathBuf> = room.parts.outputs.files();
        let files = mention::project_files(room, query.trim(), |room| room.parts.palette.files(), cx);
        let home = bruh_core::process::home();
        let mut seen: Vec<PathBuf> = vec![];
        for path in mine.into_iter().chain(files) {
            if seen.contains(&path) { continue; }
            let up = path.parent().map(|p| crate::typing::git::shortened(p, &home)).unwrap_or_default();
            named.push(Row::new(Group::Files, Go::File(path.clone()), "file-text", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).note(up));
            seen.push(path);
        }
    }
    if wants(Group::Settings) {
        named.extend(std::iter::once(settings::Page::Accounts).chain(settings::GROUPS.iter().flat_map(|g| g.1.iter().copied())).map(|p| Row::new(Group::Settings, Go::Page(p), p.symbol(), p.title())));
        named.extend(settings::PARTS.map(|(name, icon, page, lit)| Row::new(Group::Settings, Go::Part(page, lit), icon, bruh_lang::tr(name)).note(page.title())));
    }
    if bare { named.truncate(WHOLE); return named; }
    found(&wanted, named, said, if tab == Tab::All { MOST } else { WHOLE })
}
/// What can be done with the conversation in front, if there is one.
fn this(room: &Room) -> Vec<Row> {
    let Some(id) = room.chat.clone().filter(|_| room.parts.stage.view() == crate::stage::View::Chat) else { return vec![] };
    let Some((pinned, working, settled)) = room.entries("").into_iter().find(|e| e.id == id).map(|e| (e.pinned, e.status == Status::Working, e.done.is_some())) else { return vec![] };
    let unread = room.desk.read(|s| s.chat(&id).is_some_and(|c| c.news)) || room.parts.sides.unread.as_deref() == Some(id.as_str());
    let does = |here, icon, words: &'static str| Row::new(Group::This, Go::This(here), icon, words);
    let mut all = vec![
        if pinned { does(Here::Pin, "pin-off", t!("Desanclar el hilo")) } else { does(Here::Pin, "pin", t!("Anclar el hilo")) },
        does(Here::Rename, "pencil", t!("Cambiar el nombre del hilo")), does(Here::Link, "link", t!("Copiar el enlace del hilo")),
        if unread { does(Here::News, "checks", t!("Marcar como leído")) } else { does(Here::News, "message-circle-more", t!("Marcar como no leído")) },
        does(Here::Title, "rotate-cw", t!("Generar otro título")),
    ];
    if !working {
        all.push(if settled { does(Here::Settle, "rotate-ccw", t!("Reabrir el hilo")) } else { does(Here::Settle, "circle-check", t!("Marcar como resuelto")) });
        all.push(does(Here::Archive, "archive", t!("Archivar el hilo")).end(hotkeys::of(Act::Done).map(|k| k.label()).unwrap_or_default()));
    }
    all
}
fn actions(room: &Room, bare: bool) -> Vec<Row> {
    let mut all: Vec<Row> = INSIDE.iter().filter(|a| !matches!(a, Act::Search | Act::Recent | Act::Done) && (**a != Act::Stop || room.live()) && (**a != Act::Lane || room.bar_divided()))
        .map(|&act| Row::new(Group::Actions, Go::Do(act), symbol(act), act.name()).end(hotkeys::of(act).map(|k| k.label()).unwrap_or_default())).collect();
    let archived = match room.desk.read(|s| s.archived.len()) { 0 => String::new(), 1 => t!("1 conversación").into(), n => tf!("{n} conversaciones", n = n) };
    all.push(Row::new(Group::Actions, Go::Usage, "gauge", t!("Uso y tokens")));
    all.push(Row::new(Group::Actions, Go::Pulls, "git-pull-request", t!("Pull requests")));
    all.push(Row::new(Group::Actions, Go::Automations, "calendar-clock", t!("Automatizaciones")));
    all.push(Row::new(Group::Actions, Go::Archived, "archive", t!("Archivadas")).note(archived));
    if !bare {
        all.push(Row::new(Group::Actions, Go::Wrap, "text-wrap", if crate::cards::code::wraps() { t!("No ajustar las líneas") } else { t!("Ajustar las líneas") }));
        all.extend(room.desk.read(|s| s.prefs.projects.clone()).into_iter().map(|p| Row::new(Group::Actions, Go::Project(p.clone()), "folder", crate::remote::name_of(&p)).note(t!("Conversación nueva en el proyecto"))));
    }
    all
}
fn symbol(act: Act) -> &'static str {
    match act {
        Act::New => "square-pen", Act::Stop => "circle-stop", Act::Done => "check", Act::Rail => "panel-left", Act::Lane => "arrow-left-right", Act::Panel => "panel-right", Act::Canvas => "shapes", Act::Inbox => "inbox",
        Act::Changes => "diff", Act::Terminal => "terminal", Act::Settings => "settings", Act::Back => "arrow-left", Act::Ahead => "arrow-right", _ => "search",
    }
}

#[cfg(test)]
mod tests {
    use super::{Act, Go, Group, Row, Tab, found, heading, rank};
    fn row(id: &str, words: &str) -> Row { Row::new(Group::Threads, Go::Chat(id.into()), "", words) }
    #[test]
    fn what_begins_so_goes_before_what_has_it_inside() {
        assert_eq!((rank("ter", "Terminal"), rank("ter", "Abrir Términal"), rank("min", "Terminal"), rank("zzz", "Terminal")), (Some(0), Some(1), Some(2), None));
    }
    #[test]
    fn what_only_says_it_goes_last_and_nothing_comes_twice() {
        let named = vec![row("a", "Mi paisaje"), row("b", "Paisajes"), row("c", "Otra")];
        let said = vec![row("a", "Mi paisaje"), row("c", "Otra")];
        assert_eq!(found("pais", named, said, 30).iter().map(|r| match &r.go { Go::Chat(id) => id.as_str(), _ => "" }).collect::<String>(), "bac");
    }
    #[test]
    fn each_group_says_its_name_once_and_one_alone_says_nothing() {
        let act = Row::new(Group::Actions, Go::Do(Act::New), "", "");
        let all = vec![row("a", "Una"), row("b", "Otra"), act.clone(), act.clone()];
        assert_eq!((0..4).map(|i| heading(&all, i).is_some()).collect::<Vec<_>>(), [true, false, true, false]);
        assert_eq!(heading(&[act], 0), None);
    }
    #[test]
    fn the_arrows_go_round_and_every_group_has_a_page() {
        assert_eq!((Tab::All.next(true), Tab::Settings.next(false), Tab::All.next(false)), (Tab::Settings, Tab::All, Tab::Agents));
        for g in [Group::Agents, Group::This, Group::Threads, Group::Pulls, Group::Automations, Group::Files, Group::Actions, Group::Settings] {
            assert_eq!(Tab::ALL.iter().filter(|t| t.holds(g)).count(), 2, "{g:?} goes in everything and in its own");
        }
    }
}
