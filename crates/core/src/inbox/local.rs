//! iMessage and WhatsApp, read from the databases of their Mac apps with the system's `sqlite3`, only to read. They need
//! «Full Disk Access». Nothing is written, nothing is marked as read over there. Both apps change their tables between versions,
//! so what is there is looked at first and what is missing is left out instead of failing whole.
use super::{Form, Item, Media, Message, Source, people, signs, talk};
use serde_json::Value;
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::RwLock, time::Duration};

#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    /// macOS did not let it in: Full Disk Access is missing.
    Access,
    /// The app is not there, or never wrote anything.
    Missing,
    Failed(String),
}

/// The messages of WhatsApp that come by Bruh's own line, when there is one: they are read before those of its Mac app.
static LINE: RwLock<Option<PathBuf>> = RwLock::new(None);
pub fn line(path: Option<PathBuf>) { *LINE.write().unwrap_or_else(|e| e.into_inner()) = path; }
pub fn lined() -> bool { LINE.read().is_ok_and(|l| l.is_some()) }

/// Where each app keeps its messages on this computer.
pub fn database(source: Source) -> Option<PathBuf> {
    if source == Source::WhatsApp && let Some(path) = LINE.read().ok().and_then(|l| l.clone()) { return Some(path); }
    if !cfg!(target_os = "macos") { return None; }
    let home = crate::process::home();
    match source {
        Source::IMessage => Some(home.join("Library/Messages/chat.db")),
        Source::WhatsApp => Some(home.join("Library/Group Containers/group.net.whatsapp.WhatsApp.shared/ChatStorage.sqlite")),
        _ => None,
    }
}

/// The dates of Apple count from 2001.
const EPOCH: f64 = 978_307_200.0;
/// How many conversations, the freshest, and how many messages of each. Each is read by itself: a busy group pushes out nobody.
pub const RECENT: usize = 100;
const LAST: usize = 30;
/// How many more come with each page of older ones.
pub const PAGE: usize = 40;
/// Longer than this without an answer, it no longer waits for one.
const WAITS: f64 = 14.0 * 86400.0;
/// How much of a conversation a model reads.
const TALK: usize = 6;

fn open(path: &Path) -> Result<(), Trouble> {
    // Asked of the file first: what macOS refuses is told apart from what is broken.
    std::fs::File::open(path).map(drop).map_err(|e| match e.kind() { std::io::ErrorKind::NotFound => Trouble::Missing, std::io::ErrorKind::PermissionDenied => Trouble::Access, _ => Trouble::Failed(e.to_string()) })
}

/// The conversations, the freshest first. Those where the user had the last word come too, marked as waiting for nothing.
pub fn read(source: Source, path: &Path, now: f64) -> Result<Vec<Item>, Trouble> {
    open(path)?;
    match source {
        Source::IMessage => imessage(path, now),
        Source::WhatsApp => whatsapp(path, now),
        _ => Ok(vec![]),
    }
}

/// What came before `before` in the chats of one conversation, oldest first: a page for who scrolls up.
pub fn older(source: Source, path: &Path, chats: &[i64], before: f64) -> Result<Vec<Message>, Trouble> {
    open(path)?;
    if chats.is_empty() { return Ok(vec![]); }
    let schema = Schema::read(path)?;
    let said: Vec<Message> = match source {
        Source::IMessage => {
            let from = before - EPOCH;
            let sql = format!("SELECT j.chat_id AS chat, {} FROM chat_message_join j JOIN message m ON m.ROWID = j.message_id LEFT JOIN handle h ON h.ROWID = m.handle_id \
                WHERE j.chat_id IN ({}) AND (CASE WHEN m.date > 10000000000 THEN m.date / 1000000000.0 ELSE m.date END) < {from} {} ORDER BY m.date DESC LIMIT {PAGE}",
                imessage_columns(&schema), list(chats), imessage_filters(&schema, "m"));
            let rows = query(path, &sql)?;
            let group = schema.has("chat", "style") && !query(path, &format!("SELECT 1 AS x FROM chat WHERE ROWID IN ({}) AND style = 43", list(chats)))?.is_empty();
            imessage_messages(path, &schema, &rows, group)?.into_iter().map(|said| said.1).collect()
        }
        Source::WhatsApp => {
            let book = Book::read(path, &schema)?;
            let jid = schema.column("s", "ZWACHATSESSION", "ZCONTACTJID", "jid", "''");
            let group = query(path, &format!("SELECT {jid} FROM ZWACHATSESSION s WHERE s.Z_PK IN ({})", list(chats)))?.iter().any(|r| text(r, "jid").ends_with("@g.us"));
            let (columns, joins) = whatsapp_columns(&schema);
            let sql = format!("SELECT {columns} FROM ZWAMESSAGE m {joins} WHERE m.ZCHATSESSION IN ({}) AND m.ZMESSAGEDATE < {} {} ORDER BY m.ZMESSAGEDATE DESC LIMIT {PAGE}",
                list(chats), before - EPOCH, whatsapp_filters(&schema, "m"));
            query(path, &sql)?.iter().filter_map(|row| book.message(row, group)).collect()
        }
        _ => vec![],
    };
    Ok(talk::tidy(said))
}

