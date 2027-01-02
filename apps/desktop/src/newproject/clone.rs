//! «Clonar de GitHub»: a list of the repositories of the user with a field over it. A click brings one, and the ones that are
//! already here are opened.
use super::{DETAILS, FIELD, Hub, INSET, bring, enter, place};
use crate::{life::projects, look::*, room::Room, sides::list::ago, typing::menu::{Heard, Inside, PAD, Panel, ROOMY_ROW, ROW_INSET}};
use bruh_core::create::{self, Repo};
use crate::{feel::{Moving, ease_out, glide, tap, tint}, speech::tip::Named as _};
use gpui::{prelude::*, *};
use gpui_component::input::InputState;

/// Whether it goes over SSH, as it was the last time. That is how it starts.
const WAY: &str = "cloneOverSsh";
/// Where and how, in one line.
const FOOT: f32 = 34.0;
/// Four full rows and half the next, including the padding before it.
const MOST: f32 = 4.5 * DETAILS - PAD;
/// With nothing to list there are a couple of words.
const WORDS: f32 = 48.0;

/// How one of the list is.
#[derive(Clone, Debug, PartialEq)]
enum State { New, /// It is in this folder.
    Here(String), /// On its way, by how many of a hundred.
    Going(u32), Failed(String) }
#[derive(Clone, Debug)]
struct Line { repo: Repo, state: State, top: f32, /// It is what is written and not one of the list.
    written: bool }
impl Line {
    /// The second line. One that says nothing of itself at least says what it is written in.
    fn note(&self) -> String {
        match &self.state {
            State::Going(part) => tf!("Clonando… {part} %", part = part),
            State::Failed(why) => why.clone(),
            _ if self.repo.about.is_empty() => self.repo.language.clone(),
            _ => self.repo.about.clone(),
        }
    }
    fn tall(&self) -> f32 {
        match self.state {
            State::Failed(_) => DETAILS + 14.0,
            State::Going(_) => DETAILS + 6.0,
            _ if self.repo.about.is_empty() && self.repo.language.is_empty() => ROOMY_ROW,
            _ => DETAILS,
        }
    }
    fn bottom(&self) -> f32 { self.top + self.tall() }
}
/// What is lit. By its name: the list may change under it when the new one arrives.
#[derive(Clone, Debug, PartialEq)]
enum Hot { Line(String), Again, Way }

/// The ones to show for what is written. What is on its way or could not come goes first when the list does not have it.
fn lines(hub: &Hub, typed: &str) -> Vec<Line> {
    let state = |repo: &Repo| match hub.works.iter().find(|w| w.repo.name == repo.name) {
        Some(w) => w.failed.clone().map_or(State::Going(w.shown), State::Failed),
        None => hub.here.get(&repo.name.to_lowercase()).cloned().map_or(State::New, State::Here),
    };
    // Round each position only once at paint time. Adding pixel-rounded flex heights drifts away from the light at fractional zoom.
    let mut top = PAD;
    let mut line = |repo: &Repo, written: bool| {
        let row = Line { state: state(repo), repo: repo.clone(), written, top };
        top = row.bottom();
        row
    };
    let none = vec![];
    let all = hub.list.as_ref().unwrap_or(&none);
    let mut out: Vec<Line> = hub.works.iter().filter(|w| !all.iter().any(|r| r.name == w.repo.name)).filter(|w| w.repo.name.to_lowercase().contains(&typed.to_lowercase())).map(|w| line(&w.repo, false)).collect();
    out.extend(create::matching(all, typed).into_iter().map(|i| line(&all[i], false)));
    // What is written may be one that is in no list. It is known by its short name when it is of GitHub.
    if create::source(typed, true).is_some() {
        let name = create::source(typed, false).and_then(|(url, _)| url.strip_prefix("https://github.com/").map(|r| r.trim_end_matches(".git").to_owned())).unwrap_or_else(|| typed.to_owned());
        if !out.iter().any(|l| l.repo.name.eq_ignore_ascii_case(&name)) { out.push(line(&Repo { name, ..Repo::default() }, true)); }
    }
    out
}
/// Stars as GitHub writes them.
fn stars(n: u64) -> String {
    match n {
        0..1000 => n.to_string(),
        1000..10_000 => format!("{}k", (n / 100) as f64 / 10.0),
        10_000..1_000_000 => format!("{}k", n / 1000),
        _ => format!("{}M", (n / 100_000) as f64 / 10.0),
    }
}
/// When it was last touched. After most of a year a day without its year would say another thing.
fn touched(then: f64, now: f64) -> String {
    use chrono::Datelike as _;
    if now - then < 300.0 * 86400.0 { return ago(then, now); }
    let Some(day) = chrono::DateTime::from_timestamp(then as i64, 0) else { return String::new() };
    let month = bruh_lang::month_short(day.month());
    if bruh_lang::now() == bruh_lang::Lang::Zh { format!("{}年{month}", day.year()) } else { format!("{month} {}", day.year()) }
}

