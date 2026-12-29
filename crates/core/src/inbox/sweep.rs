//! What «Limpiar» would take away and what it would really do in each app. It only plans: who shows it to the user and who does
//! it are others. What nobody can do over there is said as it is, «only hidden in Bruh», and never passes for done.
use super::{Item, Kind, Marks, Source, Tab, signs::{self, Sign}};
use std::collections::BTreeMap;

/// Why something can go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Cause { Junk, Codes, Offers, Newsletters, Notices }
impl Cause {
    pub const ALL: [Cause; 5] = [Cause::Junk, Cause::Codes, Cause::Offers, Cause::Newsletters, Cause::Notices];
    pub fn name(self) -> &'static str { match self { Cause::Junk => t!("Basura"), Cause::Codes => t!("Códigos vencidos"), Cause::Offers => t!("Ofertas"), Cause::Newsletters => t!("Boletines"), Cause::Notices => t!("Avisos") } }
    pub fn why(self) -> &'static str {
        match self {
            Cause::Junk => t!("Spam y mensajes con trampa"), Cause::Codes => t!("Ya no sirven para entrar"), Cause::Offers => t!("Publicidad y promociones"),
            Cause::Newsletters => t!("Leídos o de hace más de dos días"), Cause::Notices => t!("Leídos y de hace más de dos días"),
        }
    }
    pub fn kind(self) -> Kind { match self { Cause::Junk => Kind::Junk, Cause::Codes => Kind::Codes, Cause::Offers => Kind::Offers, Cause::Newsletters => Kind::Newsletters, Cause::Notices => Kind::Notices } }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MailClean { #[default] Trash, Spam, Archive }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WaClean { #[default] Delete, Archive, Mute }

/// Why something can only be hidden here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LocalWhy { MessagesNoApi, SlackNoApi, WhatsAppNotLinked, MailNoConnector, Unverified }
impl LocalWhy {
    pub fn label(self) -> &'static str {
        match self {
            LocalWhy::MessagesNoApi => t!("Mensajes no deja que otra app borre"), LocalWhy::SlackNoApi => t!("Slack no deja limpiar desde Bruh"),
            LocalWhy::WhatsAppNotLinked => t!("Vincula WhatsApp para limpiarlo allí"), LocalWhy::MailNoConnector => t!("Conecta Gmail para limpiarlo allí"),
            LocalWhy::Unverified => t!("No pude confirmar cuál es en Gmail"),
        }
    }
}

/// What is done, and where.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RealAction { Mail(MailClean), WhatsApp(WaClean), AgentArchive, Local(LocalWhy) }
impl RealAction {
    /// Whether it changes something where the message lives.
    pub fn real(self) -> bool { !matches!(self, RealAction::Local(_)) }
    /// Whether it takes it away over there, which deserves to be asked first.
    pub fn destructive(self) -> bool { matches!(self, RealAction::Mail(MailClean::Trash | MailClean::Spam) | RealAction::WhatsApp(WaClean::Delete)) }
    pub fn label(self) -> &'static str {
        match self {
            RealAction::Mail(MailClean::Trash) => t!("Enviar a la papelera en Gmail"), RealAction::Mail(MailClean::Spam) => t!("Marcar como spam en Gmail"), RealAction::Mail(MailClean::Archive) => t!("Archivar en Gmail"),
            RealAction::WhatsApp(WaClean::Delete) => t!("Eliminar chat en WhatsApp"), RealAction::WhatsApp(WaClean::Archive) => t!("Archivar en WhatsApp"), RealAction::WhatsApp(WaClean::Mute) => t!("Silenciar en WhatsApp"),
            RealAction::AgentArchive => t!("Archivar chat en Bruh"), RealAction::Local(_) => t!("Solo ocultar en Bruh"),
        }
    }
    pub fn note(self) -> Option<&'static str> { if let RealAction::Local(why) = self { Some(why.label()) } else { None } }
    pub fn progress(self) -> &'static str {
        match self {
            RealAction::Mail(MailClean::Trash) => t!("Enviando a la papelera en Gmail…"), RealAction::Mail(MailClean::Spam) => t!("Marcando spam en Gmail…"), RealAction::Mail(MailClean::Archive) => t!("Archivando en Gmail…"),
            RealAction::WhatsApp(WaClean::Delete) => t!("Eliminando en WhatsApp…"), RealAction::WhatsApp(WaClean::Archive) => t!("Archivando en WhatsApp…"), RealAction::WhatsApp(WaClean::Mute) => t!("Silenciando en WhatsApp…"),
            RealAction::AgentArchive => t!("Archivando en Bruh…"), RealAction::Local(_) => t!("Ocultando en Bruh…"),
        }
    }
    pub fn done_words(self, count: usize) -> String {
        match (self, count) {
            (RealAction::Mail(MailClean::Trash), n) => tf!("{n} a la papelera en Gmail", n = n),
            (RealAction::Mail(MailClean::Spam), n) => tf!("{n} a spam en Gmail", n = n),
            (RealAction::Mail(MailClean::Archive), 1) => t!("1 archivado en Gmail").into(),
            (RealAction::Mail(MailClean::Archive), n) => tf!("{n} archivados en Gmail", n = n),
            (RealAction::WhatsApp(WaClean::Delete), 1) => t!("1 chat eliminado en WhatsApp").into(),
            (RealAction::WhatsApp(WaClean::Delete), n) => tf!("{n} chats eliminados en WhatsApp", n = n),
            (RealAction::WhatsApp(WaClean::Archive), 1) => t!("1 chat archivado en WhatsApp").into(),
            (RealAction::WhatsApp(WaClean::Archive), n) => tf!("{n} chats archivados en WhatsApp", n = n),
            (RealAction::WhatsApp(WaClean::Mute), 1) => t!("1 chat silenciado en WhatsApp").into(),
            (RealAction::WhatsApp(WaClean::Mute), n) => tf!("{n} chats silenciados en WhatsApp", n = n),
            (RealAction::AgentArchive, 1) => t!("1 chat archivado en Bruh").into(),
            (RealAction::AgentArchive, n) => tf!("{n} chats archivados en Bruh", n = n),
            (RealAction::Local(_), 1) => t!("1 oculto solo en Bruh").into(),
            (RealAction::Local(_), n) => tf!("{n} ocultos solo en Bruh", n = n),
        }
    }
}

