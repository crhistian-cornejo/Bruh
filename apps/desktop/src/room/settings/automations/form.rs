//! What the form of an automation knows, new or not (`RoutineForm`), and how it is opened and saved. `editor` draws it.
use super::super::*;
use super::{Routine, Way};
use bruh_core::routine::When;
use gpui_component::input::InputState;

/// What GitHub may start one with, instead of an hour. Only here.
pub(super) const EVENTS: [(&str, &str); 3] = [("check", mark!("Falla una comprobación")), ("pull", mark!("Llega una pull request")), ("issue", mark!("Llega una incidencia"))];
pub(super) const EVERY: [(u32, &str); 6] = [(0, mark!("Una vez al día")), (1, mark!("Cada hora")), (2, mark!("Cada 2 horas")), (3, mark!("Cada 3 horas")), (4, mark!("Cada 4 horas")), (6, mark!("Cada 6 horas"))];
/// What one may be about, for whoever has none yet. `logo` is the app it works with.
pub struct Idea { pub symbol: &'static str, pub logo: &'static str, pub name: &'static str, pub prompt: &'static str }
pub const IDEAS: [Idea; 7] = [
    Idea { symbol: "newspaper", logo: "", name: mark!("Noticias de IA"), prompt: mark!("Busca las 5 noticias más importantes de inteligencia artificial y resume cada una en una línea.") },
    Idea { symbol: "calendar", logo: "", name: mark!("La semana que viene"), prompt: mark!("Mira mi calendario de la semana que viene y dime lo importante de cada día.") },
    Idea { symbol: "git-pull-request", logo: "GitHub", name: mark!("Fallos en GitHub"), prompt: mark!("Mira por qué falló la comprobación y dime cómo se arregla.") },
    Idea { symbol: "git-pull-request", logo: "GitHub", name: mark!("Revisar cada pull request"), prompt: mark!("Lee la pull request que acaba de llegar y dime qué cambia, qué puede romper y qué probarías antes de unirla.") },
    Idea { symbol: "circle-dot", logo: "GitHub", name: mark!("De la incidencia al arreglo"), prompt: mark!("Lee la incidencia que acaba de llegar, busca la causa en el código y propón cómo arreglarla.") },
    Idea { symbol: "mail", logo: "", name: mark!("El correo de la mañana"), prompt: mark!("Mira los correos sin leer y dime cuáles piden respuesta hoy y qué contestarías a cada uno.") },
    Idea { symbol: "layers", logo: "", name: mark!("Dependencias al día"), prompt: mark!("Mira qué dependencias del proyecto tienen versión nueva y prepara las actualizaciones pequeñas y seguras.") },
];
/// The ones the classic list has always had.
pub const FIRST: usize = 3;
/// The one of an idea, still without who does it.
pub fn idea(n: usize) -> Routine {
    let one = &IDEAS[n.min(IDEAS.len() - 1)];
    let at = |hour, minute, days| When::Daily { hour, minute, days };
    let when = match n { 0 => at(8, 0, vec![]), 1 => at(18, 0, vec![4]), 2 => When::Event { kind: "check".into() }, 3 => When::Event { kind: "pull".into() }, 4 => When::Event { kind: "issue".into() }, 5 => at(8, 30, vec![0, 1, 2, 3, 4]), _ => at(9, 0, vec![0]) };
    Routine { name: bruh_lang::tr(one.name).into(), prompt: bruh_lang::tr(one.prompt).into(), when, ..Routine::default() }
}
/// iMessage only goes out of a Mac.
pub(super) const MESSAGES: bool = cfg!(target_os = "macos");

pub struct Form {
    pub(super) item: Routine,
    pub(super) existing: bool,
    pub(super) problem: String,
    pub(super) days: Vec<u32>,
    /// The kind of thing that starts it, when it is not an hour.
    pub(super) event: Option<String>,
    /// The hour, as it is written.
    pub(super) time: Entity<InputState>,
    pub(super) hour: u32,
    pub(super) minute: u32,
    pub(super) panel: Option<super::schedule::Panel>,
    pub(super) scroll: ScrollHandle,
    pub(super) rolls: [super::wheel::Roll; 4],
    pub(super) intervals: Vec<u32>,
}
/// Parses an automation clock value (`H`, `HH`, `H:MM`, `HH:MM`) without falling back to an older hour.
fn parse_clock(text: &str) -> Result<(u32, u32), String> {
    let raw = text.trim();
    let parsed = match raw.split_once(':') {
        None => ((1..=2).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_digit()))
            .then(|| raw.parse::<u32>().ok().map(|h| (h, 0)))
            .flatten(),
        Some((h, m)) => ((1..=2).contains(&h.len()) && m.len() == 2 && h.bytes().all(|b| b.is_ascii_digit()) && m.bytes().all(|b| b.is_ascii_digit()))
            .then(|| h.parse::<u32>().ok().zip(m.parse::<u32>().ok()))
            .flatten(),
    };
    parsed.filter(|&(h, m)| h < 24 && m < 60).ok_or_else(|| t!("Escribe una hora válida, de 0:00 a 23:59.").into())
}

