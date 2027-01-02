//! What the computer and the phone say to each other. It is the whole of it: what has no word here cannot be asked from a phone.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What this computer understands beyond the first words, told in `State`. A phone only asks for what the number covers, because
/// an `Ask` it does not know is refused whole. 1: replies, reactions and agents. 2: skills, files, the model of a new
/// conversation and the editor of agents. 3: who answers in a conversation. 4: the files an answer changed, their lines and the
/// pictures of a message. 5: where the phone is, when a task of its user needs it. 6: erasing, naming and closing a conversation, and
/// taking a project off the list. 7: what was run and read to answer, with its output, and the files it made. 8: the conversations put away, putting one
/// away and bringing it back, and passing to the task a question that was answered apart. 9: what an agent saw while it worked.
/// 10: the icon of a site. 11: typed link errors, capabilities, per-device health/permit in `State` and requesting access or renewal.
/// 12: computer-to-computer peer links, in-place thread claims with `claim_id` fencing, `linkOrigin`/`linkFence` anti-escalation and 1-click `mint_invite`.
pub const LEVEL: u32 = 12;
/// The conversation of an agent goes by this and its id: it is read, written to, stopped and approved as any other.
pub const AGENT: &str = "agente:";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Working,
    /// It cannot go on until someone answers.
    Needs,
    /// It finished and nobody has looked yet.
    Ready,
    #[default]
    Idle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Changes {
    pub files: u32,
    pub added: u32,
    pub removed: u32,
}

/// One file an answer changed. The path is inside the folder of its project.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Changed {
    pub path: String,
    pub added: u32,
    pub removed: u32,
    /// A, M or D, as in git.
    pub kind: String,
}

/// The answer to `Ask::Changes`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Files {
    pub files: Vec<Changed>,
    /// Files that are not listed.
    pub more: u32,
    /// They were taken back.
    pub undone: bool,
}

/// One line of a file that changed: 0 the same, 1 added, 2 removed, 3 the place where lines are left out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Row {
    pub kind: u8,
    /// Its number before and after; zero where it has none.
    pub old: u32,
    pub new: u32,
    pub text: String,
    /// The piece that changed inside the line, in bytes of `text`; empty when there is none to mark.
    pub mark: Vec<u32>,
}

/// The answer to `Ask::Diff`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Diff {
    pub rows: Vec<Row>,
    /// The file goes on: only its beginning travels.
    pub longer: bool,
    /// Why there are no lines to show.
    pub note: String,
}

/// One thing done to answer: what was run or read, and what came back.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    /// `command`, `edit`, `thinking`, `note` or `tool`.
    pub kind: String,
    pub title: String,
    /// The command, the file or what was asked, with keys covered.
    pub detail: String,
    /// The end of what it said, with keys covered; empty while it runs.
    pub output: String,
    pub running: bool,
    pub failed: bool,
    /// It touches a file that usually holds keys, so neither detail nor output travel.
    pub hidden: bool,
}

/// A file an answer handed over, asked for by its message and its place with `Ask::File`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Made {
    pub item: String,
    pub index: u32,
    pub name: String,
    pub size: u64,
}

/// A non-image file attached to a message (video, audio or document), asked for by its `index` with `Ask::File`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Attachment {
    pub index: u32,
    pub name: String,
    pub size: u64,
    /// `video`, `audio` or `file`.
    pub kind: String,
}

/// The answer to `Ask::Work`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Work {
    /// The message these steps belong to; empty when there is none with any.
    pub item: String,
    pub steps: Vec<Step>,
    /// Older steps that stayed on the computer.
    pub more: u32,
    /// The message whose changed files go with them; empty when none changed any.
    pub changed: String,
    /// The files of the whole conversation, the newest first.
    pub files: Vec<Made>,
}

/// A conversation, as a row of the list.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Talk {
    pub id: String,
    pub title: String,
    pub project: String,
    pub model: String,
    /// Who was chosen to answer in it and how hard it thinks; no client is the computer's own choice.
    pub engine: Engine,
    pub status: Status,
    /// What it is doing now, or how it ended.
    pub line: String,
    /// Seconds since 1970 of the last thing that happened in it.
    pub at: u64,
    pub changes: Option<Changes>,
    /// Something was said in it that the user has not looked at.
    pub news: bool,
    /// It is in «Hechas», by the same rule as the list of the computer.
    pub done: bool,
    /// An automation opened it, and not the user.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auto: bool,
    /// It ended badly and nobody has looked. Its status is still `Ready`, which is what a phone of before knows of.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub failed: bool,
    /// Active takeover ownership on this conversation, when adopted by a local or remote captain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claim: Option<ClaimInfo>,
}

/// Active ownership of a conversation, advertised in `State` so linked peers can display and fence claims.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClaimInfo {
    pub captain: String,
    pub claim_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub captain_title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peer: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub peer_name: String,
}

/// A task that starts by itself. Only to look at: what it is told to do does not travel, and it is changed on the computer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Automation {
    pub id: String,
    pub name: String,
    /// «De lunes a viernes a las 9:00», in the words of the computer.
    pub when: String,
    /// The agent that does it; empty when a conversation does.
    pub agent: String,
    /// The next time it starts, in seconds since 1970; none when paused, or when it waits for something to happen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<u64>,
    /// Off is paused.
    pub on: bool,
    /// The last one did not end well.
    pub failed: bool,
    /// It goes on in the cloud with this computer off.
    pub cloud: bool,
}

/// A conversation that was put away: it is not in the list, and it is whole again when it is brought back.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stored {
    pub id: String,
    pub title: String,
    pub project: String,
    /// Who answered in it, `claude`, `codex`…; empty when nobody did.
    pub client: String,
    /// The beginning of the last thing said in it.
    pub line: String,
    /// When it was put away, in seconds since 1970, and how many messages it has.
    pub at: u64,
    pub messages: u32,
}

