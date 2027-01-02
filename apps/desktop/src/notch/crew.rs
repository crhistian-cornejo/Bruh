//! Who is at work, on the notch: closed, the marks of who works and what plays or, in silence, what they are at; open, a row for each with how far it has got; and when
//! the last one ends, what it left to look at. What is counted is in `work`.
use super::{draw::Stage as Span, island::Notch, paint::*, rules::*, work::{self, Act, Job, Place, Round, Stage}};
use crate::{feel::{self, Moving}, look::icon, speech::{brand, matrix, sweep}};
use bruh_core::model::{Client, now};
use gpui::{prelude::*, *};
use std::{collections::HashMap, f32::consts::{PI, TAU}, sync::Arc, time::{Duration, Instant}};

/// How long the card of what ended stays by itself, in seconds.
const CARD: f32 = 7.0;
/// A tick takes the place of its ring, and its row goes dim, in this long.
const TICKS: f32 = 0.2;
/// Each letter of the heading takes this to change, and begins so much after the one before.
const LETTER: f32 = 0.15;
const WAVE: f32 = 0.014;
const MARK: f32 = 14.0;
const LOGO: f32 = 16.0;
const BIG: f32 = 32.0;
/// How tall the way back from the music is: it goes beside the camera.
const BACK: f32 = 22.0;
/// How wide what a row is doing may be.
const DOING: f32 = 150.0;

/// The side of the cover in the closed wing.
const THUMB: f32 = 20.0;
/// The word of what is being done: its size, the most it may take beside its matrix, what one takes to give way to the next and the
/// least it stays, as steps can last less than it takes to read them.
const WORD: f32 = 11.0;
const WORD_ROOM: f32 = BUSY_WING - INSET - 12.5 - 5.0 - 2.0;
const WORD_TURN: f32 = 0.3;
const WORD_STAY: f32 = 0.8;

/// What the closed island says is being done, and what it said before while that leaves.
#[derive(Default)]
struct Said { now: Act, old: Option<Act>, since: Option<Instant> }
impl Said {
    fn say(&mut self, act: Act) {
        if self.now == act || self.since.is_some_and(|t| t.elapsed().as_secs_f32() < WORD_STAY) { return; }
        *self = Said { now: act, old: Some(self.now), since: Some(Instant::now()) };
    }
}

/// The heading, and the one before while its letters go.
#[derive(Default)]
struct Roll { old: SharedString, new: SharedString, since: Option<Instant> }
impl Roll {
    fn say(&mut self, words: String) {
        if self.new.as_ref() == words { return; }
        // The first one was not there to change.
        self.since = (!self.new.is_empty()).then(Instant::now);
        self.old = std::mem::replace(&mut self.new, words.into());
    }
}

#[derive(Default)]
pub struct Work {
    /// The round, and the last one there was, which stays while the island folds.
    pub round: Round, pub worn: Round,
    pub open: bool,
    /// What ended and is still to be seen, and since when its card is out by itself.
    pub review: Option<Job>, alone: Option<Instant>,
    /// How much of the island is of this and not of what plays, and how far the list has turned into the card.
    pub ink: Moving, pub card: Moving,
    heading: Roll, said: Said,
    /// The share each ring shows, on its way to the real one.
    shares: HashMap<Place, f32>,
    /// The row under the pointer: it says what it is doing and can be stopped.
    pub over: Option<Place>,
    /// The colours of its letters, on their way to the ones of who works now.
    pub cloth: super::weave::Cloth,
}
impl Work {
    fn shown(&self) -> &Round { if self.round.is_empty() { &self.worn } else { &self.round } }
    fn carded(&self) -> bool { self.review.is_some() && self.round.over > 0.0 }
    /// What it takes under the camera.
    pub fn height(&self) -> f32 { if let Some(job) = self.review.as_ref().filter(|_| self.carded()) { WORK_CARD + work_gist(lines(&job.gist)) } else { work_list(self.shown().jobs.len()) } }
    /// The colours of who works now, each once.
    fn colours(&self) -> Vec<Hsla> {
        let mut all: Vec<Hsla> = vec![];
        let round = self.shown();
        for job in round.jobs.iter().filter(|j| round.over > 0.0 || j.stage.busy()) { if let Some(c) = tone(job.client) && !all.contains(&c) { all.push(c) } }
        all
    }
    /// Whether something on it moves by itself.
    pub fn lively(&self) -> bool { self.round.over <= 0.0 && self.round.jobs.iter().any(|j| j.stage == Stage::Working) }
}