/// The end of a long path, which is what tells one folder from another.
fn ending(path: &str) -> String {
    let parts: Vec<&str> = path.split(['/', '\\']).collect();
    if path.chars().count() <= 28 || parts.len() < 4 { return path.to_owned(); }
    format!("…/{}", parts[parts.len() - 2..].join("/"))
}

pub struct Cloner {
    room: WeakEntity<Room>, hub: Entity<Hub>, pub(super) field: Entity<InputState>, scroll: ScrollHandle,
    /// What was written the last time it was looked for.
    said: String,
    hot: Option<Hot>, /// The pointer lit it, and takes it away when it leaves.
    pointed: bool,
    top: Moving, high: Moving, shine: Moving, _subs: Vec<Subscription>,
}
impl Cloner {
    pub fn open(room: &WeakEntity<Room>, window: &mut Window, cx: &mut App) -> Panel {
        let hub = Hub::of(cx);
        let folders = room.update(cx, |room, cx| { projects::look(room, false, cx); room.desk.read(|s| s.prefs.projects.iter().chain(&s.prefs.spaces).cloned().collect()) }).unwrap_or_default();
        let cloner = cx.new(|cx| {
            let field = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Busca o pega una dirección")));
            let subs = vec![cx.observe(&hub, |_, _, cx| cx.notify()),
                // What empties it with a cross or with Escape does not tell of a change: it is looked at.
                cx.observe(&field, |c: &mut Cloner, _, cx| { let now = c.written(cx); if c.said != now { c.said = now; c.typed(cx); } })];
            Cloner { room: room.clone(), hub: hub.clone(), field, scroll: ScrollHandle::new(), said: String::new(), hot: None, pointed: false, top: Moving::new(0.0), high: Moving::new(0.0), shine: Moving::new(0.0), _subs: subs }
        });
        hub.update(cx, |hub, cx| {
            hub.card = Some(cloner.downgrade());
            hub.works.retain(|w| w.failed.is_none());
            hub.look(folders, cx);
            hub.ask(false, cx);
        });
        Panel::new(cloner, cx)
    }
    fn written(&self, cx: &App) -> String { self.field.read(cx).value().trim().to_owned() }
    fn lines(&self, cx: &App) -> Vec<Line> { lines(self.hub.read(cx), &self.written(cx)) }
    fn ssh(&self, cx: &App) -> bool { self.room.upgrade().is_none_or(|r| r.read(cx).body.prefs.on(WAY, true)) }
    fn way(&mut self, ssh: bool, cx: &mut Context<Self>) { let _ = self.room.update(cx, |room, _| room.body.prefs.set(WAY, ssh)); cx.notify(); }