fn query(path: &Path, sql: &str) -> Result<Vec<Value>, Trouble> {
    let path = path.to_str().ok_or_else(|| Trouble::Failed(t!("La ruta no se puede leer.").into()))?;
    let mut tries = 0;
    loop {
        // Where the system does not bring it, Bruh's own program answers the same.
        let ran = if cfg!(target_os = "macos") { crate::process::run("/usr/bin/sqlite3", &["-readonly", "-json", "-cmd", ".timeout 3000", path, sql], Path::new("/"), 20) }
            else {
                let program = crate::extra::WHATSAPP.here(&crate::store::home()).ok_or(Trouble::Missing)?;
                crate::process::run(&program.to_string_lossy(), &["--read", path, sql], program.parent().unwrap_or(Path::new("/")), 20)
            }.map_err(Trouble::Failed)?;
        if !ran.ok {
            let why = ran.why();
            // Its app may be writing just now: it is asked again in a moment.
            if (why.contains("locked") || why.contains("busy")) && tries < 2 { tries += 1; std::thread::sleep(Duration::from_millis(300 * tries)); continue; }
            return Err(if why.contains("authorization denied") || why.contains("Operation not permitted") { Trouble::Access } else { Trouble::Failed(why) });
        }
        // With no rows it writes nothing at all.
        if ran.out.iter().all(u8::is_ascii_whitespace) { return Ok(vec![]); }
        // Lossy on purpose: a message cut in the middle of a character must not take all the others with it.
        return serde_json::from_str(&String::from_utf8_lossy(&ran.out)).map_err(|e| Trouble::Failed(e.to_string()));
    }
}

/// The last message WhatsApp has kept, to know later which ones are new.
pub fn mark(path: &Path) -> Result<i64, Trouble> {
    open(path)?;
    Ok(query(path, "SELECT IFNULL(MAX(Z_PK), 0) AS pk FROM ZWAMESSAGE")?.first().map_or(0, |r| number(r, "pk") as i64))
}
/// The words of what the user sent after that one. WhatsApp keeps a message as soon as it takes it from the field.
pub fn left(path: &Path, mark: i64) -> Result<Vec<String>, Trouble> {
    Ok(query(path, &format!("SELECT ZTEXT AS words FROM ZWAMESSAGE WHERE Z_PK > {mark} AND ZISFROMME = 1 ORDER BY Z_PK LIMIT 50"))?.iter().map(|r| text(r, "words").to_owned()).collect())
}

/// How a message by Messages went, as Messages itself keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sent { pub words: String, pub gone: bool, pub failed: bool }
pub fn imessage_mark(path: &Path) -> Result<i64, Trouble> {
    open(path)?;
    Ok(query(path, "SELECT IFNULL(MAX(ROWID), 0) AS pk FROM message")?.first().map_or(0, |r| number(r, "pk") as i64))
}
pub fn imessage_sent(path: &Path, mark: i64) -> Result<Vec<Sent>, Trouble> {
    let schema = Schema::read(path)?;
    let m = |c: &str, name: &str, or: &str| schema.column("m", "message", c, name, or);
    let rich = if schema.has("message", "attributedBody") { "CASE WHEN IFNULL(m.text,'') = '' THEN IFNULL(hex(m.attributedBody),'') ELSE '' END" } else { "''" };
    let rows = query(path, &format!("SELECT {}, {rich} AS rich, {}, {}, {} FROM message m WHERE m.ROWID > {mark} AND m.is_from_me = 1 ORDER BY m.ROWID LIMIT 50", m("text", "text", "''"), m("is_sent", "gone", "0"), m("is_delivered", "there", "0"), m("error", "error", "0")))?;
    Ok(rows.iter().map(|r| {
        let words = match text(r, "text") { "" => attributed(text(r, "rich")), words => words.to_owned() };
        Sent { words, gone: number(r, "gone") != 0.0 || number(r, "there") != 0.0, failed: number(r, "error") != 0.0 }
    }).collect())
}

fn text<'a>(row: &'a Value, key: &str) -> &'a str { row[key].as_str().unwrap_or("") }
fn number(row: &Value, key: &str) -> f64 { row[key].as_f64().unwrap_or(0.0) }
fn list(ids: &[i64]) -> String { ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",") }

/// The tables of a database and their columns.
struct Schema(HashSet<(String, String)>);
impl Schema {
    fn read(path: &Path) -> Result<Schema, Trouble> {
        let rows = query(path, "SELECT m.name AS t, p.name AS c FROM sqlite_master m, pragma_table_info(m.name) p WHERE m.type = 'table'")?;
        Ok(Schema(rows.iter().map(|r| (text(r, "t").to_uppercase(), text(r, "c").to_uppercase())).collect()))
    }
    fn has(&self, table: &str, column: &str) -> bool { self.0.contains(&(table.to_uppercase(), column.to_uppercase())) }
    fn needs(&self, all: &[(&str, &str)]) -> Result<(), Trouble> {
        if all.iter().all(|(t, c)| self.has(t, c)) { Ok(()) } else { Err(Trouble::Failed(t!("No reconozco su base de datos: quizá la app cambió.").into())) }
    }
    /// The column as `name`, or what stands for it where it is not there.
    fn column(&self, alias: &str, table: &str, column: &str, name: &str, or: &str) -> String {
        if self.has(table, column) { format!("IFNULL({alias}.{column}, {or}) AS {name}") } else { format!("{or} AS {name}") }
    }
}

/// The words of a message that only keeps them inside an archived attributed string (`typedstream`): after the name of the
/// string class comes a `+` and the length, in one byte, or in two or four after a mark.
pub fn attributed(hex: &str) -> String {
    let bytes: Vec<u8> = hex.as_bytes().chunks_exact(2).filter_map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()).collect();
    let Some(at) = bytes.windows(8).position(|w| w == b"NSString") else { return String::new() };
    let rest = &bytes[at + 8..];
    let Some(plus) = rest.iter().take(12).position(|b| *b == b'+') else { return String::new() };
    let rest = &rest[plus + 1..];
    let (long, skip) = match rest {
        [0x81, a, b, ..] => (u16::from_le_bytes([*a, *b]) as usize, 3),
        [0x82, a, b, c, d, ..] => (u32::from_le_bytes([*a, *b, *c, *d]) as usize, 5),
        [a, ..] => (*a as usize, 1),
        [] => return String::new(),
    };
    String::from_utf8_lossy(rest.get(skip..(skip + long).min(rest.len())).unwrap_or_default()).into_owned()
}

