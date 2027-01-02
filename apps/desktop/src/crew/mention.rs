//! «@» in the composer (`SuggestionList`, `Brain+Mentions.swift`): the agents as they are typed, and the message that names one
//! goes to it.
use super::{avatar, face};
use crate::{look::*, room::Room, typing::{menu, offer}};
use bruh_core::{connectors::Connector, crew, model::Client};
use bruh_figure::Mood;
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};
use gpui_component::input::{InlineToken, InlineTokenContext, InputContent, TextDecoration};

#[derive(Default)]
pub struct State { pub ids: Vec<String>, light: offer::Light, open: Option<String>, dismissed: Option<String>, files: Files, /** The agents named in the field, with their faces. */ named: Vec<avatar::Named> }
impl State {
    /// How many pills there are among the words.
    pub fn pills(&self) -> usize { self.named.len() }
}

/// The files of the project as someone looks for them: the folder and the words they were asked with, what came and how many times.
#[derive(Default)]
pub struct Files { asked: Option<(std::path::PathBuf, String)>, found: Vec<String>, pub turn: usize }

/// The word being typed at the end, if it starts with «@».
pub fn token(text: &str) -> Option<&str> {
    let word = text.rsplit(char::is_whitespace).next()?;
    // Only the path of a file goes on after a bar, and only where files are being asked for.
    word.strip_prefix('@').filter(|rest| !rest.contains(['@', '#']) && (!rest.contains('/') || parted(rest).0 == Some(Kind::Files)))
}
/// The best matches first; names that only resemble what was typed appear when nothing else does (`CatalogEntry.search`).
pub fn search(typed: &str, names: &[String]) -> Vec<usize> {
    let wanted = crew::key(typed);
    if wanted.is_empty() { return (0..names.len()).collect(); }
    let mut found: Vec<(u8, usize)> = names.iter().enumerate().filter_map(|(i, name)| {
        let name = crew::key(name);
        if name == wanted { return Some((0, i)); }
        if name.starts_with(&wanted) { return Some((1, i)); }
        name.find(&wanted).map(|at| (if name[..at].chars().last().is_some_and(char::is_alphanumeric) { 3 } else { 2 }, i))
    }).collect();
    if found.is_empty() && wanted.chars().count() > 3 { found = names.iter().enumerate().filter(|(_, name)| near(&wanted, &crew::key(name))).map(|(i, _)| (0, i)).collect(); }
    found.sort();
    found.into_iter().map(|f| f.1).collect()
}
/// One wrong, missing, extra or swapped letter at the start of the name.
fn near(text: &str, name: &str) -> bool {
    let a: Vec<char> = text.chars().collect();
    let b: Vec<char> = name.chars().take(a.len() + 1).collect();
    let Some(i) = (0..a.len()).find(|&i| i >= b.len() || a[i] != b[i]) else { return true };
    let rest = |x: usize, y: usize| b[y.min(b.len())..].starts_with(&a[x.min(a.len())..]);
    rest(i + 1, i + 1) || rest(i + 1, i) || rest(i, i + 1) || (i + 1 < a.len() && i + 1 < b.len() && a[i] == b[i + 1] && a[i + 1] == b[i] && rest(i + 2, i + 2))
}
/// The draft with the word being typed changed for the name of that agent.
pub fn chosen(text: &str, name: &str) -> String {
    let word = text.rsplit(char::is_whitespace).next().filter(|w| w.starts_with('@')).map_or(0, str::len);
    let mut head = text[..text.len() - word].to_owned();
    if head.chars().last().is_some_and(|c| !c.is_whitespace()) { head.push(' '); }
    format!("{head}@{name} ")
}

