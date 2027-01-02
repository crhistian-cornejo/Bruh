//! What a conversation is. The same words for the window, the files on disk and the phone.
use crate::goal::Goal;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub fn id() -> String { uuid::Uuid::new_v4().to_string() }
pub fn now() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0) }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Client { #[default] Claude, Codex, Devin, Cursor, Grok, Antigravity, Opencode, /** It has no program: Bruh talks to it with the session of the user (`connectors::perplexity`). */ Perplexity }
impl Client {
    /// The ones with a program on this computer.
    pub const ALL: [Client; 7] = [Client::Codex, Client::Claude, Client::Devin, Client::Cursor, Client::Grok, Client::Antigravity, Client::Opencode];
    /// The ones the model picker offers, in its order.
    pub const PICKER: [Client; 7] = [Client::Claude, Client::Codex, Client::Antigravity, Client::Grok, Client::Devin, Client::Perplexity, Client::Opencode];
    pub fn name(self) -> &'static str { match self { Client::Claude => "Claude", Client::Codex => "ChatGPT", Client::Devin => "Devin", Client::Cursor => "Cursor", Client::Grok => "Grok", Client::Antigravity => "Antigravity", Client::Opencode => "OpenCode", Client::Perplexity => "Perplexity" } }
    /// What the user knows its models as.
    pub fn brand(self) -> &'static str { if self == Client::Antigravity { "Gemini" } else { self.name() } }
    /// «/claude», to choose it from the field, and the name of its logo.
    pub fn command(self) -> &'static str { match self { Client::Claude => "claude", Client::Codex => "codex", Client::Devin => "devin", Client::Cursor => "cursor", Client::Grok => "grok", Client::Antigravity => "antigravity", Client::Opencode => "opencode", Client::Perplexity => "perplexity" } }
    pub fn program(self) -> &'static str { match self { Client::Cursor => "cursor-agent", Client::Antigravity => "agy", _ => self.command() } }
    /// Its program, where it is. Cursor also answers to «agent».
    pub fn find(self) -> Option<std::path::PathBuf> { if self == Client::Perplexity { return None; } crate::process::find(self.program()).or_else(|| (self == Client::Cursor).then(|| crate::process::find("agent")).flatten()) }
    /// The official instructions to install it.
    pub fn website(self) -> &'static str {
        match self {
            Client::Opencode => "https://opencode.ai/docs/cli/", Client::Codex => "https://developers.openai.com/codex/cli/", Client::Claude => "https://code.claude.com/docs/en/setup",
            Client::Devin => "https://cli.devin.ai/", Client::Cursor => "https://cursor.com/docs/cli/installation", Client::Antigravity => "https://antigravity.google/docs/install/?tab=cli", Client::Grok => "https://docs.grok.com/build/cli/reference", Client::Perplexity => "https://www.perplexity.ai/",
        }
    }
    fn auth(self) -> &'static [&'static str] { if matches!(self, Client::Claude | Client::Devin) { &["auth"] } else { &[] } }
    /// The order that signs in, in a terminal.
    pub fn sign_in(self) -> Vec<&'static str> { if matches!(self, Client::Claude | Client::Opencode | Client::Devin) { vec!["auth", "login"] } else { vec!["login"] } }
    /// The order that says whether there is a session, without using a model.
    pub fn status(self) -> Vec<&'static str> {
        match self {
            Client::Opencode | Client::Antigravity | Client::Grok => vec!["models"], Client::Codex => vec!["login", "status"],
            _ => self.auth().iter().copied().chain(["status"]).chain((self == Client::Claude).then_some("--text")).collect(),
        }
    }
    /// What it may do in a project.
    pub fn editing(self) -> &'static str {
        match self { Client::Codex | Client::Claude | Client::Antigravity => t!("Edita y ejecuta comandos en su carpeta"), Client::Grok => t!("Edita archivos, sin ejecutar comandos"), Client::Devin => t!("Edita archivos"), Client::Opencode => t!("Edita archivos; solo comandos de consulta"), Client::Cursor => t!("Cursor solo funciona en modo lectura"), Client::Perplexity if cfg!(unix) => t!("Trabaja en tu carpeta con «Acceso total»; si no, en su nube"), Client::Perplexity => t!("Trabaja en su nube: no ve ni cambia tu carpeta") }
    }
    /// It takes what is written while it works, through the unified global steering layer.
    pub fn steers(self) -> bool { self != Client::Perplexity }
    /// It keeps a session of its own to go on with.
    pub fn resumes(self) -> bool { matches!(self, Client::Claude | Client::Codex) }
}
/// Who answers and how hard it thinks. Empty is what the client uses by itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Engine { pub client: Client, pub model: String, pub effort: String }
impl Engine {
    pub fn new(client: Client, model: &str, effort: &str) -> Engine { Engine { client, model: model.into(), effort: effort.into() } }
    pub fn name(&self) -> String { if self.model.is_empty() { self.client.name().into() } else { nice(&self.model) } }
}
/// The names Perplexity gives its models: its ids tell nothing («pplx_asi_glm» is Computer-1). They stay learned after signing out,
/// for the conversations that used them.
static TOLD: std::sync::RwLock<std::collections::BTreeMap<String, String>> = std::sync::RwLock::new(std::collections::BTreeMap::new());
const HOUSE: &str = "pplx_asi_";
/// Learns them from the list of its plan, as `catalog::Lists` keeps it.
pub fn learn(list: &str) {
    let all: Value = serde_json::from_str(list).unwrap_or_default();
    let mut told = TOLD.write().unwrap_or_else(|e| e.into_inner());
    for m in all["models"].as_array().into_iter().flatten() {
        if let (Some(id), Some(label)) = (m["id"].as_str(), m["label"].as_str().filter(|l| !l.is_empty() && !l.starts_with(HOUSE))) { told.insert(id.into(), label.into()); }
    }
}
/// «claude-opus-5-6» is «Opus 5.6» for a person.
pub fn nice(model: &str) -> String {
    if let Some(name) = TOLD.read().unwrap_or_else(|e| e.into_inner()).get(model) { return name.clone(); }
    if model == "pplx_asi_glm" { return "Computer-1".into(); }
    if let Some(rest) = model.strip_prefix(HOUSE) { return nice(&rest.replace('_', "-")); }
    // Its modes choose the model by themselves: how hard they try is no name.
    if matches!(model, "light" | "standard" | "high" | "ultra") { return Client::Perplexity.name().into(); }
    let plain = model.split('[').next().unwrap_or(model);
    // «opencode/deepseek-v4.1-flash-free»: who serves it and at what price is not its name.
    let plain = plain.rsplit('/').next().unwrap_or(plain).trim_end_matches("-free").trim_end_matches(":free").trim_start_matches("claude-");
    // The day a model came out says nothing to the user.
    let plain = plain.rsplit_once('-').filter(|(_, day)| day.len() == 8 && day.bytes().all(|b| b.is_ascii_digit())).map(|(name, _)| name).unwrap_or(plain);
    let mut out = String::new();
    for part in plain.split('-') {
        let number = part.chars().all(|c| c.is_ascii_digit() || c == '.');
        let after = out.chars().last().is_some_and(|c| c.is_ascii_digit());
        if !out.is_empty() { out.push(if number && after { '.' } else { ' ' }); }
        let own = [("gpt", "GPT"), ("swe", "SWE"), ("deepseek", "DeepSeek"), ("glm", "GLM"), ("minimax", "MiniMax")].into_iter().find(|n| n.0 == part);
        if let Some((_, name)) = own { out.push_str(name); } else { let mut c = part.chars(); out.extend(c.next().map(|c| c.to_ascii_uppercase())); out.push_str(c.as_str()); }
    }
    out.replace("GPT ", "GPT-")
}