/// Words as they are shown: without the mark where an attachment sits, nor the marks of direction nobody sees.
pub fn clean(words: &str) -> String { words.chars().filter(|c| !matches!(c, '\u{fffc}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}')).take(4000).collect::<String>().trim().to_owned() }

/// A file only if it is inside the folder of its app, followed to where it really is: a name in a database is not to be trusted.
fn inside(root: &Path, path: &Path) -> Option<PathBuf> {
    let (root, full) = (root.canonicalize().ok()?, path.canonicalize().ok()?);
    (full.starts_with(&root) && full.is_file()).then_some(full)
}
fn string(path: Option<PathBuf>) -> String { path.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default() }

/// `34612345678@s.whatsapp.net` is +34612345678.
fn number_of(jid: &str) -> Option<String> {
    let (digits, server) = jid.split_once('@')?;
    (server == "s.whatsapp.net" && digits.bytes().all(|b| b.is_ascii_digit()) && digits.len() >= 7).then(|| format!("+{digits}"))
}
/// «+34 600 000 001»: the code of the country and the rest in threes.
fn spaced(number: &str) -> String {
    let digits: Vec<char> = number.chars().filter(char::is_ascii_digit).collect();
    let code = digits.len().saturating_sub(9);
    let mut parts = vec![digits[..code].iter().collect::<String>()];
    parts.extend(digits[code..].chunks(3).map(|c| c.iter().collect::<String>()));
    format!("+{}", parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" "))
}
/// What WhatsApp sometimes keeps where a name goes: an encoded value that is nobody's name.
pub fn encoded(name: &str) -> bool {
    let t = name.trim();
    if t.is_empty() || t.chars().any(|c| c.is_control() || c == '\u{fffd}') { return true; }
    if t.contains(char::is_whitespace) { return false; }
    let code = t.trim_end_matches(':');
    let base64 = code.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=_-".contains(&b));
    // Padded as base64 is, or a «+», which begins a number and never a word.
    if base64 && code.len() >= 4 && code.ends_with('=') || code.starts_with('+') && code.bytes().any(|b| b.is_ascii_alphabetic()) { return true; }
    // A long run mixing cases and digits.
    base64 && code.len() >= 16 && code.bytes().any(|b| b.is_ascii_digit()) && code.bytes().any(|b| b.is_ascii_uppercase()) && code.bytes().any(|b| b.is_ascii_lowercase())
}
fn named(name: &str) -> Option<String> { let name = clean(name); (!encoded(&name)).then_some(name) }

/// One conversation as it was read, before it is told as an item.
#[derive(Default)]
struct Chat { rows: Vec<i64>, key: String, ident: String, name: String, group: bool, unread: bool, address: String, picture: String, said: Vec<Message>,
    /// Nobody the contacts know, when there are contacts to ask.
    stranger: bool,
    /// Every address WhatsApp keeps this conversation by: what is done to it over there is done to all.
    sessions: Vec<String> }

fn item(source: Source, chat: Chat, now: f64) -> Option<Item> {
    let talk = talk::tidy(chat.said);
    let last = talk.last()?;
    let past = last.mine || now - last.date > WAITS;
    // What came since the user last answered.
    let since = talk.iter().rev().take_while(|m| !m.mine).count();
    let who = chat.name;
    let speaker = |m: &Message| if m.mine { t!("Tú").to_owned() } else if m.who.is_empty() { who.clone() } else { m.who.clone() };
    let body = talk[talk.len().saturating_sub(TALK.max(since + 1).min(20))..].iter().map(|m| format!("{}: {}", speaker(m), m.words())).collect::<Vec<_>>().join("\n");
    let words = last.words().replace('\n', " ").chars().take(300).collect::<String>();
    let subject = if last.mine { format!("{}: {words}", t!("Tú")) }
        else if chat.group && !last.who.is_empty() { let first = if last.who.starts_with('+') { last.who.as_str() } else { last.who.split(' ').next().unwrap_or_default() }; format!("{first}: {words}") }
        else { words };
    let asks = !past && talk[talk.len() - since..].iter().any(|m| !m.note && signs::question(&m.text));
    // Whoever was answered once is no stranger.
    let stranger = chat.stranger && !talk.iter().any(|m| m.mine);
    let item = Item {
        // The conversation's own, so that what is open and half written stays when something new arrives.
        id: format!("{}:{}", source.key(), chat.key), was: format!("{}:{}", source.key(), last.id), source, address: chat.address, thread: chat.ident, place: if chat.group { t!("grupo").into() } else { String::new() },
        subject, detail: String::new(), body, date: last.date, read: past || !chat.unread, past, many: chat.group, picture: chat.picture, chats: chat.rows, who, stranger, sessions: chat.sessions,
        // Before it is sorted: what it is is read in what they said.
        talk: talk.into(), ..Item::default()
    };
    Some(item.sorted(asks))
}

// --- WhatsApp ---