/// The connector mentioned with its whole name, as a word: not part of an address nor of a path.
pub(crate) fn named(words: &str, all: &[Connector]) -> Option<Connector> {
    let text = words.to_lowercase();
    all.iter().filter(|c| {
        let tag = format!("@{}", c.name.to_lowercase());
        c.name.chars().count() > 1 && text.match_indices(&tag).any(|(at, _)| text[..at].chars().next_back().is_none_or(char::is_whitespace) && text[at + tag.len()..].chars().next().is_none_or(|n| n.is_whitespace() || ",.;:!?)".contains(n)))
    }).max_by_key(|c| c.name.len()).cloned()
}
/// Where each whole «@name» of the text is, the longest name first: what the field highlights (`Brain.marks`).
pub fn marks(text: &str, names: &[String]) -> Vec<(std::ops::Range<usize>, usize)> {
    let mut order: Vec<usize> = (0..names.len()).filter(|&i| names[i].chars().count() > 1).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(names[i].len()));
    text.match_indices('@').filter(|(at, _)| text[..*at].chars().next_back().is_none_or(char::is_whitespace)).filter_map(|(at, _)| order.iter().find_map(|&i| {
        let mut rest = text[at + 1..].char_indices();
        for wanted in names[i].chars() { if !rest.next()?.1.to_lowercase().eq(wanted.to_lowercase()) { return None; } }
        let (end, next) = rest.next().map_or((text.len(), None), |(n, c)| (at + 1 + n, Some(c)));
        next.is_none_or(|c| c.is_whitespace() || ",.;:!?)".contains(c)).then_some((at..end, i))
    })).collect()
}
/// Where each «/name» of a skill that will be used is.
fn skills(text: &str, all: &[bruh_core::skills::Skill]) -> Vec<std::ops::Range<usize>> {
    text.split_whitespace().filter_map(|word| {
        bruh_core::skills::written(word, all)?;
        let at = word.as_ptr() as usize - text.as_ptr() as usize;
        Some(at..at + word.trim_end_matches([',', '.', ';', ':', '!', '?', ')']).len())
    }).collect()
}
/// Every app of this computer that can be named, with where it is. Asked only when the text has an «@».
fn local_apps(room: &Room) -> (Vec<String>, Vec<std::path::PathBuf>) { room.body.hands.installed().into_iter().map(|a| (a.name, a.path)).unzip() }
/// The names in the field: an agent as its pill, the rest in the accent colour. Called every time the composer is drawn.
pub fn mark(room: &mut Room, cx: &mut Context<Room>) {
    let text = room.fields.text.read(cx).value().to_string();
    let mut named = crate::typing::images::named(&text, &room.files, cx);
    let agents = agents(&text, cx);
    named.extend(agents.into_iter().filter(|a| !named.iter().any(|n| n.range.start == a.range.start)).collect::<Vec<_>>());
    let mut found: Vec<std::ops::Range<usize>> = if text.contains('@') {
        let mut names: Vec<String> = vec![];
        names.extend(room.desk.connections.connectors().into_iter().map(|c| c.name));
        names.extend(local_apps(room).0);
        names.extend(devices(room).into_iter().map(|d| d.1));
        // An agent goes before an app of the same name, as when it is sent.
        marks(&text, &names).into_iter().map(|m| m.0).filter(|r| !named.iter().any(|n| n.range.start == r.start)).collect()
    } else { vec![] };
    if text.contains('/') { found.extend(skills(&text, &room.desk.skills())); }
    found.sort_by_key(|r| r.start);
    let dark = avatar::dark(cx);
    let accent: Hsla = rgb(if dark { 0x0a84ff } else { 0x007aff }).into();
    let style = HighlightStyle { color: Some(accent), ..HighlightStyle::default() };
    let mut decorations: Vec<TextDecoration> = found.into_iter().map(|range| TextDecoration::new(range, style)).collect();
    let pulls = crate::pulls::field::marks(room, &text, cx);
    decorations.retain(|d| !pulls.iter().any(|p| p.range.start < d.range.end && d.range.start < p.range.end));
    decorations.extend(pulls);
    // The name of a conversation may be the one of an app too: once it is of that, it is only of that.
    let linked = crate::typing::linked::marks(room, &text, cx);
    decorations.retain(|d| !linked.iter().any(|p| p.range.start < d.range.end && d.range.start < p.range.end));
    named.retain(|n| !linked.iter().any(|p| p.range.start < n.range.end && n.range.start < p.range.end));
    decorations.extend(linked);
    decorations.sort_by_key(|d| d.range.start);
    if let Some(rage) = room.parts.typing.rage.decoration(&text, dark, cx.reduce_motion()) {
        decorations.retain(|d| d.range.end <= rage.range.start || d.range.start >= rage.range.end);
        decorations.push(rage);
        decorations.sort_by_key(|d| d.range.start);
    }
    room.fields.text.update(cx, |f, cx| {
        f.set_decorations(decorations, cx);
        let chosen = f.selected_range();
        // One that is being corrected by hand has the caret inside, and is words until it leaves.
        let whole = |n: &&avatar::Named| ![chosen.start, chosen.end].iter().any(|at| n.range.start < *at && *at < n.range.end);
        let pieces = pieced(&f.content(), named.iter().filter(whole).map(|n| (n.range.clone(), n.id())));
        // It only refuses while an accent is being composed: the names stay as words until it is.
        let _ = f.set_tokens(pieces, cx);
    });
    room.parts.crew.mention.named = named;
}
/// The words with those agents as pieces, and the pieces of other kinds they already had.
pub fn pieced(old: &InputContent, agents: impl Iterator<Item = (std::ops::Range<usize>, String)>) -> InputContent {
    let words = old.text().clone();
    let new = agents.map(|(range, id)| { let said = words[range.clone()].to_owned(); let name = said.trim_start_matches('@').to_owned(); (range, InlineToken::new(id, said).with_label(name)) });
    let others = old.tokens().iter().filter(|t| !t.token().id().starts_with("agent ") && !t.token().id().starts_with("image ")).map(|t| (t.range(), t.token().clone()));
    new.chain(others).fold(InputContent::new(words.clone()), |all, (range, one)| all.clone().with_token(range, one).unwrap_or(all))
}
/// Whether the field names an agent: its rows open for the pills.
pub fn any(room: &Room) -> bool { !room.parts.crew.mention.named.is_empty() }
/// How the field paints its pieces: the agents with their faces, and the terms of the dictation.
pub fn piece(room: &Room) -> impl Fn(&InlineTokenContext, &mut Window, &mut App) -> AnyElement + 'static {
    let named = room.parts.crew.mention.named.clone();
    move |one, window, cx| match named.iter().find(|n| n.id() == one.token().id().as_ref()) {
        Some(n) => n.chip(one.token().label().clone(), one.is_selected(), one.line_height(), one.available_width(), cx),
        None => crate::typing::voice::token(one, window, cx),
    }
}
/// Every agent by its name, with its face for the words. It is apart from the room because an answer that is done draws itself.
#[derive(Default)]
struct Called(Vec<(String, avatar::Named)>);
impl Global for Called {}
/// Looks at who there is, and at the faces already drawn. Called every time the window is drawn.
pub fn gather(room: &mut Room, window: &Window, cx: &mut Context<Room>) {
    let who: Vec<(String, usize)> = room.desk.read(|s| s.crew.members.iter().map(|m| (m.profile.name.clone(), avatar::guise(&m.profile))).collect());
    let now: Vec<_> = who.into_iter().map(|(name, tone)| { let face = avatar::Named::new(room, 0..0, tone, window); (name, face) }).collect();
    let same = cx.try_global::<Called>().is_some_and(|c| c.0.len() == now.len() && c.0.iter().zip(&now).all(|(a, b)| a.0 == b.0 && a.1.same(&b.1)));
    if !same { cx.set_global(Called(now)); }
}
/// The agents named in some words, each with its face.
pub fn agents(text: &str, cx: &App) -> Vec<avatar::Named> {
    let Some(all) = cx.try_global::<Called>().filter(|_| text.contains('@')) else { return vec![] };
    let names: Vec<String> = all.0.iter().map(|a| a.0.clone()).collect();
    marks(text, &names).into_iter().map(|(range, i)| { let mut one = all.0[i].1.clone(); one.range = range; one }).collect()
}
/// The pills of the pull requests and the links over the field. It is painted after the words, where they are in this frame.
pub fn overlay(room: &Room) -> Option<AnyElement> {
    let mut pulls = crate::pulls::field::spots(room);
    pulls.extend(crate::typing::linked::spots(room));
    if pulls.is_empty() { return None; }
    let field = room.fields.text.clone();
    Some(canvas(|_, _, _| (), move |_, _, window, cx| {
        let field = field.clone();
        let (seen, row) = (field.read(cx).input_bounds(), window.line_height());
        // Only what is in sight of the field: a long message scrolls inside of it.
        window.with_content_mask(Some(ContentMask { bounds: seen.dilate(px(4.0)) }), |window| {
            for one in &pulls { let field = field.clone(); let places: Vec<_> = one.places().map(|r| (r.clone(), field.read(cx).range_to_bounds(&r))).collect(); one.paint(|r| places.iter().find(|p| p.0 == *r).and_then(|p| p.1), row, window, cx); }
        });
    }).absolute().inset_0().into_any_element())
}
/// The app of this computer that the message names, unless it is a connector or one of yours.
fn mentioned_app(room: &Room, words: &str) -> Option<std::path::PathBuf> {
    if !words.contains('@') { return None; }
    let (names, mut paths) = local_apps(room);
    let taken: Vec<String> = room.desk.connections.connectors().into_iter().map(|c| c.name.to_lowercase()).collect();
    let at = marks(words, &names).into_iter().map(|m| m.1).find(|&i| !taken.contains(&names[i].to_lowercase()))?;
    Some(paths.swap_remove(at))
}
/// What a row of the list is: one of yours, a document, a tool of Bruh, a connector, an app of this computer and the rest.
const APP: &str = "app:";
const LOCAL: &str = "local:";
const DOC: &str = "doc:";
const TOOL: &str = "tool:";
const THREAD: &str = "thread:";
const SKILL: &str = "skill:";
const PULL: &str = "pull:";
const DEVICE: &str = "device:";
const IMAGE: &str = "image:";