/// The answer to `Ask::Archived`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Archive {
    /// The last put away first.
    pub talks: Vec<Stored>,
    /// Those that are not listed.
    pub more: u32,
}

/// A short question answered apart while a task works, without a turn of its own. It is not a message of the conversation.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quick {
    pub id: String,
    /// Empty when it only says that the message it goes with was heard.
    pub question: String,
    pub answer: String,
    /// Who answered; both empty when the computer did by itself.
    pub model: String,
    pub client: String,
    /// It is still being answered, with what there is of it in `answer`.
    pub pending: bool,
}

/// The piece of another message that one answers, already cut to what fits in a couple of lines.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quote {
    /// The message it came from; empty when it is gone.
    pub to: String,
    pub author: String,
    pub text: String,
}

/// An emoji on a message. Without a name it is the user's.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reaction {
    pub by: String,
    pub emoji: String,
}

/// One of the agents of the user, as a row of its own list.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Agent {
    /// Already with `AGENT` in front: it is the name of its conversation.
    pub id: String,
    pub name: String,
    /// The number of its colour, and the seven colours of its face as 0xRRGGBB, so that no phone has to work them out. Over the first,
    /// in its highest byte, goes the number of its silhouette, or none from a computer of before.
    pub tone: u32,
    pub colors: Vec<u32>,
    /// What it is for, in the user's words.
    pub role: String,
    pub model: String,
    /// Who it answers with, `claude`, `codex`…: the phone draws its mark. Empty from a computer of before.
    pub client: String,
    /// What it is set to answer with.
    pub engine: Engine,
    pub status: Status,
    pub line: String,
    pub at: u64,
    /// The sound chosen for it on the computer; empty is the one of its colour.
    pub sound: String,
    pub spent: Spending,
    /// The last answer's contribution, with no filenames.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changes: Option<Changes>,
}

/// A capture or a picture an agent saw with its tools, asked for by its place with `Ask::Sight`. Its size goes with it, so that
/// its room is made before it comes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sight {
    /// The same while it works and once it has ended.
    pub id: String,
    pub wide: u32,
    pub high: u32,
    /// The step that saw it, by its place in `steps`.
    pub step: u32,
}

/// Something a step brought: «286 líneas», «+12». `tone` is `good`, `bad` or nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Remark {
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tone: String,
}
/// A step as its row tells it, or several pages read at once.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stride {
    pub id: String,
    /// `think`, `note`, `search`, `read`, `edit`, `run`, `look`, `web`, `pages`, `skill`, or another name with a sign of its own.
    pub kind: String,
    pub name: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub meta: Vec<Remark>,
    /// Its name is a command as it was typed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub typed: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub running: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub failed: bool,
    /// The sites it found or read, by name; the icon of each is asked for with `Ask::Site`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<String>,
    /// What it saw, by the `id` of each `Sight` of its message.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sights: Vec<String>,
}
/// A piece of an answer, in order: something said, or what was done until something else was said.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stretch {
    /// The same while it works and once it has ended.
    pub id: String,
    /// What was said; with it, nothing of what follows.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub words: String,
    /// All of it in one line. At work, what it is doing, or nothing when the line of the conversation says it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub told: String,
    /// How many steps there were, thoughts aside, and how many of its rows did not travel.
    pub count: u32,
    #[serde(skip_serializing_if = "none")]
    pub more: u32,
    pub strides: Vec<Stride>,
    /// It is what is being done now, since then; `whole` when the computer shows every step and not only what is seen.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub live: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub whole: bool,
    pub since: u64,
    /// Once over: seconds, «2 errores», and the lines it put and took away.
    #[serde(skip_serializing_if = "none")]
    pub took: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub errors: String,
    #[serde(skip_serializing_if = "none")]
    pub added: u32,
    #[serde(skip_serializing_if = "none")]
    pub removed: u32,
}
fn none(count: &u32) -> bool {
    *count == 0
}

/// One message.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub id: String,
    pub mine: bool,
    pub text: String,
    pub model: String,
    /// The client that said it, `claude`, `codex`…; empty for what the user says.
    pub client: String,
    pub at: u64,
    pub steps: Vec<String>,
    pub changes: Option<Changes>,
    pub failed: bool,
    /// The agent that said it, by name.
    pub agent: String,
    pub reply: Option<Quote>,
    pub reactions: Vec<Reaction>,
    /// Said while it works, and not read yet.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub waiting: bool,
    /// The names of the pictures that go with it, each asked for by its place with `Ask::Picture`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<String>,
    /// Videos, audio and documents that go with it, each asked for by its `index` with `Ask::File`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<Attachment>,
    /// In an answer, what was asked and answered apart while it was being made; in one that waits, that it was heard.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub quick: Vec<Quick>,
    /// What was seen to answer, in the order it came.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sights: Vec<Sight>,
    /// What was said and done to answer, in order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Stretch>,
    /// The words that close it, when some of `text` was already said in `parts`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rest: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Todo {
    pub text: String,
    pub done: bool,
    /// The one in hand.
    pub now: bool,
}

/// A conversation from the inside.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    pub id: String,
    pub items: Vec<Item>,
    pub todos: Vec<Todo>,
    /// What is being written, not yet a message.
    pub draft: String,
    /// The part of `draft` that was not said yet in the `parts` of the turn at work, when some of it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rest: Option<String>,
    /// What is asked and answered apart while it works. When the task ends it goes with its answer.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub quick: Vec<Quick>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub label: String,
    pub detail: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Question {
    pub text: String,
    pub choices: Vec<Choice>,
    /// More than one choice at a time.
    pub several: bool,
}