/// The names and pictures of people, from the files WhatsApp keeps beside its messages.
struct Book {
    folder: PathBuf,
    /// By address: the names of the address book, and those each one chose for themself.
    contacts: HashMap<String, String>,
    pushed: HashMap<String, String>,
    /// The number behind an address that hides it (`@lid`).
    numbers: HashMap<String, String>,
    pictures: HashMap<String, String>,
    /// The newest picture of each in the folder of profiles, for those the table does not name.
    files: HashMap<String, (u64, PathBuf)>,
}
impl Book {
    fn read(path: &Path, schema: &Schema) -> Result<Book, Trouble> {
        let folder = path.parent().unwrap_or(Path::new("/")).to_path_buf();
        let mut book = Book { folder, contacts: HashMap::new(), pushed: HashMap::new(), numbers: HashMap::new(), pictures: HashMap::new(), files: HashMap::new() };
        if schema.has("ZWAPROFILEPUSHNAME", "ZJID") && schema.has("ZWAPROFILEPUSHNAME", "ZPUSHNAME") {
            for row in query(path, "SELECT ZJID AS jid, ZPUSHNAME AS name FROM ZWAPROFILEPUSHNAME WHERE ZJID IS NOT NULL")? {
                if let Some(name) = named(text(&row, "name")) { book.pushed.insert(text(&row, "jid").into(), name); }
            }
        }
        if schema.has("ZWAPROFILEPICTUREITEM", "ZJID") && schema.has("ZWAPROFILEPICTUREITEM", "ZPATH") {
            for row in query(path, "SELECT ZJID AS jid, ZPATH AS path FROM ZWAPROFILEPICTUREITEM WHERE ZJID IS NOT NULL AND ZPATH IS NOT NULL")? {
                book.pictures.insert(text(&row, "jid").into(), text(&row, "path").into());
            }
        }
        // The address book is a file of its own; without it, or if it cannot be read, the names are the others.
        let contacts = book.folder.join("ContactsV2.sqlite");
        if contacts.is_file() {
            let table = "ZWAADDRESSBOOKCONTACT";
            if let Ok(theirs) = Schema::read(&contacts) {
                let column = |c: &str, name: &str| theirs.column("a", table, c, name, "''");
                if theirs.has(table, "ZFULLNAME") {
                    let sql = format!("SELECT {}, {}, {}, {} FROM {table} a", column("ZFULLNAME", "name"), column("ZWHATSAPPID", "wa"), column("ZLID", "lid"), column("ZPHONENUMBER", "phone"));
                    for row in query(&contacts, &sql).unwrap_or_default() {
                        let with = |id: &str, server: &str| (!id.is_empty()).then(|| if id.contains('@') { id.to_owned() } else { format!("{id}@{server}") });
                        let digits: String = text(&row, "phone").chars().filter(char::is_ascii_digit).collect();
                        let wa = with(text(&row, "wa"), "s.whatsapp.net").or_else(|| with(&digits, "s.whatsapp.net"));
                        let lid = with(text(&row, "lid"), "lid");
                        if let (Some(lid), Some(number)) = (&lid, wa.as_deref().and_then(number_of)) { book.numbers.insert(lid.clone(), number); }
                        let Some(name) = named(text(&row, "name")) else { continue };
                        for jid in [wa, lid].into_iter().flatten() { book.contacts.insert(jid, name.clone()); }
                    }
                }
            }
        }
        for entry in std::fs::read_dir(book.folder.join("Media/Profile")).into_iter().flatten().flatten() {
            let file = entry.path();
            // `<id>-<stamp>.jpg`: the id of a group has a dash of its own.
            let Some((id, stamp)) = file.file_stem().and_then(|s| s.to_str()).and_then(|s| s.rsplit_once('-')) else { continue };
            let Ok(stamp) = stamp.parse::<u64>() else { continue };
            let id = id.to_owned();
            // Of the same age, the small one.
            let better = book.files.get(&id).is_none_or(|had| stamp > had.0 || stamp == had.0 && file.extension().is_some_and(|e| e == "thumb"));
            if better { book.files.insert(id, (stamp, file)); }
        }
        Ok(book)
    }
    fn number(&self, jid: &str) -> Option<String> { number_of(jid).or_else(|| self.numbers.get(jid).cloned()) }
    /// The address by number of who is known by another.
    fn other(&self, jid: &str) -> Option<String> { self.number(jid).map(|n| format!("{}@s.whatsapp.net", &n[1..])) }
    /// A name for an address: the address book's, the one of the contacts of this computer, the one they chose, or the number.
    fn called(&self, jid: &str) -> Option<String> {
        let other = self.other(jid);
        let ids = [Some(jid), other.as_deref()];
        ids.iter().flatten().find_map(|j| self.contacts.get(*j)).cloned().or_else(|| people::called(&self.number(jid)?)).or_else(|| ids.iter().flatten().find_map(|j| self.pushed.get(*j)).cloned()).or_else(|| self.number(jid).map(|n| spaced(&n)))
    }
    /// Whether an address is of somebody the user keeps, by WhatsApp or by this computer.
    fn knows(&self, jid: &str) -> bool {
        [Some(jid.to_owned()), self.other(jid)].iter().flatten().any(|j| self.contacts.contains_key(j)) || self.number(jid).is_some_and(|n| people::called(&n).is_some())
    }
    /// The file of the picture of an address, the small one when there is one.
    fn picture(&self, jid: &str) -> String {
        let other = self.other(jid);
        for jid in [Some(jid), other.as_deref()].into_iter().flatten() {
            if let Some(path) = self.pictures.get(jid) {
                for name in [format!("{path}.thumb"), format!("{path}.jpg"), path.clone()] {
                    if let Some(found) = inside(&self.folder, &self.folder.join(name)) { return string(Some(found)); }
                }
            }
            if let Some(found) = self.files.get(jid.split('@').next().unwrap_or(jid)).and_then(|f| inside(&self.folder, &f.1)) { return string(Some(found)); }
        }
        String::new()
    }
    fn file(&self, name: &str) -> String {
        if name.is_empty() { return String::new(); }
        string([self.folder.join("Message").join(name), self.folder.join(name)].iter().find_map(|p| inside(&self.folder, p)))
    }

