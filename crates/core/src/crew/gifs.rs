//! The reactions an agent can send, and when. Only a catalog entry can become an attachment, never a model-supplied path.
//! They are drawn by `figure/gifs.sh`. The model chooses one; here it is kept from being tiresome.
use crate::model::Item;
use std::{path::{Path, PathBuf}, sync::Mutex};

pub struct Gif {
    pub id: &'static str,
    pub bytes: &'static [u8],
    /// Its first frame, for when it does not move.
    pub still: &'static [u8],
    /// What says the same in one character, when a GIF would be too much.
    pub emoji: &'static str,
    /// The moment it is for, told to the model.
    when: &'static str,
    terms: &'static str,
}
/// How long a loop is, in seconds.
pub const LOOP: f32 = 1.92;

macro_rules! gif {
    ($id:literal, $emoji:literal, $when:literal, $terms:literal) => {
        Gif { id: $id, bytes: include_bytes!(concat!("../../assets/gifs/", $id, ".webp")), still: include_bytes!(concat!("../../assets/gifs/still/", $id, ".webp")), emoji: $emoji, when: $when, terms: $terms }
    };
}
pub static ALL: &[Gif] = &[
    gif!("hola", "👋", "te saluda o volvéis a hablar tras un tiempo", "👋 saludo adios buenos dias hello hi wave bye 你好"),
    gif!("gracias", "🙏", "te ayuda o te da algo que pediste", "🙏 ❤️ agradecido muchas gracias thank thanks 谢谢"),
    gif!("listo", "👍", "acabas un encargo sencillo o confirmas algo", "✅ 👍 ok si hecho genial perfecto done yes ready 好 完成"),
    gif!("fiesta", "🎉", "celebra un logro grande, un lanzamiento o un cumpleaños", "🥳 🎉 celebrar celebracion felicidades feliz party celebrate happy 庆祝"),
    gif!("risa", "😂", "bromea o cuenta algo gracioso", "😂 🤣 jaja jajaja reir divertido lol haha laugh 笑"),
    gif!("pensando", "🤔", "te plantea una duda abierta y le das vueltas con él", "🤔 duda pensando hmm pensar think thinking 思考"),
    gif!("sorpresa", "😮", "cuenta algo que sorprende", "😮 😲 wow asombro increible surprised surprise 惊讶"),
    gif!("amor", "❤️", "te dice algo cariñoso o le encanta el resultado", "😍 ❤️ 🥰 corazon quiero encanta love heart 爱"),
    gif!("aplausos", "👏", "el mérito es suyo: algo le salió bien", "👏 bravo bien aplauso clap well done 鼓掌"),
    gif!("trabajando", "💻", "pregunta cómo vas y sigues en ello", "💻 ⏳ estoy en ello en proceso espera escribiendo typing working busy 工作"),
    gif!("ups", "😅", "te señala un despiste tuyo pequeño, junto a la solución", "😅 perdon disculpa error nervios oops sorry 抱歉"),
    gif!("dormir", "😴", "se despide por la noche o dice que está cansado", "😴 buenas noches sueño cansancio descanso sleep sleepy night 晚安"),
];

impl Gif {
    fn path(&self, home: &Path) -> PathBuf { home.join("gifs").join(format!("{}.webp", self.id)) }
    pub fn attach(&self, home: &Path) -> crate::Done<PathBuf> {
        // Two agents can pick the same reaction at once. Publish one complete file.
        static LOCK: Mutex<()> = Mutex::new(());
        let _guard = LOCK.lock().unwrap();
        let path = self.path(home);
        if std::fs::read(&path).as_deref().ok() != Some(self.bytes) { crate::store::write(&path, self.bytes)?; }
        Ok(path)
    }
    /// Whether an emoji already says the same.
    pub(super) fn says(&self, emoji: &str) -> bool { !emoji.is_empty() && (self.emoji == emoji || self.terms.split_whitespace().any(|t| t == emoji)) }
    pub fn caption(&self) -> String { format!("GIF · {}", self.id) }
}

pub fn attached(home: &Path, file: &str) -> Option<&'static Gif> {
    ALL.iter().find(|g| g.path(home) == Path::new(file))
}

