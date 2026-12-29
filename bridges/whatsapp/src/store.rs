//! The messages, in the user's folder and in no other place. The tables are named as those of WhatsApp for Mac, only the few that
//! Bruh reads: so the inbox reads one or the other with the same questions.
use rusqlite::{Connection, OpenFlags, OptionalExtension, params, types::ValueRef};
use serde_json::{Map, Value, json};
use std::path::Path;

/// The dates of Apple count from 2001.
const EPOCH: i64 = 978_307_200;
pub type Failed = rusqlite::Error;

/// A message as it is kept.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    pub chat: String, pub id: String, pub date: i64, pub mine: bool, /// Who said it, in a group.
    pub from: String, pub kind: i64, pub text: String, pub carried: Option<Carried>,
    /// The whole of it, only for what has a file to bring later.
    pub raw: Vec<u8>,
    /// What became of one's own: 1 it left, 2 it arrived, 3 it was read. Zero when nobody has said.
    pub fate: i64,
    pub reply: Option<Quoted>,
}
/// The message that one answers, as it was told with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quoted { pub id: String, pub who: String, pub text: String, pub kind: i64 }
/// What comes with a message.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carried { pub title: String, pub size: i64, pub seconds: f64, pub ratio: f64, pub thumb: String, pub path: String, pub person: String }

