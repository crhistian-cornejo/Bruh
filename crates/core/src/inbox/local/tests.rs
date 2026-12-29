//! Made up databases with the tables and columns that are read. Nobody's messages are used.
use super::*;

fn archived(words: &str) -> String {
    let mut bytes = b"\x04\x0bstreamtyped\x81\xe8\x03\x84\x01@\x84\x84\x84\x12NSAttributedString\x00\x84\x84\x08NSObject\x00\x85\x92\x84\x84\x84\x08NSString\x01\x94\x84\x01+".to_vec();
    if words.len() < 128 { bytes.push(words.len() as u8); } else { bytes.push(0x81); bytes.extend((words.len() as u16).to_le_bytes()); }
    bytes.extend(words.as_bytes());
    bytes.extend(b"\x86\x84\x02iI\x01");
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

#[test]
fn the_words_inside_an_attributed_string() {
    assert_eq!(attributed(&archived("Hola, ¿qué tal?")), "Hola, ¿qué tal?");
    let long = "largo ".repeat(60);
    assert_eq!(attributed(&archived(&long)), long);
    assert_eq!((attributed(""), attributed("00ff"), attributed("zz")), (String::new(), String::new(), String::new()));
    // Cut short, it gives what there is instead of failing.
    let cut = archived("cortado");
    let words = cut.find("636F727461646F").unwrap();
    assert_eq!(attributed(&cut[..words + 6]), "cor");
}

#[test]
fn what_is_encoded_is_not_a_name() {
    for code in ["+IAE=:", "+IAE=", "CgRBbmE=", "ChoKEjM0NjAwMDAwMDAxEAE", "", "a\u{1}b"] { assert!(encoded(code), "{code:?}"); }
    for name in ["Ana", "Marta R.", "+34 600 000 001", "+34600000001", "李雷", "Leo=)", "JuanPabloSegundo", "🎉 Fiesta"] { assert!(!encoded(name), "{name:?}"); }
    assert_eq!((spaced("+34600000001"), spaced("+51999000111")), ("+34 600 000 001".into(), "+51 999 000 111".into()));
}

#[test]
fn what_is_not_there_is_told_apart() {
    assert_eq!(read(Source::IMessage, Path::new("/nada/chat.db"), 0.0), Err(Trouble::Missing));
}

/// A folder of its own for each test, gone when it ends.
#[cfg(target_os = "macos")]
struct Home(PathBuf);
#[cfg(target_os = "macos")]
impl Home {
    fn new() -> Home { let dir = std::env::temp_dir().join(format!("bruh-inbox-{}", crate::model::id())); std::fs::create_dir_all(&dir).unwrap(); Home(dir) }
    fn database(&self, name: &str, sql: &str) -> PathBuf {
        let path = self.0.join(name);
        let ran = crate::process::feed("/usr/bin/sqlite3", &[path.to_str().unwrap()], Path::new("/"), 20, Some(sql.as_bytes()), &[]).unwrap();
        assert!(ran.ok, "{}", ran.why());
        path
    }
    fn file(&self, name: &str) -> String {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"x").unwrap();
        path.canonicalize().unwrap().to_string_lossy().into_owned()
    }
}
#[cfg(target_os = "macos")]
impl Drop for Home { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

const NOW: f64 = 1_700_000_000.0;
fn apple(ago: f64) -> i64 { (NOW - ago - EPOCH) as i64 }

const MESSAGES: &str = "CREATE TABLE chat(ROWID INTEGER PRIMARY KEY, chat_identifier TEXT, display_name TEXT, style INTEGER);
    CREATE TABLE handle(ROWID INTEGER PRIMARY KEY, id TEXT);
    CREATE TABLE message(ROWID INTEGER PRIMARY KEY, guid TEXT, text TEXT, attributedBody BLOB, date INTEGER, is_from_me INTEGER, is_read INTEGER, handle_id INTEGER, cache_has_attachments INTEGER, item_type INTEGER, associated_message_type INTEGER);
    CREATE TABLE chat_message_join(chat_id INTEGER, message_id INTEGER);";

#[cfg(target_os = "macos")]
#[test]
fn messages_of_a_made_up_database() {
    let home = Home::new();
    let at = |ago: f64| ((NOW - ago - EPOCH) * 1e9) as i64;
    let path = home.database("chat.db", &format!("{MESSAGES}
        INSERT INTO chat VALUES(1,'+34600000001',NULL,45),(2,'chat99','Familia',43),(3,'+34600000003','',45),(4,'+34600000001',NULL,45);
        INSERT INTO handle VALUES(1,'+34600000001'),(2,'+34600000002');
        INSERT INTO message VALUES(1,'a','Hola',NULL,{},0,1,1,0,0,0),(2,'b',NULL,X'{}',{},0,0,1,0,0,0),(3,'c','Comemos el domingo',NULL,{},0,0,2,0,0,0),
          (4,'d','Voy',NULL,{},0,1,1,0,0,0),(5,'e','Ya voy yo',NULL,{},1,1,0,0,0,0),(6,'f','Le gustó',NULL,{},0,1,1,0,0,2000),(7,'g','Muy viejo',NULL,{},0,0,1,0,0,0),(8,'h','Hola',NULL,{},0,1,1,0,0,0);
        INSERT INTO chat_message_join VALUES(1,1),(1,2),(2,3),(3,4),(3,5),(1,6),(1,7),(4,8);",
        at(500.0), archived("¿Quedamos mañana?"), at(400.0), at(300.0), at(200.0), at(100.0), at(50.0), at(40.0 * 86400.0), at(499.0)));
    let all = read(Source::IMessage, &path, NOW).unwrap();
    // The one already answered comes, waiting for nothing; a reaction is not a message.
    assert_eq!(all.iter().map(|i| (i.who.as_str(), i.past, i.many)).collect::<Vec<_>>(), [("+34600000003", true, false), ("Familia", false, true), ("+34600000001", false, false)]);
    assert_eq!((all[0].subject.as_str(), all[0].read), ("Tú: Ya voy yo", true));
    assert_eq!((all[1].subject.as_str(), all[1].answers()), ("+34600000002: Comemos el domingo", false));
    assert_eq!((all[2].subject.as_str(), all[2].weight, all[2].read, all[2].answers()), ("¿Quedamos mañana?", 3, false, true));
    // The same words by SMS and by iMessage are said once, and both chats are one.
    assert_eq!(all[2].talk.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["Muy viejo", "Hola", "¿Quedamos mañana?"]);
    assert_eq!((all[2].chats.len(), all[2].body.ends_with("+34600000001: Hola\n+34600000001: ¿Quedamos mañana?")), (2, true));
    // What came before the first one in sight.
    assert_eq!(older(Source::IMessage, &path, &all[2].chats, all[2].talk[1].date).unwrap().iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["Muy viejo"]);
}

#[cfg(target_os = "macos")]
#[test]
fn people_have_the_name_of_the_contacts() {
    let home = Home::new();
    let at = |ago: f64| ((NOW - ago - EPOCH) * 1e9) as i64;
    // Numbers of this test alone: the names are the same for all that run beside it.
    people::know(Some(people::People::of([("+1 415 555 0101".to_owned(), "Grok Bot".to_owned()), ("955 550 102".to_owned(), "Ana Ruiz".to_owned())])));
    let path = home.database("chat.db", &format!("{MESSAGES}
        INSERT INTO chat VALUES(1,'+14155550101',NULL,45),(2,'chat7','Familia',43),(3,'+14155550199',NULL,45);
        INSERT INTO handle VALUES(1,'+14155550101'),(2,'+51955550102'),(3,'+14155550199');
        INSERT INTO message VALUES(1,'a','Hola',NULL,{},0,0,1,0,0,0),(2,'b','Comemos',NULL,{},0,0,2,0,0,0),(3,'c','Quién',NULL,{},0,0,3,0,0,0);
        INSERT INTO chat_message_join VALUES(1,1),(2,2),(3,3);", at(10.0), at(20.0), at(30.0)));
    let all = read(Source::IMessage, &path, NOW).unwrap();
    // The number is still where an answer goes; a stranger keeps theirs.
    assert_eq!(all.iter().map(|i| (i.who.as_str(), i.address.as_str(), i.subject.as_str())).collect::<Vec<_>>(), [("Grok Bot", "+14155550101", "Hola"), ("Familia", "", "Ana: Comemos"), ("+14155550199", "+14155550199", "Quién")]);
}

#[cfg(target_os = "macos")]
#[test]
fn what_messages_knows_of_what_was_sent() {
    let home = Home::new();
    let at = |ago: f64| ((NOW - ago - EPOCH) * 1e9) as i64;
    let path = home.database("chat.db", &format!("{MESSAGES}
        ALTER TABLE message ADD COLUMN service TEXT; ALTER TABLE message ADD COLUMN is_delivered INTEGER; ALTER TABLE message ADD COLUMN date_read INTEGER;
        INSERT INTO chat VALUES(1,'+34600000001',NULL,45); INSERT INTO handle VALUES(1,'+34600000001');
        INSERT INTO message VALUES(1,'a','Hola',NULL,{},0,1,1,0,0,0,'iMessage',1,{}),(2,'b','Voy',NULL,{},1,1,0,0,0,0,'iMessage',1,{}),(3,'c','Ya casi',NULL,{},1,1,0,0,0,0,'SMS',0,0),(4,'d','Bien',NULL,{},0,0,1,0,0,0,NULL,0,0);
        INSERT INTO chat_message_join VALUES(1,1),(1,2),(1,3),(1,4);", at(400.0), at(390.0), at(300.0), at(250.0), at(200.0), at(100.0)));
    let all = read(Source::IMessage, &path, NOW).unwrap();
    // When theirs was read is one's own business, and is not said of it.
    assert_eq!(all[0].talk.iter().map(|m| (m.sms, m.arrived, m.read.round())).collect::<Vec<_>>(), [(false, false, 0.0), (false, true, NOW - 250.0), (true, false, 0.0), (false, false, 0.0)]);
}

#[cfg(target_os = "macos")]
#[test]
fn attachments_of_messages_stay_in_their_folder() {
    let home = Home::new();
    let photo = home.file("Attachments/aa/foto.heic");
    let outside = Home::new();
    let secret = outside.file("secreto.txt");
    let path = home.database("chat.db", &format!("{MESSAGES}
        CREATE TABLE attachment(ROWID INTEGER PRIMARY KEY, filename TEXT, mime_type TEXT, transfer_name TEXT, total_bytes INTEGER);
        CREATE TABLE message_attachment_join(message_id INTEGER, attachment_id INTEGER);
        INSERT INTO chat VALUES(1,'+34600000001',NULL,45);
        INSERT INTO handle VALUES(1,'+34600000001');
        INSERT INTO message VALUES(1,'a','\u{fffc}Mira',NULL,{},0,1,1,1,0,0),(2,'b','\u{fffc}',NULL,{},0,1,1,1,0,0);
        INSERT INTO chat_message_join VALUES(1,1),(1,2);
        INSERT INTO attachment VALUES(1,'{photo}','image/heic','foto.heic',2048),(2,'{secret}','text/plain','secreto.txt',1);
        INSERT INTO message_attachment_join VALUES(1,1),(2,2);", apple(60.0), apple(30.0)));
    let talk = &read(Source::IMessage, &path, NOW).unwrap()[0].talk;
    let first = talk[0].media.as_ref().unwrap();
    assert_eq!((talk[0].text.as_str(), first.form, first.path.as_str()), ("Mira", Form::Photo, photo.as_str()));
    // A name that leads out of the folder of Messages is not opened.
    assert_eq!((talk[1].media.as_ref().unwrap().path.as_str(), talk[1].words().as_str()), ("", "Documento · secreto.txt"));
}

const WHATSAPP: &str = "CREATE TABLE ZWACHATSESSION(Z_PK INTEGER PRIMARY KEY, ZCONTACTJID TEXT, ZPARTNERNAME TEXT, ZUNREADCOUNT INTEGER, ZARCHIVED INTEGER, ZSESSIONTYPE INTEGER, ZLASTMESSAGEDATE REAL);
    CREATE TABLE ZWAGROUPMEMBER(Z_PK INTEGER PRIMARY KEY, ZCONTACTNAME TEXT, ZFIRSTNAME TEXT, ZMEMBERJID TEXT);
    CREATE TABLE ZWAMEDIAITEM(Z_PK INTEGER PRIMARY KEY, ZMEDIALOCALPATH TEXT, ZTITLE TEXT, ZFILESIZE INTEGER, ZMOVIEDURATION INTEGER, ZXMPPTHUMBPATH TEXT, ZASPECTRATIO REAL);
    CREATE TABLE ZWAMESSAGE(Z_PK INTEGER PRIMARY KEY, ZCHATSESSION INTEGER, ZGROUPMEMBER INTEGER, ZMEDIAITEM INTEGER, ZSTANZAID TEXT, ZTEXT TEXT, ZMESSAGEDATE REAL, ZISFROMME INTEGER, ZMESSAGETYPE INTEGER, ZFROMJID TEXT, ZTOJID TEXT);
    CREATE INDEX ZWAMESSAGE_ZCHATSESSION_INDEX ON ZWAMESSAGE(ZCHATSESSION);
    CREATE TABLE ZWAPROFILEPUSHNAME(Z_PK INTEGER PRIMARY KEY, ZJID TEXT, ZPUSHNAME TEXT);
    CREATE TABLE ZWAPROFILEPICTUREITEM(Z_PK INTEGER PRIMARY KEY, ZJID TEXT, ZPATH TEXT);";
fn session(pk: i64, jid: &str, name: &str, unread: i64, kind: i64, ago: f64) -> String { format!("INSERT INTO ZWACHATSESSION VALUES({pk},'{jid}','{name}',{unread},0,{kind},{});", apple(ago)) }
fn message(pk: i64, chat: i64, member: &str, media: &str, words: &str, ago: f64, mine: i64, kind: i64) -> String {
    format!("INSERT INTO ZWAMESSAGE VALUES({pk},{chat},{member},{media},'w{pk}','{words}',{},{mine},{kind},NULL,NULL);", apple(ago))
}

#[cfg(target_os = "macos")]
#[test]
fn whatsapp_as_its_app_has_it() {
    let home = Home::new();
    let face = home.file("Media/Profile/34600000001-1700000000.thumb");
    let newer = home.file("Media/Profile/111-222-1700000005.jpg");
    home.file("Media/Profile/111-222-1600000000.jpg");
    let sql = [WHATSAPP.to_owned(),
        session(1, "34600000001@s.whatsapp.net", "Marta", 2, 0, 90.0), session(2, "111-222@g.us", "Equipo", 0, 1, 30.0),
        // Status posts, broadcast lists and newsletters are not conversations.
        session(3, "34600000001@s.whatsapp.net", "Marta", 1, 3, 1.0), session(4, "1@broadcast", "Lista", 0, 2, 2.0), session(5, "9@newsletter", "Canal", 0, 0, 3.0),
        // The same person by a hidden address; one archived.
        session(6, "777@lid", "Marta R.", 0, 0, 120.0), session(7, "34600000009@s.whatsapp.net", "Viejo", 1, 0, 5.0), "UPDATE ZWACHATSESSION SET ZARCHIVED = 1 WHERE Z_PK = 7;".into(),
        // One where the user had the last word, and one with no name of its own.
        session(8, "34600000002@s.whatsapp.net", "+IAE=:", 0, 0, 200.0),
        message(1, 1, "NULL", "NULL", "Mira esto", 100.0, 0, 0), message(2, 1, "NULL", "NULL", "¿Vienes?", 90.0, 0, 0), message(3, 3, "NULL", "NULL", "mi estado", 1.0, 0, 1),
        message(4, 6, "NULL", "NULL", "Antes", 120.0, 0, 0), message(5, 8, "NULL", "NULL", "Claro", 200.0, 1, 0),
        "INSERT INTO ZWAGROUPMEMBER VALUES(1,'','+IAE=:','555@lid'),(2,NULL,'CgRBbmE=','34600000004@s.whatsapp.net'),(3,'Leo','Leo','34600000005@s.whatsapp.net'),(4,NULL,NULL,'888@lid');".into(),
        message(10, 2, "1", "NULL", "uno", 60.0, 0, 0), message(11, 2, "2", "NULL", "dos", 50.0, 0, 0), message(12, 2, "3", "NULL", "tres", 40.0, 0, 0), message(13, 2, "4", "NULL", "cuatro", 30.0, 0, 0),
        // Someone joined, and the number of someone changed: events.
        message(14, 2, "1", "NULL", "", 29.0, 0, 6), message(15, 2, "1", "NULL", "", 28.0, 0, 10),
        "INSERT INTO ZWAPROFILEPUSHNAME VALUES(1,'34600000002@s.whatsapp.net','Nico'),(2,'555@lid','Vale'),(3,'34600000001@s.whatsapp.net','otra');".into(),
    ].concat();
    let path = home.database("ChatStorage.sqlite", &sql);
    home.database("ContactsV2.sqlite", "CREATE TABLE ZWAADDRESSBOOKCONTACT(ZFULLNAME TEXT, ZWHATSAPPID TEXT, ZLID TEXT, ZPHONENUMBER TEXT);
        INSERT INTO ZWAADDRESSBOOKCONTACT VALUES('Marta Ruiz','34600000001@s.whatsapp.net','777@lid','+34 600 000 001');");
    let all = read(Source::WhatsApp, &path, NOW).unwrap();
    assert_eq!(all.iter().map(|i| (i.who.as_str(), i.many, i.past)).collect::<Vec<_>>(), [("Equipo", true, false), ("Marta", false, false), ("Nico", false, true)]);
    // No encoded name is ever shown: the name each one chose, the number, or none.
    assert_eq!(all[0].talk.iter().map(|m| m.who.as_str()).collect::<Vec<_>>(), ["Vale", "+34 600 000 004", "Leo", ""]);
    assert_eq!((all[0].picture.as_str(), all[0].subject.as_str(), all[0].read), (newer.as_str(), "cuatro", true));
    // The two sessions of Marta are one, with her number, her picture and both histories.
    assert_eq!((all[1].chats.len(), all[1].address.as_str(), all[1].picture.as_str(), all[1].read), (2, "+34600000001", face.as_str(), false));
    assert_eq!(all[1].talk.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["Antes", "Mira esto", "¿Vienes?"]);
    assert_eq!((all[2].subject.as_str(), all[2].weight), ("Tú: Claro", 2));
}

#[cfg(target_os = "macos")]
#[test]
fn a_busy_group_pushes_out_nobody() {
    let home = Home::new();
    let mut sql = [WHATSAPP.to_owned(), session(1, "111-222@g.us", "Ruido", 0, 1, 1.0), session(2, "34600000001@s.whatsapp.net", "Marta", 0, 0, 30.0 * 86400.0)].concat();
    for n in 0..900 { sql += &message(100 + n, 1, "NULL", "NULL", &format!("m{n}"), 1000.0 - n as f64, 0, 0); }
    sql += &message(2, 2, "NULL", "NULL", "¿Sigues ahí?", 30.0 * 86400.0, 0, 0);
    let path = home.database("ChatStorage.sqlite", &sql);
    let all = read(Source::WhatsApp, &path, NOW).unwrap();
    assert_eq!(all.iter().map(|i| (i.who.as_str(), i.talk.len(), i.past)).collect::<Vec<_>>(), [("Ruido", LAST, false), ("Marta", 1, true)]);
    assert_eq!(all[0].talk[LAST - 1].text, "m899");
    let before = older(Source::WhatsApp, &path, &all[0].chats, all[0].talk[0].date).unwrap();
    assert_eq!((before.len(), before[0].text.as_str(), before[PAGE - 1].text.as_str()), (PAGE, "m830", "m869"));
}

#[cfg(target_os = "macos")]
#[test]
fn kinds_of_whatsapp_and_their_files() {
    let home = Home::new();
    let photo = home.file("Message/Media/a/foto.jpg");
    let paper = home.file("Message/Media/a/plan.pdf");
    let outside = Home::new();
    let secret = outside.file("secreto.jpg");
    let sql = [WHATSAPP.to_owned(), session(1, "34600000001@s.whatsapp.net", "Marta", 0, 0, 1.0),
        format!("INSERT INTO ZWAMEDIAITEM VALUES(1,'Media/a/foto.jpg','La cima',10,0,NULL,1.5),(2,'Media/a/plan.pdf','Plan.pdf',2048,0,NULL,0),(3,'{secret}',NULL,1,0,NULL,0),(4,NULL,NULL,900,14,NULL,0),(5,'../../x',NULL,1,0,NULL,0);"),
        message(1, 1, "NULL", "1", "", 90.0, 0, 1), message(2, 1, "NULL", "2", "Plan.pdf", 80.0, 0, 8), message(3, 1, "NULL", "3", "", 70.0, 0, 1), message(4, 1, "NULL", "4", "", 60.0, 0, 3),
        message(5, 1, "NULL", "NULL", "", 50.0, 0, 14), message(6, 1, "NULL", "NULL", "", 40.0, 0, 59), message(7, 1, "NULL", "NULL", "", 30.0, 0, 99), message(8, 1, "NULL", "NULL", "https://ejemplo.com", 20.0, 0, 7),
        message(9, 1, "NULL", "NULL", "", 10.0, 0, 0), message(10, 1, "NULL", "5", "", 5.0, 0, 2),
    ].concat();
    let path = home.database("ChatStorage.sqlite", &sql);
    let talk = read(Source::WhatsApp, &path, NOW).unwrap()[0].talk.clone();
    assert_eq!(talk.iter().map(Message::words).collect::<Vec<_>>(), ["La cima", "Documento · Plan.pdf", "Foto", "Audio", "Mensaje eliminado", "Llamada", "https://ejemplo.com", "Vídeo"]);
    let media: Vec<&Media> = talk.iter().filter_map(|m| m.media.as_ref()).collect();
    assert_eq!((media[0].path.as_str(), media[0].ratio, media[1].path.as_str(), media[1].size), (photo.as_str(), 1.5, paper.as_str(), 2048));
    // What leads outside the folder of WhatsApp stays unopened; a voice note not downloaded keeps its length.
    assert_eq!((media[2].path.as_str(), media[3].path.as_str(), media[3].seconds, media[4].path.as_str()), ("", "", 14.0, ""));
}

#[cfg(target_os = "macos")]
#[test]
fn an_older_shape_of_the_database_is_still_read() {
    let home = Home::new();
    let path = home.database("ChatStorage.sqlite", &format!("CREATE TABLE ZWACHATSESSION(Z_PK INTEGER PRIMARY KEY, ZCONTACTJID TEXT);
        CREATE TABLE ZWAMESSAGE(Z_PK INTEGER PRIMARY KEY, ZCHATSESSION INTEGER, ZTEXT TEXT, ZMESSAGEDATE REAL, ZISFROMME INTEGER);
        INSERT INTO ZWACHATSESSION VALUES(1,'34600000001@s.whatsapp.net');
        INSERT INTO ZWAMESSAGE VALUES(1,1,'Hola',{},0);", apple(5.0)));
    let all = read(Source::WhatsApp, &path, NOW).unwrap();
    assert_eq!((all[0].who.as_str(), all[0].subject.as_str(), all[0].picture.as_str()), ("+34 600 000 001", "Hola", ""));
    let broken = home.database("otra.sqlite", "CREATE TABLE cosas(x INTEGER);");
    assert!(matches!(read(Source::WhatsApp, &broken, NOW), Err(Trouble::Failed(_))));
}

#[cfg(target_os = "macos")]
#[test]
fn what_whatsapp_kept_after_a_mark() {
    let home = Home::new();
    let sql = [WHATSAPP.to_owned(), session(1, "34600000001@s.whatsapp.net", "Marta", 0, 0, 90.0), message(4, 1, "NULL", "NULL", "Antes", 100.0, 1, 0)].concat();
    let path = home.database("ChatStorage.sqlite", &sql);
    assert_eq!((mark(&path), left(&path, 4)), (Ok(4), Ok(vec![])));
    let more = [message(5, 1, "NULL", "NULL", "De ella", 2.0, 0, 0), message(6, 1, "NULL", "NULL", "Voy", 1.0, 1, 0)].concat();
    assert!(crate::process::run("/usr/bin/sqlite3", &[path.to_str().unwrap(), &more], Path::new("/"), 20).unwrap().ok);
    assert_eq!(left(&path, 4), Ok(vec!["Voy".to_owned()]));
    assert_eq!(mark(&home.0.join("no.sqlite")), Err(Trouble::Missing));
}

#[cfg(target_os = "macos")]
#[test]
fn how_a_message_went() {
    let path = std::env::temp_dir().join(format!("bruh-{}.db", uuid::Uuid::new_v4()));
    let make = "CREATE TABLE message(text TEXT, is_from_me INT, is_sent INT, is_delivered INT, error INT); INSERT INTO message VALUES('antes',1,1,1,0);";
    assert!(std::process::Command::new("/usr/bin/sqlite3").arg(&path).arg(make).status().unwrap().success());
    let mark = imessage_mark(&path).unwrap();
    assert_eq!((mark, imessage_sent(&path, mark).unwrap()), (1, vec![]));
    let more = "INSERT INTO message VALUES('hola',1,1,0,0),('suyo',0,0,0,0),('mal',1,0,0,22),('aún',1,0,0,0);";
    assert!(std::process::Command::new("/usr/bin/sqlite3").arg(&path).arg(more).status().unwrap().success());
    let said: Vec<_> = imessage_sent(&path, mark).unwrap().into_iter().map(|s| (s.words, s.gone, s.failed)).collect();
    assert_eq!(said, [("hola".into(), true, false), ("mal".into(), false, true), ("aún".into(), false, false)]);
    let _ = std::fs::remove_file(path);
}