/// The rows there is room for, in their order. Who waits for the user and who failed never give up their place to the others; of
/// those that ended well the last ones stay.
pub(super) fn rows(round: &Round) -> Vec<&Job> {
    let rank = |j: &Job| match j.stage { Stage::Waiting => 0, Stage::Failed => 1, Stage::Working => 2, Stage::Done => 3 };
    let mut all: Vec<(usize, &Job)> = round.jobs.iter().enumerate().collect();
    all.sort_by_key(|(i, j)| (rank(j), if j.stage == Stage::Done { round.jobs.len() - i } else { *i }));
    all.truncate(WORK_MOST);
    all.sort_by_key(|(i, _)| *i);
    all.into_iter().map(|(_, j)| j).collect()
}
/// How many wait for the user and how many failed, each when there are some.
fn alerts(waiting: usize, failed: usize) -> Vec<String> {
    let waits = match waiting { 0 => None, 1 => Some(t!("1 te espera").to_owned()), n => Some(tf!("{n} te esperan", n = n)) };
    waits.into_iter().chain((failed > 0).then(|| tf!("{n} con error", n = failed))).collect()
}
/// The rows there is no room for, and what of them the user should know.
pub(super) fn left_out(round: &Round) -> Option<String> {
    let shown = rows(round);
    let more = round.jobs.len() - shown.len();
    let hidden = |stage: Stage| round.count(stage) - shown.iter().filter(|j| j.stage == stage).count();
    (more > 0).then(|| [vec![tf!("y {more} más", more = more)], alerts(hidden(Stage::Waiting), hidden(Stage::Failed))].concat().join(" · "))
}
/// What ended well is counted apart from what failed, and there is only room for two things.
pub(super) fn heading(round: &Round) -> String {
    let (all, done, working) = (round.jobs.len(), round.count(Stage::Done), round.count(Stage::Working));
    if let [job] = &round.jobs[..] { return match job.stage { Stage::Working => t!("Trabajando"), Stage::Waiting => t!("Te espera"), Stage::Done => t!("Listo"), Stage::Failed => t!("No pudo terminar") }.into(); }
    let mut said = alerts(round.count(Stage::Waiting), round.count(Stage::Failed));
    if said.len() < 2 {
        if done > 0 { said.insert(0, tf!("{done} de {all} listos", done = done, all = all)) } else if working > 0 || said.is_empty() { said.insert(0, tf!("{n} trabajando", n = working)) }
    }
    said.join(" · ")
}
/// The lines its sentence takes on the card, two at most. An ideogram is as wide as two letters.
pub(super) fn lines(gist: &str) -> usize {
    const LINE: usize = 46;
    match gist.chars().map(|c| if c >= '\u{2e80}' { 2 } else { 1 }).sum::<usize>() { 0 => 0, n if n <= LINE => 1, _ => 2 }
}
/// The colour of a client's own mark, light enough for the black; nothing for the ones drawn in a single ink.
pub fn tone(client: Client) -> Option<Hsla> { match client { Client::Claude => Some(rgb(0xe08562).into()), Client::Codex => Some(rgb(0x8b90ff).into()), Client::Antigravity => Some(rgb(0x4f9dff).into()), _ => None } }
/// What its ring and its bar are drawn with.
fn hue(client: Client) -> Hsla { tone(client).unwrap_or(white()) }
/// The way back from the music where there is no camera to go beside: the mark of who works, on its colour.
pub fn way_face(round: &Round) -> (Hsla, Option<Div>) { let first = work::marks(round).0.first().copied(); (first.and_then(tone).unwrap_or(white()), first.map(|c| logo(c, 15.0, 1.0))) }
/// What waits for the user, what failed and what is done.
fn amber() -> Hsla { rgb(0xffb84d).into() }
fn red() -> Hsla { rgb(0xff6b61).into() }
fn green() -> Hsla { rgb(0x4cd97b).into() }
/// The mark of a client in its own colours, and in white the ones of a single ink.
pub(crate) fn logo(client: Client, size: f32, alpha: f32) -> Div {
    let drawn = size * if matches!(client, Client::Codex | Client::Cursor | Client::Claude) { 1.22 } else { 0.96 };
    let at = px((size - drawn) / 2.0);
    let seat = div().flex_none().relative().size(px(size));
    if brand::mono(client) { return seat.child(svg().data(brand::drawing(client)).absolute().left(at).top(at).size(px(drawn)).text_color(ink(alpha))); }
    seat.child(img(ImageSource::Image(brand::image(client))).absolute().left(at).top(at).size(px(drawn)).opacity(alpha))
}
fn even(d: Div) -> Div { d.font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)]))) }