/// Something that waits for a yes or a no, or a question of the model when `questions` is not empty.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Approval {
    pub id: String,
    /// The conversation it stops.
    #[serde(default)]
    pub talk: String,
    pub title: String,
    #[serde(default)]
    pub who: String,
    /// The exact command or text. Never shortened: one decides on what it says.
    #[serde(default)]
    pub detail: String,
    /// It can destroy or send something: the phone says so before it is allowed. A desk that forgets to say it gets the careful
    /// answer.
    #[serde(default = "yes")]
    pub delicate: bool,
    #[serde(default)]
    pub questions: Vec<Question>,
    /// The app it is about, as its logo is named (`gmail`); empty when it is about none.
    #[serde(default)]
    pub app: String,
    /// What the button of the yes says when allowing is not the word, «Eliminar»; empty is the usual one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub yes: String,
}
fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Usage {
    pub name: String,
    /// «5 horas», «Semana».
    pub span: String,
    /// From 0 to 1.
    pub used: f32,
    pub resets: Option<u64>,
    /// The subscription, «Max», when the computer has read it.
    pub plan: String,
    /// How long the window lasts; zero when it is not known.
    pub minutes: u32,
}

/// A folder where a task can start. Its path stays in the computer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub id: String,
    pub name: String,
}

/// A run is identified separately from its conversation: one agent can answer many routines there.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutomationRun {
    pub id: String, pub routine: String, pub talk: String, pub at: f64,
    pub working: bool, pub failed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Github { pub repo: String, pub at: u64, pub pulls: Vec<Review>, pub issues: Vec<Review> }

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Review { pub number: u64, pub title: String, pub asked: bool }

/// Everything the phone shows without opening a conversation.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub name: String,
    pub version: String,
    pub talks: Vec<Talk>,
    pub approvals: Vec<Approval>,
    pub usage: Vec<Usage>,
    pub projects: Vec<Project>,
    /// Where the computer answers now. The host fills it in, and the phone keeps it for the next time.
    pub addresses: Vec<String>,
    pub agents: Vec<Agent>,
    /// `LEVEL` of the computer, filled in by the host; zero is one from before.
    pub level: u32,
    /// What a new conversation starts with, and the client that answers when nothing is chosen.
    pub engine: Engine,
    pub auto: String,
    /// Nobody is at the computer: its screen is locked or it has not been touched for a while. A phone that only wants to be
    /// told then reads it.
    pub away: bool,
    /// The colours of the backdrop chosen on the computer, so that the phone is painted with them. None with the plain panel or
    /// a picture, and from a computer of before.
    pub theme: Option<Theme>,
    /// A task of a conversation needs to know where the user is, and the user wrote from a phone: the phone that wrote answers with
    /// `Ask::Here`. Said again in every `State` until it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locate: Option<Locate>,
    /// What plays on the computer; none in silence, and from a computer of before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tune: Option<Tune>,
    /// What the user has asked for since midnight on the computer; none when nothing, and from a computer of before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub today: Option<Day>,
    /// What starts by itself on the computer; none from a computer of before.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub automations: Vec<Automation>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<AutomationRun>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub github: Option<Github>,
    /// Who is at work, as the notch of the computer tells it; none when nobody is, and from a computer of before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round: Option<Round>,
    /// What this host supports beyond the numbered protocol level; empty from a computer of before.
    #[serde(default, skip_serializing_if = "Capabilities::is_empty")]
    pub capabilities: Capabilities,
    /// This phone's current access, expiry and health on the computer; none from a computer of before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permit: Option<Permit>,
}

/// Machine-readable reason why a link operation cannot proceed, used for one-click recovery UI and fencing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// No pairing exists or this device was revoked on the computer.
    LinkMissing,
    /// The pairing window ran out and must be renewed on the computer.
    LinkExpired,
    /// The device is paired, but its access level is lower than what the action requires.
    LinkAccess,
    /// Blocked by anti-escalation (`linkFence`) or missing peer capability.
    CapabilityDenied,
    /// The target thread was detached locally or holds a different `claim_id`.
    ClaimReleased,
}

/// Whether a paired endpoint is a mobile device or another Bruh computer/server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceKind {
    #[default]
    Phone,
    Computer,
}
impl DeviceKind {
    pub fn is_phone(&self) -> bool {
        matches!(self, Self::Phone)
    }
}

/// Authenticated caller context passed to `Desk::answer_from` to enforce `linkOrigin` / `linkFence` and access ceilings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    pub device_id: String,
    pub device_name: String,
    pub kind: DeviceKind,
    pub access: Access,
    /// Always true for requests arriving over a remote link: prevents pivoting into outbound links on this machine.
    pub fenced: bool,
}

/// Traffic-light health of a paired device's access.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Health {
    /// Connected now and not close to expiring.
    Online,
    /// Valid access, not connected right now.
    #[default]
    Idle,
    /// Valid for now, but close to expiring and worth renewing.
    Expiring,
    /// Expired and refused until renewed on the computer.
    Expired,
}

/// Feature flags advertised by the host in `State` so clients can gate recovery and multi-machine UX cleanly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Capabilities {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub typed_errors: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub access_request: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub link_health: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub peer_link: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub captain_claims: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub link_fence: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub mint_invite: bool,
}
impl Capabilities {
    pub const CURRENT: Self = Self {
        typed_errors: true,
        access_request: true,
        link_health: true,
        peer_link: true,
        captain_claims: true,
        link_fence: true,
        mint_invite: true,
    };
    pub fn is_empty(&self) -> bool {
        !self.typed_errors
            && !self.access_request
            && !self.link_health
            && !self.peer_link
            && !self.captain_claims
            && !self.link_fence
            && !self.mint_invite
    }
}