fn build_routine(base: &Routine, event: Option<&str>, days: &[u32], clock_text: &str) -> Result<Routine, String> {
    let mut item = base.clone();
    match event {
        Some(kind) => {
            item.when = When::Event { kind: kind.to_owned() };
            item.cloud = false;
        }
        None => {
            let (hour, minute) = parse_clock(clock_text)?;
            item.until = item.until.max(hour);
            item.when = When::Daily { hour, minute, days: days.to_vec() };
        }
    }
    Ok(item)
}

impl Form {
    /// What is written in the field of the hour, or a validation error when it is not a valid clock value.
    pub(super) fn clock(&self, cx: &App) -> Result<(u32, u32), String> {
        parse_clock(&self.time.read(cx).value())
    }
    #[cfg(feature = "puppet")]
    pub fn puppet(&mut self, cloud: bool) { (self.item.cloud, self.item.way) = (cloud, if cloud { Way::Notice } else { Way::Messages }); }
    /// The automation as the form has it now, returning an error instead of silently restoring the previous hour.
    pub(super) fn made(&self, cx: &App) -> Result<Routine, String> {
        build_routine(&self.item, self.event.as_deref(), &self.days, &self.time.read(cx).value())
    }
    /// Snapshot for rendering form controls while the user may be mid-typing an invalid hour.
    pub(super) fn preview(&self, cx: &App) -> Routine {
        self.made(cx).unwrap_or_else(|_| {
            let mut item = self.item.clone();
            item.until = item.until.max(self.hour);
            item.when = When::Daily { hour: self.hour, minute: self.minute, days: self.days.clone() };
            item
        })
    }
}

impl Room {
    pub fn open_form(&mut self, one: Option<Routine>, window: &mut Window, cx: &mut Context<Self>) {
        let existing = one.as_ref().is_some_and(|r| !r.id.is_empty());
        let mut item = one.unwrap_or_else(|| Routine { when: When::Daily { hour: 8, minute: 0, days: vec![] }, ..Routine::default() });
        if !existing {
            // By Messages only when it already knows where to write.
            let way = if MESSAGES && !self.body.courier.address().is_empty() { Way::Messages } else { Way::Notice };
            item = Routine {
                agent: self.desk.read(|s| s.crew.members.first().map(|m| m.profile.id.clone()).unwrap_or_default()), on: true, way, quiet: true, until: 22,
                engine: self.new.engine.clone(), access: self.new.access, project: if item.timed() { String::new() } else { self.new.project.clone().unwrap_or_default() }, ..item
            };
        }
        let (hour, minute, days, event) = match &item.when {
            When::Daily { hour, minute, days } => (*hour, *minute, days.clone(), None),
            // What was saved before there were hours: from midnight, every so many.
            When::Every { minutes } => { (item.every, item.until) = ((minutes / 60).max(1), 23); (0, 0, vec![], None) }
            When::Event { kind } => (8, 0, vec![], Some(kind.clone())),
        };
        let time = cx.new(|cx| InputState::new(window, cx).default_value(format!("{hour:02}:{minute:02}")));
        self.fields.name.update(cx, |f, cx| f.set_value(item.name.clone(), window, cx));
        self.fields.prompt.update(cx, |f, cx| f.set_value(item.prompt.clone(), window, cx));
        self.parts.sides.nav.auto.removing = None;
        self.parts.sides.nav.auto.form = Some(Form {
            intervals: super::wheel::intervals(item.every), item, existing, problem: String::new(), days, event, time, hour, minute,
            panel: None, scroll: ScrollHandle::new(), rolls: Default::default(),
        });
        self.parts.sides.nav.scroll.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }
    pub fn typed_routine(&mut self, cx: &mut Context<Self>) { if let Some(form) = &mut self.parts.sides.nav.auto.form { form.problem.clear(); cx.notify(); } }
    /// A new one for this agent, from its card.
    pub fn plan_for(&mut self, agent: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_form(None, window, cx);
        if let Some(form) = &mut self.parts.sides.nav.auto.form { form.item.agent = agent.into(); }
    }
    pub(super) fn close_form(&mut self, cx: &mut Context<Self>) {
        (self.parts.sides.nav.auto.form, self.parts.sides.nav.auto.removing) = (None, None);
        self.parts.sides.nav.scroll.set_offset(point(px(0.0), px(0.0)));
        cx.notify();
    }
    /// Keeps it and goes back to the list. With `run` it also works right now, which is how one is tried.
    pub(super) fn save_routine(&mut self, run: bool, cx: &mut Context<Self>) {
        let by_messages = self.parts.sides.nav.auto.form.as_ref().is_some_and(|f| f.event.is_none() && !f.item.cloud && f.item.way == Way::Messages);
        // A number written and not saved yet counts: they are ending the form.
        if by_messages && self.body.courier.address().is_empty() { self.save_messages(cx); }
        let nowhere = by_messages && self.body.courier.address().is_empty();
        let Some(form) = &self.parts.sides.nav.auto.form else { return };
        let mut item = match form.made(cx) {
            Ok(item) => item,
            Err(problem) => {
                if let Some(form) = &mut self.parts.sides.nav.auto.form { form.problem = problem; }
                cx.notify();
                return;
            }
        };
        item.name = self.fields.name.read(cx).value().trim().into();
        item.prompt = self.fields.prompt.read(cx).value().trim().into();
        let who = self.desk.read(|s| s.crew.member(&item.agent).map(|m| (m.profile.name.clone(), m.profile.client)));
        let mut problem = item.problem(who.as_ref().map(|w| (w.0.as_str(), w.1))).unwrap_or_default();
        if problem.is_empty() && !item.timed() && item.project.is_empty() { problem = t!("Elige un proyecto de GitHub.").into(); }
        if problem.is_empty() && nowhere { problem = t!("Escribe a qué número te avisa, o elige «Solo en Bruh».").into(); }
        if problem.is_empty() {
            // It is saved to be used.
            if !form.existing { item.on = true; }
            if item.name.is_empty() && !item.timed() { item.name = bruh_core::desk::title(&item.prompt); }
            if item.id.is_empty() { item.id = bruh_core::model::id(); }
            let id = item.id.clone();
            if self.desk.put_routine(item) {
                if run { super::start(self, &id); }
                return self.close_form(cx);
            }
            problem = t!("Espera a que la nube responda al cambio anterior.").into();
        }
        if let Some(form) = &mut self.parts.sides.nav.auto.form { form.problem = problem; }
        cx.notify();
    }