/// How much it may do by itself: the three of «Permisos», planning first, and only looking.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    /// It only looks.
    Read,
    /// Each change and each command is asked.
    Ask,
    /// It edits and runs commands in its folder; only the dangerous is asked.
    #[default]
    Auto,
    /// Nothing is asked, except what only the user can decide. No sandbox. Only the user chooses it.
    Full,
    /// First the plan, and nothing changes until the user accepts it.
    Plan,
}
impl Access {
    /// The three of the menu.
    pub const LEVELS: [Access; 3] = [Access::Ask, Access::Auto, Access::Full];
    pub fn name(self) -> &'static str { match self { Access::Read => t!("Solo leer"), Access::Ask => t!("Preguntar"), Access::Auto => t!("Automático"), Access::Full => t!("Acceso total"), Access::Plan => t!("Planificar antes") } }
    pub fn help(self) -> &'static str {
        match self {
            Access::Read => t!("Lee y responde, sin cambiar nada"), Access::Ask => t!("Pregunta antes de cada app, cambio y comando"), Access::Auto => t!("Pregunta antes de borrar, enviar, pagar, subir código o salir de la zona segura"),
            Access::Full => t!("Nunca pregunta, salvo antes de pagar. Sin zona segura"), Access::Plan => t!("Te propone un plan y espera tu visto bueno antes de cambiar nada"),
        }
    }
    /// The same in a few words, for a menu.
    pub fn brief(self) -> &'static str {
        match self { Access::Read => t!("Solo lee"), Access::Ask => t!("Pregunta antes de cada cambio"), Access::Auto => t!("Pregunta solo lo delicado"), Access::Full => t!("Pregunta solo antes de pagar"), Access::Plan => t!("Te enseña el plan primero") }
    }
    /// The answer changes nothing.
    pub fn looks(self) -> bool { matches!(self, Access::Read | Access::Plan) }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind { #[default] Tool, Command, Edit, Thinking, Note }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step { pub id: String, pub kind: Kind, pub title: String, pub detail: String, pub output: String, pub running: bool, pub failed: bool, /** The name its client gave the tool, in lower case. */ pub tool: String,
    /// The pages of the internet it looked at: they are what an answer may cite.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub webs: Vec<crate::webs::Web>,
    /// What it saw: captures and pictures, in the order they came.
    #[serde(skip_serializing_if = "Vec::is_empty")] pub pictures: Vec<crate::pictures::Picture>,
    /// When it was first heard of, and when it was told to be over: 0 while it is not, and both 0 in what was saved before they
    /// were kept. A stretch of work says with them how long it took.
    #[serde(skip_serializing_if = "none")] pub began: f64, #[serde(skip_serializing_if = "none")] pub ended: f64,
    /// How much it brought: the lines it read or the places it found. Counted when all of it is at hand, as only the end of what a
    /// tool says is kept; 0 when it is not known.
    #[serde(skip_serializing_if = "nothing")] pub brought: u32,
    /// The lines an edit put and took away, as its client told them; both 0 when it did not.
    #[serde(skip_serializing_if = "nothing")] pub added: u32, #[serde(skip_serializing_if = "nothing")] pub removed: u32,
    /// The code it reads or changes, as it does it. Only while the turn lasts: it is never saved.
    #[serde(skip)] pub code: Option<std::sync::Arc<crate::change::Code>> }
const COMPACTED: &str = "compacted";
fn none(time: &f64) -> bool { *time == 0.0 }
fn nothing(count: &u32) -> bool { *count == 0 }
impl Step {
    /// Its client left room at this point of the work: a line across what it says, with these words. It is a note so that an earlier
    /// Bruh, and a phone, read it as one.
    pub fn compacted(words: String) -> Step { Step { id: id(), kind: Kind::Note, title: words.clone(), detail: words, tool: COMPACTED.into(), ..Step::default() } }
    pub fn is_compacted(&self) -> bool { self.kind == Kind::Note && self.tool == COMPACTED }
    /// Goes to its place among the ones of its turn, with the hour it began and the one it ended.
    pub(crate) fn join(mut self, all: &mut Vec<Step>) {
        let (old, now) = (all.iter_mut().find(|s| s.id == self.id), now());
        self.began = old.as_ref().map(|o| o.began).filter(|t| *t > 0.0).unwrap_or(now);
        self.ended = if self.running { 0.0 } else { old.as_ref().map(|o| o.ended).filter(|t| *t > 0.0).unwrap_or(now) };
        // What Bruh added to it meanwhile (`show_files`) its client does not know.
        if self.pictures.is_empty() && let Some(old) = &old { self.pictures = old.pictures.clone(); }
        match old { Some(old) => *old = self, None => all.push(self) }
    }
    /// Whether it may leave files behind. The ones that only look name files of anyone.
    pub fn makes(&self) -> bool {
        !matches!(self.kind, Kind::Thinking | Kind::Note) && !matches!(self.tool.as_str(), "read" | "view_file" | "read_file" | "ls" | "list_dir" | "list_directory" | "list_files" | "imageview" | "show_files"
            | "grep" | "glob" | "grep_search" | "find_by_name" | "search_files" | "websearch" | "webfetch" | "doc_search" | "doc_read" | "doc_page" | "sheet_fill" | "ask_user" | "request_secret" | "deep_research" | "look_at_screen" | "read_screen" | "read_canvas" | "look_design" | "read_page")
    }
    /// What he is doing with it, in the words of Swift's `Activity`.
    pub fn doing(&self) -> &'static str {
        if matches!(self.kind, Kind::Thinking | Kind::Note) { return mark!("Pensando"); }
        match self.tool.as_str() {
            "bash" | "powershell" | "shell" | "exec_command" | "run_command" | "terminal" | "commandexecution" | "run_shell_command" | "run_terminal_cmd" | "run_terminal_command" => mark!("Ejecutando comandos"),
            "read" | "list_dir" | "imageview" | "view_file" | "read_file" | "show_files" => mark!("Revisando archivos"),
            "glob" | "grep" | "grep_search" | "find_by_name" | "search_files" => mark!("Buscando archivos"),
            "edit" | "multiedit" | "notebookedit" | "edit_file" | "write" | "write_to_file" | "write_file" | "search_replace" | "replace_file_content" | "multi_replace_file_content" => mark!("Editando archivos"),
            "apply_patch" | "filechange" | "change_setting" => mark!("Aplicando cambios"),
            "websearch" | "webfetch" | "web_fetch" | "web_search" | "search_web" | "read_url_content" | "read_page" | "search_site" | "find_media" | "find_images" | "find_papers" | "find_similar" | "search_science" | "get_papers" => mark!("Buscando en la web"),
            "imagegeneration" | "generate_image" | "make_figure" => mark!("Creando"),
            "type_text" | "write_on_screen" => mark!("Escribiendo"),
            // What was saved before the name was kept is told by its kind.
            "" => match self.kind { Kind::Command => mark!("Ejecutando comandos"), Kind::Edit => mark!("Editando archivos"), _ => mark!("Usando herramientas") },
            _ => mark!("Usando herramientas"),
        }
    }
}

