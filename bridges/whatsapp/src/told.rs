//! What a message of WhatsApp says, in the few kinds Bruh knows how to show. The numbers are those WhatsApp for Mac gives them.
use crate::store::{Carried, Quoted};
use whatsapp_rust::{prelude::*, wacore::proto_helpers::MessageExt};

pub const WORDS: i64 = 0;
pub const PHOTO: i64 = 1;
pub const VIDEO: i64 = 2;
pub const AUDIO: i64 = 3;
pub const PERSON: i64 = 4;
pub const PLACE: i64 = 5;
pub const PAPER: i64 = 8;
pub const GIF: i64 = 11;
pub const STICKER: i64 = 15;
pub const ONCE_PHOTO: i64 = 38;
pub const ONCE_VIDEO: i64 = 39;
pub const POLL: i64 = 46;

#[derive(Debug, Default, PartialEq)]
pub struct Told { pub kind: i64, pub text: String, pub carried: Option<Carried>, /// The small picture that comes inside.
    pub thumb: Option<Vec<u8>>, /// The ending of its file, when there is one to bring.
    pub ending: Option<String> }

fn some(text: &Option<String>) -> String { text.clone().unwrap_or_default() }
fn shape(width: Option<u32>, height: Option<u32>) -> f64 { match (width, height) { (Some(w), Some(h)) if w > 0 && h > 0 => w as f64 / h as f64, _ => 0.0 } }
/// An ending of plain letters: it comes from outside and goes into the name of a file.
fn plain(ending: &str) -> Option<String> { let e: String = ending.to_lowercase(); (!e.is_empty() && e.len() <= 8 && e.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(e) }
fn ending(kind: &Option<String>, or: &str) -> Option<String> {
    let kind = kind.as_deref().unwrap_or("").split(';').next().unwrap_or("").trim().to_lowercase();
    Some(match kind.as_str() { "image/jpeg" => "jpg", "image/png" => "png", "image/webp" => "webp", "image/gif" => "gif", "video/mp4" => "mp4", "video/quicktime" => "mov", "audio/ogg" => "ogg", "audio/mpeg" => "mp3", "audio/mp4" | "audio/aac" => "m4a", _ => or }.to_owned())
}

/// The one it answers, if it answers one: who said it goes as its address.
pub fn quoted(message: &wa::Message) -> Option<Quoted> {
    let context = message.context_info()?;
    let id = context.stanza_id.clone().filter(|id| !id.is_empty())?;
    let said = told(context.quoted_message.as_option()?);
    let (text, kind) = said.map(|s| (if s.text.is_empty() { s.carried.map(|c| c.title).unwrap_or_default() } else { s.text }, s.kind)).unwrap_or_default();
    Some(Quoted { id, who: context.participant.clone().unwrap_or_default(), text, kind })
}

/// Nothing for what is not a message: keys, reactions, receipts of the app itself.
pub fn told(message: &wa::Message) -> Option<Told> {
    let once = message.is_view_once();
    let m = message.get_base_message();
    if let Some(i) = m.image_message.as_option() {
        // What can be seen once is seen on the phone: it is not kept here.
        if once { return Some(Told { kind: ONCE_PHOTO, ..Told::default() }); }
        return Some(Told { kind: PHOTO, text: some(&i.caption), thumb: i.jpeg_thumbnail.as_ref().map(|t| t.to_vec()), ending: ending(&i.mimetype, "jpg"),
            carried: Some(Carried { size: i.file_length.unwrap_or(0) as i64, ratio: shape(i.width, i.height), ..Carried::default() }) });
    }
    if let Some(v) = m.video_message.as_option().or(m.ptv_message.as_option()) {
        if once { return Some(Told { kind: ONCE_VIDEO, ..Told::default() }); }
        return Some(Told { kind: if v.gif_playback == Some(true) { GIF } else { VIDEO }, text: some(&v.caption), thumb: v.jpeg_thumbnail.as_ref().map(|t| t.to_vec()), ending: ending(&v.mimetype, "mp4"),
            carried: Some(Carried { size: v.file_length.unwrap_or(0) as i64, seconds: v.seconds.unwrap_or(0) as f64, ratio: shape(v.width, v.height), ..Carried::default() }) });
    }
    if let Some(a) = m.audio_message.as_option() {
        return Some(Told { kind: AUDIO, ending: ending(&a.mimetype, "ogg"), carried: Some(Carried { size: a.file_length.unwrap_or(0) as i64, seconds: a.seconds.unwrap_or(0) as f64, ..Carried::default() }), ..Told::default() });
    }
    if let Some(d) = m.document_message.as_option() {
        let name = [&d.file_name, &d.title].into_iter().flatten().find(|n| !n.trim().is_empty()).cloned().unwrap_or_default();
        return Some(Told { kind: PAPER, text: some(&d.caption), thumb: d.jpeg_thumbnail.as_ref().map(|t| t.to_vec()),
            ending: name.rsplit_once('.').and_then(|n| plain(n.1)).or_else(|| ending(&d.mimetype, "bin")),
            carried: Some(Carried { title: name, size: d.file_length.unwrap_or(0) as i64, ..Carried::default() }) });
    }
    if let Some(s) = m.sticker_message.as_option() {
        return Some(Told { kind: STICKER, ending: ending(&s.mimetype, "webp"), carried: Some(Carried { size: s.file_length.unwrap_or(0) as i64, ratio: shape(s.width, s.height), ..Carried::default() }), ..Told::default() });
    }
    if let Some(c) = m.contact_message.as_option() { return Some(Told { kind: PERSON, carried: Some(Carried { person: some(&c.display_name), ..Carried::default() }), ..Told::default() }); }
    if m.location_message.is_set() || m.live_location_message.is_set() { return Some(Told { kind: PLACE, ..Told::default() }); }
    if let Some(p) = [&m.poll_creation_message, &m.poll_creation_message_v2, &m.poll_creation_message_v3].into_iter().find_map(|p| p.as_option()) { return Some(Told { kind: POLL, text: some(&p.name), ..Told::default() }); }
    let words = m.text_content().filter(|t| !t.trim().is_empty())?;
    Some(Told { kind: WORDS, text: words.to_owned(), ..Told::default() })
}

/// What changes one that was said before: which, and its new words, or none when it was taken back.
pub fn changed(message: &wa::Message) -> Option<(String, Option<String>)> {
    use wa::message::protocol_message::Type;
    let p = message.get_base_message().protocol_message.as_option()?;
    let id = p.key.as_option()?.id.clone()?;
    if p.r#type == Some(Type::REVOKE) { return Some((id, None)); }
    let words = p.edited_message.as_option()?;
    let words = words.get_base_message();
    Some((id, Some(words.text_content().or_else(|| words.get_caption())?.to_owned())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use whatsapp_rust::protobuf::MessageField;
    #[test]
    fn a_message_is_told_by_its_kind() {
        assert_eq!(told(&wa::Message::text("Hola")).unwrap(), Told { text: "Hola".into(), ..Told::default() });
        assert_eq!(told(&wa::Message::default()), None);
        let mut paper = wa::message::DocumentMessage::default();
        (paper.file_name, paper.file_length) = (Some("Contrato final.PDF".into()), Some(2048));
        let mut m = wa::Message::default();
        m.document_message = MessageField::some(paper);
        let paper = told(&m).unwrap();
        assert_eq!((paper.kind, paper.ending.as_deref(), paper.carried.unwrap().title), (PAPER, Some("pdf"), "Contrato final.PDF".to_owned()));
        // What can be seen once leaves no file.
        let mut photo = wa::message::ImageMessage::default();
        photo.view_once = Some(true);
        let mut m = wa::Message::default();
        m.image_message = MessageField::some(photo);
        let photo = told(&m).unwrap();
        assert_eq!((photo.kind, photo.ending, photo.carried), (ONCE_PHOTO, None, None));
    }
    #[test]
    fn an_answer_says_what_it_answers() {
        let context = whatsapp_rust::wacore::proto_helpers::build_quote_context("abc", "34600@s.whatsapp.net", &wa::Message::text("¿Vienes?"));
        let answer = wa::Message::text_with_context("Voy", context);
        assert_eq!(quoted(&answer), Some(Quoted { id: "abc".into(), who: "34600@s.whatsapp.net".into(), text: "¿Vienes?".into(), kind: WORDS }));
        assert_eq!((told(&answer).unwrap().text.as_str(), quoted(&wa::Message::text("Hola"))), ("Voy", None));
    }
    #[test]
    fn a_name_from_outside_gives_only_a_plain_ending() {
        assert_eq!([plain("PDF"), plain("../x"), plain(""), plain("demasiadolargo")], [Some("pdf".into()), None, None, None]);
    }
}
