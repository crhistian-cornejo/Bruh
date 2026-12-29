use super::{Kind, Rhythm};
use crate::words::{any, fold};

/// Something he says about the music: a shout, or a song to listen to next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moment { pub text: String, pub recommendation: bool }

/// Used until a model writes some for the song.
pub const BASIC: [&str; 6] = [mark!("¡Wuuu, qué buen drop!"), mark!("¡Ese bajo!"), mark!("¡Qué entrada!"), mark!("Uf, qué subidón"), mark!("¡Ahí va!"), mark!("¡Qué groove!")];

/// When he speaks over a song. Rarely: a shout in a drop, and a suggestion every ten minutes at most.
pub struct MomentDirector { last_reaction: f64, last_tip: f64, seconds: f64, last_sample: Option<f64>, last_title: String, phrases: Vec<String>, recent: Vec<String>, stocked: Vec<String> }

impl Default for MomentDirector {
    fn default() -> Self {
        Self {
            last_reaction: -1000.0, last_tip: -1000.0, seconds: 0.0, last_sample: None, last_title: String::new(),
            phrases: BASIC.map(String::from).into(), recent: vec![], stocked: vec![],
        }
    }
}

impl MomentDirector {
    pub fn learn(&mut self, new: Vec<String>) { self.phrases = if new.len() > 3 { new } else { BASIC.map(String::from).into() } }
    pub fn shout(&mut self) -> String {
        let phrase = self.phrases.remove(0);
        let from = self.phrases.len().min(3);
        self.phrases.insert(from + any(self.phrases.len() - from + 1), phrase.clone());
        // The ready-made ones are kept in Spanish and follow the language; those of a model come as they are.
        BASIC.iter().find(|basic| **basic == phrase).map_or(phrase, |basic| bruh_lang::tr(*basic).into())
    }
    /// Ideas written for this listener. The fixed list is only for when there are none.
    pub fn stock(&mut self, ideas: Vec<String>) { if !ideas.is_empty() { self.stocked = ideas } }
    pub fn pool(bpm: u32) -> &'static [&'static str] {
        match bpm {
            ..105 => &["Air · La femme d’argent", "Tycho · Awake", "Bonobo · Cirrus", "Massive Attack · Teardrop"],
            105..135 => &["Daft Punk · Voyager", "Bicep · Glue", "Disclosure · Latch", "Four Tet · Baby", "Fred again.. · Delilah"],
            _ => &["Overmono · So U Kno", "Chase & Status · Baddadan", "Skrillex · Rumble", "Pendulum · Watercolour"],
        }
    }

    pub fn update(&mut self, beat: &Rhythm, now: f64, track: &str, comments: bool, tips: bool) -> Option<Moment> {
        let step = (now - self.last_sample.unwrap_or(now)).clamp(0.0, 0.25);
        self.last_sample = Some(now);
        if beat.kind != Kind::Music || beat.level <= 0.03 { return None }
        self.seconds += step;
        if comments && beat.drop > 0.61 && beat.drop_age < 0.23 && now - self.last_reaction > 75.0 && now - self.last_tip > 20.0 {
            self.last_reaction = now;
            return Some(Moment { text: self.shout(), recommendation: false });
        }
        if !tips || self.seconds <= 140.0 || now - self.last_tip <= 600.0 || now - self.last_reaction <= 40.0 || beat.drop_age <= 5.0 { return None }
        let bpm = beat.bpm()?;
        if !track.is_empty() && track == self.last_title { return None }
        // Local listening suggestions. Playback is never started, nor is the history sent to an agent just to show one.
        let playing = fold(track);
        let fresh = |pool: &[String]| -> Vec<String> {
            pool.iter().filter(|x| !self.recent.contains(x) && !playing.contains(&fold(x.rsplit(" · ").next().unwrap_or(x)))).cloned().collect()
        };
        let pool: Vec<String> = Self::pool(bpm).iter().map(|x| x.to_string()).collect();
        let title = fresh(&self.stocked).into_iter().next().or_else(|| { let mut all = fresh(&pool); (!all.is_empty()).then(|| all.swap_remove(any(all.len()))) })?;
        self.stocked.retain(|x| *x != title);
        (self.last_title, self.last_tip, self.seconds) = (track.into(), now, 0.0);
        self.recent.push(title.clone());
        if self.recent.len() > 2 { self.recent.remove(0); }
        Some(Moment { text: title, recommendation: true })
    }
}