/// What a turn did to the files, as two pictures of the folder.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Changes {
    pub folder: String, pub before: String, pub after: String, pub files: Vec<Changed>, pub undone: bool,
    /// Another conversation was working in the same folder, so they may be of either.
    pub mixed: bool,
    /// When someone else worked in the folder meanwhile, which of the new files came out of this turn: only those are handed
    /// over with its answer (`outputs::produced`). Nothing when it was alone, so all of them are its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub made: Option<Vec<String>>,
    /// Files already put back one by one.
    pub back: Vec<String>,
    /// `files` has only what this turn touched itself (`outputs::own_only`), and not all that changed in the folder meanwhile.
    pub own: bool,
}
impl Changes {
    pub fn added(&self) -> u64 { self.files.iter().map(|f| f.added).sum() }
    pub fn removed(&self) -> u64 { self.files.iter().map(|f| f.removed).sum() }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Changed {
    pub path: String, pub added: u64, pub removed: u64,
    /// A, M or D, as in git. Empty in what was saved before it was kept.
    pub kind: String,
}

/// A completed read-only quick exchange answered while a turn was working.
/// Kept on the final answer item so it never pollutes chat history, sidebar authorship, handoff dividers or relay logic.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickNote {
    pub id: String,
    pub question: String,
    pub answer: String,
    pub client: Option<Client>,
    pub model: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub id: String, pub mine: bool, pub text: String, pub created: f64, pub seconds: f64,
    pub client: Option<Client>, pub model: String, pub steps: Vec<Step>, pub failed: bool, pub changes: Option<Changes>,
    /// Bruh wrote it by himself: a goal that goes on, a check to repair, an automation.
    pub auto: bool,
    /// The automation that said it: what it was asked is not in the chat, only what it found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ran: Option<Ran>,
    /// Added while it was working.
    pub steered: bool,
    /// What it had said and done when it read something the user added: the turn goes on under it.
    pub part: bool,
    /// Its client could not go on, out of quota or with no session: what the user said in this turn is still owed an answer (`relay`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub halted: bool,
    /// Bruh closed or fell half way through this turn: it says so, and what was asked is still owed an answer (`desk::flight`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
    /// The user stopped it half way, so it can be gone on with or given to another (`desk::pass`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stopped: bool,
    /// A plan that waits for the user's yes.
    pub plan: bool,
    /// The plan it handed in, whole. `text` ends with it, so that whoever knows nothing of plans reads it too.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub proposal: String,
    /// Copies of what the user attached, in the folder of Bruh.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    /// How each file it handed over was then, with a copy: a later answer may write over it (`versions`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kept: Vec<crate::versions::Kept>,
    /// Social posts (X, Instagram, Facebook) attached by the user.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub posts: Vec<crate::social::Post>,
    /// The connector the user chose with the message, and its answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<crate::connectors::Connector>,
    /// The agent of the user that answered, by name.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub agent: String,
    /// The helpers the model put to work for this answer.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub helpers: Vec<crate::crew::helpers::Record>,
    /// The threads proposed with this answer, and which of them were opened.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub offers: Vec<Offer>,
    /// Read-only quick Q&As answered while this turn was working.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub quick: Vec<QuickNote>,
    /// The piece of another message this one answers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<crate::reply::Reply>,
    /// The emoji on it, one for each who reacted.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reactions: Vec<crate::reply::Reaction>,
    /// The tokens it took: sent, read from the cache and written. All zeros when its client does not count them, or it is from before.
    #[serde(skip_serializing_if = "unspent")]
    pub spent: [u64; 3],
    /// Bruh says here that the conversation was summed up between two turns.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub compacted: bool,
    /// Other conversations that go with this message: the ones the user brought, the one that wrote it or the ones that ended.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<Linked>,
}
fn unspent(n: &[u64; 3]) -> bool { *n == [0; 3] }
impl Item {
    pub fn mine(text: &str) -> Item { Item { id: id(), mine: true, text: text.into(), created: now(), ..Item::default() } }
    pub fn note(text: &str, failed: bool) -> Item { Item { id: id(), text: text.into(), created: now(), failed, ..Item::default() } }
}