/// A piece of a ring with round ends, in turns from the top. On the black a faint colour is a solid darker one: see-through, its ends would
/// show as dots where they lie over the line.
fn arc(middle: Point<Pixels>, radius: f32, (from, to): (f32, f32), wide: f32, color: Hsla, window: &mut Window) {
    if to <= from || color.a <= 0.0 { return; }
    let color = feel::tint(black(), color.opacity(1.0 / color.a.max(0.001)), color.a);
    let at = |turn: f32| { let a = turn * TAU - PI / 2.0; middle + point(px(radius * a.cos()), px(radius * a.sin())) };
    let steps = (((to - from) * 64.0).ceil() as usize).max(2);
    let mut path = PathBuilder::stroke(px(wide));
    path.move_to(at(from));
    for n in 1..=steps { path.line_to(at(from + (to - from) * n as f32 / steps as f32)); }
    if let Ok(path) = path.build() { window.paint_path(path, color); }
    if to - from >= 1.0 { return; }
    for end in [from, to] { window.paint_quad(fill(Bounds::centered_at(at(end), size(px(wide), px(wide))), color).corner_radii(px(wide / 2.0))); }
}
/// The tick, drawn from its short side as far as `t`.
fn tick(b: Bounds<Pixels>, t: f32, color: Hsla, window: &mut Window) {
    let at = |x: f32, y: f32| b.origin + point(b.size.width * x, b.size.height * y);
    let (a, m, z) = ((0.16, 0.54), (0.40, 0.78), (0.86, 0.24));
    let mut path = PathBuilder::stroke(px(1.8));
    path.move_to(at(a.0, a.1));
    let (first, second) = ((t / 0.35).min(1.0), ((t - 0.35) / 0.65).clamp(0.0, 1.0));
    path.line_to(at(lerp(a.0, m.0, first), lerp(a.1, m.1, first)));
    if second > 0.0 { path.line_to(at(lerp(m.0, z.0, second), lerp(m.1, z.1, second))); }
    if let Ok(path) = path.build() { window.paint_path(path, color); }
}
/// How long ago one ended, as a share of the time its tick takes.
fn ticked(job: &Job, still: bool) -> f32 { if job.stage.busy() { 0.0 } else if still { 1.0 } else { ((now() - job.ended) as f32 / TICKS).clamp(0.0, 1.0) } }

/// The ring of one: what it has done of its list or, without one, a comet that goes round; then its tick.
fn mark(job: &Job, share: Option<f32>) -> AnyElement {
    // The colour is of the disc: the sign on it stays a plain ink.
    let sign = |name: &'static str, ground: Hsla| div().size(px(MARK + 2.0)).m(px(-1.0)).flex_none().flex().items_center().justify_center().rounded_full().bg(ground).child(icon(name).size(px(MARK - 3.0)).text_color(black())).into_any_element();
    match job.stage { Stage::Waiting => return sign("hand", amber()), Stage::Failed => return sign("triangle-alert", red()), _ => {} }
    let job = job.clone();
    canvas(|_, _, _| (), move |b, _, window, cx| {
        let still = cx.reduce_motion();
        let done = ticked(&job, still);
        if done > 0.0 && done < 1.0 { window.request_animation_frame(); }
        let (wide, radius) = (2.2, (MARK - 2.2) / 2.0 - 0.6);
        if done < 1.0 {
            arc(b.center(), radius, (0.0, 1.0), wide, ink(0.25 * (1.0 - done)), window);
            let (from, to) = match share { Some(s) => (0.0, s.clamp(0.0, 1.0)), None => { let t = if still { 0.0 } else { (clock() / 1.05).fract() }; (t, t + 0.3) } };
            arc(b.center(), radius, (from, to), wide, hue(job.client).opacity(1.0 - done), window);
        }
        if done > 0.0 { tick(b, feel::ease_out(done), green(), window); }
    }).size(px(MARK)).flex_none().into_any_element()
}
/// One piece of ring for each row, lit when that one ends, and in the colour of its sign when it failed or waits.
fn ring(round: &Round) -> AnyElement {
    let jobs = round.jobs.clone();
    canvas(|_, _, _| (), move |b, _, window, cx| {
        let (still, count) = (cx.reduce_motion(), jobs.len());
        let (wide, radius) = (2.4, (LOGO - 2.4) / 2.0);
        // Too many would be dots: then it is one ring with the share of them.
        if count > 10 {
            arc(b.center(), radius, (0.0, 1.0), wide, ink(0.25), window);
            return arc(b.center(), radius, (0.0, jobs.iter().filter(|j| !j.stage.busy()).count() as f32 / count as f32), wide, white(), window);
        }
        // The round ends reach past each piece.
        let gap = 0.045 + wide / (TAU * radius);
        for (i, job) in jobs.iter().enumerate() {
            let (from, to) = (i as f32 / count as f32 + gap / 2.0, (i + 1) as f32 / count as f32 - gap / 2.0);
            arc(b.center(), radius, (from, to), wide, match job.stage { Stage::Failed => red(), Stage::Waiting => amber(), _ => hue(job.client).opacity(lerp(0.45, 1.0, ticked(job, still))) }, window);
        }
    }).size(px(LOGO)).flex_none().into_any_element()
}
/// Three bars that breathe one after another while someone works, in the colours of who does.
fn bars(moving: bool, colours: Vec<Hsla>) -> impl IntoElement {
    canvas(|_, _, _| (), move |b, _, window, cx| {
        for i in 0..3 {
            let turn = clock() / 0.95 + i as f32 / 3.0;
            let level = if !moving { 0.36 } else if cx.reduce_motion() { [0.5, 0.75, 1.0][i] } else { 0.36 + 0.64 * (0.5 + 0.5 * (turn * TAU).sin()) };
            let tall = b.size.height * level;
            window.paint_quad(fill(Bounds::new(point(b.left() + px(i as f32 * 4.5), b.center().y - tall / 2.0), size(px(2.5), tall)), if colours.is_empty() { ink(0.95) } else { colours[i % colours.len()] }).corner_radii(px(1.25)));
        }
    }).w(px(11.5)).h(px(12.0)).flex_none()
}
/// The heading: the letters that change leave upwards one after another, and the new ones come from below. The others keep still.
fn rolled(roll: &Roll, tall: f32) -> impl IntoElement {
    let (old, new, since) = (roll.old.clone(), roll.new.clone(), roll.since);
    canvas(|_, _, _| (), move |b, _, window, cx| {
        let shape = |text: &str, alpha: f32, window: &mut Window| {
            let mut font = window.text_style().font();
            font.weight = FontWeight::SEMIBOLD;
            let run = TextRun { len: text.len(), font, color: ink(0.96 * alpha), background_color: None, underline: None, strikethrough: None };
            window.text_system().shape_line(text.to_owned().into(), px(13.0), &[run], None)
        };
        let (was, is): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
        let (head, foot) = work::alike(&was, &is);
        let last = was.len().max(is.len()).saturating_sub(foot + head).saturating_sub(1);
        let gone = since.filter(|_| !cx.reduce_motion()).map(|s| s.elapsed().as_secs_f32()).filter(|t| *t < LETTER + WAVE * last as f32);
        let line = px(tall);
        let Some(gone) = gone else { let _ = shape(&new, 1.0, window).paint(b.origin, line, TextAlign::Left, None, window, cx); return };
        window.request_animation_frame();
        for (text, letters, coming) in [(&old, &was, false), (&new, &is, true)] {
            let whole = shape(text, 1.0, window);
            let mut byte = 0;
            for (i, letter) in letters.iter().enumerate() {
                let x = whole.x_for_index(byte);
                byte += letter.len_utf8();
                let still = i < head || i >= letters.len() - foot;
                if still && !coming { continue; }
                let t = if still { 1.0 } else { feel::ease_out(((gone - WAVE * (i - head) as f32) / LETTER).clamp(0.0, 1.0)) };
                let (alpha, y) = if coming { (t, 6.0 * (1.0 - t)) } else { (1.0 - t, -6.0 * t) };
                if alpha < 0.02 { continue; }
                // There is no blur for a letter here: faint copies along its way read as one at this size.
                let haze = 1.0 - alpha;
                for (shift, part) in [(0.0, 1.0), (1.6, 0.3), (-1.6, 0.3)] {
                    if shift != 0.0 && haze < 0.05 { continue; }
                    let _ = shape(&letter.to_string(), alpha * part, window).paint(b.origin + point(x, px(y + shift * haze)), line, TextAlign::Left, None, window, cx);
                }
            }
        }
    }).flex_1().min_w_0().h(px(tall))
}