    /// One row of a message, or nothing for those that say nothing.
    fn message(&self, row: &Value, group: bool) -> Option<Message> {
        let kind = number(row, "type") as i64;
        let words = clean(text(row, "text"));
        let title = clean(text(row, "title"));
        let mine = number(row, "mine") != 0.0;
        let id = match text(row, "id") { "" => format!("pk{}", number(row, "pk") as i64), id => id.to_owned() };
        let mut message = Message { id, mine, date: EPOCH + number(row, "date"), ..Message::default() };
        if group && !mine {
            let member = text(row, "member");
            message.who = named(text(row, "contact")).or_else(|| named(text(row, "first"))).or_else(|| self.called(member)).unwrap_or_default();
            message.face = self.picture(member);
        }
        if mine { message.fate = number(row, "fate").clamp(0.0, 3.0) as u8; }
        if !text(row, "reply").is_empty() {
            let own = number(row, "replymine") != 0.0;
            let words = clean(text(row, "replytext"));
            // What has no words is named by its kind, as the message itself.
            let words = if !words.is_empty() { words } else { match number(row, "replykind") as i64 { 1 | 38 => Form::Photo.name(), 2 | 39 => Form::Video.name(), 3 => Form::Audio.name(), 4 => t!("Contacto"), 5 => t!("Ubicación"), 8 => Form::Document.name(), 11 => Form::Gif.name(), 15 => Form::Sticker.name(), _ => t!("Mensaje") }.to_owned() };
            message.reply = Some(super::Reply { id: text(row, "reply").into(), mine: own, who: if own || !group { String::new() } else { self.called(text(row, "replywho")).unwrap_or_default() }, text: words });
        }
        let media = |form: Form| {
            let name = if form != Form::Document { String::new() } else {
                [&title, &words].into_iter().find(|w| !w.is_empty()).cloned().unwrap_or_else(|| Path::new(text(row, "local")).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
            };
            Some(Media { form, path: self.file(text(row, "local")), thumb: self.file(text(row, "thumb")), name, size: number(row, "size") as u64, seconds: number(row, "seconds"), ratio: number(row, "ratio") as f32 })
        };
        let note = |message: &mut Message, words: String| { message.text = words; message.note = true; };
        let with = |name: &str, more: &str| if more.is_empty() { name.to_owned() } else { format!("{name} · {more}") };
        // What has a caption keeps it with its media.
        let caption = || if title.is_empty() { words.clone() } else { title.clone() };
        match kind {
            1 => (message.media, message.text) = (media(Form::Photo), caption()),
            2 => (message.media, message.text) = (media(Form::Video), caption()),
            3 => message.media = media(Form::Audio),
            4 => { let name = named(text(row, "vcard")).unwrap_or_else(|| words.clone()); note(&mut message, with(t!("Contacto"), &name)) }
            5 => note(&mut message, t!("Ubicación").into()),
            7 if words.is_empty() => note(&mut message, with(t!("Enlace"), &title)),
            8 => {
                message.media = media(Form::Document);
                // Words that are only the name of a file are not a caption.
                let ending = Path::new(text(row, "local")).extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase()));
                if !title.is_empty() && words != title && !ending.is_some_and(|e| words.to_lowercase().ends_with(&e)) { message.text = words; }
            }
            11 => (message.media, message.text) = (media(Form::Gif), caption()),
            14 => note(&mut message, t!("Mensaje eliminado").into()),
            15 => message.media = media(Form::Sticker),
            38 => note(&mut message, t!("Foto de una sola vez").into()),
            39 => note(&mut message, t!("Vídeo de una sola vez").into()),
            46 => { let asked = caption(); note(&mut message, with(t!("Encuesta"), &asked)) }
            59 => note(&mut message, t!("Llamada").into()),
            // Words, of a kind that is words or of one nobody knows; with none, nothing is made up.
            _ if !words.is_empty() => message.text = words,
            _ => return None,
        }
        Some(message)
    }
}