/// One run of an automation, or several in a row with nothing to tell.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ran { pub id: String, pub name: String,
    /// How many times in a row it had nothing new. Zero when it tells something.
    pub quiet: u32 }

/// The copy of the project where a conversation works apart.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Copy { pub project: String, pub root: String, pub path: String, pub branch: String, pub from: String, pub start: String,
    /// It was there before, or it is of another conversation: this one works in it and never takes it away.
    pub borrowed: bool,
    /// How its branch was called when its model was told, until it is told the name it has now.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub was: String }

/// The thread each client keeps, and the last thing of the conversation that is in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session { pub client: Client, pub id: String, pub last: String, pub folder: String,
    /// It belongs to the conversation this one came from: the first message makes one of its own.
    pub fork: bool,
    /// Of which account of its client it is, when it is not the usual one: another does not have it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub account: String }

/// How full the head of the model is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Head { pub used: u64, pub window: u64 }
impl Head {
    pub fn clamped_used(&self) -> u64 { if self.window > 0 { self.used.min(self.window) } else { self.used } }
    pub fn part(&self) -> f32 { if self.window == 0 { 0.0 } else { (self.used as f32 / self.window as f32).min(1.0) } }
}

/// Stored summary boundary created by manual or automatic compaction.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Compaction {
    /// Last real item id folded into `summary`. Messages after this id remain verbatim.
    pub up_to: String,
    /// Structured handoff summary used when starting/resuming stateless or switched sessions.
    pub summary: String,
    /// Reported context tokens immediately before compaction.
    pub before: u64,
    /// Reported or estimated context tokens immediately after compaction.
    pub after: u64,
    /// Unix timestamp of compaction.
    pub at: f64,
    /// Whether this compaction ran automatically via autocompact.
    pub auto: bool,
}