/// The groups of the list. «@skills:» asks for one alone, and the «+» writes it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Images, Agents, Threads, Pulls, Skills, Devices, Files, Tools, Apps }
impl Kind {
    pub const ALL: [Kind; 9] = [Kind::Images, Kind::Agents, Kind::Threads, Kind::Pulls, Kind::Skills, Kind::Devices, Kind::Files, Kind::Tools, Kind::Apps];
    pub fn title(self) -> &'static str {
        match self { Kind::Images => t!("Imágenes"), Kind::Agents => t!("Agentes"), Kind::Threads => t!("Hilos"), Kind::Pulls => "Pull requests", Kind::Skills => "Skills", Kind::Devices => t!("Dispositivos"), Kind::Files => t!("Archivos"), Kind::Tools => t!("Funciones"), Kind::Apps => t!("Apps") }
    }
    pub fn icon(self) -> &'static str {
        match self { Kind::Images => "image", Kind::Agents => "users", Kind::Threads => "message-circle", Kind::Pulls => "git-pull-request", Kind::Skills => "sparkles", Kind::Devices => "devices", Kind::Files => "files", Kind::Tools => "wand-sparkles", Kind::Apps => "plug" }
    }
    /// How it is written after the «@», and the other ways it is understood.
    fn word(self) -> &'static str {
        match self { Kind::Images => t!("imágenes"), Kind::Agents => t!("agentes"), Kind::Threads => t!("hilos"), Kind::Pulls => "pr", Kind::Skills => "skills", Kind::Devices => t!("dispositivos"), Kind::Files => t!("archivos"), Kind::Tools => t!("funciones"), Kind::Apps => "apps" }
    }
    fn others(self) -> [&'static str; 2] {
        match self { Kind::Images => ["imagenes", "images"], Kind::Agents => ["agentes", "agents"], Kind::Threads => ["hilos", "threads"], Kind::Pulls => ["pr", "prs"], Kind::Skills => ["skills", "skill"], Kind::Devices => ["dispositivos", "devices"], Kind::Files => ["archivos", "files"], Kind::Tools => ["funciones", "tools"], Kind::Apps => ["apps", "app"] }
    }
}
/// «skills:rev» is «rev» among the skills.
fn parted(typed: &str) -> (Option<Kind>, &str) {
    let Some((word, rest)) = typed.split_once(':') else { return (None, typed) };
    let word = crew::key(word);
    Kind::ALL.into_iter().find(|k| crew::key(k.word()) == word || k.others().contains(&word.as_str())).map_or((None, typed), |k| (Some(k), rest))
}
/// Writes «@skills:» at the end of what there is, which opens its list.
pub fn begin(room: &mut Room, kind: Kind, window: &mut Window, cx: &mut Context<Room>) {
    let mut text = room.fields.text.read(cx).value().to_string();
    if token(&text).is_some() { text = crate::typing::suggest::without(&text).to_owned(); }
    if text.chars().next_back().is_some_and(|c| !c.is_whitespace()) { text.push(' '); }
    room.parts.crew.mention.dismissed = None;
    room.fields.write(format!("{text}@{}:", kind.word()), window, cx);
    room.fields.text.update(cx, |f, cx| f.focus(window, cx));
    cx.notify();
}