impl Notch {
    /// The round as it is now, and what of it is still to be seen.
    pub fn follow_work(&mut self, round: Round, review: Option<Job>, cx: &mut Context<Self>) {
        // Under the pointer nothing goes away.
        if round.is_empty() && (self.work.open || self.open) && self.hovered { return; }
        if self.work.round == round && self.work.review == review { return; }
        // Seeing the one of the card brings up the next one still to be seen, which does not open it again.
        let new = review.is_some() && self.work.review.is_none();
        // Before the list is let go of: from closed there is no list to turn into the card.
        let listed = self.work.open;
        self.work.worn = if round.is_empty() { self.work.shown().clone() } else { round.clone() };
        (self.work.round, self.work.review) = (round, review);
        let W { shares, round, over, .. } = &mut self.work;
        shares.retain(|place, _| round.jobs.iter().any(|j| j.place == *place));
        if over.as_ref().is_some_and(|p| !round.jobs.iter().any(|j| j.place == *p)) { *over = None; }
        if self.work.ink.goal() <= 0.0 && let Some(act) = self.work.round.act() { self.work.said = Said { now: act, ..Said::default() }; }
        // The first of a round has nothing to walk from.
        if listed || self.work.ink.goal() > 0.0 { self.tick(cx) } else { self.work.cloth = super::weave::Cloth::crew(&self.work.colours()); }
        if new && self.asked.all.is_empty() && !self.avatar_up && !self.open && !self.tray.open {
            if !listed { self.work.card.jump(1.0); self.work.alone = Some(Instant::now()); }
            self.set_work(true, cx);
        }
        if self.work.round.is_empty() { self.set_work(false, cx); }
        self.settle(cx);
    }
    pub fn set_work(&mut self, open: bool, cx: &mut Context<Self>) {
        let open = open && !self.avatar_up && self.asked.all.is_empty() && !self.work.round.is_empty();
        if self.work.open == open { return; }
        if open { self.set_open(false, cx); self.set_tray(false, cx); if self.work.alone.is_none() { let to = if self.work.carded() { 1.0 } else { 0.0 }; self.work.card.jump(to); } }
        else { self.work.alone = None; }
        (self.work.open, self.hover, self.work.over) = (open, None, None);
        self.settle(cx);
    }
    /// One beat of its clock: the rings walk, and what stayed long enough goes.
    pub fn work_beat(&mut self, cx: &mut Context<Self>) {
        let still = cx.reduce_motion();
        for job in &self.work.round.jobs {
            let Some(goal) = job.share else { continue };
            let at = self.work.shares.entry(job.place.clone()).or_insert(goal);
            *at = if still || (goal - *at).abs() < 0.004 { goal } else { *at + (goal - *at) * 0.2 };
        }
        if let Some(act) = self.work.round.act() { self.work.said.say(act); }
        let goal = super::weave::Cloth::crew(&self.work.colours());
        self.work.cloth = self.work.cloth.toward(goal, if still { 1.0 } else { 0.14 });
        if self.staged { return; }
        if self.work.alone.is_some_and(|t| t.elapsed().as_secs_f32() > CARD) && !self.hovered { self.set_work(false, cx); }
        // Whoever keeps the round lets go of it, and tells.
        if self.work.round.spent(now()) && !self.work.open && !(self.open && self.hovered) { let room = self.room.clone(); cx.defer(move |cx| { let _ = room.update(cx, |_, cx| cx.notify()); }); }
    }
    /// How much of the island is of who works. Folding away it keeps what it had, so that nothing else shows on the way.
    pub fn work_ink(&mut self, shape: Shape, resting: bool, window: &mut Window, cx: &App) -> f32 {
        let goal = match shape { Shape::Busy | Shape::Working(_) => 1.0, Shape::Gone | Shape::Quiet if !resting => self.work.ink.goal(), _ => 0.0 };
        let card = if self.work.carded() { 1.0 } else if self.work.round.is_empty() { self.work.card.goal() } else { 0.0 };
        let jump = cx.reduce_motion() || self.freeze.is_some() || resting;
        for (what, goal, long) in [(&mut self.work.ink, goal, 0.2), (&mut self.work.card, card, 0.28)] {
            if jump { what.jump(goal) } else { what.to(goal, feel::smooth(long)) }
            if what.moving() { window.request_animation_frame(); }
        }
        self.work.ink.value().clamp(0.0, 1.0)
    }
    /// To its conversation, its agent or what the helper did.
    fn visit_job(&mut self, place: Place, cx: &mut Context<Self>) {
        self.set_work(false, cx);
        if self.staged { return; }
        let (room, main) = (self.room.clone(), self.main);
        cx.defer(move |cx| { let _ = main.update(cx, |_, window, cx| { let _ = room.update(cx, |room, cx| match place {
            Place::Chat(id) => { room.show(Some(id), window, cx); crate::stage::open(room, crate::stage::Page::Chat, window, cx); }
            Place::Agent(id) => crate::crew::open(room, id, window, cx),
            Place::Helper(chat, id) => {
                // Of an agent: its own chat, which is not one of the list.
                match chat.strip_prefix(bruh_core::crew::ASKS) { Some(agent) => crate::crew::open(room, agent.into(), window, cx), None => { room.show(Some(chat), window, cx); crate::stage::open(room, crate::stage::Page::Chat, window, cx); } }
                crate::crew::helpers::open(room, id, window, cx);
            }
        }); }); });
    }

