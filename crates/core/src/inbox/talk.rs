//! A conversation message by message: what was said twice, how the messages group into days and runs, where the links are and
//! what a mail repeats of itself. None of it draws.
use chrono::{Local, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, ops::Range};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Form { #[default] Photo, Video, Gif, Audio, Document, Sticker }
impl Form {
    pub fn name(self) -> &'static str { match self { Form::Photo => t!("Foto"), Form::Video => t!("Vídeo"), Form::Gif => "GIF", Form::Audio => t!("Audio"), Form::Document => t!("Documento"), Form::Sticker => t!("Sticker") } }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Media {
    pub form: Form,
    /// The file on this computer, inside the folder of its app; empty while its app has not downloaded it.
    pub path: String,
    /// A small picture of it, when its app keeps one.
    pub thumb: String,
    pub name: String,
    pub size: u64,
    pub seconds: f64,
    /// Width over height; zero when unknown.
    pub ratio: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Message {
    pub id: String,
    /// Who said it, in a group; empty for one's own and in a chat of two.
    pub who: String,
    /// The picture of who said it, in a group.
    pub face: String,
    pub mine: bool,
    /// The words, or the caption of its media.
    pub text: String,
    pub date: f64,
    /// How many separate times it was sent in a row, when more than once.
    pub times: u32,
    /// The words are Bruh's own name for something that has none («Ubicación»).
    pub note: bool,
    pub media: Option<Media>,
    /// By the way of the telephone company and not of Apple.
    pub sms: bool,
    /// What Messages knows of one's own: that it arrived, and when it was read.
    pub arrived: bool,
    pub read: f64,
    /// What WhatsApp says of one's own: 1 it left, 2 it arrived, 3 it was read; zero when nobody has said.
    pub fate: u8,
    /// The one it answers.
    pub reply: Option<Reply>,
}
/// A message as the one that answers it shows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reply { pub id: String, pub mine: bool, pub who: String, pub text: String }
impl Message {
    /// What stands for it in one line.
    pub fn words(&self) -> String {
        let text = self.text.trim();
        match &self.media {
            Some(m) if m.form == Form::Document && !m.name.is_empty() => if text.is_empty() || text == m.name { format!("{} · {}", m.form.name(), m.name) } else { text.to_owned() },
            Some(m) if text.is_empty() => m.form.name().to_owned(),
            _ => text.to_owned(),
        }
    }
    /// Said by the same one.
    fn by(&self, other: &Message) -> bool { self.mine == other.mine && self.who == other.who }
    /// Words of its own that can be told apart: a picture, or a note of Bruh's, is never «the same» as another.
    fn plain(&self) -> bool { !self.note && self.reply.is_none() && self.media.is_none() && !self.text.trim().is_empty() }
}

/// The same words closer than this are one message that arrived twice, not two.
const TWICE: f64 = 120.0;
/// A run of one person ends after this long in silence.
const RUN: f64 = 300.0;
/// The most pictures in one grid.
const GRID: usize = 6;

pub fn day(date: f64) -> NaiveDate { Local.timestamp_opt(date as i64, 0).single().unwrap_or_else(Local::now).date_naive() }

/// Oldest first, each once: the same message held twice goes without a trace, and the same words really sent again in a row are
/// counted on the first («×2»).
pub fn tidy(mut all: Vec<Message>) -> Vec<Message> {
    all.sort_by(|a, b| a.date.total_cmp(&b.date));
    let mut ids = HashSet::new();
    let mut out: Vec<Message> = vec![];
    // When each of those kept was last said, silent copies included.
    let mut last: Vec<f64> = vec![];
    for m in all {
        if !m.id.is_empty() && !ids.insert(m.id.clone()) { continue; }
        if m.plain() {
            // Two routes can interleave their copies, so it looks back over the run of that person, never past an answer.
            let same = out.iter().enumerate().rev().take_while(|(_, o)| o.by(&m)).find(|(_, o)| o.plain() && o.text.trim() == m.text.trim()).map(|(at, _)| at);
            if let Some(at) = same {
                // One's own by the same way is never a copy: it was sent again, however soon.
                let again = m.mine && m.sms == out[at].sms;
                if m.date - last[at] <= TWICE && !again { last[at] = m.date; continue; }
                if at + 1 == out.len() && day(m.date) == day(out[at].date) {
                    last[at] = m.date;
                    let kept = &mut out[at];
                    (kept.times, kept.date, kept.id) = (kept.times.max(1) + 1, m.date, m.id);
                    continue;
                }
            }
        }
        last.push(m.date);
        out.push(m);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    /// A new day starts here.
    Day(f64),
    /// One message; `first` and `last` of the run of its speaker.
    Said { at: usize, first: bool, last: bool },
    /// Pictures with no words, one after another, as a grid: `from..to`.
    Photos { from: usize, to: usize, first: bool, last: bool },
}

fn bare_photo(m: &Message) -> bool { m.text.trim().is_empty() && m.media.as_ref().is_some_and(|x| x.form == Form::Photo && !(x.path.is_empty() && x.thumb.is_empty())) }

/// The messages (oldest first) as they are drawn.
pub fn pieces(all: &[Message]) -> Vec<Piece> {
    let near = |a: &Message, b: &Message| a.by(b) && (b.date - a.date).abs() <= RUN && day(a.date) == day(b.date);
    let mut out = vec![];
    let mut at = 0;
    while at < all.len() {
        if at == 0 || day(all[at - 1].date) != day(all[at].date) { out.push(Piece::Day(all[at].date)); }
        let mut to = at + 1;
        if bare_photo(&all[at]) { while to < all.len() && to - at < GRID && bare_photo(&all[to]) && near(&all[to - 1], &all[to]) { to += 1; } }
        let first = at == 0 || !near(&all[at - 1], &all[at]);
        let last = to == all.len() || !near(&all[to - 1], &all[to]);
        out.push(if to - at > 1 { Piece::Photos { from: at, to, first, last } } else { Piece::Said { at, first, last } });
        at = to;
    }
    out
}

/// Where the web addresses are. The punctuation that ends a sentence is not part of them.
pub fn links(text: &str) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut at = 0;
    while let Some(start) = text[at..].find("http").map(|n| n + at) {
        let rest = &text[start..];
        let scheme = if rest.starts_with("https://") { 8 } else if rest.starts_with("http://") { 7 } else { at = start + 4; continue };
        let mut end = start + rest.find(|c: char| c.is_whitespace() || "<>\"«»".contains(c)).unwrap_or(rest.len());
        while end > start + scheme {
            let Some(last) = text[..end].chars().next_back() else { break };
            let unmatched = |open: char, close: char| last == close && text[start..end].matches(open).count() < text[start..end].matches(close).count();
            if ".,;:!?'”’…。，！？）】".contains(last) || unmatched('(', ')') || unmatched('[', ']') || unmatched('{', '}') { end -= last.len_utf8(); } else { break; }
        }
        if end > start + scheme { out.push(start..end); }
        at = end.max(start + 4);
    }
    out
}

/// The body of a mail without what it repeats: its subject at the head, and a quoted copy at the foot of words already above it.
pub fn mail(body: &str, subject: &str) -> String {
    let norm = |line: &str| line.trim().trim_start_matches('>').trim_start_matches('>').split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let mut lines: Vec<&str> = body.lines().collect();
    let subject = norm(subject.trim_end_matches('…'));
    if let Some(first) = lines.iter().position(|l| !l.trim().is_empty()) {
        let head = norm(lines[first]);
        let head = head.strip_prefix("asunto:").or_else(|| head.strip_prefix("subject:")).map_or(head.as_str(), str::trim);
        // Only a whole line of it: a first sentence that merely starts alike is the message.
        if !subject.is_empty() && head == subject && lines[first + 1..].iter().any(|l| !l.trim().is_empty()) { lines.drain(..=first); }
    }
    // Where a quoted chain starts.
    let opens = |line: &str| {
        let l = line.trim();
        l.starts_with('>') || l.starts_with("-----") && (l.contains("Original") || l.contains("original"))
            || (l.starts_with("On ") && l.ends_with("wrote:")) || (l.starts_with("El ") && (l.ends_with("escribió:")))
    };
    if let Some(from) = lines.iter().position(|l| opens(l)) {
        let above = lines[..from].iter().map(|l| norm(l)).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
        let quoted: Vec<String> = lines[from..].iter().filter(|l| !opens(l) || l.trim().starts_with('>')).map(|l| norm(l)).filter(|l| !l.is_empty()).collect();
        if !quoted.is_empty() && !above.is_empty() && quoted.iter().all(|q| above.contains(q.as_str())) { lines.truncate(from); }
    }
    lines.join("\n").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noon of a made up day, so that minutes around it stay in it whatever the zone.
    fn noon() -> f64 { Local.with_ymd_and_hms(2026, 12, 20, 12, 0, 0).unwrap().timestamp() as f64 }
    fn said(id: &str, mine: bool, text: &str, at: f64) -> Message { Message { id: id.into(), mine, text: text.into(), date: noon() + at, ..Message::default() } }
    fn texts(all: &[Message]) -> Vec<(&str, u32)> { all.iter().map(|m| (m.text.as_str(), m.times)).collect() }

    #[test]
    fn the_same_message_twice_goes_and_a_second_send_is_counted() {
        // The same id, and the same words by two routes a moment apart.
        let all = tidy(vec![said("a", false, "Código 1234", 0.0), said("a", false, "Código 1234", 0.0), said("b", false, "Código 1234 ", 3.0)]);
        assert_eq!(texts(&all), [("Código 1234", 0)]);
        // Copies interleaved by two routes.
        let all = tidy(vec![said("1", false, "uno", 0.0), said("2", false, "dos", 1.0), said("3", false, "uno", 2.0), said("4", false, "dos", 3.0)]);
        assert_eq!(texts(&all), [("uno", 0), ("dos", 0)]);
        // Really sent again, minutes later: counted, and it takes the latest time.
        let all = tidy(vec![said("a", false, "¿Estás?", 0.0), said("b", false, "¿Estás?", 600.0), said("c", false, "¿Estás?", 1200.0)]);
        assert_eq!((texts(&all), all[0].id.as_str(), all[0].date), (vec![("¿Estás?", 3)], "c", noon() + 1200.0));
        // With an answer between, both are real; and what the other says is not a copy of mine.
        let all = tidy(vec![said("a", false, "ok", 0.0), said("b", true, "ok", 10.0), said("c", false, "ok", 20.0)]);
        assert_eq!(all.len(), 3);
        // Mine sent twice in a hurry are two; the same one by SMS and by iMessage, one.
        assert_eq!(texts(&tidy(vec![said("a", true, "jaja", 0.0), said("b", true, "jaja", 2.0)])), [("jaja", 2)]);
        assert_eq!(texts(&tidy(vec![said("a", true, "jaja", 0.0), Message { sms: true, ..said("b", true, "jaja", 2.0) }])), [("jaja", 0)]);
        // Another day, said again: two messages.
        assert_eq!(tidy(vec![said("a", false, "buenos días", -86400.0), said("b", false, "buenos días", 0.0)]).len(), 2);
    }

    #[test]
    fn pictures_and_notes_are_only_the_same_by_their_id() {
        let photo = |id: &str, at: f64| Message { media: Some(Media { path: format!("/x/{id}.jpg"), ..Media::default() }), ..said(id, false, "", at) };
        let note = |id: &str| Message { note: true, ..said(id, false, "Ubicación", 0.0) };
        assert_eq!(tidy(vec![photo("a", 0.0), photo("b", 1.0), note("c"), note("d"), photo("a", 0.0)]).len(), 4);
    }

    #[test]
    fn oldest_first_in_days_and_runs() {
        let mut group = vec![said("5", true, "voy", 100.0), said("1", false, "hola", -86400.0), said("2", false, "¿vienes?", 0.0), said("3", false, "responde", 30.0), said("4", false, "eh", 500.0)];
        group[2].who = "Leo".into(); group[3].who = "Leo".into(); group[4].who = "Ana".into();
        let all = tidy(group);
        assert_eq!(all.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["1", "2", "3", "5", "4"]);
        let kinds: Vec<(bool, bool, bool)> = pieces(&all).iter().map(|p| match p { Piece::Day(_) => (true, false, false), Piece::Said { first, last, .. } => (false, *first, *last), _ => unreachable!() }).collect();
        // Day, one alone; day, a run of two of Leo, mine, Ana.
        assert_eq!(kinds, [(true, false, false), (false, true, true), (true, false, false), (false, true, false), (false, false, true), (false, true, true), (false, true, true)]);
    }

    #[test]
    fn pictures_in_a_row_make_a_grid() {
        let photo = |id: &str, at: f64| Message { media: Some(Media { path: "/x.jpg".into(), ..Media::default() }), ..said(id, false, "", at) };
        let all = vec![photo("a", 0.0), photo("b", 1.0), photo("c", 2.0), said("d", false, "mira", 3.0), photo("e", 4.0)];
        assert_eq!(pieces(&all)[1..], [Piece::Photos { from: 0, to: 3, first: true, last: false }, Piece::Said { at: 3, first: false, last: false }, Piece::Said { at: 4, first: false, last: true }]);
    }

    #[test]
    fn where_the_links_are() {
        let found = |t: &str| links(t).into_iter().map(|r| t[r].to_owned()).collect::<Vec<_>>();
        assert_eq!(found("mira https://ejemplo.com/a?b=1, y (http://x.io/p_(1)). Fin https://"), ["https://ejemplo.com/a?b=1", "http://x.io/p_(1)"]);
        assert_eq!(found("httpd no es un enlace, ni ftp://x"), Vec::<String>::new());
        assert_eq!(found("«https://a.pe»…"), ["https://a.pe"]);
    }

    #[test]
    fn a_mail_does_not_repeat_itself() {
        assert_eq!(mail("Cena del viernes\n\nHola, ¿vienes?", "Cena del viernes"), "Hola, ¿vienes?");
        assert_eq!(mail("Sí, voy.\nLlevo vino.\n\nEl lun, 3 de dic, Ana escribió:\n> Llevo vino.\n> Sí, voy.", "Cena"), "Sí, voy.\nLlevo vino.");
        // What is quoted and not above stays: it is the only copy there is.
        let kept = "Te respondo abajo.\n\nOn Monday Ana wrote:\n> ¿Vienes a cenar?";
        assert_eq!(mail(kept, "Cena"), kept);
        // A body that is only the subject keeps it.
        assert_eq!(mail("Cena", "Cena"), "Cena");
    }
}