pub struct Store { base: Connection, people: Connection, #[cfg(test)] folder: std::path::PathBuf }

impl Store {
    pub fn open(folder: &Path) -> Result<Store, Failed> {
        let base = Connection::open(folder.join("ChatStorage.sqlite"))?;
        // Bruh reads while this writes.
        base.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA busy_timeout=4000;
            CREATE TABLE IF NOT EXISTS ZWACHATSESSION(Z_PK INTEGER PRIMARY KEY, ZCONTACTJID TEXT UNIQUE, ZPARTNERNAME TEXT, ZUNREADCOUNT INTEGER DEFAULT 0, ZLASTMESSAGEDATE REAL, ZARCHIVED INTEGER DEFAULT 0);
            CREATE TABLE IF NOT EXISTS ZWAGROUPMEMBER(Z_PK INTEGER PRIMARY KEY, ZMEMBERJID TEXT UNIQUE);
            CREATE TABLE IF NOT EXISTS ZWAMEDIAITEM(Z_PK INTEGER PRIMARY KEY, ZMEDIALOCALPATH TEXT, ZTITLE TEXT, ZFILESIZE INTEGER, ZMOVIEDURATION REAL, ZXMPPTHUMBPATH TEXT, ZASPECTRATIO REAL, ZVCARDNAME TEXT);
            CREATE TABLE IF NOT EXISTS ZWAMESSAGE(Z_PK INTEGER PRIMARY KEY, ZCHATSESSION INTEGER, ZSTANZAID TEXT, ZMESSAGEDATE REAL, ZISFROMME INTEGER, ZGROUPMEMBER INTEGER, ZMEDIAITEM INTEGER, ZMESSAGETYPE INTEGER, ZTEXT TEXT, BREAD INTEGER DEFAULT 1, BRAW BLOB, UNIQUE(ZCHATSESSION, ZSTANZAID));
            CREATE INDEX IF NOT EXISTS BYDATE ON ZWAMESSAGE(ZCHATSESSION, ZMESSAGEDATE);
            CREATE TABLE IF NOT EXISTS ZWAPROFILEPUSHNAME(ZJID TEXT PRIMARY KEY, ZPUSHNAME TEXT);")?;
        // What came later, for a database from before.
        for (column, kind) in [("BFATE", "INTEGER DEFAULT 0"), ("BREPLY", "TEXT"), ("BREPLYWHO", "TEXT"), ("BREPLYTEXT", "TEXT"), ("BREPLYKIND", "INTEGER")] {
            let there = base.query_row("SELECT 1 FROM pragma_table_info('ZWAMESSAGE') WHERE name = ?1", [column], |_| Ok(())).optional()?.is_some();
            if !there { base.execute_batch(&format!("ALTER TABLE ZWAMESSAGE ADD COLUMN {column} {kind};"))?; }
        }
        for column in ["ZDELETED", "ZMUTED"] {
            let there = base.query_row("SELECT 1 FROM pragma_table_info('ZWACHATSESSION') WHERE name = ?1", [column], |_| Ok(())).optional()?.is_some();
            if !there { base.execute_batch(&format!("ALTER TABLE ZWACHATSESSION ADD COLUMN {column} INTEGER DEFAULT 0;"))?; }
        }
        let people = Connection::open(folder.join("ContactsV2.sqlite"))?;
        people.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA busy_timeout=4000;
            CREATE TABLE IF NOT EXISTS ZWAADDRESSBOOKCONTACT(ZWHATSAPPID TEXT PRIMARY KEY, ZLID TEXT, ZFULLNAME TEXT, ZPHONENUMBER TEXT);
            CREATE INDEX IF NOT EXISTS BYLID ON ZWAADDRESSBOOKCONTACT(ZLID);")?;
        Ok(Store { base, people, #[cfg(test)] folder: folder.to_path_buf() })
    }

    /// Many changes that are one: all of them or none, and far quicker.
    pub fn together<T>(&self, work: impl FnOnce(&Store) -> Result<T, Failed>) -> Result<T, Failed> {
        self.base.execute_batch("BEGIN")?;
        let done = work(self);
        self.base.execute_batch(if done.is_ok() { "COMMIT" } else { "ROLLBACK" })?;
        done
    }

    fn session(&self, chat: &str) -> Result<i64, Failed> {
        self.base.execute("INSERT OR IGNORE INTO ZWACHATSESSION(ZCONTACTJID) VALUES(?1)", [chat])?;
        self.base.query_row("SELECT Z_PK FROM ZWACHATSESSION WHERE ZCONTACTJID = ?1", [chat], |r| r.get(0))
    }
    /// The name of a group, how many are unread and whether it is put away: only what is said changes.
    pub fn chat(&self, chat: &str, name: Option<&str>, unread: Option<i64>, away: Option<bool>) -> Result<(), Failed> {
        let pk = self.session(chat)?;
        self.base.execute("UPDATE ZWACHATSESSION SET ZPARTNERNAME = COALESCE(?2, ZPARTNERNAME), ZUNREADCOUNT = COALESCE(?3, ZUNREADCOUNT), ZARCHIVED = COALESCE(?4, ZARCHIVED) WHERE Z_PK = ?1",
            params![pk, name.filter(|n| !n.trim().is_empty()), unread, away])?;
        Ok(())
    }
    pub fn unnamed(&self, chat: &str) -> bool {
        self.base.query_row("SELECT IFNULL(ZPARTNERNAME,'') = '' FROM ZWACHATSESSION WHERE ZCONTACTJID = ?1", [chat], |r| r.get(0)).unwrap_or(true)
    }

    /// Keeps one. False when it was here already, as the echo of what was sent from here.
    pub fn keep(&self, m: &Kept, unread: bool) -> Result<bool, Failed> {
        let pk = self.session(&m.chat)?;
        if self.base.query_row("SELECT 1 FROM ZWAMESSAGE WHERE ZCHATSESSION = ?1 AND ZSTANZAID = ?2", params![pk, m.id], |_| Ok(())).optional()?.is_some() { return Ok(false); }
        let member = if m.from.is_empty() { None } else {
            self.base.execute("INSERT OR IGNORE INTO ZWAGROUPMEMBER(ZMEMBERJID) VALUES(?1)", [&m.from])?;
            Some(self.base.query_row("SELECT Z_PK FROM ZWAGROUPMEMBER WHERE ZMEMBERJID = ?1", [&m.from], |r| r.get::<_, i64>(0))?)
        };
        let item = match &m.carried {
            None => None,
            Some(c) => {
                self.base.execute("INSERT INTO ZWAMEDIAITEM(ZMEDIALOCALPATH, ZTITLE, ZFILESIZE, ZMOVIEDURATION, ZXMPPTHUMBPATH, ZASPECTRATIO, ZVCARDNAME) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![c.path, c.title, c.size, c.seconds, c.thumb, c.ratio, c.person])?;
                Some(self.base.last_insert_rowid())
            }
        };
        let date = m.date - EPOCH;
        self.base.execute("INSERT INTO ZWAMESSAGE(ZCHATSESSION, ZSTANZAID, ZMESSAGEDATE, ZISFROMME, ZGROUPMEMBER, ZMEDIAITEM, ZMESSAGETYPE, ZTEXT, BREAD, BRAW, BFATE, BREPLY, BREPLYWHO, BREPLYTEXT, BREPLYKIND) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![pk, m.id, date, m.mine, member, item, m.kind, m.text, !unread, m.raw, m.fate, m.reply.as_ref().map(|r| &r.id), m.reply.as_ref().map(|r| &r.who), m.reply.as_ref().map(|r| &r.text), m.reply.as_ref().map(|r| r.kind)])?;
        // One's own words from any device say that the rest was read. A deleted chat that speaks again comes back, out of the archive too.
        self.base.execute("UPDATE ZWACHATSESSION SET ZARCHIVED = CASE WHEN IFNULL(ZDELETED, 0) = 1 THEN 0 ELSE ZARCHIVED END, ZDELETED = 0, ZLASTMESSAGEDATE = MAX(IFNULL(ZLASTMESSAGEDATE, 0), ?2), ZUNREADCOUNT = CASE WHEN ?3 THEN IFNULL(ZUNREADCOUNT, 0) + 1 WHEN ?4 THEN 0 ELSE ZUNREADCOUNT END WHERE Z_PK = ?1",
            params![pk, date, unread, m.mine])?;
        Ok(true)
    }
    /// The last so many of the others are still to be read, as the phone counts them.
    pub fn pending(&self, chat: &str, count: i64) -> Result<(), Failed> {
        self.base.execute("UPDATE ZWAMESSAGE SET BREAD = 0 WHERE Z_PK IN (SELECT m.Z_PK FROM ZWAMESSAGE m JOIN ZWACHATSESSION s ON s.Z_PK = m.ZCHATSESSION WHERE s.ZCONTACTJID = ?1 AND m.ZISFROMME = 0 ORDER BY m.ZMESSAGEDATE DESC LIMIT ?2)", params![chat, count])?;
        Ok(())
    }
    /// Everything of a chat is read. Gives those that were not, each with who said it, to tell WhatsApp.
    pub fn read(&self, chat: &str) -> Result<Vec<(String, String)>, Failed> {
        let mut asked = self.base.prepare("SELECT m.ZSTANZAID, IFNULL(g.ZMEMBERJID, '') FROM ZWAMESSAGE m JOIN ZWACHATSESSION s ON s.Z_PK = m.ZCHATSESSION LEFT JOIN ZWAGROUPMEMBER g ON g.Z_PK = m.ZGROUPMEMBER WHERE s.ZCONTACTJID = ?1 AND m.BREAD = 0 AND m.ZISFROMME = 0 ORDER BY m.ZMESSAGEDATE DESC LIMIT 300")?;
        let all = asked.query_map([chat], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<Vec<_>, _>>()?;
        self.base.execute("UPDATE ZWAMESSAGE SET BREAD = 1 WHERE BREAD = 0 AND ZCHATSESSION IN (SELECT Z_PK FROM ZWACHATSESSION WHERE ZCONTACTJID = ?1)", [chat])?;
        self.base.execute("UPDATE ZWACHATSESSION SET ZUNREADCOUNT = 0 WHERE ZCONTACTJID = ?1", [chat])?;
        Ok(all)
    }

    /// What became of some of one's own. It only goes forward: that it arrived may be told after that it was read. True when something changed.
    pub fn fate(&self, chat: &str, ids: &[String], fate: i64) -> Result<bool, Failed> {
        let mut changed = 0;
        for id in ids {
            changed += self.base.execute("UPDATE ZWAMESSAGE SET BFATE = ?3 WHERE ZSTANZAID = ?2 AND ZISFROMME = 1 AND IFNULL(BFATE, 0) < ?3 AND ZCHATSESSION IN (SELECT Z_PK FROM ZWACHATSESSION WHERE ZCONTACTJID = ?1)", params![chat, id, fate])?;
        }
        Ok(changed > 0)
    }
    /// One that is going to be answered: whether it is one's own, who said it in a group, its words and the whole of it when it is kept.
    #[allow(clippy::type_complexity)]
    pub fn said(&self, chat: &str, id: &str) -> Result<Option<(bool, String, String, Vec<u8>)>, Failed> {
        self.base.query_row("SELECT m.ZISFROMME, IFNULL(g.ZMEMBERJID, ''), IFNULL(m.ZTEXT, ''), IFNULL(m.BRAW, x'') FROM ZWAMESSAGE m JOIN ZWACHATSESSION s ON s.Z_PK = m.ZCHATSESSION LEFT JOIN ZWAGROUPMEMBER g ON g.Z_PK = m.ZGROUPMEMBER WHERE s.ZCONTACTJID = ?1 AND m.ZSTANZAID = ?2",
            [chat, id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).optional()
    }

    /// The newest message of a chat: which one, whether it is one's own, when (Unix seconds) and who said it in a group.
    /// WhatsApp wants it to know up to where an action on the whole chat reaches.
    pub fn last_key(&self, chat: &str) -> Result<Option<(String, bool, i64, String)>, Failed> {
        self.base.query_row("SELECT m.ZSTANZAID, m.ZISFROMME, m.ZMESSAGEDATE, IFNULL(g.ZMEMBERJID, '') FROM ZWAMESSAGE m JOIN ZWACHATSESSION s ON s.Z_PK = m.ZCHATSESSION LEFT JOIN ZWAGROUPMEMBER g ON g.Z_PK = m.ZGROUPMEMBER WHERE s.ZCONTACTJID = ?1 AND IFNULL(m.ZSTANZAID, '') <> '' ORDER BY m.ZMESSAGEDATE DESC, m.Z_PK DESC LIMIT 1",
            [chat], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, f64>(2)? as i64 + EPOCH, r.get(3)?))).optional()
    }
    /// The chat was deleted: its messages go, and the session stays marked so it is not shown.
    #[cfg(test)]
    pub fn delete_chat(&self, chat: &str) -> Result<(), Failed> { self.delete_chat_before(chat, None) }
    /// Deletes messages up to `up_to_unix` (inclusive), keeping any message that arrived later intact.
    pub fn delete_chat_before(&self, chat: &str, up_to_unix: Option<i64>) -> Result<(), Failed> {
        self.together(|s| {
            let of = "IN (SELECT Z_PK FROM ZWACHATSESSION WHERE ZCONTACTJID = ?1)";
            match up_to_unix {
                Some(ts) => {
                    let cut = (ts - EPOCH) as f64;
                    s.base.execute(&format!("DELETE FROM ZWAMEDIAITEM WHERE Z_PK IN (SELECT ZMEDIAITEM FROM ZWAMESSAGE WHERE ZMEDIAITEM IS NOT NULL AND ZCHATSESSION {of} AND ZMESSAGEDATE <= ?2)"), params![chat, cut])?;
                    s.base.execute(&format!("DELETE FROM ZWAMESSAGE WHERE ZCHATSESSION {of} AND ZMESSAGEDATE <= ?2"), params![chat, cut])?;
                    let left: i64 = s.base.query_row(&format!("SELECT COUNT(*) FROM ZWAMESSAGE WHERE ZCHATSESSION {of}"), [chat], |r| r.get(0))?;
                    if left == 0 {
                        s.base.execute("UPDATE ZWACHATSESSION SET ZDELETED = 1, ZUNREADCOUNT = 0, ZARCHIVED = 1 WHERE ZCONTACTJID = ?1", [chat])?;
                    } else {
                        s.base.execute(&format!("UPDATE ZWACHATSESSION SET ZDELETED = 0, ZLASTMESSAGEDATE = (SELECT MAX(ZMESSAGEDATE) FROM ZWAMESSAGE WHERE ZCHATSESSION {of}), ZUNREADCOUNT = (SELECT COUNT(*) FROM ZWAMESSAGE WHERE ZCHATSESSION {of} AND ZISFROMME = 0 AND BREAD = 0) WHERE ZCONTACTJID = ?1"), [chat])?;
                    }
                }
                None => {
                    s.base.execute(&format!("DELETE FROM ZWAMEDIAITEM WHERE Z_PK IN (SELECT ZMEDIAITEM FROM ZWAMESSAGE WHERE ZMEDIAITEM IS NOT NULL AND ZCHATSESSION {of})"), [chat])?;
                    s.base.execute(&format!("DELETE FROM ZWAMESSAGE WHERE ZCHATSESSION {of}"), [chat])?;
                    s.base.execute("UPDATE ZWACHATSESSION SET ZDELETED = 1, ZUNREADCOUNT = 0, ZARCHIVED = 1 WHERE ZCONTACTJID = ?1", [chat])?;
                }
            }
            Ok(())
        })
    }
    pub fn mute(&self, chat: &str, muted: bool) -> Result<(), Failed> {
        let pk = self.session(chat)?;
        self.base.execute("UPDATE ZWACHATSESSION SET ZMUTED = ?2 WHERE Z_PK = ?1", params![pk, muted])?;
        Ok(())
    }

    /// The words of one changed, or it was taken back.
    pub fn edit(&self, chat: &str, id: &str, words: Option<&str>) -> Result<(), Failed> {
        let of = "ZSTANZAID = ?2 AND ZCHATSESSION IN (SELECT Z_PK FROM ZWACHATSESSION WHERE ZCONTACTJID = ?1)";
        match words {
            Some(words) => self.base.execute(&format!("UPDATE ZWAMESSAGE SET ZTEXT = ?3 WHERE {of}"), params![chat, id, words])?,
            None => self.base.execute(&format!("UPDATE ZWAMESSAGE SET ZTEXT = '', ZMESSAGETYPE = 14, ZMEDIAITEM = NULL, BRAW = NULL WHERE {of}"), params![chat, id])?,
        };
        Ok(())
    }
    /// One that did not leave is not kept as if it had.
    pub fn forget(&self, chat: &str, id: &str) -> Result<(), Failed> {
        self.base.execute("DELETE FROM ZWAMESSAGE WHERE ZSTANZAID = ?2 AND ZCHATSESSION IN (SELECT Z_PK FROM ZWACHATSESSION WHERE ZCONTACTJID = ?1)", params![chat, id])?;
        Ok(())
    }

    /// The files of a chat that are not here yet, the newest first: which message, and the whole of it.
    pub fn missing(&self, chat: &str, id: Option<&str>, most: i64) -> Result<Vec<(String, Vec<u8>)>, Failed> {
        let mut asked = self.base.prepare("SELECT m.ZSTANZAID, m.BRAW FROM (SELECT x.* FROM ZWAMESSAGE x JOIN ZWACHATSESSION s ON s.Z_PK = x.ZCHATSESSION WHERE s.ZCONTACTJID = ?1 AND (?2 IS NULL OR x.ZSTANZAID = ?2) ORDER BY x.ZMESSAGEDATE DESC LIMIT ?3) m JOIN ZWAMEDIAITEM i ON i.Z_PK = m.ZMEDIAITEM WHERE IFNULL(i.ZMEDIALOCALPATH, '') = '' AND LENGTH(m.BRAW) > 0")?;
        asked.query_map(params![chat, id, most], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
    }
    pub fn arrived(&self, chat: &str, id: &str, path: &str) -> Result<(), Failed> {
        self.base.execute("UPDATE ZWAMEDIAITEM SET ZMEDIALOCALPATH = ?3 WHERE Z_PK IN (SELECT m.ZMEDIAITEM FROM ZWAMESSAGE m JOIN ZWACHATSESSION s ON s.Z_PK = m.ZCHATSESSION WHERE s.ZCONTACTJID = ?1 AND m.ZSTANZAID = ?2)", params![chat, id, path])?;
        Ok(())
    }

    /// The name a person gave themself.
    pub fn pushed(&self, who: &str, name: &str) -> Result<(), Failed> {
        if name.trim().is_empty() || name == "-" { return Ok(()); }
        self.base.execute("INSERT INTO ZWAPROFILEPUSHNAME VALUES(?1, ?2) ON CONFLICT(ZJID) DO UPDATE SET ZPUSHNAME = ?2 WHERE ZPUSHNAME <> ?2", [who, name])?;
        Ok(())
    }
    /// A person of the address book: their number, the address that hides it, and how the user calls them.
    pub fn person(&self, number: &str, hidden: Option<&str>, name: Option<&str>) -> Result<(), Failed> {
        let digits = number.split('@').next().unwrap_or_default();
        if digits.is_empty() { return Ok(()); }
        self.people.execute("INSERT INTO ZWAADDRESSBOOKCONTACT(ZWHATSAPPID, ZLID, ZFULLNAME, ZPHONENUMBER) VALUES(?1, ?2, ?3, ?4) ON CONFLICT(ZWHATSAPPID) DO UPDATE SET ZLID = COALESCE(?2, ZLID), ZFULLNAME = COALESCE(?3, ZFULLNAME)",
            params![format!("{digits}@s.whatsapp.net"), hidden, name.filter(|n| !n.trim().is_empty()), format!("+{digits}")])?;
        Ok(())
    }
    /// The number behind an address that hides it, when it is known.
    pub fn number(&self, hidden: &str) -> Option<String> {
        self.people.query_row("SELECT ZWHATSAPPID FROM ZWAADDRESSBOOKCONTACT WHERE ZLID = ?1", [hidden], |r| r.get(0)).optional().ok().flatten()
    }
    /// The freshest chats, to bring their pictures.
    pub fn recent(&self, most: i64) -> Result<Vec<String>, Failed> {
        let mut asked = self.base.prepare("SELECT ZCONTACTJID FROM ZWACHATSESSION WHERE ZLASTMESSAGEDATE IS NOT NULL AND ZARCHIVED = 0 AND IFNULL(ZDELETED, 0) = 0 ORDER BY ZLASTMESSAGEDATE DESC LIMIT ?1")?;
        asked.query_map([most], |r| r.get(0))?.collect()
    }
}

/// The rows of a question as `sqlite3 -json` gives them, for the systems that do not bring it. It only reads.
pub fn answer(path: &Path, sql: &str) -> Result<Value, Failed> {
    let base = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    base.execute_batch("PRAGMA busy_timeout=3000;")?;
    let mut asked = base.prepare(sql)?;
    let names: Vec<String> = asked.column_names().into_iter().map(str::to_owned).collect();
    let mut rows = asked.query([])?;
    let mut all = vec![];
    while let Some(row) = rows.next()? {
        let mut one = Map::new();
        for (n, name) in names.iter().enumerate() {
            one.insert(name.clone(), match row.get_ref(n)? {
                ValueRef::Null => Value::Null, ValueRef::Integer(i) => json!(i), ValueRef::Real(r) => json!(r),
                ValueRef::Text(t) | ValueRef::Blob(t) => json!(String::from_utf8_lossy(t)),
            });
        }
        all.push(Value::Object(one));
    }
    Ok(Value::Array(all))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn store(name: &str) -> Store {
        let folder = std::env::temp_dir().join(format!("bruh-whatsapp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Store::open(&folder).unwrap()
    }
    fn said(id: &str, date: i64, mine: bool) -> Kept { Kept { chat: "34600@s.whatsapp.net".into(), id: id.into(), date, mine, text: id.into(), ..Kept::default() } }

    #[test]
    fn what_comes_counts_until_it_is_read() {
        let s = store("cuenta");
        assert!(s.keep(&said("a", 1_700_000_000, false), true).unwrap() && s.keep(&said("b", 1_700_000_001, false), true).unwrap());
        // The echo of one that is here is not another.
        assert!(!s.keep(&said("b", 1_700_000_001, false), true).unwrap());
        let count = |s: &Store| answer(&s.folder.join("ChatStorage.sqlite"), "SELECT ZUNREADCOUNT AS n FROM ZWACHATSESSION").unwrap()[0]["n"].as_i64();
        assert_eq!(count(&s), Some(2));
        assert_eq!(s.read("34600@s.whatsapp.net").unwrap().len(), 2);
        assert_eq!((count(&s), s.read("34600@s.whatsapp.net").unwrap().len()), (Some(0), 0), "WhatsApp is told once");
        // Answering from the phone reads it too.
        s.keep(&said("c", 1_700_000_002, false), true).unwrap();
        s.keep(&said("d", 1_700_000_003, true), false).unwrap();
        assert_eq!(count(&s), Some(0));
        let _ = std::fs::remove_dir_all(&s.folder);
    }
    #[test]
    fn a_file_is_asked_for_until_it_is_here() {
        let s = store("archivo");
        s.keep(&Kept { kind: 1, carried: Some(Carried::default()), raw: vec![1], ..said("foto", 1_700_000_000, false) }, true).unwrap();
        s.keep(&said("palabras", 1_700_000_001, false), true).unwrap();
        let chat = "34600@s.whatsapp.net";
        assert_eq!(s.missing(chat, None, 40).unwrap(), [("foto".to_owned(), vec![1])]);
        assert!(s.missing(chat, Some("palabras"), 1).unwrap().is_empty());
        s.arrived(chat, "foto", "Media/foto.jpg").unwrap();
        assert!(s.missing(chat, None, 40).unwrap().is_empty());
        // Taken back, nothing of it stays to be shown.
        s.edit(chat, "foto", None).unwrap();
        assert_eq!(answer(&s.folder.join("ChatStorage.sqlite"), "SELECT ZMESSAGETYPE AS t, ZMEDIAITEM AS i FROM ZWAMESSAGE WHERE ZSTANZAID = 'foto'").unwrap()[0], json!({"t": 14, "i": null}));
        let _ = std::fs::remove_dir_all(&s.folder);
    }
    #[test]
    fn what_became_of_it_only_goes_forward() {
        let s = store("destino");
        let chat = "34600@s.whatsapp.net";
        let quoted = Quoted { id: "b".into(), who: chat.into(), text: "¿Vienes?".into(), kind: 0 };
        s.keep(&Kept { fate: 1, reply: Some(quoted), ..said("a", 1_700_000_000, true) }, false).unwrap();
        s.keep(&said("b", 1_700_000_001, false), true).unwrap();
        let all = ["a".to_owned(), "b".to_owned()];
        assert!(s.fate(chat, &all, 3).unwrap() && !s.fate(chat, &all, 2).unwrap() && !s.fate(chat, &all, 3).unwrap());
        let kept = answer(&s.folder.join("ChatStorage.sqlite"), "SELECT ZSTANZAID AS id, BFATE AS f, BREPLY AS r, BREPLYTEXT AS t FROM ZWAMESSAGE ORDER BY Z_PK").unwrap();
        // The other's is not one's own: nothing is said of it.
        assert_eq!(kept, json!([{"id": "a", "f": 3, "r": "b", "t": "¿Vienes?"}, {"id": "b", "f": 0, "r": null, "t": null}]));
        assert_eq!(s.said(chat, "a").unwrap(), Some((true, String::new(), "a".into(), vec![])));
        assert_eq!(s.said(chat, "z").unwrap(), None);
        let _ = std::fs::remove_dir_all(&s.folder);
    }
    /// A database from before the marks opens, and keeps what it had.
    #[test]
    fn one_from_before_grows() {
        let folder = std::env::temp_dir().join(format!("bruh-whatsapp-antes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Connection::open(folder.join("ChatStorage.sqlite")).unwrap().execute_batch("CREATE TABLE ZWAMESSAGE(Z_PK INTEGER PRIMARY KEY, ZCHATSESSION INTEGER, ZSTANZAID TEXT, ZMESSAGEDATE REAL, ZISFROMME INTEGER, ZGROUPMEMBER INTEGER, ZMEDIAITEM INTEGER, ZMESSAGETYPE INTEGER, ZTEXT TEXT, BREAD INTEGER DEFAULT 1, BRAW BLOB, UNIQUE(ZCHATSESSION, ZSTANZAID));
            INSERT INTO ZWAMESSAGE(ZCHATSESSION, ZSTANZAID, ZISFROMME, ZTEXT) VALUES(1, 'viejo', 1, 'Hola');").unwrap();
        for _ in 0..2 { drop(Store::open(&folder).unwrap()); }
        assert_eq!(answer(&folder.join("ChatStorage.sqlite"), "SELECT ZTEXT AS t, IFNULL(BFATE, 0) AS f FROM ZWAMESSAGE").unwrap(), json!([{"t": "Hola", "f": 0}]));
        let _ = std::fs::remove_dir_all(&folder);
    }
    /// A database from before chats could be deleted or muted opens, and keeps its chats.
    #[test]
    fn chats_from_before_grow() {
        let folder = std::env::temp_dir().join(format!("bruh-whatsapp-chats-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Connection::open(folder.join("ChatStorage.sqlite")).unwrap().execute_batch("CREATE TABLE ZWACHATSESSION(Z_PK INTEGER PRIMARY KEY, ZCONTACTJID TEXT UNIQUE, ZPARTNERNAME TEXT, ZUNREADCOUNT INTEGER DEFAULT 0, ZLASTMESSAGEDATE REAL, ZARCHIVED INTEGER DEFAULT 0);
            INSERT INTO ZWACHATSESSION(ZCONTACTJID, ZLASTMESSAGEDATE) VALUES('34600@s.whatsapp.net', 1);").unwrap();
        for _ in 0..2 { drop(Store::open(&folder).unwrap()); }
        assert_eq!(answer(&folder.join("ChatStorage.sqlite"), "SELECT ZDELETED AS d, ZMUTED AS m FROM ZWACHATSESSION").unwrap(), json!([{"d": 0, "m": 0}]));
        assert_eq!(Store::open(&folder).unwrap().recent(5).unwrap(), ["34600@s.whatsapp.net"]);
        let _ = std::fs::remove_dir_all(&folder);
    }
    #[test]
    fn the_last_key_is_that_of_the_newest() {
        let s = store("ultimo");
        let chat = "34600@s.whatsapp.net";
        assert_eq!(s.last_key(chat).unwrap(), None);
        s.keep(&said("b", 1_700_000_001, true), false).unwrap();
        // One that comes late and is older does not take its place.
        s.keep(&said("a", 1_700_000_000, false), true).unwrap();
        assert_eq!(s.last_key(chat).unwrap(), Some(("b".into(), true, 1_700_000_001, String::new())));
        let group = "1@g.us";
        s.keep(&Kept { chat: group.into(), from: "34600@s.whatsapp.net".into(), ..said("g", 1_700_000_005, false) }, true).unwrap();
        assert_eq!(s.last_key(group).unwrap(), Some(("g".into(), false, 1_700_000_005, "34600@s.whatsapp.net".into())));
        let _ = std::fs::remove_dir_all(&s.folder);
    }
    #[test]
    fn a_deleted_chat_goes_and_comes_back_if_they_write_again() {
        let s = store("borrado");
        let chat = "34600@s.whatsapp.net";
        let state = |s: &Store| answer(&s.folder.join("ChatStorage.sqlite"), "SELECT ZDELETED AS d, ZARCHIVED AS a, ZUNREADCOUNT AS n, (SELECT COUNT(*) FROM ZWAMESSAGE) AS m, (SELECT COUNT(*) FROM ZWAMEDIAITEM) AS f FROM ZWACHATSESSION WHERE ZCONTACTJID = '34600@s.whatsapp.net'").unwrap()[0].clone();
        s.keep(&Kept { carried: Some(Carried::default()), ..said("a", 1_700_000_000, false) }, true).unwrap();
        s.keep(&Kept { chat: "1@g.us".into(), ..said("otro", 1_700_000_000, true) }, false).unwrap();
        s.delete_chat(chat).unwrap();
        // The other chat keeps its message.
        assert_eq!(state(&s), json!({"d": 1, "a": 1, "n": 0, "m": 1, "f": 0}));
        assert_eq!((s.recent(5).unwrap(), s.last_key(chat).unwrap()), (vec!["1@g.us".to_owned()], None));
        s.keep(&said("b", 1_700_000_009, false), true).unwrap();
        assert_eq!(state(&s), json!({"d": 0, "a": 0, "n": 1, "m": 2, "f": 0}));
        assert_eq!(s.recent(5).unwrap(), [chat, "1@g.us"]);
        // One that was only archived stays archived when it speaks.
        s.chat(chat, None, None, Some(true)).unwrap();
        s.keep(&said("c", 1_700_000_010, false), true).unwrap();
        assert_eq!(state(&s)["a"], 1);
        // Deleting up to a cutoff keeps any newer message that arrived meanwhile.
        s.keep(&said("d", 1_700_000_020, false), true).unwrap();
        s.delete_chat_before(chat, Some(1_700_000_015)).unwrap();
        assert_eq!(s.last_key(chat).unwrap(), Some(("d".into(), false, 1_700_000_020, String::new())));
        assert_eq!(state(&s)["d"], 0);
        let _ = std::fs::remove_dir_all(&s.folder);
    }
    #[test]
    fn a_chat_is_muted_and_not() {
        let s = store("silencio");
        let chat = "34600@s.whatsapp.net";
        let muted = |s: &Store| answer(&s.folder.join("ChatStorage.sqlite"), "SELECT ZMUTED AS m FROM ZWACHATSESSION").unwrap();
        s.mute(chat, true).unwrap();
        assert_eq!(muted(&s), json!([{"m": 1}]));
        s.mute(chat, false).unwrap();
        assert_eq!(muted(&s), json!([{"m": 0}]));
        let _ = std::fs::remove_dir_all(&s.folder);
    }
    #[test]
    fn a_hidden_address_leads_to_its_number() {
        let s = store("oculto");
        s.person("34600", Some("99@lid"), None).unwrap();
        s.person("34600@s.whatsapp.net", None, Some("Ana")).unwrap();
        assert_eq!(s.number("99@lid").as_deref(), Some("34600@s.whatsapp.net"));
        let _ = std::fs::remove_dir_all(&s.folder);
    }
}