    /// Stops one, as the button of its own conversation does.
    fn stop_job(&mut self, place: &Place, cx: &mut Context<Self>) {
        self.work.over = None;
        cx.notify();
        if self.staged { return; }
        let place = place.clone();
        let _ = self.room.update(cx, |room, cx| { match &place { Place::Chat(id) => room.desk.stop(id), Place::Agent(id) => room.desk.cancel_agent(id), Place::Helper(_, id) => room.desk.stop_helper(id) } cx.notify(); });
    }
    /// Two fingers to a side go from who works to what plays, and back. One gesture changes it once, however long it is.
    pub fn swiped(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        const FAR: f32 = 36.0;
        // A mouse with no phases ends a gesture by staying still.
        const REST: Duration = Duration::from_millis(220);
        let late = self.swipe.1.is_none_or(|t| t.elapsed() > REST);
        if late || event.touch_phase == TouchPhase::Started { self.swipe.0 = Some(0.0); }
        self.swipe.1 = Some(Instant::now());
        let delta = event.delta.pixel_delta(px(16.0));
        let Some(gone) = self.swipe.0.as_mut().filter(|_| delta.x.abs() > delta.y.abs()) else { return };
        *gone += f32::from(delta.x);
        let gone = *gone;
        if gone.abs() < FAR { return; }
        self.swipe.0 = None;
        self.turn(gone < 0.0, cx);
    }
    /// The notices are on the left and the music on the right of them.
    pub fn turn(&mut self, onward: bool, cx: &mut Context<Self>) {
        if self.scrub.is_some() { return; }
        if onward && self.work.open { self.set_open(true, cx) } else if !onward && self.open { self.set_work(true, cx) }
    }
    /// The way back from the music, in the wing at the left of the camera: who works and for how long, as when it is closed.
    pub fn way_back(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let camera = camera(&self.display.screen)?;
        let round = &self.work.round;
        if round.is_empty() { return None; }
        let (marks, more) = work::marks(round);
        let ground = marks.first().and_then(|c| tone(*c)).unwrap_or(white());
        let time = work::clock(round.seconds(now()));
        let face = feel::tap("notch-back-face", move |p, _, _| even(div()).h(px(BACK * p.scale)).pl(px(5.0)).pr(px(9.0)).flex().items_center().gap(px(4.0)).rounded_full().bg(ground.opacity(if p.held { 0.42 } else { lerp(0.2, 0.32, p.light) }))
            .text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(ink(0.96))
            .child(icon("chevron-left").size(px(11.0)).text_color(ink(0.8))).children(marks.into_iter().map(|c| logo(c, 13.0, 1.0)))
            .child(if more > 0 { format!("+{more}") } else { time }));
        Some(div().id("notch-back").aria_label(t!("Quién trabaja")).absolute().left(px(PANEL_PAD - 6.0)).top(px((camera.height - BACK) / 2.0 + 1.0)).h(px(BACK)).cursor_pointer().child(face)
            .on_click(cx.listener(|n, _, _, cx| { cx.stop_propagation(); n.set_work(true, cx) })))
    }