pub fn search(query: &str) -> impl Iterator<Item = &'static Gif> {
    let q = query.to_lowercase().replace('á',"a").replace('é',"e").replace('í',"i").replace('ó',"o").replace('ú',"u");
    ALL.iter().filter(move |g| q.split_whitespace().all(|w| g.id.starts_with(w) || g.terms.split_whitespace().any(|term| term.starts_with(w))))
}

/// Answers of an agent between one GIF of its own accord and the next.
const REST: usize = 4;
/// More words than these are read, not glanced at: a GIF over them is in the way.
const LONG: usize = 280;

/// What there has been of them in a chat, seen from the message to answer.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Mood {
    /// The user asks for one, or has just sent one.
    wanted: bool,
    /// The one the user sent.
    got: Option<&'static str>,
    /// The last one it sent and how many of its answers ago, from 1.
    last: Option<(&'static str, usize)>,
}
impl Mood {
    /// `prior` is what was said before the message, and `text` and `files` what comes in it.
    pub(super) fn of(home: &Path, prior: &[Item], text: &str, files: &[String]) -> Mood {
        let mine = |files: &[String]| files.iter().find_map(|f| attached(home, f)).map(|g| g.id);
        let got = mine(files);
        let last = prior.iter().rev().filter(|i| !i.mine && !i.failed).enumerate().find_map(|(n, i)| Some((mine(&i.files)?, n + 1)));
        Mood { wanted: got.is_some() || asks(text), got, last }
    }
    fn rests(&self) -> bool { !self.wanted && self.last.is_some_and(|(_, ago)| ago <= REST) }
    /// Whether this is the moment for the one it chose. When it is not, its emoji says it better.
    pub(super) fn allows(&self, gif: &Gif, text: &str) -> bool {
        if self.wanted { return true; }
        !self.rests() && self.last.is_none_or(|(id, _)| id != gif.id) && text.chars().count() <= LONG && !text.contains("```")
    }
    /// The ones there are and when each goes: the same words in every message.
    pub(super) fn rules() -> String {
        let list = ALL.iter().map(|g| format!("{} (si {})", g.id, g.when)).collect::<Vec<_>>().join("; ");
        format!("Tienes tres formas de responder, y eliges según el momento:\n\
            - Palabras: lo normal. Siempre que haya algo que contar, preguntar o resolver.\n\
            - Emoji, con <reacciona>: el gesto de cada día. Para un gracias, un visto bueno o un detalle simpático; solo o con palabras.\n\
            - GIF: el gesto grande, de vez en cuando. Para un saludo, un logro, una broma o cariño. Escribe <gif>hola</gif> al principio, después de la cita o la reacción, solo o con una o dos frases.\n\
            Los GIF son: {list}. No existen otros, ni rutas ni enlaces.\n\
            Sin GIF si algo falló, si el usuario está molesto, preocupado o con prisa, si el tema es serio, o en respuestas largas o con código. Un solo gesto por respuesta: emoji o GIF, no los dos. No los describas ni los anuncies.")
    }
    /// How to answer now, with words, an emoji or a GIF.
    pub(super) fn hint(&self) -> String { format!("{}{}", Self::rules(), self.now()) }
    /// Only what changes from one message to the next.
    pub(super) fn now(&self) -> String {
        let mut said = String::new();
        if let Some(id) = self.got { said += &format!(" Ahora el usuario te mandó el GIF «{id}»: contesta a ese gesto con otro que siga la conversación o con un emoji; el mismo solo si es un saludo o una despedida."); }
        else if self.wanted { said += " Ahora el usuario habla de GIF: si te pide uno, mándalo."; }
        else if self.rests() { said += " Ya mandaste uno hace poco: ahora, palabras o emoji."; }
        else if let Some((id, _)) = self.last { said += &format!(" El último que mandaste fue «{id}»: no lo repitas."); }
        said
    }
}
/// «mándame un gif», «GIFs?». Not «logo.gif», which is a file.
fn asks(text: &str) -> bool {
    // What is quoted was said before: «GIF · hola» there asks for nothing.
    let text = text.rsplit_once("</cita>").map_or(text, |(_, own)| own);
    text.to_lowercase().split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '¿' | '?' | '¡' | '!' | '(' | ')' | '«' | '»' | '"')).any(|w| matches!(w.trim_end_matches('.'), "gif" | "gifs"))
}

