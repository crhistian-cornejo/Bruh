//! Chats of nobody, for the photos: databases shaped as those of WhatsApp and Messages, with pictures, films and papers drawn on
//! the spot, read by the same engine as the real ones. No face, name or word is anyone's.
use bruh_core::inbox::{Item, Source, local};
use std::{collections::HashMap, fmt::Write as _, path::{Path, PathBuf}};

/// The dates of Apple count from 2001.
const EPOCH: f64 = 978_307_200.0;

/// A landscape of flat shapes in one hue: a sky, a sun and two hills.
fn drawn(path: &Path, w: u32, h: u32, hue: f32, seed: u32) {
    let _ = path.parent().map(std::fs::create_dir_all);
    let paint = |s: f32, l: f32| { let c: gpui::Rgba = gpui::hsla(hue % 1.0, s, l, 1.0).into(); image::Rgba([(c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8, 255]) };
    let picture = image::RgbaImage::from_fn(w, h, |x, y| {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let k = seed as f32;
        let far = 0.62 + 0.09 * (u * 5.0 + k).sin() + 0.03 * (u * 13.0 + k * 2.0).sin();
        let near = 0.78 + 0.08 * (u * 3.0 + k * 3.0).cos();
        let sun = ((u - 0.68 + 0.03 * k.sin()) * w as f32 / h as f32).hypot(v - 0.32);
        if v > near { paint(0.42, 0.24) } else if v > far { paint(0.38, 0.40) } else if sun < 0.13 { paint(0.85, 0.88) } else { paint(0.55, 0.80 - v * 0.34) }
    });
    let _ = picture.save_with_format(path, image::ImageFormat::Png);
}
fn database(path: &Path, sql: &str) -> bool {
    let _ = std::fs::remove_file(path);
    bruh_core::process::feed("/usr/bin/sqlite3", &[path.to_string_lossy().as_ref()], Path::new("/"), 30, Some(sql.as_bytes()), &[]).is_ok_and(|ran| ran.ok)
}
fn quoted(text: &str) -> String { format!("'{}'", text.replace('\'', "''")) }

struct Made { sql: String, next: i64, media: i64, now: f64 }
impl Made {
    fn chat(&mut self, pk: i64, jid: &str, name: &str, unread: i64, kind: i64, minutes: f64) {
        let at = self.now - minutes * 60.0 - EPOCH;
        let _ = write!(self.sql, "INSERT INTO ZWACHATSESSION VALUES({pk},{},{},{unread},0,{kind},{at});", quoted(jid), quoted(name));
    }
    /// A message `minutes` ago. `member` is zero outside groups.
    fn say(&mut self, chat: i64, member: i64, mine: bool, kind: i64, words: &str, minutes: f64, media: Option<(&str, &str, i64, i64, &str, f32)>) {
        self.next += 1;
        let item = media.map(|(local, title, size, seconds, thumb, ratio)| {
            self.media += 1;
            let _ = write!(self.sql, "INSERT INTO ZWAMEDIAITEM VALUES({},{},{},{size},{seconds},{},{ratio},NULL);", self.media, quoted(local), quoted(title), quoted(thumb));
            self.media
        });
        let at = self.now - minutes * 60.0 - EPOCH;
        let _ = write!(self.sql, "INSERT INTO ZWAMESSAGE VALUES({},{chat},{},{},'demo{}',{},{at},{},{kind},NULL,NULL,{},NULL,NULL,NULL,0);", self.next,
            if member == 0 { "NULL".into() } else { member.to_string() }, item.map_or("NULL".into(), |i| i.to_string()), self.next, quoted(words), i64::from(mine), if !mine { 0 } else if minutes > 20.0 { 3 } else if minutes > 2.0 { 2 } else { 1 });
    }
    /// The last one answers another of the chat.
    fn answers(&mut self, who: &str, words: &str) {
        let _ = write!(self.sql, "UPDATE ZWAMESSAGE SET BREPLYWHO = {}, BREPLYTEXT = {}, BREPLY = (SELECT ZSTANZAID FROM ZWAMESSAGE WHERE ZTEXT = {} AND Z_PK < {} ORDER BY Z_PK DESC LIMIT 1) WHERE Z_PK = {};", quoted(who), quoted(words), quoted(words), self.next, self.next);
    }
    fn words(&mut self, chat: i64, member: i64, mine: bool, words: &str, minutes: f64) { self.say(chat, member, mine, 0, words, minutes, None) }
}

fn whatsapp(folder: &Path, now: f64) -> PathBuf {
    let mut m = Made { sql: "CREATE TABLE ZWACHATSESSION(Z_PK INTEGER PRIMARY KEY, ZCONTACTJID TEXT, ZPARTNERNAME TEXT, ZUNREADCOUNT INTEGER, ZARCHIVED INTEGER, ZSESSIONTYPE INTEGER, ZLASTMESSAGEDATE REAL);
        CREATE TABLE ZWAGROUPMEMBER(Z_PK INTEGER PRIMARY KEY, ZCONTACTNAME TEXT, ZFIRSTNAME TEXT, ZMEMBERJID TEXT);
        CREATE TABLE ZWAMEDIAITEM(Z_PK INTEGER PRIMARY KEY, ZMEDIALOCALPATH TEXT, ZTITLE TEXT, ZFILESIZE INTEGER, ZMOVIEDURATION INTEGER, ZXMPPTHUMBPATH TEXT, ZASPECTRATIO REAL, ZVCARDNAME TEXT);
        CREATE TABLE ZWAMESSAGE(Z_PK INTEGER PRIMARY KEY, ZCHATSESSION INTEGER, ZGROUPMEMBER INTEGER, ZMEDIAITEM INTEGER, ZSTANZAID TEXT, ZTEXT TEXT, ZMESSAGEDATE REAL, ZISFROMME INTEGER, ZMESSAGETYPE INTEGER, ZFROMJID TEXT, ZTOJID TEXT, BFATE INTEGER, BREPLY TEXT, BREPLYWHO TEXT, BREPLYTEXT TEXT, BREPLYKIND INTEGER);
        CREATE INDEX ZWAMESSAGE_ZCHATSESSION_INDEX ON ZWAMESSAGE(ZCHATSESSION);
        CREATE TABLE ZWAPROFILEPUSHNAME(Z_PK INTEGER PRIMARY KEY, ZJID TEXT, ZPUSHNAME TEXT);
        CREATE TABLE ZWAPROFILEPICTUREITEM(Z_PK INTEGER PRIMARY KEY, ZJID TEXT, ZPATH TEXT);".into(), next: 0, media: 0, now };
    for (id, hue, seed) in [("5119990001", 0.02, 1), ("5119990100-1700000000", 0.36, 2), ("5119990002", 0.58, 3), ("5119990011", 0.12, 4), ("5119990012", 0.78, 5), ("5119990013", 0.92, 6)] {
        drawn(&folder.join(format!("Media/Profile/{id}-1700000001.thumb")), 96, 96, hue, seed);
    }
    for (name, w, h, hue, seed) in [("cima", 960, 640, 0.55, 7), ("uno", 640, 640, 0.08, 8), ("dos", 640, 640, 0.33, 9), ("tres", 640, 640, 0.72, 10), ("meta", 640, 800, 0.95, 11), ("vuelta", 960, 540, 0.45, 12), ("mapa", 800, 600, 0.28, 13), ("pegatina", 256, 256, 0.14, 14)] {
        drawn(&folder.join(format!("Message/Media/demo/{name}.jpg")), w, h, hue, seed);
    }
    for (name, holds) in [("plan.pdf", "%PDF-1.4\n% de muestra\n"), ("ruta.md", "# Ruta del domingo\n\nSalida a las 7:00 desde el puente. 12 km suaves.\n"), ("vuelta.mp4", "")] {
        let _ = std::fs::write(folder.join("Message/Media/demo").join(name), holds);
    }
    // A voice that is nobody's: syllables, words and breaths of a hum.
    let hum: Vec<f32> = (0..14 * 8000).map(|i| { let t = i as f32 / 8000.0; let word = (0.5 + 0.5 * (t * 2.1).sin() * (t * 0.83 + 1.0).cos()).powi(2); let syllable = (t * 13.0).sin().abs() * (0.6 + 0.4 * (t * 5.3).sin()); (t * 900.0).sin() * word * syllable * 0.6 }).collect();
    let _ = std::fs::write(folder.join("Message/Media/demo/nota.wav"), bruh_system::chime::wave(&hum));
    let file = |name: &str| format!("Media/demo/{name}");

    // A long story with one person, for the pages of what came before.
    m.chat(1, "5119990001@s.whatsapp.net", "Marisol Quiroga", 2, 0, 3.0);
    for n in 0..96 {
        let words = ["¿Salimos a trotar el sábado?", "Dale, a las 7 en el puente.", "Llevo agua.", "Perfecto.", "Hoy no llego, mañana sí.", "Vale, avísame."][n % 6];
        m.words(1, 0, n % 2 == 1, words, 9000.0 - n as f64 * 40.0);
    }
    m.words(1, 0, false, "¿Se perdió lo del domingo?", 1520.0);
    m.words(1, 0, false, "Corrí 21 km y no me aparece nada.", 1519.0);
    m.words(1, 0, true, "Lo miro esta noche y te cuento.", 1500.0);
    m.words(1, 0, true, "Creo que se quedó sin sincronizar.", 1499.6);
    m.say(1, 0, false, 1, "", 95.0, Some((&file("cima.jpg"), "Desde arriba se veía así", 90_000, 0, "", 1.5)));
    m.words(1, 0, false, "Te dejo la ruta completa: https://www.ejemplo.com/rutas/domingo/21k?desde=el-puente&hasta=el-mirador&vista=perfil-de-altura", 94.0);
    m.say(1, 0, false, 8, "plan.pdf", 93.0, Some((&file("plan.pdf"), "Plan de la semana.pdf", 184_320, 0, "", 0.0)));
    m.say(1, 0, true, 1, "", 70.0, Some((&file("uno.jpg"), "", 80_000, 0, "", 1.0)));
    m.say(1, 0, true, 1, "", 69.8, Some((&file("dos.jpg"), "", 80_000, 0, "", 1.0)));
    m.say(1, 0, true, 1, "", 69.6, Some((&file("tres.jpg"), "", 80_000, 0, "", 1.0)));
    m.words(1, 0, true, "Las de la semana pasada", 69.0);
    m.say(1, 0, false, 3, "", 55.0, Some((&file("nota.wav"), "", 9_000, 14, "", 0.0)));
    m.say(1, 0, false, 2, "", 54.0, Some((&file("vuelta.mp4"), "", 2_400_000, 42, &file("vuelta.jpg"), 1.777)));
    m.say(1, 0, false, 14, "", 40.0, None);
    // The same message held twice goes; sent again minutes later, it is counted.
    m.words(1, 0, false, "¿Estás?", 22.0);
    m.words(1, 0, false, "¿Estás?", 21.98);
    m.words(1, 0, false, "¿Estás?", 12.0);
    m.words(1, 0, false, "¿Estás?", 3.0);
    m.words(1, 0, true, "Sí, lo encontré: faltaba sincronizar el reloj.", 2.5);
    m.answers("5119990001@s.whatsapp.net", "Corrí 21 km y no me aparece nada.");
    m.words(1, 0, true, "Ya lo tienes en el historial.", 1.0);

    m.chat(2, "5119990100-1700000000@g.us", "Equipo carreras", 0, 1, 8.0);
    m.sql += "INSERT INTO ZWAGROUPMEMBER VALUES(1,'Leo Ramírez','Leo','5119990011@s.whatsapp.net'),(2,NULL,'+IAE=:','900@lid'),(3,NULL,'CgRBbmE=','5119990013@s.whatsapp.net'),(4,NULL,NULL,'5119990014@s.whatsapp.net');";
    m.sql += "INSERT INTO ZWAPROFILEPUSHNAME VALUES(1,'900@lid','Vale'),(2,'5119990013@s.whatsapp.net','Inés Paz');";
    m.words(2, 1, false, "Mañana salimos a las 6:30", 200.0);
    m.words(2, 1, false, "El que llegue tarde invita el desayuno", 199.0);
    m.words(2, 2, false, "Voy 🙌", 196.0);
    m.say(2, 3, false, 1, "", 120.0, Some((&file("meta.jpg"), "La meta del año pasado", 120_000, 0, "", 0.8)));
    m.say(2, 2, false, 15, "", 60.0, Some((&file("pegatina.jpg"), "", 30_000, 0, "", 1.0)));
    m.words(2, 0, true, "Yo llevo los geles", 45.0);
    m.say(2, 1, false, 1, "", 30.0, Some(("", "Foto del recorrido", 400_000, 0, "", 1.33)));
    m.say(2, 1, false, 8, "Mira el segundo tramo, es el difícil", 29.0, Some((&file("ruta.md"), "Ruta del domingo.md", 2_048, 0, "", 0.0)));
    m.say(2, 4, false, 46, "", 10.0, Some(("", "¿Puente o malecón?", 0, 0, "", 0.0)));
    m.words(2, 2, false, "¿Alguien tiene un cinturón de más?", 8.0);
    m.answers("5119990011@s.whatsapp.net", "Mañana salimos a las 6:30");

    m.chat(3, "5119990002@s.whatsapp.net", "Bruno Salas", 0, 0, 51.0);
    m.words(3, 0, false, "Ya dejé las llaves abajo, en portería", 60.0);
    m.words(3, 0, true, "Perfecto, gracias. Paso a las 8.", 51.0);
    // No picture and no name of its own.
    m.chat(4, "5119990044@s.whatsapp.net", "", 1, 0, 130.0);
    m.words(4, 0, false, "Hola, soy del taller. Su bicicleta está lista.", 130.0);
    m.chat(5, "5119990055@s.whatsapp.net", "Rosa Aranda", 0, 0, 300.0);
    m.words(5, 0, false, "Subí las capturas de la tienda, míralas cuando puedas.", 300.0);
    m.chat(6, "5119990066@g.us", "Familia", 0, 1, 2900.0);
    m.sql += "INSERT INTO ZWAGROUPMEMBER VALUES(5,'Mamá','Mamá','5119990015@s.whatsapp.net');";
    m.words(6, 5, false, "El domingo almorzamos en casa", 2900.0);
    m.words(6, 0, true, "Ahí estaré", 2890.0);
    // A status, which is not a conversation.
    m.chat(7, "5119990001@s.whatsapp.net", "Marisol Quiroga", 1, 3, 1.0);
    m.say(7, 0, false, 2, "", 1.0, None);

    let path = folder.join("ChatStorage.sqlite");
    database(&path, &m.sql);
    path
}

fn messages(folder: &Path, now: f64) -> PathBuf {
    let at = |minutes: f64| ((now - minutes * 60.0 - EPOCH) * 1e9) as i64;
    let photo = folder.join("Attachments/demo/receta.jpg");
    drawn(&photo, 640, 480, 0.07, 15);
    let mut sql = "CREATE TABLE chat(ROWID INTEGER PRIMARY KEY, chat_identifier TEXT, display_name TEXT, style INTEGER);
        CREATE TABLE handle(ROWID INTEGER PRIMARY KEY, id TEXT);
        CREATE TABLE message(ROWID INTEGER PRIMARY KEY, guid TEXT, text TEXT, date INTEGER, is_from_me INTEGER, is_read INTEGER, handle_id INTEGER, cache_has_attachments INTEGER, service TEXT, is_delivered INTEGER, date_read INTEGER);
        CREATE TABLE chat_message_join(chat_id INTEGER, message_id INTEGER);
        CREATE TABLE attachment(ROWID INTEGER PRIMARY KEY, filename TEXT, mime_type TEXT, transfer_name TEXT, total_bytes INTEGER);
        CREATE TABLE message_attachment_join(message_id INTEGER, attachment_id INTEGER);
        INSERT INTO chat VALUES(1,'31198',NULL,45),(2,'31198',NULL,45),(3,'+5119990021',NULL,45);
        INSERT INTO handle VALUES(1,'31198'),(2,'+5119990021');".to_owned();
    let code = "Banco Demo: tu código es 482 913. No lo compartas con nadie. Vence en 5 minutos.";
    // The same text by two routes, and once more later.
    for (n, chat, words, minutes, files) in [(1, 1, "Banco Demo: se registró un ingreso a tu cuenta.", 1700.0, 0), (2, 1, code, 33.0, 0), (3, 2, code, 32.97, 0), (4, 1, code, 26.0, 0), (5, 3, "¿Vienes a cenar el viernes?", 90.0, 0), (6, 3, "\u{fffc}Hago esto", 89.0, 1)] {
        let handle = if chat == 3 { 2 } else { 1 };
        let _ = write!(sql, "INSERT INTO message VALUES({n},'sms{n}',{},{},0,0,{handle},{files},'{}',0,0);INSERT INTO chat_message_join VALUES({chat},{n});", quoted(words), at(minutes), if chat == 3 { "iMessage" } else { "SMS" });
    }
    // A talk of two with Messages: runs, a pause of hours and what became of the last one of one's own.
    for (n, mine, words, minutes) in [(20, 1, "¡Claro! ¿Llevo algo?", 88.0), (21, 0, "Un postre estaría bien", 87.0), (22, 0, "El que tú quieras", 86.8), (23, 1, "Va una tarta de limón, de la pastelería de la esquina, que siempre queda bien", 12.0), (24, 1, "Llego a las 8", 11.8)] {
        let _ = write!(sql, "INSERT INTO message VALUES({n},'im{n}',{},{},{mine},1,2,0,'iMessage',1,{});INSERT INTO chat_message_join VALUES(3,{n});", quoted(words), at(minutes), if mine == 1 { at(9.0) } else { 0 });
    }
    let _ = write!(sql, "INSERT INTO attachment VALUES(1,{},'image/jpeg','receta.jpg',90000);INSERT INTO message_attachment_join VALUES(6,1);", quoted(&photo.to_string_lossy()));
    let path = folder.join("chat.db");
    database(&path, &sql);
    path
}

/// The made up chats as the engine reads them, and where their databases are.
pub fn chats(home: &Path, now: f64) -> (Vec<Item>, HashMap<Source, PathBuf>) {
    let folder = home.join("demo-chats");
    let _ = std::fs::create_dir_all(&folder);
    let dbs: HashMap<Source, PathBuf> = [(Source::WhatsApp, whatsapp(&folder, now)), (Source::IMessage, messages(&folder, now))].into();
    let mut all = vec![];
    for (source, path) in &dbs {
        match local::read(*source, path, now) { Ok(mut items) => all.append(&mut items), Err(why) => eprintln!("chats de muestra: {why:?}") }
    }
    (all, dbs)
}