/// A paired device's own access, expiry and health as told in `State`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Permit {
    pub access: Access,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<u64>,
    #[serde(skip_serializing_if = "is_zero")]
    pub days: u32,
    pub health: Health,
}
fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// The conversations, agents and helpers at work, from the first that began until the last one ends. Who ends stays in its place.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Round {
    pub jobs: Vec<Job>,
    /// When the first began, and when the last one ended or zero, in seconds since 1970.
    pub began: u64,
    pub over: u64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Job {
    pub id: String,
    /// The conversation a touch opens: the one of a helper is that of who launched it.
    pub talk: String,
    pub title: String,
    /// «Claude · tienda-web».
    pub place: String,
    /// `claude`, `codex`…: the phone draws its mark.
    pub client: String,
    /// `Ready` is that it ended.
    pub status: Status,
    pub failed: bool,
    /// How much of its list is done, from 0 to 1; none for who keeps no list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub share: Option<f32>,
}

/// A day in a few figures: the messages sent, in how many conversations, the project that took most of them, and the work:
/// the model that answered most, with its client for the mark, and how long the answers took together.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Day {
    pub sent: u32,
    pub talks: u32,
    pub project: String,
    pub model: String,
    pub client: String,
    pub seconds: u32,
}

/// The song of the computer. It says when it began and not where it is, so that it only changes when the song does.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tune {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// While it plays, when its first second was, in seconds since 1970.
    pub began: f64,
    /// Paused, the second it stopped at.
    pub at: f64,
    /// Zero when the player does not say it.
    pub duration: f64,
    /// Beats per minute, or zero: only while the computer listens to it.
    pub tempo: u32,
    /// Two colours of its cover, as 0xRRGGBB.
    pub colors: [u32; 2],
}
impl Tune {
    /// The same moment of the same song, but for what a clock drifts and a tempo wavers.
    pub fn like(&self, other: &Tune) -> bool {
        self.title == other.title && self.artist == other.artist && self.playing == other.playing && self.colors == other.colors && (self.duration - other.duration).abs() < 1.0
            && if self.playing { (self.began - other.began).abs() < 1.5 } else { (self.at - other.at).abs() < 1.0 } && self.tempo.abs_diff(other.tempo) < 4
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Locate {
    pub id: String,
    pub talk: String,
}

/// A backdrop by day and by night: the phone follows its own appearance, whatever the computer is set to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub light: Tone,
    pub dark: Tone,
}

/// Each as 0xRRGGBB, or nothing to keep the phone's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tone {
    pub accent: Option<u32>,
    pub ground: Option<u32>,
}

/// What an agent's tasks spent in tokens, as the card of the computer draws it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spending {
    /// The last tasks, the newest at the end. With `now` the last one is the task at work.
    pub bars: Vec<u64>,
    /// How many tasks ended, and what all of them spent, with the one at work.
    pub tasks: u32,
    pub total: u64,
    pub now: bool,
}

/// A thing to pick: what travels back and what is read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Named {
    pub id: String,
    pub name: String,
}

/// A model of one of the computer's clients, with how hard it can think.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub levels: Vec<Named>,
    /// What it is for, in a word or two, as the picker of the computer says it.
    pub about: String,
    /// The effort it starts with when the one there was is not among its own and it has no «high».
    pub preferred: String,
}

/// A client of the computer and its models.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Family {
    pub id: String,
    pub name: String,
    pub models: Vec<Model>,
}

/// Who answers and how hard it thinks; all empty is what the computer chooses by itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Engine {
    pub client: String,
    pub model: String,
    pub effort: String,
}

/// What a new conversation and an agent can be set with. It is asked for when a screen needs it, never pushed.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub families: Vec<Family>,
    /// What a new conversation starts with.
    pub engine: Engine,
    /// The apps the user connected, which «@» and an agent can name.
    pub connectors: Vec<String>,
    /// The apps whose logo goes by another name than theirs: «ElevenLabs MCP» is `elevenlabs`.
    pub keys: std::collections::BTreeMap<String, String>,
    /// For the apps the computer brings no logo of, the icon of the one installed there: a PNG in base64, by the same name.
    pub icons: std::collections::BTreeMap<String, String>,
    /// The sounds an agent can end with.
    pub sounds: Vec<Named>,
    /// The silhouettes and the colours an agent can be given.
    pub shapes: Vec<Named>,
    pub skins: Vec<Skin>,
}

/// A colour an agent can be given, with the seven of its face.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Skin {
    pub id: String,
    pub name: String,
    pub colors: Vec<u32>,
}

/// An agent as its editor shows it, the same things the computer's editor changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sheet {
    /// `agente:…`; empty to make a new one.
    pub id: String,
    pub name: String,
    pub role: String,
    pub soul: String,
    pub client: String,
    pub model: String,
    pub effort: String,
    /// The place of a project in the list; empty for the one of the chat, `*` for a folder of its own, which only the computer
    /// can choose and which stays as it is.
    pub folder: String,
    pub folder_name: String,
    pub can_edit: bool,
    /// The key of a sound; empty is its own.
    pub sound: String,
    /// The apps it may use; nothing means that its role decides.
    pub apps: Option<Vec<String>>,
    pub all_apps: bool,
    /// Its face, as in `Agent`.
    pub tone: u32,
    pub colors: Vec<u32>,
    /// The silhouette and the colour chosen for it: empty are those of its tone, and nothing is said by who does not know of them.
    pub shape: Option<String>,
    pub skin: Option<String>,
}
impl Default for Sheet {
    fn default() -> Self {
        let text = String::new;
        Self { id: text(), name: text(), role: text(), soul: text(), client: "claude".into(), model: text(), effort: text(), folder: text(), folder_name: text(), can_edit: true, sound: text(), apps: None, all_apps: false, tone: 0, colors: vec![], shape: None, skin: None }
    }
}