/// What can really be done now: the connector of mail has tools that change it, and WhatsApp has a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities { pub mail_real: bool, pub whatsapp_direct: bool }
/// How the user wants it done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options { pub mail: MailClean, pub whatsapp_junk: WaClean, pub whatsapp_other: WaClean }
impl Default for Options { fn default() -> Options { Options { mail: MailClean::Trash, whatsapp_junk: WaClean::Delete, whatsapp_other: WaClean::Archive } } }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate { pub id: String, pub cause: Cause, pub action: RealAction, pub reason: &'static str, pub source: Source }
/// Those that go for the same cause and in the same way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group { pub cause: Cause, pub action: RealAction, pub ids: Vec<String>, pub sources: Vec<Source> }

/// Long enough to have looked at a letter.
const OLD: f64 = 2.0 * 86400.0;

/// Whether it can go without looking at it one by one, and why. What is from people, receipts, what is on its way, what still
/// presses and what the user already put away never do.
pub fn cause_of(item: &Item, marks: &Marks, now: f64) -> Option<Cause> {
    let kind = item.group.filter(|k| k.cleanable())?;
    if item.source == Source::Agents || item.running || item.past || item.many || item.urgency(now) >= 3 || marks.tab(item, now) != Tab::Needs { return None; }
    let (read, old) = (!marks.unread(item, now), now - item.date > OLD);
    let spared = || marks.spared.contains_key(&item.sender());
    match kind {
        Kind::Junk => (!spared()).then_some(Cause::Junk),
        Kind::Codes => item.stale(now).then_some(Cause::Codes),
        Kind::Offers => (!spared()).then_some(Cause::Offers),
        Kind::Newsletters => (read || old).then_some(Cause::Newsletters),
        // What a network tells of itself is worth what a letter is; any other notice has to be both.
        Kind::Notices => (read && old || signs::tagged(item, "social") && (read || old)).then_some(Cause::Notices),
        _ => None,
    }
}

pub fn action_for(item: &Item, cause: Cause, caps: Capabilities, opts: Options) -> RealAction {
    match item.source {
        Source::Mail if !caps.mail_real => RealAction::Local(LocalWhy::MailNoConnector),
        // An id that a model may have made up is not to be thrown away.
        Source::Mail if !item.verified => RealAction::Local(LocalWhy::Unverified),
        Source::Mail if opts.mail == MailClean::Archive => RealAction::Mail(MailClean::Archive),
        Source::Mail if cause == Cause::Junk => RealAction::Mail(MailClean::Spam),
        Source::Mail => RealAction::Mail(opts.mail),
        Source::WhatsApp if !(item.direct && caps.whatsapp_direct) => RealAction::Local(LocalWhy::WhatsAppNotLinked),
        // Deleting takes the whole chat: with something in it besides codes, it is treated as any other.
        Source::WhatsApp if cause == Cause::Junk || cause == Cause::Codes && signs::only_codes(item) => RealAction::WhatsApp(opts.whatsapp_junk),
        Source::WhatsApp => RealAction::WhatsApp(opts.whatsapp_other),
        Source::Agents => RealAction::AgentArchive,
        Source::IMessage => RealAction::Local(LocalWhy::MessagesNoApi),
        Source::Slack => RealAction::Local(LocalWhy::SlackNoApi),
    }
}
/// For one the user chose by hand, of any kind: it does not have to be of those that would go by themselves.
pub fn single_action(item: &Item, caps: Capabilities, opts: Options) -> RealAction {
    action_for(item, if item.group == Some(Kind::Junk) { Cause::Junk } else { Cause::Offers }, caps, opts)
}

pub fn candidates(items: &[Item], marks: &Marks, caps: Capabilities, opts: Options, now: f64) -> Vec<Candidate> {
    items.iter().filter_map(|item| {
        let cause = cause_of(item, marks, now)?;
        Some(Candidate { id: item.id.clone(), cause, action: action_for(item, cause, caps, opts), reason: item.sign.map_or_else(|| cause.why(), Sign::words), source: item.source })
    }).collect()
}
/// By cause, and in each the ones that are really done before those only hidden here.
pub fn groups(candidates: &[Candidate]) -> Vec<Group> {
    let mut all: BTreeMap<(Cause, bool, RealAction), Group> = BTreeMap::new();
    for c in candidates {
        let group = all.entry((c.cause, !c.action.real(), c.action)).or_insert_with(|| Group { cause: c.cause, action: c.action, ids: vec![], sources: vec![] });
        group.ids.push(c.id.clone());
        if !group.sources.contains(&c.source) { group.sources.push(c.source); }
    }
    all.into_values().map(|mut g| { g.sources.sort(); g }).collect()
}
/// Whether cleaning it also silences who sent it, so the next one does not come. Only of junk with an address of its own: by SMS
/// a trap may come under the name of the user's bank, and silencing it would silence the bank.
pub fn mutes(item: &Item) -> bool {
    item.group == Some(Kind::Junk) && !item.address.is_empty() && !(item.source == Source::IMessage && signs::machine(item))
}