/// What Bruh does with a message besides sending it: its key, its name and its icon. Two models are only compared from the start.
fn tools(room: &Room) -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
    let mut all = vec![("swarm", t!("Enjambre"), "layers", t!("Varios a la vez, con límites y una sola cola")), ("goal", t!("Objetivo"), "target", t!("Sigue por su cuenta hasta cumplirlo")), ("dig", t!("Investigar a fondo"), "binoculars", t!("Busca y contrasta muchas fuentes"))];
    if room.chat.is_none() { all.push(("compare", t!("Comparar modelos"), "scales", t!("El mismo mensaje a varios a la vez"))); }
    all.push(("science", "Bruh Ciencia", "flask", t!("Trabajos, citas y figuras")));
    all
}
fn use_tool(room: &mut Room, key: &str, window: &mut Window, cx: &mut Context<Room>) {
    match key {
        "swarm" => if !room.parts.swarm.active { crate::swarm::toggle(room, window, cx) },
        "goal" => (room.goal, room.comparing, room.dig) = (true, false, false),
        "dig" => if !room.dig { crate::typing::dig::toggle(room, window, cx) },
        "compare" => if !room.comparing { crate::typing::additions::compare(room) },
        _ => crate::science::open(room, window, cx),
    }
}

/// What stands for it, made only for the rows in sight.
#[derive(Clone)]
enum Art { Picture(std::path::PathBuf), Face(usize, Client), Mark(std::path::PathBuf), Sign(&'static str), Logo, There(&'static str, bool) }
struct One { kind: Kind, id: String, name: String, detail: String, art: Art }