/// A skill that «/» offers, with where it comes from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Skill {
    pub name: String,
    pub detail: String,
}

/// What the phone asks for. A desk receives it as JSON with these same names: `{"op":"send","talk":"…","text":"…"}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
pub enum Ask {
    /// Answered with a `State`.
    State,
    /// Answered with a `Page`.
    Page { talk: String },
    /// The user has seen how it ended.
    Seen { talk: String },
    /// `reply` is the id of the message being answered. It is left out when there is none, as an older computer expects.
    /// `claim_id` optionally fences remote captain sends so a locally detached thread is never interrupted.
    Send {
        talk: String,
        text: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        reply: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        claim_id: String,
    },
    /// Answered with `{"talk": id}`. Without a project it starts with no folder, and without a client with what the computer
    /// has chosen. What is left empty is not said, as an older computer expects.
    New {
        #[serde(default)]
        project: String,
        text: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        client: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        model: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        effort: String,
    },
    Stop {
        talk: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        claim_id: String,
    },
    /// Who answers from now on in a conversation, or an agent always; all empty gives the choice back. Level 3.
    Engine {
        talk: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        client: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        model: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        effort: String,
    },
    /// The user's emoji on a message: the one it should have, or none with an empty one. Said this way it can be said twice.
    React { talk: String, item: String, emoji: String },
    /// `yes` is only for this once. `choices` answers the questions, in order.
    Answer {
        approval: String,
        yes: bool,
        #[serde(default)]
        choices: Vec<Vec<String>>,
    },
    // From here on, only a computer of level 2 understands.
    /// Answered with a `Setup`.
    Setup,
    /// Answered with `{"skills": [Skill]}`.
    Skills,
    /// The files of a project, or of the conversation's folder, that hold the words: `{"files": [path]}`.
    Files {
        #[serde(default)]
        talk: String,
        #[serde(default)]
        project: String,
        #[serde(default)]
        query: String,
    },
    /// The `Sheet` of an agent.
    Sheet { id: String },
    /// Makes the agent, or changes it: `{"agent": id}`.
    Save { agent: Sheet },
    /// Takes the agent away, with its chat.
    Remove { id: String },
    // From here on, only a computer of level 4 understands.
    /// The `Files` an answer changed; without an item, of the last answer of the conversation.
    Changes {
        talk: String,
        #[serde(default)]
        item: String,
    },
    /// The `Diff` of one of those files; `whole` leaves nothing out.
    Diff {
        talk: String,
        #[serde(default)]
        item: String,
        path: String,
        #[serde(default)]
        whole: bool,
    },
    /// One picture of a message: `{"data": base64}`.
    Picture {
        talk: String,
        item: String,
        #[serde(default)]
        index: u32,
    },
    // From here on, only a computer of level 5 understands.
    /// Where this phone is, answering a `Locate`: degrees and meters, or that the user does not want to say it.
    Here {
        id: String,
        #[serde(default)]
        lat: f64,
        #[serde(default)]
        lon: f64,
        #[serde(default)]
        accuracy: f64,
        #[serde(default)]
        refused: bool,
    },
    // From here on, only a computer of level 6 understands.
    /// Erases a conversation: `{"kept": 0}`. With work in its copy that is nowhere else it stays, `{"kept": 1}`, until it is asked
    /// for with `force`.
    Erase {
        talk: String,
        #[serde(default)]
        force: bool,
    },
    Rename { talk: String, title: String },
    /// Marks it as done, or brings it back.
    Close { talk: String, done: bool },
    /// Takes a project off the list of Bruh; its folder is never touched. With `erase` its conversations go too, and `kept` says how
    /// many stayed, as in `Erase`: with any, the project stays as well. A project is asked for by its place, which moves, so its name
    /// goes with it and both have to agree.
    Unlink {
        project: String,
        name: String,
        #[serde(default)]
        erase: bool,
        #[serde(default)]
        force: bool,
    },
    // From here on, only a computer of level 7 understands.
    /// The `Work` of an answer; without an item, of the one in hand or of the last with any.
    Work {
        talk: String,
        #[serde(default)]
        item: String,
    },
    /// One of the files of a `Work`: `{"data": base64}`.
    File {
        talk: String,
        item: String,
        #[serde(default)]
        index: u32,
    },
    // From here on, only a computer of level 8 understands.
    /// Answered with an `Archive`. One of them is erased with `Erase`, as any other.
    Archived,
    /// Puts a conversation away: `{"kept": 0}`, or `{"kept": 1}` as in `Erase`, because its copy does not go with it.
    Archive {
        talk: String,
        #[serde(default)]
        force: bool,
    },
    /// Brings one back to the list: `{"talk": id}`.
    Restore { id: String },
    /// A question that was answered apart goes into the task after all.
    Promote { talk: String, id: String },
    // From here on, only a computer of level 9 understands.
    /// One `Sight` of an answer, or of the one in hand, by its name: `{"data": base64}`. No side is longer than `side` pixels, so
    /// that away from home it does not wait for what cannot be seen; zero is the picture as it is.
    Sight {
        talk: String,
        item: String,
        id: String,
        #[serde(default)]
        side: u32,
    },
    // From here on, only a computer of level 10 understands.
    /// The icon of a site named in a `Stride` of that conversation: `{"data": base64}`, empty when it has none.
    Site { talk: String, site: String },
    // From here on, only a computer of level 11 understands.
    /// Asks the computer to raise this phone's access or renew an expired lease. Never grants access on its own.
    #[serde(rename = "request_access")]
    RequestAccess {
        #[serde(default)]
        access: Access,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        reason: String,
    },
    // From here on, only a computer of level 12 understands.
    /// Adopts an existing conversation in place under `claim_id` on behalf of a captain on a linked peer.
    Claim {
        talk: String,
        captain: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        captain_title: String,
        claim_id: String,
    },
    /// Releases a previously claimed conversation, fenced by `claim_id`.
    Release {
        talk: String,
        claim_id: String,
    },
    /// Mints a single-use pairing code on this host from an already-authenticated `Access::All` computer peer (1-click linking).
    /// Refused with `capability_denied` if requested by a phone, lower-privilege link, or from a fenced agent turn.
    #[serde(rename = "mint_invite")]
    MintInvite {
        #[serde(default)]
        kind: DeviceKind,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        from_agent: bool,
    },
}
impl Ask {
    /// The access it takes. Whatever is not in one of these lists is refused to every phone, so a new `Ask` does nothing until
    /// somebody decides who may ask for it; the tests complain of one that was forgotten.
    pub fn needs(&self) -> Option<Access> {
        // `Seen` is what looking does: every phone says it by itself a moment after a conversation is opened.
        if matches!(self, Self::State | Self::Page { .. } | Self::Seen { .. } | Self::Setup | Self::Sheet { .. } | Self::Changes { .. } | Self::Diff { .. } | Self::Picture { .. } | Self::Work { .. } | Self::File { .. } | Self::Sight { .. } | Self::Site { .. } | Self::Archived | Self::RequestAccess { .. }) {
            return Some(Access::View);
        }
        // `Skills` and `Files` only read, but they are for writing: one looks through a whole project, not through what was said.
        if matches!(self, Self::Send { .. } | Self::New { .. } | Self::Stop { .. } | Self::React { .. } | Self::Here { .. } | Self::Skills | Self::Files { .. } | Self::Promote { .. } | Self::Claim { .. } | Self::Release { .. }) {
            return Some(Access::Write);
        }
        if matches!(self, Self::Answer { .. } | Self::Engine { .. } | Self::Save { .. } | Self::Remove { .. } | Self::Erase { .. } | Self::Rename { .. } | Self::Close { .. } | Self::Unlink { .. } | Self::Archive { .. } | Self::Restore { .. } | Self::MintInvite { .. }) {
            return Some(Access::All);
        }
        None
    }
    /// Only looks, and its answer is heavy: asked twice it is simply read twice, and nothing of it is kept in memory.
    pub(crate) fn heavy(&self) -> bool {
        matches!(self, Self::Changes { .. } | Self::Diff { .. } | Self::Picture { .. } | Self::Work { .. } | Self::File { .. } | Self::Sight { .. } | Self::Site { .. } | Self::Archived)
    }
}