    /// The best one is ready for Enter. With nothing written none is: Enter would bring one that nobody chose.
    fn typed(&mut self, cx: &mut Context<Self>) {
        let first = if self.written(cx).is_empty() { None } else { self.lines(cx).into_iter().next() };
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        // The results replaced the old list: don't glide back through rows that are no longer there.
        if let Some(line) = &first { self.top.jump(line.top); self.high.jump(line.tall()); }
        self.light(first.map(|line| Hot::Line(line.repo.name)), false, cx);
    }
    fn light(&mut self, hot: Option<Hot>, pointed: bool, cx: &mut Context<Self>) {
        self.pointed = pointed;
        if self.hot != hot { self.hot = hot; cx.notify(); }
    }
    /// Where the lit one is in the list, and how tall it is.
    fn spot(&self, lines: &[Line]) -> Option<(f32, f32)> {
        let Some(Hot::Line(name)) = &self.hot else { return None };
        let line = lines.iter().find(|l| l.repo.name == *name)?;
        Some((line.top, line.tall()))
    }
    fn step(&mut self, down: bool, cx: &mut Context<Self>) {
        let lines = self.lines(cx);
        let all: Vec<Hot> = lines.iter().map(|l| Hot::Line(l.repo.name.clone())).chain([Hot::Again, Hot::Way]).collect();
        let next = match self.hot.as_ref().and_then(|h| all.iter().position(|a| a == h)) {
            Some(at) => (at + if down { 1 } else { all.len() - 1 }) % all.len(),
            None => if down { 0 } else { all.len() - 1 },
        };
        self.light(Some(all[next].clone()), false, cx);
        // Into sight, with the air of the edge.
        if let Some((top, high)) = self.spot(&lines) {
            let (at, room) = (f32::from(-self.scroll.offset().y), f32::from(self.scroll.bounds().size.height));
            let to = if top - PAD < at { top - PAD } else if top + high + PAD > at + room { top + high + PAD - room } else { at };
            self.scroll.set_offset(point(px(0.0), px(-to.max(0.0))));
        }
    }
    fn take(&mut self, line: &Line, window: &mut Window, cx: &mut Context<Self>) {
        match &line.state {
            State::Going(_) => {}
            State::Here(path) => { let path = path.clone(); let _ = self.room.update(cx, |room, cx| { room.desk.keep_space(&path); enter(room, path, window, cx) }); }
            State::New | State::Failed(_) => if let Some(from) = create::source(&line.repo.name, self.ssh(cx)) { bring(&self.room, line.repo.clone(), from, window, cx) },
        }
    }
    fn press(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.hot.clone() {
            Some(Hot::Line(name)) => if let Some(line) = self.lines(cx).into_iter().find(|l| l.repo.name == name) { self.take(&line, window, cx) },
            Some(Hot::Again) => self.hub.update(cx, |hub, cx| hub.ask(true, cx)),
            Some(Hot::Way) => { let ssh = self.ssh(cx); self.way(!ssh, cx) }
            None => {}
        }
    }