/// The devices: this one, and the phones that were linked to it.
fn devices(room: &Room) -> Vec<(String, String, String, &'static str, bool)> {
    let here = if cfg!(target_os = "macos") { t!("Este Mac") } else { t!("Este equipo") };
    let now = bruh_core::model::now();
    std::iter::once((String::new(), here.to_owned(), t!("Conectado").to_owned(), "laptop", true)).chain(room.remote.devices().into_iter().map(|(d, on)| {
        let seen = if on { t!("Conectado").to_owned() } else if d.seen == 0 { t!("Sin conexión").to_owned() } else { tf!("Última vez: {ago}", ago = crate::sides::list::ago(d.seen as f64, now)) };
        (d.id, d.name, seen, "smartphone", on)
    })).collect()
}
/// How many of the project are offered beside the rest, and when they are what is asked for.
const SOME: usize = 6;
const MANY: usize = 80;
/// The files of the project that answer to what was typed. The disk is asked apart, and what it said before stays until then.
pub(crate) fn project_files(room: &mut Room, typed: &str, of: fn(&mut Room) -> Option<&mut Files>, cx: &mut Context<Room>) -> Vec<std::path::PathBuf> {
    let Some(folder) = room.front().map_or_else(|| room.new.folder(), |c| c.copy.as_ref().map(|k| k.path.clone()).or_else(|| c.project.clone())).map(std::path::PathBuf::from) else { return vec![] };
    let asked = (folder.clone(), typed.to_owned());
    let Some(s) = of(room) else { return vec![] };
    if s.asked.as_ref() != Some(&asked) {
        if s.asked.as_ref().is_some_and(|a| a.0 != folder) { s.found.clear(); }
        s.asked = Some(asked.clone());
        cx.spawn(async move |this, cx| {
            // Who types fast asks once.
            cx.background_executor().timer(std::time::Duration::from_millis(70)).await;
            if this.update(cx, |room, _| of(room).is_none_or(|s| s.asked.as_ref() != Some(&asked))).unwrap_or(true) { return; }
            let (at, what) = asked.clone();
            let found = cx.background_executor().spawn(async move { bruh_core::files::list(&at, &what, MANY) }).await;
            let _ = this.update(cx, |room, cx| if let Some(s) = of(room).filter(|s| s.asked.as_ref() == Some(&asked)) { s.found = found; s.turn += 1; cx.notify(); });
        }).detach();
    }
    let wanted = typed.to_lowercase();
    s.found.iter().filter(|f| f.to_lowercase().contains(&wanted)).map(|f| folder.join(f)).collect()
}

/// Everything that can be named, by its groups. `only` leaves one, and then nothing of it is kept back.
fn offered(room: &mut Room, only: Option<Kind>, typed: &str, cx: &mut Context<Room>) -> Vec<One> {
    let wants = |k: Kind| only.is_none_or(|o| o == k);
    // With nothing written, each group only shows some: the whole of one is asked for by its name.
    let brief = only.is_none() && typed.is_empty();
    let mut all: Vec<One> = vec![];
    let mut add = |kind, id: String, name: String, detail: String, art| all.push(One { kind, id, name, detail, art });
    if wants(Kind::Images) {
        for (n, f) in crate::typing::images::of(&room.files).into_iter().enumerate() { let path = std::path::PathBuf::from(f); add(Kind::Images, format!("{IMAGE}{}", n + 1), crate::typing::images::label(n + 1), path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), Art::Picture(path)); }
    }
    if wants(Kind::Agents) {
        let mut mates: Vec<(String, String, String, usize, Client)> = room.desk.read(|s| s.crew.members.iter().map(|m| { let p = &m.profile; (p.id.clone(), p.name.clone(), if p.role.trim().is_empty() { super::model_name(p.client, &p.model) } else { p.role.clone() }, avatar::guise(p), p.client) }).collect());
        // In a group, those in it before the rest.
        if let Some(band) = room.current().and_then(|c| c.band) { mates.sort_by_key(|a| band.members.iter().position(|m| *m == a.0).unwrap_or(usize::MAX)); }
        for (id, name, role, tone, client) in mates { add(Kind::Agents, id, name, role, Art::Face(tone, client)); }
    }
    if wants(Kind::Threads) {
        for t in crate::typing::linked::offered(room, if only.is_some() { "*" } else { typed }) { add(Kind::Threads, format!("{THREAD}{}", t.id), t.name, t.detail, Art::Sign("message-circle")); }
    }
    if wants(Kind::Files) {
        for d in crate::typing::hand::documents(room).iter() { add(Kind::Files, format!("{DOC}{}", d.path.display()), d.name.clone(), crate::cards::files::facts(&d.path), Art::Mark(d.path.clone())); }
    }
    if only == Some(Kind::Pulls) || only.is_none() && typed.chars().count() > 1 {
        for p in crate::pulls::open_previews(room, cx) { add(Kind::Pulls, format!("{PULL}{}", p.number), p.title, format!("#{} · {}", p.number, if p.draft { t!("Borrador") } else if p.failing { t!("Con comprobaciones en rojo") } else { t!("Abierta") }), Art::Sign("git-pull-request")); }
    }
    if only == Some(Kind::Skills) || only.is_none() && typed.chars().count() > 1 {
        for s in crate::typing::skills(room) { let about = s.about.lines().next().unwrap_or("").trim(); let about = if about.is_empty() { s.detail().to_owned() } else { about.to_owned() }; add(Kind::Skills, format!("{SKILL}{}", s.short()), s.short().to_owned(), about, Art::Sign("sparkles")); }
    }
    if wants(Kind::Tools) { for (key, name, icon, about) in tools(room) { add(Kind::Tools, format!("{TOOL}{key}"), name.to_owned(), about.to_owned(), Art::Sign(icon)); } }
    if wants(Kind::Devices) { for (id, name, seen, icon, on) in devices(room) { add(Kind::Devices, format!("{DEVICE}{id}"), name, seen, Art::There(icon, on)); } }
    if wants(Kind::Apps) {
        let apps = room.desk.connections.connectors();
        let local: Vec<String> = room.body.hands.installed().into_iter().map(|a| a.name).filter(|n| !apps.iter().any(|c| c.name.eq_ignore_ascii_case(n))).collect();
        for c in apps { add(Kind::Apps, format!("{APP}{}", c.id), c.name, t!("Conector").into(), Art::Logo); }
        for name in local.into_iter().take(if brief { 12 } else { usize::MAX }) { add(Kind::Apps, format!("{LOCAL}{name}"), name, t!("Aplicación").into(), Art::Logo); }
    }
    all
}