    pub(super) fn toggle_day(&mut self, day: u32, cx: &mut Context<Self>) {
        let Some(form) = &mut self.parts.sides.nav.auto.form else { return };
        let mut now: Vec<u32> = if form.days.is_empty() { (0..7).collect() } else { form.days.clone() };
        match now.iter().position(|d| *d == day) { Some(at) => { now.remove(at); } None => { now.push(day); now.sort_unstable(); } }
        // The last one stays: with none it would be every day.
        if now.is_empty() { return; }
        form.days = if now.len() == 7 { vec![] } else { now };
        self.body.chimes.play(Chime::Pick);
        cx.notify();
    }
}
pub(super) fn name(way: Way) -> &'static str { match way { Way::Messages => "messages", Way::Notice => "notice" } }

/// What a menu of the form chose.
pub(super) fn set(room: &mut Room, which: &'static str, value: &str, _: &mut Context<Room>) {
    let Some(form) = &mut room.parts.sides.nav.auto.form else { return };
    form.problem.clear();
    match which {
        "routine-agent" => form.item.agent = value.into(),
        "routine-place" => { form.item.cloud = value == "cloud"; if form.item.cloud && form.item.way == Way::Messages { form.item.way = Way::Notice; } }
        "routine-event" => form.event = Some(value.into()),
        "routine-way" => form.item.way = match value { "messages" => Way::Messages, _ => Way::Notice },
        "routine-project" => form.item.project = value.into(),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{Routine, When, build_routine, parse_clock};

    #[test]
    fn clock_accepts_valid_hours_and_rejects_invalid_ones() {
        assert_eq!(parse_clock("0"), Ok((0, 0)));
        assert_eq!(parse_clock("8"), Ok((8, 0)));
        assert_eq!(parse_clock("08:05"), Ok((8, 5)));
        assert_eq!(parse_clock(" 23:59 "), Ok((23, 59)));
        for bad in ["", "  ", "24", "24:00", "25:10", "8:60", "8:5", "8:", ":30", "+8:00", "-1:00", "8:30:00", "abc"] {
            assert!(parse_clock(bad).is_err(), "expected error for {bad:?}");
        }
    }

    #[test]
    fn build_routine_returns_validation_error_instead_of_restoring_previous_hour() {
        let base = Routine {
            when: When::Daily { hour: 8, minute: 30, days: vec![0, 1] },
            until: 12,
            ..Routine::default()
        };
        assert!(build_routine(&base, None, &[0, 1], "25:00").is_err());
        assert!(build_routine(&base, None, &[0, 1], "abc").is_err());
        assert!(build_routine(&base, None, &[0, 1], "").is_err());

        let ok = build_routine(&base, None, &[0, 2], "15:45").unwrap();
        assert_eq!(ok.when, When::Daily { hour: 15, minute: 45, days: vec![0, 2] });
        assert_eq!(ok.until, 15);

        // GitHub event triggers do not depend on the clock field.
        let ev = build_routine(&base, Some("pull"), &[], "invalid").unwrap();
        assert_eq!(ev.when, When::Event { kind: "pull".into() });
        assert!(!ev.cloud);
    }
}