/// What the desk tells the host as things change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Update {
    State(State),
    Page(Page),
}

/// What a phone may do. Each one can do what those before it can.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", from = "String")]
pub enum Access {
    View,
    /// And say things, start conversations and stop them. A phone that has just been paired has this one.
    Write,
    /// And answer what a model asks leave for, and change how things are set. The phones from before there were levels have this
    /// one, which is why it is what a list without the word means.
    #[default]
    All,
}
impl Access {
    pub const EACH: [Self; 3] = [Self::View, Self::Write, Self::All];
    pub fn key(self) -> &'static str {
        match self {
            Self::View => "view",
            Self::Write => "write",
            Self::All => "all",
        }
    }
}
impl From<String> for Access {
    /// A word of a later version is taken for the least: failing would lose the whole list, and the key of the computer with it.
    fn from(key: String) -> Self {
        Self::EACH.into_iter().find(|access| access.key() == key).unwrap_or(Self::View)
    }
}

/// A phone or peer computer that can come in.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Device {
    /// The fingerprint of its key.
    pub id: String,
    pub name: String,
    /// Phone by default for backward compatibility with saved `movil.json` files.
    #[serde(skip_serializing_if = "DeviceKind::is_phone")]
    pub kind: DeviceKind,
    pub since: u64,
    pub seen: u64,
    /// Last reported by the phone. Earlier versions do not report it.
    pub notices: Option<bool>,
    pub access: Access,
    /// When it stops being good, in seconds since 1970; none is never.
    pub until: Option<u64>,
    /// The days it was lent for, which is what was chosen; zero is always.
    pub days: u32,
}
/// Why a paired device was refused on the host, with both the human message and the typed recovery code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Denied {
    pub code: Reason,
    pub error: String,
    pub needed: Option<Access>,
}
impl Denied {
    pub fn missing() -> Self {
        Self { code: Reason::LinkMissing, error: t!("Este teléfono no puede pedir eso.").into(), needed: None }
    }
    pub fn into_wire(self, typed: bool) -> WireErr {
        if typed {
            WireErr::Typed { error: self.error, code: self.code, needed: self.needed }
        } else {
            WireErr::Plain(self.error)
        }
    }
}

impl Device {
    /// Warn a day before a multi-day lease ends, or six hours before a one-day lease ends.
    pub const SOON: u64 = 24 * 60 * 60;
    pub const SOON_DAY: u64 = 6 * 60 * 60;