/// The list by the word, while one with «@» is being typed.
pub fn suggestions(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<Div> {
    let text = room.fields.text.read(cx).value().to_string();
    // After «el hilo» only the conversations are offered.
    let said = if token(&text).is_none() { crate::typing::linked::typed(room, &text) } else { None };
    let Some(typed) = token(&text).or(said.as_deref()).filter(|_| room.parts.crew.mention.dismissed.as_deref() != Some(text.as_str())) else {
        room.parts.crew.mention.open = None;
        room.parts.crew.mention.ids.clear();
        return None;
    };
    let from = text.len() - typed.len() - usize::from(said.is_none());
    let (kind, typed) = if said.is_some() { (Some(Kind::Threads), typed) } else { parted(typed) };
    let typed = typed.to_owned();
    if kind == Some(Kind::Skills) && room.parts.crew.mention.open.is_none() { crate::clients::load_skills(room, false, cx); }
    let all = offered(room, kind, &typed, cx);
    let names: Vec<String> = all.iter().map(|a| a.name.clone()).collect();
    let mut rows: Vec<One> = { let mut all: Vec<Option<One>> = all.into_iter().map(Some).collect(); search(&typed, &names).into_iter().filter_map(|i| all[i].take()).collect() };
    // Only some of the computer are brought at once, or there would be no end to them.
    rows.truncate(400);
    // The project goes after all that has a name of its own.
    if kind == Some(Kind::Files) || kind.is_none() && typed.chars().count() > 1 {
        for path in project_files(room, &typed, |room| Some(&mut room.parts.crew.mention.files), cx).into_iter().take(if kind.is_some() { MANY } else { SOME }) {
            let id = format!("{DOC}{}", path.display());
            if rows.iter().any(|r| r.id == id) { continue; }
            let up = path.parent().map(|p| crate::typing::git::shortened(p, &bruh_core::process::home())).unwrap_or_default();
            rows.push(One { kind: Kind::Files, id, name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), detail: up, art: Art::Mark(path) });
        }
    }
    // What is found goes by how well it answers, and then the groups say nothing.
    let grouped = typed.is_empty();
    let title: SharedString = kind.map_or(t!("Coincidencias"), Kind::title).into();
    let heads = (0..rows.len()).map(|i| if kind.is_some() || !grouped { (i == 0).then(|| title.clone()) } else { (i == 0 || rows[i - 1].kind != rows[i].kind).then(|| rows[i].kind.title().into()) }).collect();
    let s = &mut room.parts.crew.mention;
    s.ids = rows.iter().map(|r| r.id.clone()).collect();
    let now = text[from..].to_owned();
    let mut light = std::mem::take(&mut s.light);
    if s.open.as_deref() != Some(now.as_str()) { s.open = Some(now); light.first(); }
    let foot = (said.is_none() && kind.is_none_or(|k| k == Kind::Agents)).then(|| (41.0, make(&typed, rows.is_empty(), cx)));
    let empty = match kind { Some(Kind::Pulls) => t!("No hay pull requests abiertas"), Some(Kind::Skills) if room.parts.clients.loading_skills() => t!("Buscando…"), _ => t!("Sin coincidencias") };
    let l = Look::of(cx);
    let card = offer::card(room, from, title, empty.into(), heads, &mut light, foot, |room, i, window, cx| {
        let r = &rows[i];
        let picture = match &r.art {
            Art::Face(tone, client) => div().ml(px(-2.0)).child(face(room, *tone, Mood::Warm, 22.0, Some(*client), window, cx)).into_any_element(),
            Art::Picture(path) => div().size(px(20.0)).flex_none().rounded(px(4.0)).bg(l.ink.opacity(0.08)).child(img(crate::shown::at(path.clone(), 20.0, 20.0)).size_full().rounded(px(4.0)).object_fit(ObjectFit::Cover)).into_any_element(),
            Art::Mark(path) => crate::cards::files::mark(path, 18.0, cx).into_any_element(),
            Art::Sign(icon) => offer::sign(icon, &l),
            Art::There(icon, on) => offer::there(icon, *on, &l),
            Art::Logo => crate::links::logo(&r.name, 20.0, &l).into_any_element(),
        };
        offer::Face { id: format!("mention-{}", r.id).into(), picture, name: r.name.clone().into(), detail: r.detail.clone().into() }
    }, |room, i| std::mem::replace(&mut room.parts.crew.mention.light.at, i) != i, |room, i, window, cx| { room.parts.crew.mention.light.at = i; take(room, window, cx) }, window, cx);
    room.parts.crew.mention.light = light;
    Some(card)
}
/// What was typed is the name of the one that could be made.
fn make(typed: &str, alone: bool, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let new = if alone { crew::handle(typed) } else { String::new() };
    let words = if new.is_empty() { t!("Nuevo agente…").to_owned() } else { tf!("Crear el agente «{new}»…", new = new) };
    crate::feel::stir("mention-new", div().id("mention-new").h(px(30.0)).px(px(8.0)).flex().items_center().gap(px(10.0)).rounded(corner::ROW).cursor_pointer().hover(|s| s.bg(l.ink.opacity(0.06)))
        .child(div().w(px(20.0)).flex_none().flex().justify_center().child(glyph("plus", 15.0, l.soft))).child(div().min_w_0().truncate().text_size(text::BODY).child(words))
        .on_click(cx.listener(move |room, _, window, cx| {
            // The «@» that brought here would be left alone in the message.
            let text = room.fields.text.read(cx).value().to_string();
            if token(&text).is_some_and(|t| parted(t).1.is_empty()) { let rest = crate::typing::suggest::without(&text).to_owned(); room.fields.text.update(cx, |f, cx| f.set_value(rest, window, cx)); }
            room.parts.crew.mention.ids.clear();
            room.create_agent(window, cx);
            let profile = crew::Profile { name: new.clone(), ..Default::default() };
            super::edit(room, profile, window, cx);
        }))).into_any_element()
}