    fn row(&self, line: Line, ssh: bool, l: Look, cx: &mut Context<Self>) -> AnyElement {
        let id = |what: &str| SharedString::from(format!("{what} {}", line.repo.name));
        let (owner, own) = line.repo.parts();
        // Whose it is only matters when it is not of the user, and then it says it in a lower voice.
        let before = if line.written { format!("{} ", t!("Clonar")) } else if line.repo.mine || owner.is_empty() { String::new() } else { format!("{owner}/") };
        let own = if line.written { line.repo.name.as_str() } else { own };
        let title = format!("{before}{own}");
        // A long owner gives way before the name does: it is by the name that one is found.
        let words = if line.written { div().min_w_0().truncate().child(title.clone()) } else {
            div().min_w_0().flex().when(!before.is_empty(), |d| d.child(div().max_w(px(104.0)).flex_none().truncate().text_color(l.soft).child(before))).child(div().min_w_0().truncate().child(own.to_owned()))
        };
        let (note, failed) = (line.note(), matches!(line.state, State::Failed(_)));
        let quiet = || div().flex_none().flex().items_center().gap(px(4.0)).text_size(px(11.0)).text_color(l.soft).font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])));
        let end = match &line.state {
            State::Going(_) => {
                let name = line.repo.name.clone();
                Some(tap(id("newproject-stop"), move |p, _, _| div().size_full().flex().items_center().justify_center().child(glyph("x", 13.0, tint(l.soft, l.ink, p.light)))).size(px(22.0)).mr(px(-5.0)).says(t!("Cancelar"), "").aria_label(t!("Cancelar")).on_click(cx.listener(move |c, _, _, cx| { cx.stop_propagation(); c.hub.update(cx, |hub, cx| hub.stop(&name, cx)); })).into_any_element())
            }
            State::Failed(_) => Some(quiet().child(glyph("rotate-cw", 12.0, l.soft)).child(t!("Reintentar")).into_any_element()),
            State::Here(_) => Some(quiet().child(glyph("folder", 13.0, l.soft)).child(t!("Abrir")).into_any_element()),
            State::New if line.written => Some(quiet().child(if ssh { "SSH" } else { "HTTPS" }).into_any_element()),
            State::New => Some(quiet().gap(px(8.0))
                .when(line.repo.stars > 0, |d| d.child(div().flex().items_center().gap(px(3.0)).child(glyph("star", 10.0, l.soft)).child(stars(line.repo.stars))))
                .when(line.repo.pushed > 0.0, |d| d.child(touched(line.repo.pushed, bruh_core::model::now())))
                .into_any_element()),
        };
        let part = if let State::Going(part) = line.state { Some(part as f32 / 100.0) } else { None };
        let (name, tall) = (line.repo.name.clone(), line.tall());
        div().id(id("newproject-repo")).absolute().top(px(line.top)).left_0().w_full().h(px(tall)).px(px(INSET)).flex().items_center().gap(px(10.0)).cursor_pointer().aria_label(title)
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0)).when(part.is_some(), |d| d.pb(px(6.0)))
                .child(div().flex().items_center().gap(px(5.0)).text_size(px(13.0)).line_height(px(16.0)).child(words).when(line.repo.private, |d| d.child(glyph("lock", 12.0, l.soft).flex_none())))
                .when(!note.is_empty(), |d| d.child(div().text_size(px(11.0)).line_height(px(14.0)).text_color(if failed { l.bad } else { l.soft }).map(|d| if failed { d.line_clamp(2).text_ellipsis() } else { d.truncate() }).child(note))))
            .children(end)
            .children(part.map(|part| div().absolute().left(px(INSET)).right(px(INSET)).bottom(px(7.0)).child(Progress::new(part).h(px(2.0)).glides(id("newproject-part")))))
            .on_mouse_move(cx.listener(move |c, _, _, cx| c.light(Some(Hot::Line(name.clone())), true, cx)))
            .on_click(cx.listener(move |c, _, window, cx| c.take(&line, window, cx)))
            .into_any_element()
    }
    /// What is said when there is nothing to list: what happens, and what can be done.
    fn words(&self, words: String, more: &'static str, l: Look) -> AnyElement {
        div().size_full().px(px(INSET)).flex().flex_col().items_center().justify_center().gap(px(3.0)).text_center()
            .child(div().text_size(px(12.0)).line_height(px(16.0)).line_clamp(3).child(words))
            .child(div().text_size(px(11.0)).line_height(px(14.0)).text_color(l.soft).child(more)).into_any_element()
    }
}
impl Focusable for Cloner { fn focus_handle(&self, cx: &App) -> FocusHandle { self.field.focus_handle(cx) } }
impl Inside for Cloner {
    const WIDE: f32 = 320.0;
    /// Of what there is and no more. Its top stays where it is while one writes: it is its foot that comes and goes.
    fn tall(&self, cx: &App) -> f32 {
        let hub = self.hub.read(cx);
        let typed = self.written(cx);
        let list = match lines(hub, &typed).last() {
            Some(last) => (last.bottom() - PAD).min(MOST),
            None if hub.list.is_none() && hub.trouble.is_none() => MOST,
            None => WORDS,
        };
        FIELD + 1.0 + list + 2.0 * PAD + 1.0 + FOOT
    }
    fn held(&self, cx: &App) -> bool { !self.written(cx).is_empty() || !self.hub.read(cx).works.is_empty() }
    fn key(&mut self, stroke: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> Heard {
        let m = &stroke.modifiers;
        if m.platform || m.control || m.alt { return Heard::Pass; }
        let empty = self.field.read(cx).value().is_empty();
        match stroke.key.as_str() {
            "down" => self.step(true, cx),
            "up" => self.step(false, cx),
            "enter" => self.press(window, cx),
            "tab" => self.step(!m.shift, cx),
            "left" | "right" if self.hot == Some(Hot::Way) => { let ssh = self.ssh(cx); self.way(!ssh, cx) }
            "left" if empty => return Heard::Back,
            "escape" if empty => return Heard::Back,
            // First it takes away what was written, as any other field of search.
            "escape" => self.field.update(cx, |f, cx| f.set_value("", window, cx)),
            _ => return Heard::Pass,
        }
        Heard::Kept
    }
}
impl Render for Cloner {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (l, still, lines, ssh) = (Look::of(cx), cx.reduce_motion(), self.lines(cx), self.ssh(cx));
        let typed = self.written(cx);
        // The same light as in the menus: it goes from row to row, and comes on where it is asked for.
        if let Some((top, high)) = self.spot(&lines) {
            if still || self.shine.goal() == 0.0 { self.top.jump(top); self.high.jump(high); } else { self.top.to(top, glide()); self.high.to(high, glide()); }
            if still { self.shine.jump(1.0) } else { self.shine.ease(1.0, 0.13, ease_out) }
        } else if still { self.shine.jump(0.0) } else { self.shine.ease(0.0, 0.13, ease_out) }
        if self.top.moving() || self.high.moving() || self.shine.moving() { window.request_animation_frame(); }
        let light = div().absolute().left(px(PAD)).right(px(PAD)).top(px(self.top.value() + ROW_INSET)).h(px((self.high.value() - 2.0 * ROW_INSET).max(0.0))).rounded(corner::ROW).bg(l.ink.opacity(0.10 * self.shine.value()));