/// The way of a change to the pull request.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ship {
    /// The state of git and the pull request, as `git.state` and `pull.view` say them.
    pub git: Value, pub pull: Value,
    pub problem: String,
    /// It repairs the checks and pushes by itself.
    pub fix: bool, pub tries: u32,
    /// The commit whose failure was already sent to repair.
    pub seen: String,
    /// The comments on its lines that were already given to the model, by their id in GitHub: until someone settles them there, they are still open.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub told: Vec<String>,
    /// The commit of the branch whose conflicts were already tried, and the one of the main branch that is being joined while it is tried.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub joined: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub joining: String,
    /// The commit that was said to be ready to merge. With another in the branch, that is no longer known.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ready: String,
    /// What it waits for, in words for the user, while there is nothing it can do by itself.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub waits: String,
    /// What was found and what was done about it, the oldest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<Mend>,
    #[serde(skip)]
    pub busy: String,
}
/// One step of the way to a pull request that can be merged.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mend { pub at: f64, pub what: Mending, /** The checks, the people or the files it is about. */ pub about: String,
    /// What the model read anew and wrote to do it.
    #[serde(skip_serializing_if = "is_zero")]
    pub tokens: u64 }
fn is_zero(n: &u64) -> bool { *n == 0 }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mending { Failed, Asked, Conflict, Fixed, Ready, #[default] #[serde(other)] Stopped }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chat {
    pub id: String, pub title: String, pub project: Option<String>, pub engine: Engine, pub access: Access, pub items: Vec<Item>,
    /// It works in a copy of its own, made with the first message, from the branch in `base` or from what there is.
    pub apart: bool, pub base: String,
    pub copy: Option<Copy>,
    /// Copies of its own it no longer works in and that still hold work.
    pub left: Vec<Copy>,
    pub sessions: Vec<Session>, pub goal: Option<Goal>, pub context: Option<Head>, pub compaction: Option<Compaction>,
    /// What of, when its client says it.
    pub makeup: Option<crate::makeup::Makeup>,
    /// When it was last read into a cache that lasts an hour. None when its client keeps it for less, or does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warm: Option<f64>,
    pub ship: Ship,
    pub created: f64, pub updated: f64,
    /// Where it came from, when it is a fork.
    pub parent: Option<String>,
    /// The ones that got the same message, to compare them.
    pub group: Option<String>,
    pub automation: Option<String>,
    /// When it goes on by itself, because its quota is back.
    pub wake: Option<f64>,
    /// It ended and the user has not looked at it yet.
    pub news: bool,
    /// Its title was given by a model or by the user, so nothing names it again.
    pub named: bool,
    /// It is a question beside another conversation: it is seen in the panel of that one and not in the lists.
    pub aside: Option<Aside>,
    /// The session of the terminal it was brought from. The first message here makes another of its own, and by that one alone it
    /// would be offered again.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub brought: String,
    /// It is a thread of `parent`: it works by itself and what it finds goes back there. A fork has a parent and not this.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub born: Option<Born>,
    /// The project it was found to be about, having begun with none: what is told or offered of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space: Option<Space>,
    /// The conversations it waits for: it goes on by itself once all of them are over.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub awaits: Vec<Linked>,
    /// Its canvas, once it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canvas: Option<Canvas>,
    /// What the user did with the versions of what it made.
    #[serde(skip_serializing_if = "crate::versions::Notes::is_empty")]
    pub versions: crate::versions::Notes,
    /// What was held behind an answer that failed, only on disk: open, it is in the queue of the desk.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<crate::hand::Extra>,
    /// The files that what was taken back had changed and that stayed as they are: its model hears of it, once.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stayed: Vec<String>,
    /// The user closed the line that says it is long and cold (`compact::cold`): it is not told again.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hushed: bool,
    /// It is a group: what is said in it goes to these agents and not to the model of the conversation. `group` was already taken.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub band: Option<Band>,
    /// Active `/swarm` orchestration contract and deterministic limits for this conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swarm: Option<crate::crew::swarm::Swarm>,
    /// Active takeover ownership by a local or remote orchestrator, fenced by `claim_id`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claim: Option<Claim>,
}
/// Ownership of an existing conversation taken over by an orchestrator ("captain"), local or on a linked peer.
/// Releasing locally clears `claim` immediately so any subsequent captain call with the old `claim_id` fails with `claim_released`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Claim {
    pub captain: String,
    pub claim_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub captain_title: String,
    /// Fingerprint of the remote peer that adopted this conversation; `None` for a local captain.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peer: Option<String>,
    /// Human name of the remote peer, when adopted remotely.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub peer_name: String,
    pub since: f64,
}
/// The agents of a group, by their ids, and how it is seen in the lists.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Band {
    pub members: Vec<String>,
    /// The drawing of its cover, by its name. With none, the cover is their faces.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub emblem: String,
    /// The one that answers what names nobody and shares out the work. With none said, the first of them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lead: Option<String>,
    /// All of them answer what names nobody, each on its own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub all: bool,
    /// What the group remembers from one task to the next. The one who answers for it keeps it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub memory: String,
    /// What it is for: each of them is told of it, and nobody works against it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub goal: String,
    /// Every how many minutes it makes a round of what it has pending, with nobody asking (`pace`). 0 is never.
    pub beat: u32,
    /// All of them use the same computer, with its files and its sessions, instead of each one its own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub machine: bool,
}
/// The canvas of a conversation, since when it is turned on in it and whether it is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Canvas { pub board: String, pub since: f64, pub on: bool }
impl Canvas { pub fn new(board: String, on: bool) -> Canvas { Canvas { board, since: now(), on } } }
/// Another conversation seen from this one. Its name is kept: it may be gone by the time this is read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Linked {
    pub id: String, pub title: String, pub role: Role,
    /// Since when it is waited for.
    pub since: f64,
    /// How it ended. None while it is at work.
    pub end: Option<Ended>,
    /// The user does not want to wait for it any longer: it goes on with what there is.
    pub skip: bool,
    /// What it said last and what it changed, once it is over.
    pub report: String, pub files: u64, pub added: u64, pub removed: u64,
}
impl Linked {
    pub fn new(id: &str, title: &str, role: Role) -> Linked { Linked { id: id.into(), title: title.into(), role, ..Linked::default() } }
}
/// `Read`: the user brought it to be known. `Wait`: and to be waited for. `From`: it wrote this message. `Back`: it was waited for, and this is what it left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role { Wait, From, Back, #[default] #[serde(other)] Read }
/// `Stopped` may go on yet; the others are for good.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ended { Well, Badly, Gone, #[default] #[serde(other)] Stopped }
/// `item` is the message it came from, `fresh` whether the bar did not have that folder before, and `no` the ones he does not want here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Space { pub path: String, pub item: String, pub how: Found, pub fresh: bool, pub no: Vec<String> }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Found { /// There is nothing to say any more.
    #[default] Told, /// The user named it, and it works there already.
    Set, /// It was made for what he asked.
    Made, /// The agent looked in it: he is asked.
    Offer }