    /// Good for these days from now, or for always with zero.
    pub fn lend(&mut self, days: u32) {
        self.days = days;
        self.until = (days > 0).then(|| crate::now() + u64::from(days) * 24 * 60 * 60);
    }
    pub fn over(&self, now: u64) -> bool {
        self.until.is_some_and(|until| until <= now)
    }
    /// Still valid, but close enough to expiry that the UI should highlight renewal.
    pub fn expiring(&self, now: u64) -> bool {
        let Some(until) = self.until else { return false };
        if until <= now {
            return false;
        }
        let window = if self.days == 1 { Self::SOON_DAY } else { Self::SOON };
        until - now <= window
    }
    /// Seconds remaining until expiry, `Some(0)` if expired, or `None` when permanent.
    pub fn remaining(&self, now: u64) -> Option<u64> {
        self.until.map(|until| until.saturating_sub(now))
    }
    pub fn health(&self, connected: bool, now: u64) -> Health {
        if self.over(now) {
            Health::Expired
        } else if self.expiring(now) {
            Health::Expiring
        } else if connected {
            Health::Online
        } else {
            Health::Idle
        }
    }
    pub fn permit(&self, connected: bool, now: u64) -> Permit {
        Permit { access: self.access, until: self.until, days: self.days, health: self.health(connected, now) }
    }
    /// Whether it may do what takes this access, or why not with a typed recovery reason. `None` is something nobody may ask for.
    pub(crate) fn check(&self, needs: Option<Access>, now: u64) -> Result<(), Denied> {
        if self.over(now) {
            return Err(Denied {
                code: Reason::LinkExpired,
                error: t!("El acceso de este teléfono caducó. Renuévalo en los ajustes del ordenador.").into(),
                needed: needs,
            });
        }
        match needs {
            Some(needs) if needs <= self.access => Ok(()),
            Some(needs) if self.access == Access::View => Err(Denied {
                code: Reason::LinkAccess,
                error: t!("Este teléfono solo puede ver. Se cambia en los ajustes del ordenador.").into(),
                needed: Some(needs),
            }),
            Some(needs) => Err(Denied {
                code: Reason::LinkAccess,
                error: t!("Este teléfono no puede aprobar ni cambiar ajustes. Se cambia en los ajustes del ordenador.").into(),
                needed: Some(needs),
            }),
            None => Err(Denied {
                code: Reason::LinkAccess,
                error: t!("Este teléfono no puede pedir eso.").into(),
                needed: None,
            }),
        }
    }
    /// Whether it may do what takes this access, or why not in words for the phone.
    #[allow(dead_code)]
    pub(crate) fn may(&self, needs: Option<Access>, now: u64) -> Result<(), String> {
        self.check(needs, now).map_err(|denied| denied.error)
    }
}

/// A page as it travels: only the messages that changed since the last time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Patch {
    pub id: String,
    pub order: Vec<String>,
    pub items: Vec<Item>,
    pub todos: Vec<Todo>,
    pub draft: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<String>,
    /// Always whole: they are few and short, and one that ended has to go.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quick: Vec<Quick>,
}
impl Patch {
    pub fn between(old: Option<&Page>, new: &Page) -> Self {
        let known: BTreeMap<&str, &Item> = old.iter().flat_map(|page| &page.items).map(|item| (item.id.as_str(), item)).collect();
        Self {
            id: new.id.clone(),
            order: new.items.iter().map(|item| item.id.clone()).collect(),
            items: new.items.iter().filter(|item| known.get(item.id.as_str()) != Some(item)).cloned().collect(),
            todos: new.todos.clone(),
            draft: new.draft.clone(),
            rest: new.rest.clone(),
            quick: new.quick.clone(),
        }
    }
    pub fn apply(self, page: &mut Page) {
        let mut known: BTreeMap<String, Item> = std::mem::take(&mut page.items).into_iter().chain(self.items).map(|item| (item.id.clone(), item)).collect();
        *page = Page { id: self.id, items: self.order.iter().filter_map(|id| known.remove(id)).collect(), todos: self.todos, draft: self.draft, rest: self.rest, quick: self.quick };
    }
}