/// Only leading markup is special. Never show half a tag while streaming.
pub(super) fn read(text: &str, writing: bool) -> (Option<&'static Gif>, &str) {
    let start = text.trim_start();
    let Some(body) = start.strip_prefix("<gif>") else {
        return (None, if writing && "<gif>".starts_with(start) { "" } else { text });
    };
    let Some((id, rest)) = body.split_once("</gif>") else { return (None, ""); };
    (ALL.iter().find(|g| g.id.eq_ignore_ascii_case(id.trim())), rest.trim_start())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_search_and_private_marks() {
        for (q, id) in [("CORAZÓN", "amor"), ("👏", "aplausos"), ("en ello","trabajando"), ("thanks","gracias")] {
            assert_eq!(search(q).next().unwrap().id, id);
        }
        assert_eq!(search("nada de esto").count(), 0);
        let tag = "<gif>hola</gif>";
        for n in 1..tag.len() { assert_eq!(read(&tag[..n], true).1, ""); }
        assert!(read("<gif>../../file</gif>", false).0.is_none());
        assert_eq!(read("Código <gif>hola</gif>", false).1, "Código <gif>hola</gif>");
        assert_eq!(read("<gif>hola</gif> ¡Hola!", false).1, "¡Hola!");
    }
    #[test]
    fn every_one_moves_has_its_still_and_an_emoji() {
        for g in ALL {
            assert!(g.bytes.starts_with(b"RIFF") && g.bytes.windows(4).filter(|w| w == b"ANMF").count() > 20, "{}", g.id);
            assert!(g.still.starts_with(b"RIFF") && !g.still.windows(4).any(|w| w == b"ANMF"), "{}", g.id);
            assert_eq!(crate::reply::emoji(g.emoji).as_deref(), Some(g.emoji));
            assert!(search(g.emoji).any(|found| found.id == g.id), "{} is found by its emoji", g.id);
        }
    }
    #[test]
    fn a_gif_now_and_then_and_never_in_the_way() {
        let home = Path::new("/casa");
        let one = |id: &str| ALL.iter().find(|g| g.id == id).unwrap();
        let sent = |id: &str| Item { files: vec![one(id).path(home).to_string_lossy().into_owned()], ..Item::default() };
        let plain = || Item { text: "Hecho.".into(), ..Item::default() };
        let mood = |prior: &[Item], text: &str| Mood::of(home, prior, text, &[]);
        // The first is welcome; right after it, an emoji; and later on another, but not the same.
        assert!(mood(&[], "hola").allows(one("hola"), ""));
        let mut chat = vec![sent("hola")];
        assert!(!mood(&chat, "genial").allows(one("listo"), "") && mood(&chat, "genial").hint().contains("hace poco"));
        chat.extend((0..REST).map(|_| plain()));
        assert!(mood(&chat, "genial").allows(one("listo"), "") && !mood(&chat, "hola").allows(one("hola"), ""));
        // What failed is not counted as an answer.
        let failed = [vec![sent("hola")], (0..REST).map(|_| Item { failed: true, ..plain() }).collect()].concat();
        assert!(!mood(&failed, "genial").allows(one("listo"), ""));
        // Never over a long answer or code.
        assert!(!mood(&[], "hola").allows(one("listo"), &"a".repeat(LONG + 1)) && !mood(&[], "hola").allows(one("listo"), "```\nls\n```"));
        // Asked for, always; answering one with another too.
        for text in ["mándame un GIF", "¿gifs?", "otro gif."] { assert!(mood(&chat[..1], text).allows(one("hola"), ""), "{text}"); }
        assert!(!mood(&chat[..1], "abre logo.gif").wanted && !mood(&chat[..1], "<cita>\nGIF · hola\n</cita>\n\njaja").wanted);
        let back = Mood::of(home, &chat[..1], "", &sent("amor").files);
        assert!(back.allows(one("fiesta"), "") && back.hint().contains("«amor»"));
    }
}
