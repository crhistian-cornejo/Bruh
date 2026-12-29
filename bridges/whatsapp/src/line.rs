//! The line with WhatsApp: a linked device, as WhatsApp Web is, which the user allows from their phone and can take away there.
use crate::{say, store::{Carried, Kept, Store}, told::{self, Told}};
use serde_json::{Value, json};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}, time::Duration};
use tokio::sync::{Semaphore, mpsc::UnboundedReceiver};
use whatsapp_rust::{MessageId, MessageRef, wacore_binary::JidExt, download::DownloadLimits, features::{PresencePolicy, ProfilePictureRequest, ProfilePictureTarget, SyncActionMessageRange, message_range}, pair_code::PairCodeOptions, prelude::*, send::{SendOptions, SendRequest}, types::{events::{Event, LazyHistorySync}, presence::ReceiptType}, upload::UploadOptions,
    wacore::{download::{Downloadable, MediaType}, iq::contacts::{ProfilePictureLookup, ProfilePictureType}, proto_helpers::MessageExt, store::DevicePropsOverride}, waproto::codec};

/// Bigger than this, a file waits to be asked for.
const ALONE: i64 = 24 << 20;
/// And bigger than this it is not brought at all: it is held in memory while it is opened.
const MOST: u64 = 512 << 20;
/// How many messages of an open chat bring their files.
const LOOKED: i64 = 40;
type Fault = Box<dyn std::error::Error + Send + Sync>;

pub struct Line {
    store: Mutex<Store>,
    folder: PathBuf,
    /// Several changes in a moment are said once.
    stirred: AtomicBool,
    fetching: Semaphore,
    asked: Mutex<HashSet<String>>,
    /// The chat Bruh has open: its files are brought as they come.
    open: Mutex<HashSet<String>>,
}

fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
fn seconds(date: u64) -> i64 { if date == 0 { now() } else { date as i64 } }
fn mark(folder: &Path) -> PathBuf { folder.join("vinculado") }
/// What did not go well, by its hour, to know later why something is missing. Never who, nor what it said.
fn note(folder: &Path, what: &str) {
    use std::io::Write;
    let path = folder.join("avisos.txt");
    // A line that keeps falling would fill the disk.
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 << 10) { let _ = std::fs::rename(&path, folder.join("avisos-antes.txt")); }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) { let _ = writeln!(file, "{} {what}", now()); }
}
/// An address as part of a name of a file.
fn safe(text: &str) -> String { text.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.@".contains(c) { c } else { '_' }).collect::<String>().trim_start_matches('.').to_owned() }

impl Line {
    fn with<T>(&self, work: impl FnOnce(&Store) -> Result<T, crate::store::Failed>) -> Option<T> {
        match work(&self.store.lock().unwrap_or_else(|e| e.into_inner())) { Ok(done) => Some(done), Err(why) => { say(&json!({"is": "trouble", "why": why.to_string()})); None } }
    }
    fn stir(self: &Arc<Self>) {
        if self.stirred.swap(true, Ordering::SeqCst) { return; }
        let me = self.clone();
        tokio::spawn(async move { tokio::time::sleep(Duration::from_millis(40)).await; me.stirred.store(false, Ordering::SeqCst); say(&json!({"is": "changed"})); });
    }
    /// A person known by their number has one chat, whatever the address it came by.
    async fn known(&self, client: &Client, jid: &Jid, other: Option<&Jid>) -> String {
        let jid = jid.to_non_ad();
        if !jid.is_lid() { return jid.to_string(); }
        let hidden = jid.to_string();
        if let Some(number) = other.map(Jid::to_non_ad).filter(Jid::is_pn) { self.with(|s| s.person(&number.to_string(), Some(&hidden), None)); return number.to_string(); }
        if let Some(number) = self.with(|s| Ok(s.number(&hidden))).flatten() { return number; }
        if let Ok(Some(entry)) = client.get_lid_pn_entry(&jid).await {
            let number = format!("{}@s.whatsapp.net", entry.phone_number);
            self.with(|s| s.person(&number, Some(&hidden), None));
            return number;
        }
        hidden
    }

    fn thumb(&self, chat: &str, id: &str, bytes: &Option<Vec<u8>>) -> String {
        let Some(bytes) = bytes.as_ref().filter(|b| b.len() > 100) else { return String::new() };
        let name = format!("Media/{}/{}.thumb.jpg", safe(chat), safe(id));
        let path = self.folder.join(&name);
        let kept = path.parent().map(std::fs::create_dir_all).is_some_and(|r| r.is_ok()) && std::fs::write(&path, bytes).is_ok();
        if kept { name } else { String::new() }
    }
    fn kept(&self, chat: &str, id: &str, date: i64, mine: bool, from: String, message: &wa::Message, told: Told) -> Kept {
        let raw = if told.ending.is_some() { codec::message_to_vec(message.get_base_message()) } else { vec![] };
        let thumb = self.thumb(chat, id, &told.thumb);
        Kept { chat: chat.into(), id: id.into(), date, mine, from, kind: told.kind, text: told.text, carried: told.carried.map(|c| Carried { thumb, ..c }), raw, fate: i64::from(mine), reply: told::quoted(message) }
    }

    async fn heard(self: &Arc<Self>, client: &Arc<Client>, message: &wa::Message, info: &whatsapp_rust::types::message::MessageInfo) {
        let source = &info.source;
        if info.is_status_stanza || source.chat.is_status_broadcast() || source.chat.is_newsletter() || source.chat.to_string().ends_with("@broadcast") { return; }
        let (mine, group) = (source.is_from_me, source.is_group);
        let other = if group { None } else if mine { source.recipient_alt.as_ref() } else { source.sender_alt.as_ref() };
        let chat = self.known(client, &source.chat, other).await;
        if let Some((id, words)) = told::changed(message) { self.with(|s| s.edit(&chat, &id, words.as_deref())); return self.stir(); }
        let Some(told) = told::told(message) else { return };
        let from = if group && !mine { self.known(client, &source.sender, source.sender_alt.as_ref()).await } else { String::new() };
        let who = if group { from.clone() } else { chat.clone() };
        let size = told.carried.as_ref().map_or(0, |c| c.size);
        let files = told.ending.is_some();
        let mut kept = self.kept(&chat, &info.id, info.timestamp.as_secs(), mine, from, message, told);
        if let Some(r) = &mut kept.reply && let Ok(jid) = r.who.parse::<Jid>() { r.who = self.known(client, &jid, None).await; }
        let fresh = self.with(|s| s.together(|s| { if !mine { s.pushed(&who, &info.push_name)?; } s.keep(&kept, !mine) })).unwrap_or(false);
        if !fresh { return; }
        self.stir();
        if group && self.with(|s| Ok(s.unnamed(&chat))) == Some(true) { self.named(client, &chat).await; }
        if files && size <= ALONE { self.fetch(client, &chat, Some(&info.id), 1); }
    }
    async fn named(self: &Arc<Self>, client: &Arc<Client>, chat: &str) {
        let Ok(jid) = chat.parse::<Jid>() else { return };
        if let Ok(meta) = client.groups().fetch_metadata(&jid).await { self.with(|s| s.chat(chat, meta.subject.as_deref(), None, None)); self.stir(); }
    }

    /// The conversations the phone hands over when it is linked, one at a time.
    fn history(self: &Arc<Self>, sync: &LazyHistorySync) {
        let mut stream = sync.stream();
        let mut counts: HashMap<String, i64> = HashMap::new();
        while let Ok(Some(one)) = stream.next_conversation() {
            let chat = match (&one.pn_jid, &one.id) { (Some(number), id) if id.ends_with("@lid") && !number.is_empty() => { self.with(|s| s.person(number, Some(id), None)); number.clone() } (_, id) => id.clone() };
            if chat.ends_with("@broadcast") || chat.ends_with("@newsletter") { continue; }
            let group = chat.ends_with("@g.us");
            let mut all = vec![];
            for m in one.messages.iter().filter_map(|m| m.message.as_option()) {
                let (Some(key), Some(message)) = (m.key.as_option(), m.message.as_option()) else { continue };
                let (Some(id), Some(told)) = (key.id.as_deref(), told::told(message)) else { continue };
                let mine = key.from_me == Some(true);
                let from = if group && !mine { key.participant.clone().or(m.participant.clone()).unwrap_or_default() } else { String::new() };
                let name = m.push_name.clone().filter(|_| !mine);
                let mut kept = self.kept(&chat, id, seconds(m.message_timestamp.unwrap_or(0)), mine, from, message, told);
                // Pending, at the server, arrived, read, played.
                if mine && let Some(status) = m.status { kept.fate = (status as i64 - 1).clamp(0, if group { 2 } else { 3 }); }
                all.push((name, kept));
            }
            let title = [&one.name, &one.display_name].into_iter().flatten().find(|n| !n.trim().is_empty()).cloned();
            self.with(|s| s.together(|s| {
                s.chat(&chat, title.as_deref().filter(|_| group), None, one.archived)?;
                if let (false, Some(name)) = (group, &title) { if chat.ends_with("@s.whatsapp.net") { s.person(&chat, None, Some(name))?; } }
                for (name, kept) in &all { if let Some(name) = name { s.pushed(if group { &kept.from } else { &chat }, name)?; } s.keep(kept, false)?; }
                Ok(())
            }));
            if let Some(n) = one.unread_count { counts.insert(chat, n as i64); }
        }
        let rest = stream.remainder();
        self.with(|s| s.together(|s| {
            for (chat, n) in &counts { s.chat(chat, None, Some(*n), None)?; if *n > 0 { s.pending(chat, *n)?; } }
            if let Ok(rest) = &rest {
                for p in &rest.pushnames { if let (Some(id), Some(name)) = (&p.id, &p.pushname) { s.pushed(id, name)?; } }
                for p in &rest.phone_number_to_lid_mappings { if let (Some(number), Some(hidden)) = (&p.pn_jid, &p.lid_jid) { s.person(number, Some(hidden), None)?; } }
            }
            Ok(())
        }));
        say(&json!({"is": "loading", "part": sync.progress().unwrap_or(0)}));
        self.stir();
    }

    /// Brings the files a chat has not here, a few at a time and the newest first.
    fn fetch(self: &Arc<Self>, client: &Arc<Client>, chat: &str, id: Option<&str>, most: i64) {
        for (id, raw) in self.with(|s| s.missing(chat, id, most)).unwrap_or_default() {
            let key = format!("{chat} {id}");
            if !self.asked.lock().unwrap().insert(key.clone()) { continue; }
            let (me, client, chat) = (self.clone(), client.clone(), chat.to_owned());
            tokio::spawn(async move {
                let Ok(_turn) = me.fetching.acquire().await else { return };
                let done = me.bring(&client, &chat, &id, &raw).await;
                me.asked.lock().unwrap().remove(&key);
                match done { Ok(()) => me.stir(), Err(_) => say(&json!({"is": "missing", "chat": chat, "id": id})) }
            });
        }
    }
    async fn bring(&self, client: &Client, chat: &str, id: &str, raw: &[u8]) -> Result<(), Fault> {
        let message = codec::message_decode(raw)?;
        let ending = told::told(&message).and_then(|t| t.ending).ok_or("no file")?;
        let what: &dyn Downloadable = if let Some(m) = message.image_message.as_option() { m } else if let Some(m) = message.video_message.as_option().or(message.ptv_message.as_option()) { m }
            else if let Some(m) = message.audio_message.as_option() { m } else if let Some(m) = message.document_message.as_option() { m } else if let Some(m) = message.sticker_message.as_option() { m } else { return Err("no file".into()) };
        let bytes = client.download(what, DownloadLimits::new(MOST, MOST)).await?;
        let name = format!("Media/{}/{}.{ending}", safe(chat), safe(id));
        let path = self.folder.join(&name);
        if let Some(folder) = path.parent() { std::fs::create_dir_all(folder)?; }
        // Whole or not at all: Bruh may be looking.
        let half = path.with_extension("parte");
        std::fs::write(&half, bytes)?;
        std::fs::rename(&half, &path)?;
        self.with(|s| s.arrived(chat, id, &name));
        Ok(())
    }
    /// The faces of the freshest chats that have none here.
    async fn faces(self: &Arc<Self>, client: &Arc<Client>) {
        let folder = self.folder.join("Media/Profile");
        if std::fs::create_dir_all(&folder).is_err() { return; }
        let had: HashSet<String> = std::fs::read_dir(&folder).into_iter().flatten().flatten().filter_map(|e| Some(e.file_name().to_str()?.rsplit_once('-')?.0.to_owned())).collect();
        for chat in self.with(|s| s.recent(60)).unwrap_or_default() {
            let Ok(jid) = chat.parse::<Jid>() else { continue };
            let id = chat.split('@').next().unwrap_or_default().to_owned();
            if had.contains(&id) { continue; }
            let target = if jid.is_group() { ProfilePictureTarget::Group(&jid) } else { ProfilePictureTarget::Contact(&jid) };
            if let Ok(ProfilePictureLookup::Found(picture)) = client.pictures().lookup(ProfilePictureRequest::new(target, ProfilePictureType::Preview)).await {
                let path = folder.join(format!("{}-{}.jpg", safe(&id), now()));
                let got = tokio::task::spawn_blocking(move || -> Result<(), Fault> { let bytes = ureq::get(&picture.url).call()?.body_mut().with_config().limit(4 << 20).read_to_vec()?; std::fs::write(path, bytes)?; Ok(()) }).await;
                if matches!(got, Ok(Ok(()))) { self.stir(); }
            }
            // Slowly: nobody waits for them, and it is somebody else's house.
            tokio::time::sleep(Duration::from_millis(350)).await;
        }
    }

    /// Read here is read everywhere, with the mark the user's own privacy allows.
    async fn read(self: &Arc<Self>, client: &Arc<Client>, chat: &str) {
        let unread = self.with(|s| s.read(chat)).unwrap_or_default();
        if unread.is_empty() { return; }
        self.stir();
        let Ok(jid) = chat.parse::<Jid>() else { return };
        let mut by: HashMap<&str, Vec<&str>> = HashMap::new();
        for (id, from) in &unread { by.entry(from).or_default().push(id); }
        for (from, ids) in by { let from = from.parse::<Jid>().ok(); let _ = client.mark_as_read(&jid, from.as_ref(), &ids).await; }
    }

    /// Up to where an action on a whole chat reaches, from the newest message kept here, along with its Unix cutoff.
    fn message_range(&self, chat: &str) -> Option<(SyncActionMessageRange, i64)> {
        let (id, mine, date, from) = self.with(|s| s.last_key(chat)).flatten()?;
        let jid = chat.parse::<Jid>().ok()?;
        let sender = from.parse::<Jid>().ok().filter(|_| !from.is_empty());
        let last = MessageRef::new(&jid, MessageId::new(id).ok()?, sender.as_ref(), mine).ok()?;
        Some((message_range(date, None, [(last, date)]), date))
    }

    /// What the user asked to be done with some chats, one after another: it stops at the first that fails. Here it changes
    /// only what WhatsApp took.
    async fn act(self: &Arc<Self>, client: &Arc<Client>, command: &str, chats: &[String], what: &Value) -> Result<(), Fault> {
        if chats.is_empty() { return Err("no chats".into()); }
        for chat in chats {
            let jid = chat.parse::<Jid>()?;
            match command {
                "archive" => {
                    let away = what["archived"].as_bool().unwrap_or(true);
                    let range = self.message_range(chat).map(|r| r.0);
                    if away { client.chat_actions().archive_chat(&jid, range).await?; } else { client.chat_actions().unarchive_chat(&jid, range).await?; }
                    self.with(|s| s.chat(chat, None, None, Some(away)));
                }
                "delete" => {
                    let range = self.message_range(chat);
                    let cutoff = range.as_ref().map(|r| r.1);
                    client.chat_actions().delete_chat(&jid, true, range.map(|r| r.0)).await?;
                    self.with(|s| s.delete_chat_before(chat, cutoff));
                }
                "mute" => {
                    let muted = what["muted"].as_bool().unwrap_or(true);
                    if muted { client.chat_actions().mute_chat(&jid).await?; } else { client.chat_actions().unmute_chat(&jid).await?; }
                    self.with(|s| s.mute(chat, muted));
                }
                "block" => client.blocking().block(&jid).await?,
                _ => return Err("unknown action".into()),
            }
            self.stir();
        }
        Ok(())
    }

    /// Words, or one file with its words. It is seen here at once, and taken away if it does not leave.
    async fn send(self: &Arc<Self>, client: &Arc<Client>, chat: &str, words: &str, file: Option<&Path>, reply: Option<&str>, shown: impl FnOnce()) -> Result<(), Fault> {
        let jid = chat.parse::<Jid>()?;
        let given = client.generate_message_id();
        let id = given.to_string();
        let context = match reply { Some(id) => self.context(client, chat, id), None => None };
        let message = match (file, context) {
            (None, None) => wa::Message::text(words),
            (None, Some(context)) => wa::Message::text_with_context(words, context),
            (Some(path), context) => { let mut m = carry(client, path, words).await?; if let Some(context) = context { m.set_context_info(context); } m }
        };
        let told = told::told(&message).ok_or("nothing to send")?;
        let ending = told.ending.clone();
        let mut kept = self.kept(chat, &id, now(), true, String::new(), &message, told);
        if let (Some(path), Some(ending), Some(c)) = (file, ending, &mut kept.carried) {
            let name = format!("Media/{}/{}.{ending}", safe(chat), safe(&id));
            let to = self.folder.join(&name);
            if to.parent().map(std::fs::create_dir_all).is_some_and(|r| r.is_ok()) && std::fs::copy(path, &to).is_ok() { c.path = name; }
        }
        // Nobody has it yet.
        kept.fate = 0;
        self.with(|s| s.keep(&kept, false));
        shown();
        self.stir();
        let options = SendOptions::default().with_message_id(given);
        if let Err(why) = client.send(SendRequest::new(&jid, message).with_options(options)).await { self.with(|s| s.forget(chat, &id)); self.stir(); return Err(why.into()); }
        if self.with(|s| s.fate(chat, &[id], 1)) == Some(true) { self.stir(); }
        Ok(())
    }
    /// What goes with an answer for the other to see which message it is of. Without that message here, it goes as any other.
    fn context(&self, client: &Client, chat: &str, id: &str) -> Option<wa::ContextInfo> {
        let (mine, from, words, raw) = self.with(|s| s.said(chat, id)).flatten()?;
        let who = if mine { client.pn()?.to_non_ad().to_string() } else if from.is_empty() { chat.to_owned() } else { from };
        let whole = codec::message_decode(&raw).ok().filter(|_| !raw.is_empty()).unwrap_or_else(|| wa::Message::text(words));
        Some(whatsapp_rust::wacore::proto_helpers::build_quote_context(id, who, &whole))
    }
}

/// The kind of a file by its ending: what WhatsApp shows is sent as such, the rest as a paper.
fn kind(path: &Path) -> (MediaType, &'static str) {
    match path.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
        Some("jpg" | "jpeg") => (MediaType::Image, "image/jpeg"), Some("png") => (MediaType::Image, "image/png"),
        Some("mp4" | "m4v") => (MediaType::Video, "video/mp4"),
        Some("mp3") => (MediaType::Audio, "audio/mpeg"), Some("m4a" | "aac") => (MediaType::Audio, "audio/mp4"), Some("ogg" | "opus") => (MediaType::Audio, "audio/ogg; codecs=opus"),
        Some("pdf") => (MediaType::Document, "application/pdf"), Some("txt" | "md" | "csv") => (MediaType::Document, "text/plain"), Some("zip") => (MediaType::Document, "application/zip"),
        _ => (MediaType::Document, "application/octet-stream"),
    }
}
async fn carry(client: &Client, path: &Path, words: &str) -> Result<wa::Message, Fault> {
    use whatsapp_rust::media::{AudioOptions, DocumentOptions, ImageOptions, VideoOptions, audio_message, document_message, image_message, video_message};
    let bytes = std::fs::read(path)?;
    let size = if bytes.starts_with(b"\x89PNG") && bytes.len() > 24 { let n = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]); Some((n(16), n(20))) } else { None };
    let (kind, mime) = kind(path);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let up = client.upload(bytes, kind, UploadOptions::new()).await?;
    let words = words.trim();
    Ok(match kind {
        MediaType::Image => {
            let o = ImageOptions::default().with_mimetype(mime);
            let mut m = image_message(up, if words.is_empty() { o } else { o.with_caption(words) });
            if let (Some((w, h)), Some(i)) = (size, m.image_message.as_option_mut()) { (i.width, i.height) = (Some(w), Some(h)); }
            m
        }
        MediaType::Video => { let o = VideoOptions::default().with_mimetype(mime); video_message(up, if words.is_empty() { o } else { o.with_caption(words) }) }
        MediaType::Audio => audio_message(up, AudioOptions::default().with_mimetype(mime)),
        _ => { let o = DocumentOptions::default().with_mimetype(mime).with_file_name(name.clone()).with_title(name); document_message(up, if words.is_empty() { o } else { o.with_caption(words) }) }
    })
}