fn take(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let s = &room.parts.crew.mention;
    let Some(id) = s.ids.get(s.light.at).cloned() else { return };
    // What was typed to find it goes, and `put` takes its place.
    let change = |room: &mut Room, put: String, window: &mut Window, cx: &mut Context<Room>| {
        room.body.chimes.play(Chime::Pick);
        let rest = crate::typing::suggest::without(&room.fields.text.read(cx).value()).to_owned();
        room.parts.crew.mention.ids.clear();
        room.fields.write(format!("{rest}{put}"), window, cx);
    };
    if let Some(n) = id.strip_prefix(IMAGE).and_then(|n| n.parse().ok()) {
        change(room, format!("@{} ", crate::typing::images::label(n)), window, cx);
        return cx.notify();
    }
    if let Some(path) = id.strip_prefix(DOC) {
        // Its sheet over the field says it.
        change(room, String::new(), window, cx);
        crate::typing::hand::put(room, std::path::Path::new(path), window, cx);
        return crate::typing::touch::align();
    }
    if let Some(thread) = id.strip_prefix(THREAD) {
        room.parts.crew.mention.ids.clear();
        let text = room.fields.text.read(cx).value().to_string();
        if let Some(text) = crate::typing::linked::chosen(room, &text, thread) { room.body.chimes.play(Chime::Pick); room.fields.write(text, window, cx); }
        crate::typing::touch::align();
        return cx.notify();
    }
    if let Some(key) = id.strip_prefix(TOOL) {
        // Its chip over the field says it.
        change(room, String::new(), window, cx);
        use_tool(room, key, window, cx);
        crate::typing::touch::align();
        return cx.notify();
    }
    // A skill and a pull request are written as they always are, and the field already knows how to paint them.
    if let Some(put) = id.strip_prefix(SKILL).map(|name| format!("/{name} ")).or_else(|| id.strip_prefix(PULL).map(|n| format!("PR #{n} "))) {
        change(room, put, window, cx);
        crate::typing::touch::align();
        return cx.notify();
    }
    let name = if let Some(app) = id.strip_prefix(APP) {
        // A connector goes with the message, as when it is chosen from its page.
        let Some(chosen) = room.desk.connections.connectors().into_iter().find(|c| c.id == app) else { return };
        let name = chosen.name.clone();
        crate::links::choose(room, chosen, window, cx);
        name
    } else if let Some(local) = id.strip_prefix(LOCAL) { local.to_owned() } else if let Some(device) = id.strip_prefix(DEVICE) {
        let Some(name) = devices(room).into_iter().find(|d| d.0 == device).map(|d| d.1) else { return };
        name
    } else {
        let Some(name) = room.desk.read(|s| s.crew.member(&id).map(|m| m.profile.name.clone())) else { return };
        name
    };
    room.body.chimes.play(Chime::Pick);
    let text = chosen(&room.fields.text.read(cx).value(), &name);
    room.parts.crew.mention.ids.clear();
    room.fields.write(text, window, cx);
    crate::typing::touch::align();
    cx.notify();
}
/// The arrows, Tab, Return and Escape, while the panel is there.
pub fn key(room: &mut Room, stroke: &Keystroke, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let m = &stroke.modifiers;
    let text = room.fields.text.read(cx).value().to_string();
    if room.parts.crew.mention.open.is_none() || token(&text).is_none() && crate::typing::linked::typed(room, &text).is_none() || menu::is_open(cx) || crate::typing::picker::is_open(room) || m.platform || m.control || m.alt || m.shift || !room.fields.text.focus_handle(cx).is_focused(window) { return false; }
    let s = &mut room.parts.crew.mention;
    // Offered without «@», Return still sends: the words may be an ordinary sentence. Tab or the arrows choose.
    if stroke.key == "enter" && s.light.at == 0 && token(&text).is_none() { return false; }
    let count = s.ids.len();
    match stroke.key.as_str() {
        "up" if count > 0 => s.light.step(-1),
        "down" if count > 0 => s.light.step(1),
        "tab" | "enter" if count > 0 => take(room, window, cx),
        "escape" => {
            (s.open, s.dismissed) = (None, Some(text.clone()));
            s.ids.clear();
            // «@skills:» was written by the «+» and says nothing by itself.
            if token(&text).is_some_and(|t| parted(t).0.is_some()) { let rest = crate::typing::suggest::without(&text).to_owned(); room.fields.write(rest, window, cx); }
        }
        _ => return false,
    }
    cx.notify();
    true
}