/// What is read of each message of WhatsApp, and what it is joined to.
fn whatsapp_columns(schema: &Schema) -> (String, String) {
    let m = |c: &str, name: &str, or: &str| schema.column("m", "ZWAMESSAGE", c, name, or);
    let grouped = schema.has("ZWAMESSAGE", "ZGROUPMEMBER") && schema.has("ZWAGROUPMEMBER", "Z_PK");
    let carried = schema.has("ZWAMESSAGE", "ZMEDIAITEM") && schema.has("ZWAMEDIAITEM", "Z_PK");
    let g = |c: &str, name: &str| if grouped { schema.column("g", "ZWAGROUPMEMBER", c, name, "''") } else { format!("'' AS {name}") };
    let i = |c: &str, name: &str, or: &str| if carried { schema.column("i", "ZWAMEDIAITEM", c, name, or) } else { format!("{or} AS {name}") };
    let columns = [
        "m.Z_PK AS pk".to_owned(), "m.ZCHATSESSION AS chat".to_owned(), "m.ZMESSAGEDATE AS date".to_owned(), "m.ZISFROMME AS mine".to_owned(),
        m("ZSTANZAID", "id", "''"), m("ZTEXT", "text", "''"), m("ZMESSAGETYPE", "type", "0"),
        g("ZCONTACTNAME", "contact"), g("ZFIRSTNAME", "first"), g("ZMEMBERJID", "member"),
        i("ZMEDIALOCALPATH", "local", "''"), i("ZTITLE", "title", "''"), i("ZFILESIZE", "size", "0"), i("ZMOVIEDURATION", "seconds", "0"),
        // Only Bruh's own line keeps these.
        m("BFATE", "fate", "0"), m("BREPLY", "reply", "''"), m("BREPLYWHO", "replywho", "''"), m("BREPLYTEXT", "replytext", "''"), m("BREPLYKIND", "replykind", "0"),
        if schema.has("ZWAMESSAGE", "BREPLY") { "IFNULL((SELECT q.ZISFROMME FROM ZWAMESSAGE q WHERE q.ZCHATSESSION = m.ZCHATSESSION AND q.ZSTANZAID = m.BREPLY), 0) AS replymine".to_owned() } else { "0 AS replymine".to_owned() },
        i("ZXMPPTHUMBPATH", "thumb", "''"), i("ZASPECTRATIO", "ratio", "0"), i("ZVCARDNAME", "vcard", "''"),
    ].join(", ");
    let joins = format!("{} {}", if grouped { "LEFT JOIN ZWAGROUPMEMBER g ON g.Z_PK = m.ZGROUPMEMBER" } else { "" }, if carried { "LEFT JOIN ZWAMEDIAITEM i ON i.Z_PK = m.ZMEDIAITEM" } else { "" });
    (columns, joins)
}
/// Events (someone joined, a number changed) and what belongs to a status are not messages.
fn whatsapp_filters(schema: &Schema, alias: &str) -> String {
    let mut out = String::new();
    if schema.has("ZWAMESSAGE", "ZMESSAGETYPE") { out += &format!(" AND IFNULL({alias}.ZMESSAGETYPE,0) NOT IN (6, 10)"); }
    for column in ["ZFROMJID", "ZTOJID"] { if schema.has("ZWAMESSAGE", column) { out += &format!(" AND IFNULL({alias}.{column},'') <> 'status@broadcast'"); } }
    out
}

fn whatsapp(path: &Path, now: f64) -> Result<Vec<Item>, Trouble> {
    let schema = Schema::read(path)?;
    schema.needs(&[("ZWACHATSESSION", "Z_PK"), ("ZWACHATSESSION", "ZCONTACTJID"), ("ZWAMESSAGE", "ZCHATSESSION"), ("ZWAMESSAGE", "ZMESSAGEDATE"), ("ZWAMESSAGE", "ZISFROMME")])?;
    let table = "ZWACHATSESSION";
    let s = |c: &str, name: &str, or: &str| schema.column("s", table, c, name, or);
    let last = if schema.has(table, "ZLASTMESSAGEDATE") { "s.ZLASTMESSAGEDATE" } else { "(SELECT MAX(x.ZMESSAGEDATE) FROM ZWAMESSAGE x WHERE x.ZCHATSESSION = s.Z_PK)" };
    let mut wanted = "IFNULL(s.ZCONTACTJID,'') NOT LIKE '%@broadcast' AND IFNULL(s.ZCONTACTJID,'') NOT LIKE '%@newsletter'".to_owned();
    // 2 is a broadcast list and 3 the status of a contact, which is a session of its own.
    if schema.has(table, "ZSESSIONTYPE") { wanted += " AND IFNULL(s.ZSESSIONTYPE,0) NOT IN (2, 3)"; }
    if schema.has(table, "ZARCHIVED") { wanted += " AND IFNULL(s.ZARCHIVED,0) = 0"; }
    // Deleted by Bruh's own line, which keeps its place until something new comes.
    if schema.has(table, "ZDELETED") { wanted += " AND IFNULL(s.ZDELETED, 0) = 0"; }
    let sessions = query(path, &format!("SELECT s.Z_PK AS chat, {}, {}, {} FROM {table} s WHERE {wanted} AND {last} IS NOT NULL ORDER BY {last} DESC LIMIT {RECENT}",
        s("ZCONTACTJID", "jid", "''"), s("ZPARTNERNAME", "name", "''"), s("ZUNREADCOUNT", "unread", "0")))?;
    if sessions.is_empty() { return Ok(vec![]); }
    let book = Book::read(path, &schema)?;
    let mut chats: Vec<Chat> = vec![];
    // One person can have a session by number and another by hidden address: they are one conversation.
    let mut people: HashMap<String, usize> = HashMap::new();
    let mut hidden: Vec<usize> = vec![];
    for row in &sessions {
        let (jid, id) = (text(row, "jid"), number(row, "chat") as i64);
        let group = jid.ends_with("@g.us");
        let known = book.number(jid);
        let key = if group { jid.to_owned() } else { known.clone().unwrap_or_else(|| jid.to_owned()) };
        let unread = number(row, "unread") > 0.0;
        if let Some(at) = people.get(&key).copied() { chats[at].rows.push(id); chats[at].unread |= unread; chats[at].stranger &= !book.knows(jid); chats[at].sessions.push(jid.into()); continue; }
        // With no contacts at all, or behind an address that hides the number, nobody can be told a stranger.
        let stranger = !group && known.is_some() && (people::ready() || !book.contacts.is_empty()) && !book.knows(jid);
        let name = named(text(row, "name")).or_else(|| if group { None } else { book.called(jid) }).unwrap_or_else(|| if group { t!("Grupo") } else { t!("Contacto") }.into());
        people.insert(key.clone(), chats.len());
        if !group && known.is_none() { hidden.push(chats.len()); }
        let address = if group { String::new() } else { known.unwrap_or_default() };
        chats.push(Chat { rows: vec![id], key, ident: jid.into(), name, group, unread, address, picture: book.picture(jid), said: vec![], stranger, sessions: vec![jid.into()] });
    }
    // A hidden address with nothing to tell its number by: the same real name as one with a number is shown together,
    // but its unverified JID is never added to `sessions` for destructive real-app actions.
    let generic = [t!("Contacto"), t!("Grupo")];
    for at in hidden.into_iter().rev() {
        if chats[at].name.is_empty() || generic.contains(&chats[at].name.as_str()) { continue; }
        let Some(to) = chats.iter().enumerate().position(|(n, c)| n != at && !c.group && !c.address.is_empty() && c.name == chats[at].name) else { continue };
        let gone = std::mem::take(&mut chats[at]);
        chats[to].rows.extend(gone.rows);
        chats[to].unread |= gone.unread;
        chats[to].stranger &= gone.stranger;
    }
    let rows: Vec<i64> = chats.iter().flat_map(|c| c.rows.iter().copied()).collect();
    let (columns, joins) = whatsapp_columns(&schema);
    // The last few of each, each looked up by the index of its session.
    let messages = query(path, &format!("SELECT {columns} FROM ZWACHATSESSION s CROSS JOIN ZWAMESSAGE m ON m.Z_PK IN (SELECT x.Z_PK FROM ZWAMESSAGE x WHERE x.ZCHATSESSION = s.Z_PK {} ORDER BY x.ZMESSAGEDATE DESC LIMIT {LAST}) {joins} WHERE s.Z_PK IN ({})",
        whatsapp_filters(&schema, "x"), list(&rows)))?;
    let of: HashMap<i64, usize> = chats.iter().enumerate().flat_map(|(n, c)| c.rows.iter().map(move |row| (*row, n))).collect();
    for row in &messages {
        let Some(&at) = of.get(&(number(row, "chat") as i64)) else { continue };
        if let Some(message) = book.message(row, chats[at].group) { chats[at].said.push(message); }
    }
    let mut all: Vec<Item> = chats.into_iter().filter_map(|c| item(Source::WhatsApp, c, now)).collect();
    all.sort_by(|a, b| b.date.total_cmp(&a.date));
    Ok(all)
}