async fn happened(me: Arc<Line>, event: Arc<Event>, client: Arc<Client>) {
    match &*event {
        Event::PairingQrCode(q) => say(&json!({"is": "code", "code": q.code, "seconds": q.timeout.as_secs()})),
        Event::PairingCode(c) => say(&json!({"is": "words", "code": c.code, "seconds": c.timeout.as_secs()})),
        Event::PairingCodeError(_) => say(&json!({"is": "refused"})),
        Event::PairingQrCodesExhausted(_) => say(&json!({"is": "late"})),
        Event::PairSuccess(_) => { let _ = std::fs::write(mark(&me.folder), b""); say(&json!({"is": "linked"})); }
        Event::Connected(_) => {
            note(&me.folder, "conectado");
            say(&json!({"is": "online"}));
            tokio::spawn(async move { tokio::time::sleep(Duration::from_secs(6)).await; me.faces(&client).await; });
        }
        Event::Disconnected(_) => { note(&me.folder, "cortado"); say(&json!({"is": "offline"})) }
        // It came and could not be opened: the library asks for it again by itself. A status is not of the inbox.
        Event::UndecryptableMessage(u) if !u.info.source.chat.is_status_broadcast() => note(&me.folder, &format!("sin descifrar: {} {:?}", if u.info.source.is_group { "grupo" } else { "persona" }, u.unavailable_type)),
        // Taken away from the phone.
        Event::LoggedOut(_) => { let _ = std::fs::remove_file(mark(&me.folder)); say(&json!({"is": "out"})); }
        Event::ClientOutdated(_) => say(&json!({"is": "old"})),
        Event::TemporaryBan(_) => say(&json!({"is": "banned"})),
        Event::Messages(batch) => for one in batch.messages.iter() { me.heard(&client, &one.message, &one.info).await; },
        Event::HistorySync(sync) => { let (me, sync) = (me.clone(), sync.clone()); let _ = tokio::task::spawn_blocking({ let handle = tokio::runtime::Handle::current(); move || { let _in = handle.enter(); me.history(&sync) } }).await; }
        // Read on the phone or in another window.
        Event::Receipt(r) if matches!(r.r#type, ReceiptType::ReadSelf | ReceiptType::PlayedSelf) => { let chat = me.known(&client, &r.source.chat, None).await; me.with(|s| s.read(&chat)); me.stir(); }
        // What became of one's own. In a group the first one to read it is not everybody: there it only says that it arrived.
        Event::Receipt(r) if !r.source.is_from_me && matches!(r.r#type, ReceiptType::Delivered | ReceiptType::Read | ReceiptType::Played) => {
            let chat = me.known(&client, &r.source.chat, None).await;
            let fate = if r.r#type == ReceiptType::Delivered || r.source.is_group { 2 } else { 3 };
            let ids: Vec<String> = r.message_ids.iter().map(|id| id.to_string()).collect();
            if me.with(|s| s.fate(&chat, &ids, fate)) == Some(true) { me.stir(); }
        }
        Event::MarkChatAsReadUpdate(u) if u.action.read == Some(true) => { let chat = me.known(&client, &u.jid, None).await; me.with(|s| s.read(&chat)); me.stir(); }
        Event::ArchiveUpdate(u) => { let chat = me.known(&client, &u.jid, None).await; me.with(|s| s.chat(&chat, None, None, u.action.archived)); me.stir(); }
        Event::DeleteChatUpdate(u) => {
            let chat = me.known(&client, &u.jid, None).await;
            let cutoff = u.action.message_range.as_option().and_then(|r| r.last_message_timestamp).or_else(|| u.action_timestamp.map(|at| at.as_secs())).or(Some(u.timestamp.as_secs()));
            me.with(|s| s.delete_chat_before(&chat, cutoff));
            me.stir();
        }
        Event::MuteUpdate(u) => { let chat = me.known(&client, &u.jid, None).await; me.with(|s| s.mute(&chat, u.action.muted == Some(true))); me.stir(); }
        Event::ContactUpdate(u) => {
            let name = u.action.full_name.clone().or(u.action.first_name.clone());
            let (jid, hidden) = (u.jid.to_non_ad(), u.action.lid_jid.clone());
            if jid.is_pn() { me.with(|s| s.person(&jid.to_string(), hidden.as_deref(), name.as_deref())); }
            else if let Some(number) = &u.action.pn_jid { me.with(|s| s.person(number, Some(&jid.to_string()), name.as_deref())); }
            me.stir();
        }
        Event::GroupUpdate(u) => me.named(&client, &u.group_jid.to_non_ad().to_string()).await,
        Event::PictureUpdate(u) => {
            // The old one goes and the new one is asked for in its turn.
            let chat = me.known(&client, &u.jid, None).await;
            let id = format!("{}-", chat.split('@').next().unwrap_or_default());
            for e in std::fs::read_dir(me.folder.join("Media/Profile")).into_iter().flatten().flatten() { if e.file_name().to_string_lossy().rsplit_once('-').is_some_and(|n| format!("{}-", n.0) == id) { let _ = std::fs::remove_file(e.path()); } }
            me.faces(&client).await;
        }
        _ => {}
    }
}

pub async fn run(folder: PathBuf, mut told: UnboundedReceiver<Value>) -> Result<(), String> {
    let fault = |e: &dyn std::fmt::Display| e.to_string();
    std::fs::create_dir_all(&folder).map_err(|e| fault(&e))?;
    // The keys of the session live here: only for the user.
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)); }
    let me = Arc::new(Line { store: Mutex::new(Store::open(&folder).map_err(|e| fault(&e))?), folder: folder.clone(), stirred: AtomicBool::new(false), fetching: Semaphore::new(4), asked: Mutex::default(), open: Mutex::default() });
    let mut phone = None;
    // Without a session nothing is asked of WhatsApp until the user wants one.
    while !mark(&folder).exists() {
        say(&json!({"is": "alone"}));
        let Some(what) = told.recv().await else { return Ok(()) };
        match what["do"].as_str() { Some("link") => { phone = what["phone"].as_str().map(str::to_owned).filter(|p| !p.is_empty()); break } Some("end") => return Ok(()), _ => {} }
    }
    // A new link starts clean: keys of one that ended would be refused.
    if !mark(&folder).exists() { for end in ["", "-wal", "-shm"] { let _ = std::fs::remove_file(folder.join(format!("sesion.db{end}"))); } }
    let keys = SqliteStore::open(folder.join("sesion.db").to_string_lossy().as_ref()).await.map_err(|e| fault(&e))?;
    let hears = me.clone();
    let mut bot = Bot::builder().with_backend(keys)
        .with_device_props(DevicePropsOverride::new().with_os("Bruh"))
        // It never says «online»: the phone would stop ringing.
        .with_presence_policy(PresencePolicy::Manual)
        .on_event(move |event, client| happened(hears.clone(), event, client));
    if let Some(phone) = phone { bot = bot.with_pair_code(PairCodeOptions { phone_number: phone, ..Default::default() }); }
    let bot = bot.build().await.map_err(|e| fault(&e))?;
    let client = bot.client();
    let mut running = bot.spawn();
    loop {
        let what = tokio::select! { what = told.recv() => what, _ = &mut running => { say(&json!({"is": "offline"})); return Ok(()) } };
        let Some(what) = what else { break };
        let chats: Vec<String> = what["chats"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(str::to_owned)).collect();
        match what["do"].as_str().unwrap_or("") {
            "end" => break,
            "open" => {
                *me.open.lock().unwrap() = chats.iter().cloned().collect();
                for chat in chats { me.fetch(&client, &chat, None, LOOKED); let (me, client) = (me.clone(), client.clone()); tokio::spawn(async move { me.read(&client, &chat).await }); }
            }
            "fetch" => if let (Some(chat), Some(id)) = (chats.first(), what["id"].as_str()) { me.fetch(&client, chat, Some(id), 1) },
            "send" => {
                let (me, client, what) = (me.clone(), client.clone(), what.clone());
                tokio::spawn(async move {
                    let chat = chats.first().cloned().unwrap_or_default();
                    let words = what["text"].as_str().unwrap_or("").to_owned();
                    let reply = what["reply"].as_str();
                    let files: Vec<PathBuf> = what["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str().map(PathBuf::from)).collect();
                    let shown = |n: usize| { let of = what["ref"].clone(); move || say(&json!({"is": "kept", "ref": of, "n": n})) };
                    let mut done = if files.is_empty() { me.send(&client, &chat, &words, None, reply, shown(0)).await } else { Ok(()) };
                    // The words go with the first.
                    for (n, file) in files.iter().enumerate() { if done.is_ok() { done = me.send(&client, &chat, if n == 0 { &words } else { "" }, Some(file), reply.filter(|_| n == 0), shown(n)).await; } }
                    say(&json!({"is": "sent", "ref": what["ref"], "ok": done.is_ok(), "why": done.err().map(|e| e.to_string())}));
                });
            }
            "archive" | "delete" | "mute" | "block" => {
                let (me, client, what) = (me.clone(), client.clone(), what.clone());
                tokio::spawn(async move {
                    let done = me.act(&client, what["do"].as_str().unwrap_or(""), &chats, &what).await;
                    say(&json!({"is": "acted", "ref": what["ref"], "ok": done.is_ok(), "why": done.err().map(|e| e.to_string())}));
                });
            }
            "leave" => {
                let _ = tokio::time::timeout(Duration::from_secs(8), client.logout()).await;
                let _ = std::fs::remove_file(mark(&folder));
                say(&json!({"is": "out"}));
                break;
            }
            _ => {}
        }
    }
    // What it was saving is saved before it goes.
    let _ = tokio::time::timeout(Duration::from_secs(5), running.shutdown()).await;
    Ok(())
}