/// A message that names agents goes to them, and «crea un agente…» fills in the form. True when the message was taken.
pub fn send(room: &mut Room, words: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let team: Vec<String> = room.desk.read(|s| s.addressed(room.chat.as_deref(), words));
    if !team.is_empty() {
        let id = match &room.chat { Some(id) => id.clone(), None => { let id = room.desk.start(room.new.clone()); room.chat = Some(id.clone()); id } };
        room.notice = None;
        crate::pulls::field::sent(room, &id, words);
        let files = std::mem::take(&mut room.files);
        let workspace = room.of(|c| c.copy.as_ref().map(|k| k.root.clone()).or_else(|| c.project.clone())).unwrap_or(room.new.project.clone());
        room.desk.assign(&id, words, &team, files, workspace.map(Into::into));
    } else {
        // A whole name typed or pasted by hand chooses its connector too (`resolveTags`).
        if room.parts.links.chosen.is_none() { room.parts.links.chosen = named(words, &room.desk.connections.connectors()); }
        // An app of this computer named in it goes along for the model to know which one.
        if let Some(path) = mentioned_app(room, words) {
            let id = match &room.chat { Some(id) => id.clone(), None => { let id = room.desk.start(room.new.clone()); room.chat = Some(id.clone()); id } };
            room.desk.name_app(&id, words.trim(), &path);
        }
        if !room.files.is_empty() { return false; }
        let offered: Vec<(Client, String)> = super::by_name(super::offered(room));
        let projects: Vec<String> = room.desk.read(|s| s.prefs.projects.clone());
        let Some(profile) = crew::draft(words, &offered, &projects) else { return false };
        super::edit(room, profile, window, cx);
        crate::stage::open(room, crate::stage::Page::Agents, window, cx);
    }
    room.fields.text.update(cx, |f, cx| f.set_value("", window, cx));
    room.list.scroll_to_end();
    cx.notify();
    true
}

#[cfg(test)]
mod tests {
    use super::{Connector, Kind, marks, named, parted, skills, token};
    #[test]
    fn the_skills_are_marked() {
        let one = |name: &str| bruh_core::skills::Skill { name: name.into(), path: String::new(), enabled: true, ..Default::default() };
        let all = [one("mio:revisar"), one("dibujar")];
        assert_eq!(skills("añade y /revisar, por favor", &all), [9..17]);
        assert_eq!(skills("usa /revisar y /dibujar", &all), [4..12, 15..23]);
        assert!(skills("src/revisar", &all).is_empty() && skills("/nada", &all).is_empty());
    }
    #[test]
    fn a_group_is_asked_for_by_its_name() {
        assert_eq!((token("mira @skills:"), token("@archivos:src/ma"), token("@src/ma")), (Some("skills:"), Some("archivos:src/ma"), None));
        assert_eq!((parted("skills:rev"), parted("Archivos:"), parted("devices:mac")), ((Some(Kind::Skills), "rev"), (Some(Kind::Files), ""), (Some(Kind::Devices), "mac")));
        assert_eq!((parted("revisor"), parted("nada:x")), ((None, "revisor"), (None, "nada:x")));
        // What each one writes is what it is known by.
        for k in Kind::ALL { assert_eq!(parted(&format!("{}:", k.word())), (Some(k), "")); }
    }
    #[test]
    fn whole_names_are_marked() {
        let names: Vec<String> = ["Google", "Google Drive", "Gmail"].map(String::from).to_vec();
        let found = |text: &str| marks(text, &names).into_iter().map(|(r, i)| (text[r].to_owned(), i)).collect::<Vec<_>>();
        assert_eq!(found("@google drive y @Gmail, ya"), [("@google drive".to_owned(), 1), ("@Gmail".to_owned(), 2)]);
        assert!(found("ana@gmail.com @Gmailes").is_empty());
    }
    #[test]
    fn a_connector_by_its_whole_name() {
        let all = [Connector::new("a", "Gmail"), Connector::new("b", "Google Drive")];
        let id = |text: &str| named(text, &all).map(|c| c.id);
        assert_eq!([id("busca en @google drive, porfa"), id("@Gmail qué hay")], [Some("b".into()), Some("a".into())]);
        assert_eq!([id("ana@gmail.com"), id("@Gmailes")], [None, None]);
    }
}
