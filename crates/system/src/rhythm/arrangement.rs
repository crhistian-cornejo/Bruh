use super::Rhythm;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Section { #[default] Quiet, Intro, Verse, Build, Drop, BreakDown, Groove, Instrumental }

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Self::Quiet => t!("En pausa"), Self::Intro => in_three("Intro", "Intro", "前奏"), Self::Verse => t!("Verso"), Self::Build => t!("Subida"), Self::Drop => t!("Drop"),
            Self::BreakDown => in_three("Pausa", "Break", "间歇"), Self::Groove => t!("Ritmo"), Self::Instrumental => t!("Instrumental"),
        }
    }
}

/// A causal estimate from 10 ms features. A new candidate has to persist
/// before changing the section, except for a bass impact.
#[derive(Clone, Default)]
pub struct Arrangement { baseline: f32, short: f32, activity: f32, high: f32, pending: Section, persistence: u32, elapsed: u32, silence: u32, pub section: Section }

impl Arrangement {
    pub fn update(&mut self, beat: &Rhythm, energy: f32) {
        self.silence = if energy < 0.003 { self.silence + 1 } else { 0 };
        if self.silence > 85 { *self = Self::default(); return }
        self.elapsed = self.elapsed.saturating_add(1);
        self.short += 0.033 * (energy - self.short);
        self.baseline += (energy - self.baseline) * if self.elapsed < 150 { 1.0 / self.elapsed as f32 } else { 0.003 };
        self.activity += (beat.vocal - self.activity) * 0.025;
        self.high += (beat.treble - self.high) * 0.025;
        if beat.drop_age < 1.8 && beat.drop > 0.0 { self.section = Section::Drop; self.persistence = 0; return }
        let next = if self.elapsed < 300 { Section::Intro }
            else if self.short < self.baseline * 0.49 { Section::BreakDown }
            else if self.short > self.baseline * 1.24 && beat.treble > self.high * 0.55 { Section::Build }
            else if self.activity > 0.27 { Section::Verse }
            else if beat.tempo > 0.0 { Section::Groove }
            else { Section::Instrumental };
        if self.pending != next { self.pending = next; self.persistence = 0 }
        self.persistence += 1;
        if self.persistence >= if next == Section::Intro { 8 } else { 35 } { self.section = next }
    }
}

/// For words that mean something else elsewhere in Bruh (the Return key, a pause button), so they cannot share the catalog.
fn in_three(es: &'static str, en: &'static str, zh: &'static str) -> &'static str {
    match bruh_lang::now() { bruh_lang::Lang::Es => es, bruh_lang::Lang::En => en, bruh_lang::Lang::Zh => zh }
}