    // MARK: Its drawing

    /// The closed island: who works at the left of the camera, and at the right what plays or, in silence, what they are at.
    fn busy_wings(&self, s: Span, window: &mut Window, cx: &mut App) -> Div {
        let tall = frame(&self.display.screen, Shape::Busy).height;
        let (marks, more) = work::marks(self.work.shown());
        let side = || div().absolute().top_0().h(px(tall)).flex().items_center();
        // One leaves as the other comes, in the same place.
        let music = feel::follow("notch-busy-music", if self.sounds() { 1.0 } else { 0.0 }, feel::smooth(0.22), window, cx).clamp(0.0, 1.0);
        let tune = self.tune.as_ref().or(self.worn.as_ref()).filter(|_| music > 0.0);
        div().absolute().inset_0().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(ink(0.96))
            .child(side().left(px(INSET)).gap(px(3.0)).children(marks.into_iter().map(|c| logo(c, LOGO, 0.96))).when(more > 0, |d| d.child(div().text_size(px(11.5)).child(format!("+{more}")))))
            .children(tune.map(|t| side().right(px(INSET)).gap(px(8.0)).opacity(ramp(music * 2.0 - 1.0)).child(thumb(t.cover.as_ref(), THUMB)).child(equalizer(self.heard, t.playing(), t.tones))))
            .when(music < 1.0, |d| d.child(side().right(px(INSET)).opacity(ramp(1.0 - music * 2.0)).child(self.doing(window, cx))))
            .opacity(wings_ink(along(frame(&self.display.screen, Shape::Gone).width, s.island.width, frame(&self.display.screen, Shape::Busy).width), s.open))
    }
    /// The matrix and its word, and once all is over how it went. A new word comes from below as the one before leaves upwards, and the
    /// matrix slides to where the new one begins.
    fn doing(&self, window: &mut Window, cx: &App) -> Div {
        const LINE: f32 = 15.0;
        let round = self.work.shown();
        let line = div().flex().items_center().gap(px(5.0)).text_size(px(WORD)).line_height(px(LINE)).font_weight(FontWeight::MEDIUM);
        if round.over > 0.0 {
            if round.failed() { return line.child(icon("triangle-alert").size(px(12.0)).text_color(red())).child(t!("Error")); }
            return line.child(canvas(|_, _, _| (), |b, _, window, _| tick(b, 1.0, green(), window)).size(px(12.0)).flex_none()).child(t!("Listo"));
        }
        let Said { now, old, since } = &self.work.said;
        let t = since.filter(|_| !cx.reduce_motion()).map_or(1.0, |s| (s.elapsed().as_secs_f32() / WORD_TURN).min(1.0));
        if t < 1.0 { window.request_animation_frame(); }
        // One is gone before the other comes: over each other neither could be read.
        let (gone, come, t) = (ramp(t * 2.0), ramp(t * 2.0 - 1.0), feel::ease_in_out(t));
        // The shine of the words of a turn, with the light of its matrix, but never as faint: here the grain is behind them.
        let light = (!cx.reduce_motion()).then(|| -0.45 + 1.9 * bruh_ui::beat::turn(1.9));
        let mut font = window.text_style().font();
        (font.family, font.weight) = (".SystemUIFont".into(), FontWeight::MEDIUM);
        let wide = |word: &'static str| {
            let run = TextRun { len: word.len(), font: font.clone(), color: white(), background_color: None, underline: None, strikethrough: None };
            f32::from(window.text_system().shape_line(word.into(), px(WORD), &[run], None).width).ceil().min(WORD_ROOM)
        };
        let word = |act: Act, alpha: f32, y: f32| div().absolute().left_0().top(px(y)).w(px(wide(act.word))).h(px(LINE)).flex().opacity(alpha).text_color(ink(0.66)).child(sweep(act.word, white(), light));
        let old = old.filter(|_| t < 1.0);
        line.child(matrix::dots("notch-busy-act", white(), now.shape))
            .child(div().relative().flex_none().w(px(lerp(old.map_or(0.0, |o| wide(o.word)), wide(now.word), t))).h(px(LINE)).child(word(*now, if old.is_some() { come } else { 1.0 }, if old.is_some() { 4.0 * (1.0 - come) } else { 0.0 })).children(old.map(|o| word(o, 1.0 - gone, -4.0 * gone))))
    }
    /// All of it. `s.open` is how far down it has come.
    pub fn working(&mut self, s: Span, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let round = self.work.shown().clone();
        self.work.heading.say(heading(&round));
        let turned = self.work.card.value().clamp(0.0, 1.0);
        let shown = player_ink(s.open);
        let width = frame(&self.display.screen, Shape::Working(0.0)).width;
        let left = px((s.island.width - width) / 2.0);
        let listed = 1.0 - ramp(turned / 0.42);
        let hero = self.work.review.clone().or_else(|| round.last().cloned()).filter(|_| turned > 0.0);
        let page = |alpha: f32| div().absolute().left(left).top(px(s.top + (1.0 - shown) * 7.0)).w(px(width)).opacity(shown * alpha);
        let mut all = div().absolute().inset_0();
        // The cover is asked for before the player is, so that it is there from its first opening.
        if let Some(image) = self.tune.as_ref().and_then(|t| t.cover.as_ref()) { all = all.child(img(ImageSource::Image(image.clone())).absolute().size(px(1.0)).opacity(0.0)); }
        if s.open < 0.34 { all = all.child(self.busy_wings(s, window, cx)); }
        let place = hero.as_ref().and_then(|h| rows(&round).iter().position(|j| j.place == h.place));
        if shown > 0.0 && listed > 0.0 { all = all.child(page(listed).child(self.list(&round, if turned > 0.0 { place } else { None }, window, cx))); }
        if shown > 0.0 && let Some(job) = hero { all = all.child(page(1.0).child(self.card(&job, place, turned, width, cx))); }
        // Half way both the wings and the list are out of focus, as if one melted into the other.
        let haze = |t: f32| 4.0 * t * (1.0 - t);
        let blur = 5.0 * haze(s.open.clamp(0.0, 1.0)).max(if shown > 0.0 { 0.7 * haze(turned) } else { 0.0 });
        if blur > 0.25 && !cx.reduce_motion() { all = all.child(div().absolute().left(px(8.0)).right(px(8.0)).top(px(if self.floating() { 8.0 } else { 0.0 })).bottom(px(8.0)).child(crate::frost::veil(blur, transparent_black(), 14.0))); }
        all
    }
    fn list(&self, round: &Round, hero: Option<usize>, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let shown: Vec<Job> = rows(round).into_iter().cloned().collect();
        let still = cx.reduce_motion();
        let head = div().w_full().h(px(WORK_HEAD)).px(px(PANEL_PAD)).flex().items_center().gap(px(10.0))
            .when(round.jobs.len() > 1, |d| d.child(ring(round)))
            .child(rolled(&self.work.heading, 18.0))
            .when(self.tune.is_some(), |d| d.child(small("notch-work-music", t!("Lo que suena"), "music", self.tune.as_ref().and_then(|t| t.cover.clone())).on_click(cx.listener(|n, _, _, cx| { cx.stop_propagation(); n.set_open(true, cx) }))))
            .child(even(div().flex_none().flex().items_center().gap(px(8.0)).text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(ink(0.96))).child(bars(self.work.lively(), self.work.colours())).child(work::clock(round.seconds(now()))));
        div().w_full().flex().flex_col().child(head).child(div().h(px(WORK_GAP)))
            .children(shown.into_iter().enumerate().map(|(i, job)| {
                let light = lerp(0.96, 0.48, ticked(&job, still));
                let share = job.share.map(|s| self.work.shares.get(&job.place).copied().unwrap_or(s));
                let (place, over, stop) = (job.place.clone(), job.place.clone(), job.place.clone());
                let live = job.stage.busy();
                let near = feel::follow(("notch-job-near", i), if live && self.work.over.as_ref() == Some(&job.place) { 1.0 } else { 0.0 }, feel::smooth(0.16), window, cx).clamp(0.0, 1.0);
                // What it is doing takes the place of whose it is, and the ring gives its own to the button that stops it.
                let told = if job.doing.is_empty() { 0.0 } else { near };
                let halt = if job.stops { near } else { 0.0 };
                div().id(("notch-job", i)).aria_label(job.title.clone()).h(px(WORK_ROW)).mx(px(PANEL_PAD - 7.0)).px(px(7.0)).rounded(crate::look::corner::ROW).flex().items_center().gap(px(10.0)).cursor_pointer().hover(|s| s.bg(ink(0.1))).active(|s| s.bg(ink(0.16)))
                    .child(logo(job.client, LOGO, if hero == Some(i) { 0.0 } else { light }))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).text_color(ink(light)).child(job.title.clone()))
                    .child(div().relative().flex_none().min_w(px(DOING * told)).max_w(px(lerp(136.0, DOING, told))).h(px(16.0)).text_size(px(12.0)).line_height(px(16.0))
                        .child(div().truncate().text_right().text_color(ink(0.58)).opacity(1.0 - told).child(job.who.clone()))
                        .when(told > 0.0, |d| d.child(div().absolute().right_0().top(px((1.0 - told) * 4.0)).w(px(DOING)).truncate().text_right().text_color(feel::tint(white(), hue(job.client), 0.6)).opacity(told).child(job.doing.clone()))))
                    .child(div().relative().size(px(MARK)).flex_none().child(div().absolute().inset_0().opacity(1.0 - halt).child(mark(&job, share)))
                        .when(halt > 0.0, |d| d.child(div().id(("notch-stop", i)).aria_label(tf!("Detener {}", job.title)).absolute().inset(px(-5.0)).rounded_full().opacity(halt).bg(ink(0.16)).hover(|s| s.bg(ink(0.3))).active(|s| s.bg(ink(0.42))).flex().items_center().justify_center()
                            .child(div().size(px(8.0)).rounded(px(2.0)).bg(ink(0.96)))
                            .on_click(cx.listener(move |n, _, _, cx| { cx.stop_propagation(); n.stop_job(&stop, cx) })))))
                    .on_hover(cx.listener(move |n, on: &bool, _, cx| { if *on { n.work.over = Some(over.clone()) } else if n.work.over.as_ref() == Some(&over) { n.work.over = None } else { return } cx.notify(); }))
                    .on_click(cx.listener(move |n, _, _, cx| { cx.stop_propagation(); n.visit_job(place.clone(), cx) }))
            }).collect::<Vec<_>>())
            .children(left_out(round).map(|words| div().h(px(WORK_MORE)).pl(px(PANEL_PAD + LOGO + 10.0)).flex().items_center().text_size(px(11.5)).text_color(ink(0.5)).child(words)))
    }
    /// What ended, with its mark come from its row and a button to go and see it.
    fn card(&self, job: &Job, row: Option<usize>, turned: f32, width: f32, cx: &mut Context<Self>) -> Div {
        let fly = feel::ease_in_out((turned / 0.75).min(1.0));
        let from = row.map_or(3.0, |i| WORK_HEAD + WORK_GAP + i as f32 * WORK_ROW + (WORK_ROW - LOGO) / 2.0);
        let (side, top) = (lerp(if row.is_some() { LOGO } else { BIG }, BIG, fly), lerp(from, 3.0, fly));
        let words = ramp((turned - 0.4) / 0.6);
        let state = if job.stage == Stage::Failed { t!("No pudo terminar") } else { t!("Listo") };
        let (place, lines) = (job.place.clone(), lines(&job.gist));
        let wide = (width - 2.0 * PANEL_PAD) * lerp(0.94, 1.0, words);
        div().relative().w_full().h(px(WORK_CARD + work_gist(lines)))
            .child(div().absolute().left(px(PANEL_PAD)).top(px(top)).child(logo(job.client, side, 1.0)))
            .child(div().absolute().left(px(PANEL_PAD + BIG + 11.0)).right(px(PANEL_PAD)).top_0().opacity(words).flex().flex_col().gap(px(1.0))
                .child(div().truncate().text_size(px(15.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).text_color(ink(0.97)).child(job.title.clone()))
                .child(div().truncate().text_size(px(12.5)).line_height(px(17.0)).text_color(ink(0.62)).child(format!("{state} · {}", job.who)))
                .when(lines > 0, |d| d.child(div().mt(px(2.0)).w_full().max_h(px(lines as f32 * WORK_GIST)).overflow_hidden().line_clamp(lines).text_ellipsis().text_size(px(12.5)).line_height(px(WORK_GIST)).text_color(ink(0.86)).child(job.gist.clone()))))
            .when(words > 0.0, |d| d.child(div().absolute().left(px((width - wide) / 2.0)).top(px(49.0 + work_gist(lines))).w(px(wide)).h(px(34.0)).opacity(words)
                .child(div().id("notch-review").size_full().rounded_full().bg(ink(0.96)).hover(|s| s.bg(white())).active(|s| s.bg(ink(0.8))).cursor_pointer().flex().items_center().justify_center().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(black()).child(t!("Revisar la respuesta"))
                    .on_click(cx.listener(move |n, _, _, cx| { cx.stop_propagation(); n.visit_job(place.clone(), cx) })))))
    }
}
type W = Work;
fn ramp(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// A small round button of the head: a sign, or the cover of what plays.
pub fn small(id: &'static str, label: &'static str, name: &'static str, cover: Option<Arc<Image>>) -> Stateful<Div> {
    div().id(id).aria_label(label).size(px(WORK_HEAD)).flex_none().cursor_pointer()
        .child(feel::tap(SharedString::from(format!("{id}-face")), move |p, _, _| div().size(px(WORK_HEAD * p.scale)).flex().items_center().justify_center().rounded_full().bg(ink(if p.held { 0.28 } else { lerp(0.1, 0.2, p.light) })).map(|d| match &cover {
            Some(art) => d.child(img(ImageSource::Image(art.clone())).size(px((WORK_HEAD - 4.0) * p.scale)).rounded_full().object_fit(ObjectFit::Cover)),
            None => d.child(icon(name).size(px(14.0)).text_color(ink(0.85))),
        })).size_full())
}