// --- iMessage ---

fn imessage_columns(schema: &Schema) -> String {
    let m = |c: &str, name: &str, or: &str| schema.column("m", "message", c, name, or);
    let rich = if schema.has("message", "attributedBody") { "CASE WHEN IFNULL(m.text,'') = '' THEN IFNULL(hex(m.attributedBody),'') ELSE '' END AS rich" } else { "'' AS rich" };
    format!("m.ROWID AS pk, {}, {}, {rich}, m.date AS date, m.is_from_me AS mine, {}, IFNULL(h.id,'') AS handle, {}, {}, {}, {}",
        m("guid", "id", "''"), m("text", "text", "''"), m("is_read", "seen", "1"), m("cache_has_attachments", "files", "0"),
        m("service", "service", "''"), m("is_delivered", "arrived", "0"), m("date_read", "read", "0"))
}
/// Reactions and events are not messages.
fn imessage_filters(schema: &Schema, alias: &str) -> String {
    ["item_type", "associated_message_type"].iter().filter(|c| schema.has("message", c)).map(|c| format!(" AND IFNULL({alias}.{c},0) = 0")).collect()
}

/// The rows of messages with their attachments: for each, its chat and what it says. One with several is several.
fn imessage_messages(path: &Path, schema: &Schema, rows: &[Value], group: bool) -> Result<Vec<(i64, Message)>, Trouble> {
    let folder = path.parent().unwrap_or(Path::new("/"));
    let mut files: HashMap<i64, Vec<Media>> = HashMap::new();
    let carried: Vec<i64> = rows.iter().filter(|r| number(r, "files") != 0.0).map(|r| number(r, "pk") as i64).collect();
    if !carried.is_empty() && schema.has("attachment", "filename") && schema.has("message_attachment_join", "message_id") {
        let a = |c: &str, name: &str, or: &str| schema.column("a", "attachment", c, name, or);
        let sql = format!("SELECT j.message_id AS pk, {}, {}, {}, {} FROM message_attachment_join j JOIN attachment a ON a.ROWID = j.attachment_id WHERE j.message_id IN ({}) ORDER BY a.ROWID",
            a("filename", "file", "''"), a("mime_type", "mime", "''"), a("transfer_name", "name", "''"), a("total_bytes", "size", "0"), list(&carried));
        for row in query(path, &sql)? {
            let (file, mime) = (text(&row, "file"), text(&row, "mime"));
            // What the previews of links are made of.
            if file.ends_with(".pluginPayloadAttachment") { continue; }
            let full = match file.strip_prefix("~/") { Some(rest) => crate::process::home().join(rest), None => PathBuf::from(file) };
            let form = match mime.split('/').next().unwrap_or("") { "image" => Form::Photo, "video" => Form::Video, "audio" => Form::Audio, _ => Form::Document };
            let name = match text(&row, "name") { "" => full.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), name => name.to_owned() };
            let path = if file.is_empty() { String::new() } else { string(inside(folder, &full)) };
            files.entry(number(&row, "pk") as i64).or_default().push(Media { form, path, name, size: number(&row, "size") as u64, ..Media::default() });
        }
    }
    let mut out = vec![];
    for row in rows {
        let chat = number(row, "chat") as i64;
        let mut words = clean(text(row, "text"));
        if words.is_empty() { words = clean(&attributed(text(row, "rich"))); }
        let mine = number(row, "mine") != 0.0;
        let pk = number(row, "pk") as i64;
        let id = match text(row, "id") { "" => format!("pk{pk}"), id => id.to_owned() };
        // Messages writes nanoseconds; before 2017, seconds.
        let moment = |key: &str| { let date = number(row, key); EPOCH + if date > 1e10 { date / 1e9 } else { date } };
        let date = moment("date");
        let read = if mine && number(row, "read") > 0.0 { moment("read") } else { 0.0 };
        let base = Message { id, mine, date, read, arrived: mine && number(row, "arrived") != 0.0, sms: !matches!(text(row, "service"), "" | "iMessage"), who: if group && !mine { let handle = text(row, "handle"); people::called(handle).unwrap_or_else(|| handle.to_owned()) } else { String::new() }, ..Message::default() };
        match files.remove(&pk) {
            Some(all) => {
                // One alone takes the words as its caption; several leave them after, as Messages shows them.
                let single = all.len() == 1;
                for (n, media) in all.into_iter().enumerate() {
                    let id = if n == 0 { base.id.clone() } else { format!("{}#{n}", base.id) };
                    out.push((chat, Message { id, text: if single { words.clone() } else { String::new() }, media: Some(media), ..base.clone() }));
                }
                if !single && !words.is_empty() { out.push((chat, Message { id: format!("{}#t", base.id), text: words, ..base })); }
            }
            None if !words.is_empty() => out.push((chat, Message { text: words, ..base })),
            None if number(row, "files") != 0.0 => out.push((chat, Message { text: t!("Adjunto").into(), note: true, ..base })),
            None => {}
        }
    }
    Ok(out)
}