/// What opens each stream from the phone.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Letter {
    /// Only with the key of a code, and only this.
    Pair {
        certificate: String,
        proof: String,
        name: String,
        #[serde(default, skip_serializing_if = "DeviceKind::is_phone")]
        kind: DeviceKind,
    },
    /// `id` is the same if it has to be sent again, so nothing is done twice.
    Ask {
        id: String,
        ask: Ask,
        /// Opts in to structured link errors (`WireErr::Typed`); older phones omit this and receive plain strings.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        typed: bool,
    },
    /// Stays open and tells what changes: the list or, with a conversation, its page.
    Watch {
        talk: Option<String>,
        notices: Option<bool>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        typed: bool,
    },
}
impl Letter {
    /// The access it takes, as `Ask::needs`.
    pub fn needs(&self) -> Option<Access> {
        match self {
            Self::Ask { ask, .. } => ask.needs(),
            Self::Watch { .. } => Some(Access::View),
            Self::Pair { .. } => None,
        }
    }
    pub fn typed(&self) -> bool {
        match self {
            Self::Ask { typed, .. } | Self::Watch { typed, .. } => *typed,
            Self::Pair { .. } => false,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum News {
    State(State),
    Page(Patch),
    /// Still here.
    Beat,
}
/// Error on the wire: either a plain string (compatible with older phones) or a typed link error when the client opted in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum WireErr {
    Typed {
        error: String,
        code: Reason,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        needed: Option<Access>,
    },
    Plain(String),
}
impl From<String> for WireErr {
    fn from(error: String) -> Self {
        Self::Plain(error)
    }
}
pub(crate) type Reply<T> = Result<T, String>;
pub(crate) type WireReply<T> = Result<T, WireErr>;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_came_later_is_optional_both_ways() {
        let old: State = serde_json::from_str(r#"{"talks":[{"id":"a"}],"agents":[{"id":"agente:ana"}]}"#).unwrap();
        assert_eq!((old.theme, old.talks[0].done, old.agents[0].sound.as_str(), &old.agents[0].spent), (None, false, "", &Spending::default()));
        let theme = Theme { dark: Tone { accent: Some(0xA98A52), ground: Some(0x272119) }, ..Theme::default() };
        let read: State = serde_json::from_str(&serde_json::to_string(&State { theme: Some(theme), ..State::default() }).unwrap()).unwrap();
        assert_eq!(read.theme, Some(theme));
    }
    fn item(id: &str, text: &str) -> Item {
        Item { id: id.into(), text: text.into(), ..Item::default() }
    }
    #[test]
    fn a_patch_carries_what_changed_and_builds_the_same_page() {
        let old = Page { id: "t".into(), items: vec![item("1", "a"), item("2", "b"), item("3", "c")], ..Page::default() };
        let new = Page { id: "t".into(), items: vec![item("1", "a"), item("3", "d"), item("4", "e")], draft: "f".into(), ..Page::default() };
        let patch = Patch::between(Some(&old), &new);
        assert_eq!(patch.items.len(), 2);
        let mut page = old;
        patch.apply(&mut page);
        assert_eq!(page, new);
    }
    #[test]
    fn each_end_reads_what_an_older_one_says() {
        // What a computer from before tells: everything new is empty, and the level says not to ask for it.
        let old: State = serde_json::from_str(r#"{"name":"Mac","talks":[{"id":"t","title":"x","status":"ready"}],"usage":[{"name":"Claude","span":"Semana","used":0.5}]}"#).unwrap();
        assert_eq!((old.level, old.agents.len(), old.talks[0].news, old.usage[0].minutes), (0, 0, false, 0));
        let page: Page = serde_json::from_str(r#"{"id":"t","items":[{"id":"1","text":"hola"}]}"#).unwrap();
        assert!(page.items[0].reply.is_none() && page.items[0].reactions.is_empty());
        // What a phone from before asks is understood, and what a new one asks without a reply is word for word the same, which
        // matters because an older computer refuses anything it does not know.
        let send = Ask::Send { talk: "t".into(), text: "x".into(), reply: String::new(), claim_id: String::new() };
        assert_eq!(serde_json::from_str::<Ask>(r#"{"op":"send","talk":"t","text":"x"}"#).unwrap(), send);
        assert_eq!(serde_json::to_value(&send).unwrap(), serde_json::json!({"op": "send", "talk": "t", "text": "x"}));
        let new = Ask::New { project: String::new(), text: "x".into(), client: String::new(), model: String::new(), effort: String::new() };
        assert_eq!(serde_json::to_value(&new).unwrap(), serde_json::json!({"op": "new", "project": "", "text": "x"}));
        assert_eq!(serde_json::from_str::<Ask>(r#"{"op":"new","text":"x"}"#).unwrap(), new);
        // An agent told by halves is read with what a new one starts with.
        let sheet: Sheet = serde_json::from_str(r#"{"name":"a"}"#).unwrap();
        assert!(sheet.can_edit && sheet.client == "claude" && sheet.apps.is_none());
        // And a phone from before reads a new computer by passing over what it does not know.
        #[derive(Deserialize)]
        struct OldItem {
            id: String,
            text: String,
        }
        let new = Item { id: "1".into(), text: "hola".into(), agent: "Ana".into(), reply: Some(Quote::default()), reactions: vec![Reaction::default()], ..Item::default() };
        let read: OldItem = serde_json::from_value(serde_json::to_value(new).unwrap()).unwrap();
        assert_eq!((read.id.as_str(), read.text.as_str()), ("1", "hola"));
    }
    #[test]
    fn what_is_answered_apart_travels_and_goes_and_who_does_not_know_of_it_reads_the_same() {
        let quick = Quick { id: "q".into(), question: "¿Cuánto falta?".into(), pending: true, ..Quick::default() };
        let quiet = Page { id: "t".into(), items: vec![item("1", "a")], ..Page::default() };
        let asked = Page { quick: vec![quick.clone()], ..quiet.clone() };
        // It comes, and it goes away with nothing else having changed.
        let mut page = quiet.clone();
        Patch::between(Some(&quiet), &asked).apply(&mut page);
        assert_eq!(page, asked);
        Patch::between(Some(&asked), &quiet).apply(&mut page);
        assert_eq!(page, quiet);
        // With none, not a word more than what a phone of before was told; and a computer of before says none.
        let said = serde_json::to_string(&(Patch::between(None, &quiet), &quiet, Talk::default())).unwrap();
        assert!(!said.contains("quick") && !said.contains("auto\"") && !said.contains("\"failed\":true"), "{said}");
        assert!(!serde_json::to_string(&State::default()).unwrap().contains("automations"));
        let old: State = serde_json::from_str(r#"{"talks":[{"id":"t","status":"ready"}]}"#).unwrap();
        assert!(old.automations.is_empty() && !old.talks[0].failed && !old.talks[0].auto);
        let old: Patch = serde_json::from_str(r#"{"id":"t","order":["1"],"items":[{"id":"1","text":"a"}],"todos":[],"draft":""}"#).unwrap();
        let mut page = asked;
        old.apply(&mut page);
        assert!(page.quick.is_empty() && page.items[0].quick.is_empty());
    }
    #[test]
    fn an_approval_that_does_not_say_is_delicate() {
        let approval: Approval = serde_json::from_str(r#"{"id":"1","title":"x"}"#).unwrap();
        assert!(approval.delicate);
    }
    #[test]
    fn nothing_beyond_the_words_gets_through() {
        assert!(serde_json::from_str::<Ask>(r#"{"op":"send","talk":"1","text":"x","access":"full"}"#).is_err());
        assert!(serde_json::from_str::<Ask>(r#"{"op":"permit"}"#).is_err());
        assert!(serde_json::from_str::<Ask>(r#"{"op":"save","agent":{"name":"a"},"access":"full"}"#).is_err());
    }
}