/// How many of its messages came from its conversation, and what it has to tell it. `heard` once a turn of that one got it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Born { pub from: usize, pub report: String, pub failed: bool, pub heard: bool }
/// A thread the model proposes. `chat` is the conversation it became.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Offer { pub id: String, pub title: String, pub why: String, pub task: String, pub inherit: bool, pub apart: bool, pub chat: Option<String> }
/// The conversation it is beside, and how many of its messages came from there: those are known and not shown.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aside { pub of: String, pub from: usize }
impl Chat {
    /// What was said here, without what it brought from the conversation it is beside.
    pub fn own(&self) -> &[Item] { &self.items[self.aside.as_ref().map_or(0, |a| a.from.min(self.items.len()))..] }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Question { pub id: String, pub text: String, pub options: Vec<(String, String)>, pub many: bool }
/// A key or a password that is asked for: the name its file gets, and how the user reads it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Blank { pub name: String, pub label: String }
/// What the user wrote in one of them. It does not say itself when something is printed.
#[derive(Clone, PartialEq)]
pub struct Hidden(pub String);
impl std::fmt::Debug for Hidden { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("•••") } }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Approval {
    pub id: String, pub chat: String, pub title: String, pub reason: String, pub detail: String, pub questions: Vec<Question>,
    /// It deletes, sends or touches keys. Only the computer itself can say yes.
    pub delicate: bool,
    /// What the button of the yes says, when «Permitir» is not enough, and whether it may be said for good.
    pub yes: String, pub lasting: bool,
    /// The raw name of the MCP tool, as Claude or Codex called it: what is checked without reading the words of the title.
    #[serde(default)]
    pub tool: String,
    /// It asks for something secret: it is written in the card of this computer, and no yes from anywhere else answers it. `detail` is
    /// then the page where the user gets it.
    pub secrets: Vec<Blank>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Answer { Allow, /** From now on too. */ Always, Deny, Chosen(Vec<(String, Vec<String>)>), /** What was written in a card of secrets, by the name of each. */ Secret(Vec<(String, Hidden)>) }

/// How much of the plan is spent.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan { pub windows: Vec<(String, f64, f64)> }

#[cfg(test)]
mod tests {
    #[test]
    fn names_for_people() {
        for (id, name) in [("claude-opus-5-6", "Opus 5.6"), ("claude-haiku-5-5[1m]", "Haiku 5.5"), ("gpt-6.2-sol", "GPT-6.2 Sol"), ("opus", "Opus"), ("opencode/deepseek-v4.1-flash-free", "DeepSeek V4.1 Flash"), ("claude-haiku-4-5-20251001", "Haiku 4.5"),
            ("pplx_asi_glm", "Computer-1"), ("pplx_asi_gpt_6_2_sol", "GPT-6.2 Sol"), ("pplx_asi_opus_5_6", "Opus 5.6"), ("light", "Perplexity")] { assert_eq!(super::nice(id), name); }
        // What its plan says goes before what can be guessed.
        super::learn(r#"{"modes":["light"],"models":[{"id":"pplx_asi_prueba","label":"Uno de Prueba"},{"id":"pplx_asi_mudo_1","label":"pplx_asi_mudo_1"}]}"#);
        assert_eq!((super::nice("pplx_asi_prueba"), super::nice("pplx_asi_mudo_1")), ("Uno de Prueba".into(), "Mudo 1".into()));
    }
}