        let (asking, known, trouble) = { let hub = self.hub.read(cx); (hub.asking, hub.list.is_some(), hub.trouble.clone()) };
        let body = if let Some(last) = lines.last() {
            let height = last.bottom() + PAD;
            let rows: Vec<AnyElement> = lines.into_iter().map(|line| self.row(line, ssh, l, cx)).collect();
            let list = div().id("newproject-repos").size_full().overflow_y_scroll().track_scroll(&self.scroll).child(div().relative().h(px(height)).child(light).children(rows));
            let scroll = self.scroll.clone();
            // The row that does not fit whole fades, instead of being cut.
            crate::frost::fade_edges(list, move |_| {
                let at = f32::from(-scroll.offset().y);
                (px(if at > 2.0 { 24.0 } else { 0.0 }), px(if f32::from(scroll.max_offset().y) - at > 2.0 { 24.0 } else { 0.0 }))
            }).size_full().into_any_element()
        } else if let (false, Some(why)) = (known, trouble.clone()) { self.words(why, t!("También puedes pegar una dirección."), l) }
        else if !known {
            // The place of the first ones, still: it is for a moment.
            div().size_full().pt(px(PAD)).overflow_hidden().children([(0.42, 0.78), (0.30, 0.62), (0.50, 0.70), (0.36, 0.84), (0.46, 0.55), (0.28, 0.66)].map(|(a, b)| Skeleton::new([a, b]).tall(7.0).h(px(DETAILS)).px(px(INSET)).gap(px(6.0)).justify_center())).into_any_element()
        }
        else if typed.is_empty() { self.words(t!("Aún no tienes repositorios").into(), t!("También puedes pegar una dirección."), l) }
        else { self.words(t!("Sin coincidencias").into(), t!("Escribe dueño/repositorio para traer otro."), l) };

        let ask = cx.listener(|c, _, _, cx| c.hub.update(cx, |hub, cx| hub.ask(true, cx)));
        let again = div().size(px(24.0)).flex_none().flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).when(self.hot == Some(Hot::Again), |d| d.bg(l.ink.opacity(0.10)))
            .child(if asking { Spinner::new(l.soft).sized(12.0, 1.6).into_any_element() } else { round("newproject-again", "rotate-cw", t!("Actualizar lista"), cx).size(px(24.0)).on_click(ask).into_any_element() });
        let me = cx.entity().downgrade();
        let way = Choices::new(vec![("newproject-ssh".into(), "SSH".into(), ssh), ("newproject-https".into(), "HTTPS".into(), !ssh)]).small().air(7.0).gap(px(4.0)).on_change(move |&i, _, cx| { let _ = me.update(cx, |c, cx| c.way(i == 0, cx)); });
        // The list in sight is the one of before, and it is said where one looks for how it went.
        let stale = known && trouble.is_some() && !asking;
        let foot = if stale { t!("No se pudo actualizar la lista").to_owned() } else { place(&self.room, "", cx).map(|path| ending(&path)).unwrap_or_default() };
        let last = div().id("newproject-way").h(px(FOOT)).flex_none().pl(px(INSET)).pr(px(7.0)).flex().items_center().gap(px(8.0))
            .when(!stale, |d| d.child(glyph("folder", 12.0, l.soft).flex_none()))
            .child(div().flex_1().min_w_0().truncate().text_size(px(11.0)).text_color(l.soft).child(foot))
            .child(div().rounded(corner::SMALL).when(self.hot == Some(Hot::Way), |d| d.bg(l.ink.opacity(0.08))).child(way))
            .on_mouse_move(cx.listener(|c, _, _, cx| if c.pointed { c.light(None, false, cx) }));
        div().id("newproject-clone").size_full().flex().flex_col()
            .on_hover(cx.listener(|c, over: &bool, _, cx| if !*over && c.pointed { c.light(None, false, cx) }))
            .child(div().h(px(FIELD)).flex_none().pl(px(INSET)).pr(px(8.0)).flex().items_center().gap(px(6.0)).on_mouse_move(cx.listener(|c, _, _, cx| if c.pointed { c.light(None, false, cx) }))
                .child(SearchField::new(&self.field, cx).flex_1().min_w_0().h_full().px_0().gap(px(8.0)).rounded_none().bg(transparent_black()).clearable("newproject-clear"))
                .child(again))
            .child(div().h(px(1.0)).mx(px(INSET)).flex_none().bg(l.ink.opacity(0.09)))
            .child(div().flex_1().min_h_0().child(body))
            .child(div().h(px(1.0)).mx(px(INSET)).flex_none().bg(l.ink.opacity(0.09)))
            .child(last)
    }
}