fn imessage(path: &Path, now: f64) -> Result<Vec<Item>, Trouble> {
    let schema = Schema::read(path)?;
    schema.needs(&[("chat", "chat_identifier"), ("message", "date"), ("message", "is_from_me"), ("chat_message_join", "message_id"), ("handle", "id")])?;
    let c = |column: &str, name: &str, or: &str| schema.column("c", "chat", column, name, or);
    let dated = schema.has("chat_message_join", "message_date");
    let last = if dated { "(SELECT MAX(j.message_date) FROM chat_message_join j WHERE j.chat_id = c.ROWID)" } else { "(SELECT MAX(x.date) FROM chat_message_join j JOIN message x ON x.ROWID = j.message_id WHERE j.chat_id = c.ROWID)" };
    let sessions = query(path, &format!("SELECT * FROM (SELECT c.ROWID AS chat, {}, {}, {}, {last} AS last FROM chat c) WHERE last IS NOT NULL ORDER BY last DESC LIMIT {RECENT}",
        c("chat_identifier", "ident", "''"), c("display_name", "name", "''"), c("style", "style", "45")))?;
    if sessions.is_empty() { return Ok(vec![]); }
    let mut chats: Vec<Chat> = vec![];
    // The same number by SMS and by iMessage is one conversation.
    let mut people: HashMap<String, usize> = HashMap::new();
    for row in &sessions {
        let (ident, id) = (text(row, "ident"), number(row, "chat") as i64);
        // Style 43 is a group.
        let group = number(row, "style") as i64 == 43;
        if !group { if let Some(&at) = people.get(ident) { chats[at].rows.push(id); continue; } people.insert(ident.to_owned(), chats.len()); }
        let address = if group { String::new() } else { ident.to_owned() };
        // In a chat of two, as the user has them in their contacts.
        let known = if group { None } else { people::called(ident) };
        let stranger = !group && known.is_none() && people::ready();
        let name = known.or_else(|| named(text(row, "name"))).unwrap_or_else(|| if group { t!("Grupo").into() } else { ident.to_owned() });
        chats.push(Chat { rows: vec![id], key: ident.into(), ident: ident.into(), name, group, address, stranger, ..Chat::default() });
    }
    let rows: Vec<i64> = chats.iter().flat_map(|c| c.rows.iter().copied()).collect();
    let by = if dated { "j.message_date" } else { "x.date" };
    let messages = query(path, &format!("SELECT c.ROWID AS chat, {} FROM chat c CROSS JOIN message m ON m.ROWID IN (SELECT j.message_id FROM chat_message_join j JOIN message x ON x.ROWID = j.message_id WHERE j.chat_id = c.ROWID {} ORDER BY {by} DESC LIMIT {LAST}) \
        LEFT JOIN handle h ON h.ROWID = m.handle_id WHERE c.ROWID IN ({})", imessage_columns(&schema), imessage_filters(&schema, "x"), list(&rows)))?;
    let of: HashMap<i64, usize> = chats.iter().enumerate().flat_map(|(n, c)| c.rows.iter().map(move |row| (*row, n))).collect();
    // What has not been seen is what came from them.
    for row in &messages {
        if number(row, "mine") == 0.0 && number(row, "seen") == 0.0 { if let Some(&at) = of.get(&(number(row, "chat") as i64)) { chats[at].unread = true; } }
    }
    let (grouped, direct): (Vec<Value>, Vec<Value>) = messages.into_iter().partition(|r| of.get(&(number(r, "chat") as i64)).is_some_and(|&at| chats[at].group));
    for (rows, group) in [(grouped, true), (direct, false)] {
        for (chat, message) in imessage_messages(path, &schema, &rows, group)? { if let Some(&at) = of.get(&chat) { chats[at].said.push(message); } }
    }
    let mut all: Vec<Item> = chats.into_iter().filter_map(|c| item(Source::IMessage, c, now)).collect();
    all.sort_by(|a, b| b.date.total_cmp(&a.date));
    Ok(all)
}

#[cfg(test)]
mod tests;