#[cfg(test)]
mod tests {
    use super::{Hub, Line, State, ending, lines, stars, touched};
    use crate::newproject::Work;
    use bruh_core::create::{Going, Repo};
    fn repo(name: &str) -> Repo { Repo { name: name.into(), ..Repo::default() } }
    fn hub() -> Hub {
        Hub { list: Some(vec![repo("ana/cometa"), repo("estudio/atlas")]), here: [("estudio/atlas".to_owned(), "/p/atlas".to_owned())].into(), works: vec![Work { repo: repo("luis/notas"), going: Going::default(), shown: 40, failed: None }], ..Hub::default() }
    }
    fn names(all: &[Line]) -> Vec<&str> { all.iter().map(|l| l.repo.name.as_str()).collect() }
    #[test]
    fn what_is_on_its_way_goes_first_and_what_is_here_can_be_opened() {
        let all = lines(&hub(), "");
        assert_eq!(names(&all), ["luis/notas", "ana/cometa", "estudio/atlas"]);
        assert_eq!((&all[0].state, &all[1].state, &all[2].state), (&State::Going(40), &State::New, &State::Here("/p/atlas".into())));
    }
    #[test]
    fn mixed_rows_and_filtered_results_share_one_set_of_positions() {
        let mut hub = hub();
        hub.list.as_mut().unwrap()[1].language = "Rust".into();
        let all = lines(&hub, "");
        assert_eq!(all.iter().map(|l| (l.top, l.tall())).collect::<Vec<_>>(), [(5.0, 52.0), (57.0, 32.0), (89.0, 46.0)]);
        hub.works[0].failed = Some("Sin conexión".into());
        let failed = lines(&hub, "");
        assert_eq!(failed[0].tall(), 60.0);
        assert_eq!(failed[2].top, all[2].top + 8.0);
        assert_eq!(lines(&hub, "atlas")[0].top, super::PAD);
    }
    #[test]
    fn an_address_is_offered_only_when_the_list_does_not_have_it() {
        let hub = hub();
        assert_eq!(names(&lines(&hub, "https://github.com/ana/cometa.git")), ["ana/cometa"]);
        let other = lines(&hub, "git@github.com:Ana/Otro.git");
        assert!(names(&other) == ["Ana/Otro"] && other[0].written);
        let far = lines(&hub, "https://gitlab.com/a/web");
        assert!(names(&far) == ["https://gitlab.com/a/web"] && far[0].written);
        assert!(lines(&hub, "nada").is_empty() && lines(&hub, "ext::sh -c x").is_empty());
        // Before there is a list it can be cloned all the same.
        assert_eq!(names(&lines(&Hub::default(), "ana/cometa")), ["ana/cometa"]);
    }
    #[test]
    fn a_long_path_keeps_its_end() {
        assert_eq!((ending("~/Developer"), ending("~/Documentos/trabajo/clientes/2026/proyectos")), ("~/Developer".into(), "…/2026/proyectos".into()));
    }
    #[test]
    fn numbers_take_little_room() {
        assert_eq!([7, 999, 1280, 9999, 48_200, 1_250_000].map(stars), ["7", "999", "1.2k", "9.9k", "48k", "1.2M"]);
        let now = 1_798_675_200.0;
        assert_eq!((touched(now - 3.0 * 86400.0, now), touched(now - 900.0 * 86400.0, now)), ("3 d".into(), "jul 2024".into()));
    }
}
