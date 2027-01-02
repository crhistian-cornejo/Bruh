//! One result with its versions: what is seen of it, what can be done with it, and the ones before, which are one click away.
//! Pictures, films and sounds have this page for themselves; a document is read in its own, with the same things at its foot.
use super::{film::Film, weigh::{self, Weigh}, *};
use crate::feel::{arrive, ease_out};
use bruh_core::versions::{Piece, Sort, Version};
use bruh_ui::components::Tone;

/// The air at the sides of the page.
pub(super) const PAD: f32 = 14.0;

pub(super) struct Open { /** The version that is looked at. */ pub key: String, pub film: Option<Entity<Film>>, pub weigh: Option<Weigh> }
/// The version a change is being asked for: its file, among the ones that wait in the field, and what is told of it.
pub(super) struct Asked { file: String, name: String, number: u32, original: PathBuf, next: PathBuf }

/// Seen on its own page. The rest are documents.
pub(super) fn here(p: &Piece) -> bool { matches!(p.sort, Sort::Video | Sort::Image | Sort::Audio) && files::kind(&p.last().file) != files::Media::Other }
impl State {
    /// The piece a version is of, and which one it is.
    pub(super) fn of(&self, key: &str) -> Option<(&Piece, usize)> { self.pieces.iter().find_map(|p| p.versions.iter().position(|v| v.key == key).map(|n| (p, n))) }
    /// The version that file is.
    pub(super) fn holding(&self, path: &Path) -> Option<&Version> {
        let all = || self.pieces.iter().flat_map(|p| p.versions.iter().rev());
        all().find(|v| !v.over && v.file == path).or_else(|| all().find(|v| v.copy.as_deref() == Some(path)))
    }
    /// The version in front, on its page or as a document.
    fn front(&self) -> Option<(&Piece, usize)> {
        match (&self.open, &self.old, &self.file) { (Some(o), ..) => self.of(&o.key), (_, Some((key, _)), _) => self.of(key), (_, _, Some(file)) => self.of(&self.holding(file)?.key), _ => None }
    }
}

// MARK: What is done with it

pub(super) fn open(room: &mut Room, key: &str, cx: &mut Context<Room>) {
    let Some((p, n)) = room.parts.outputs.of(key) else { return };
    if !here(p) { let to = p.versions[n].place().to_path_buf(); return open_at(room, to, Default::default(), cx); }
    let s = &mut room.parts.outputs;
    if s.open.as_ref().is_none_or(|o| o.key != key) { s.open = Some(Open { key: key.into(), film: None, weigh: None }); }
    (s.file, s.viewer, s.old, s.held) = (None, Viewer::Loading, None, false);
    s.token += 1;
    room.side = Some(Side::File);
    cx.notify();
}
/// Another version of the one in front.
fn turn(room: &mut Room, key: &str, cx: &mut Context<Room>) {
    let s = &mut room.parts.outputs;
    if let Some(o) = &mut s.open { if o.key != key { (o.key, o.film) = (key.into(), None); } return cx.notify(); }
    let Some(to) = s.of(key).map(|(p, n)| p.versions[n].place().to_path_buf()) else { return };
    if s.file.as_ref() == Some(&to) { return bring(room, to, Default::default(), cx); }
    s.old = Some((key.into(), to.clone()));
    read_in(room, to, Default::default(), cx);
    cx.notify();
}
/// To the message it came with.
fn go_to(room: &mut Room, item: &str, cx: &mut Context<Room>) { room.go_to_piece("", item, "", cx); }
/// That version goes with the next message, which only has to say what changes.
fn ask(room: &mut Room, key: &str, window: &mut Window, cx: &mut Context<Room>) {
    let s = &room.parts.outputs;
    let Some((p, n)) = s.of(key) else { return };
    let v = &p.versions[n];
    let asked = Asked { file: v.seen().to_string_lossy().into_owned(), name: p.name(), number: v.number, original: v.file.clone(), next: p.next() };
    // One at a time: what was going to be changed gives its place.
    if let Some(old) = room.parts.outputs.asked.take() { room.files.retain(|f| *f != old.file); }
    if !room.files.contains(&asked.file) {
        if room.files.len() + room.parts.typing.coming.len() >= 10 { room.notice = Some(t!("Puedes adjuntar hasta 10 archivos.").into()); return cx.notify(); }
        room.files.push(asked.file.clone());
        room.body.chimes.play(bruh_system::chime::Chime::Attach);
    }
    room.parts.outputs.asked = Some(asked);
    crate::typing::prompts::restore_placeholder(room, window, cx);
    room.fields.text.update(cx, |f, cx| { f.set_placeholder(t!("¿Qué cambio?"), window, cx); f.focus(window, cx) });
    cx.notify();
}
/// Once it is sent or taken out, the field asks what it always does.
pub(super) fn settle(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.outputs.asked.as_ref().is_none_or(|a| room.files.contains(&a.file)) { return; }
    room.parts.outputs.asked = None;
    if !room.parts.typing.prompts.hiding_placeholder { room.fields.text.update(cx, |f, cx| f.set_placeholder(t!("Escribe a Bruh"), window, cx)); }
}
/// The file that waits in the field for its change, which has its own place there.
pub(crate) fn asking(room: &Room) -> Option<&str> { room.parts.outputs.asked.as_ref().map(|a| a.file.as_str()).filter(|f| room.files.iter().any(|g| g == f)) }
/// The message goes: whoever answers is told which one it is about, and where the new one goes.
pub(crate) fn sent(room: &Room, chat: &str, words: &str, files: &[String]) {
    let Some(a) = room.parts.outputs.asked.as_ref().filter(|a| files.contains(&a.file)) else { return };
    room.desk.brief(chat, words, format!("El usuario pide un cambio sobre un resultado de esta conversación: «{}», versión {}. Se guardó en {} y va adjunto en {}, que es la copia de esa versión: parte de ella y no la modifiques. Guarda el resultado como {}, sin sobrescribir ninguna versión anterior, y entrégalo con show_files.", a.name, a.number, a.original.display(), a.file, a.next.display()));
}
pub(crate) fn chip(room: &Room, cx: &mut Context<Room>) -> Option<Stateful<Div>> {
    asking(room)?;
    let (l, a) = (Look::of(cx), room.parts.outputs.asked.as_ref()?);
    let path = PathBuf::from(&a.file);
    let face = match crate::cards::look(&path, cx) {
        Some((file, _)) => div().w(px(46.0)).h(px(32.0)).flex_none().rounded(px(7.0)).bg(l.ink.opacity(0.08)).child(img(crate::shown::at(file, 46.0, 32.0)).size_full().object_fit(ObjectFit::Cover).rounded(px(7.0))).into_any_element(),
        None => files::sheet(&path, 34.0, cx),
    };
    let away = round("asked-out", "x", t!("Quitar"), cx).size(px(24.0)).on_click(cx.listener(|room, _, _, cx| { if let Some(a) = &room.parts.outputs.asked { let file = a.file.clone(); room.files.retain(|f| *f != file); } cx.notify(); }));
    Some(div().id("asked").flex().pt(px(4.0)).child(div().max_w_full().h(px(42.0)).pl(px(5.0)).pr(px(6.0)).flex().items_center().gap(px(9.0)).rounded(px(12.0)).bg(l.ink.opacity(0.07))
        .child(face).child(div().min_w_0().truncate().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).child(a.name.clone())).child(pill(a.number, l)).child(away)))
}
fn bring_back(room: &mut Room, key: &str, cx: &mut Context<Room>) {
    let Some(chat) = room.chat.clone() else { return };
    let (desk, key, of) = (room.desk.clone(), key.to_owned(), chat.clone());
    // A film may take a while to copy on a disk that is not the one of the Mac.
    let done = cx.background_spawn(async move { desk.bring_back(&of, &key) });
    cx.spawn(async move |this, cx| {
        let done = done.await;
        let _ = this.update(cx, |room, cx| {
            if room.chat.as_ref() != Some(&chat) { return; }
            match done {
                Err(why) => room.notice = Some(why),
                Ok(path) => {
                    room.parts.outputs.pieces = Rc::new(room.desk.pieces(&chat));
                    let key = room.parts.outputs.holding(&path).map(|v| v.key.clone());
                    if room.parts.outputs.open.is_some() { if let Some(key) = key { turn(room, &key, cx); } }
                    else if room.side == Some(Side::File) { room.parts.outputs.viewer = Viewer::Missing; open_at(room, path, Default::default(), cx); }
                }
            }
            cx.notify();
        });
    }).detach();
}
/// All that can be done with a version, the same from the list and from its page.
pub(super) fn menu(room: &mut Room, key: &str, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Room>) {
    if let Some(all) = keeper::chosen_menu(room, key, cx) { return menu::open(all, Bounds::new(at, size(px(1.0), px(1.0))), true, window, cx); }
    let Some((p, n)) = room.parts.outputs.of(key) else { return };
    let whole = p.key().to_owned();
    let (v, many, apart, last) = (p.versions[n].clone(), p.versions.len() > 1, p.apart, n + 1 == p.versions.len());
    let place = v.place().to_path_buf();
    let (a, b, c) = (place.clone(), place.clone(), place);
    let me = cx.weak_entity();
    let on = |run: fn(&mut Room, &str, &mut Window, &mut Context<Room>), with: &str| { let (me, with) = (me.clone(), with.to_owned()); move |window: &mut Window, cx: &mut App| { let _ = me.update(cx, |room, cx| run(room, &with, window, cx)); } };
    let mut all = vec![
        Entry::row(files::folder_tip(), move |_, cx| cx.reveal_path(&a)).icon("folder-open"),
        Entry::row(t!("Abrir en su app"), move |_, cx| files::open(&b, cx)).icon("external-link"),
        Entry::row(if cfg!(target_os = "macos") { t!("Copiar") } else { t!("Copiar ruta") }, move |_, cx| view::copy_file(&c, cx)).icon("copy"),
        Entry::line(),
        Entry::row(t!("Pedir un cambio"), on(ask, key)).icon("pencil"),
    ];
    if !v.item.is_empty() { all.push(Entry::row(t!("Ir al mensaje"), on(|room, item, _, cx| go_to(room, item, cx), &v.item)).icon("message-circle")); }
    if !last { all.push(Entry::row(t!("Volver a esta versión"), on(|room, key, _, cx| bring_back(room, key, cx), key)).icon("rotate-ccw-clock")); }
    // One brought back has no message of its own, and goes with the one it came from.
    if many && !v.item.is_empty() { all.extend([Entry::line(), Entry::row(t!("Separar esta versión"), on(|room, key, _, _| set_apart(room, key, true), key)).icon("git-fork")]); }
    if apart { all.extend([Entry::line(), Entry::row(t!("Unir con sus versiones"), on(|room, key, _, _| set_apart(room, key, false), key)).icon("git-merge")]); }
    // From one of the versions before, it would seem that only that one goes.
    if last { all.push(Entry::line()); all.extend(keeper::entries(room, vec![whole], cx)); }
    menu::open(all, Bounds::new(at, size(px(1.0), px(1.0))), true, window, cx);
}
fn set_apart(room: &mut Room, key: &str, on: bool) { if let Some(chat) = room.chat.clone() { room.desk.set_apart(&chat, key, on); } }
/// Seen large, with the other versions beside it. The page turns with it.
fn enlarge(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some(o) = &room.parts.outputs.open else { return };
    if let Some(film) = o.film.clone() { film.update(cx, |f, cx| f.pause(cx)); }
    let Some((p, at)) = room.parts.outputs.of(&o.key) else { return };
    let (p, keys, by) = (p.clone(), p.versions.iter().map(|v| v.key.clone()).collect::<Vec<_>>(), p.name());
    let all = p.versions.iter().map(|v| crate::cards::Slide { path: v.seen().to_path_buf(), ratio: crate::cards::look(v.seen(), cx).map_or(1.6, |s| s.1), spot: spot(&v.key) }).collect();
    let me = cx.weak_entity();
    let follow: Rc<dyn Fn(usize, &mut App)> = Rc::new(move |n, cx| if let Some(key) = keys.get(n) { let _ = me.update(cx, |room, cx| turn(room, key, cx)); });
    crate::cards::enlarge(crate::cards::Slides { all, at, by, follow: Some(follow) }, window, cx);
}
fn spot(key: &str) -> SharedString { format!("result·{key}").into() }

// MARK: How it is seen

/// «v2», in the ink of the page.
pub(super) fn pill(number: u32, l: Look) -> Div { div().flex_none().h(px(17.0)).px(px(6.0)).flex().items_center().rounded(px(6.0)).bg(l.ink.opacity(0.08)).text_size(px(11.0)).line_height(px(14.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(format!("v{number}")) }
/// The same over a picture.
pub(crate) fn over_pill(words: impl Into<SharedString>) -> Div {
    div().px(px(7.0)).py(px(2.5)).rounded(crate::look::corner::SMALL).bg(black().opacity(0.55)).text_color(white()).text_size(px(11.0)).line_height(px(14.0)).font_weight(FontWeight::SEMIBOLD).font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))).child(words.into())
}
/// «14:10», or with its day when it is not of today.
fn when(at: f64) -> String {
    use chrono::{Datelike, Local, TimeZone};
    let Some(t) = Local.timestamp_opt(at as i64, 0).single() else { return String::new() };
    let hour = t.format("%H:%M").to_string();
    if t.date_naive() == Local::now().date_naive() { hour } else { format!("{}, {hour}", bruh_lang::day_month(t.day(), t.month())) }
}
/// What is said of a version: what was asked for it.
fn title(p: &Piece, n: usize) -> String {
    let v = &p.versions[n];
    match v.from { Some(from) => tf!("Vuelta a la v{n}", n = from), None if n == 0 => t!("Primera versión").into(), None if v.asked.is_empty() => tf!("Versión {n}", n = v.number), None => v.asked.clone() }
}
/// Over its page: the way back to the list, its name and what else can be done.
pub(super) fn line(room: &Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    let o = room.parts.outputs.open.as_ref().filter(|_| room.side == Some(Side::File))?;
    let (p, n) = room.parts.outputs.of(&o.key)?;
    let (l, key, name) = (Look::of(cx), o.key.clone(), p.name());
    let number = p.many().then(|| pill(p.versions[n].number, l));
    Some(div().h(px(32.0)).flex_none().flex().items_center().gap(px(6.0)).pl(px(8.0)).pr(px(10.0))
        .child(crate::sides::action("piece-back", "chevron-left", t!("Volver a los resultados"), false, cx).size(px(28.0)).on_click(cx.listener(|room, _, _, cx| list(room, cx))))
        .child(div().min_w_0().truncate().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(name)).children(number).child(div().flex_1())
        .child(crate::sides::action("piece-more", "ellipsis", t!("Más opciones"), false, cx).size(px(28.0)).on_click(cx.listener(move |room, e: &ClickEvent, window, cx| menu(room, &key, e.position(), window, cx)))).into_any_element())
}
pub(super) fn page(room: &mut Room, wide: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let Some((p, n)) = room.parts.outputs.open.as_ref().and_then(|o| room.parts.outputs.of(&o.key)).map(|(p, n)| (p.clone(), n)) else { return div().into_any_element() };
    let inner = wide - PAD * 2.0;
    let stage = stage(room, &p, n, inner, window, cx);
    let weighs = p.sort.seen() && p.versions.len() > 1;
    let tools = tools(room, &p, n, weighs, inner, cx);
    let rows = rows(room, &p, n, cx);
    let l = Look::of(cx);
    let versions = (p.versions.len() > 1).then(|| div().flex().flex_col().gap(px(2.0)).child(div().h(px(28.0)).flex().items_center().text_size(px(12.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(t!("Versiones"))).children(rows));
    // A picture alone still says where it comes from.
    let alone = (p.versions.len() == 1 && !p.versions[0].asked.is_empty()).then(|| div().text_size(px(12.0)).line_height(px(17.0)).text_color(l.soft).child(format!("{}, {}", p.versions[0].asked, when(p.versions[0].created))));
    let body = div().px(px(PAD)).pb(px(18.0)).flex().flex_col().gap(px(12.0)).child(stage).child(tools).children(versions).children(alone);
    let body = if cx.reduce_motion() { body.into_any_element() } else { arrive(SharedString::from(format!("piece {}", p.key())), body, 0.22, point(16.0, 0.0), ease_out).into_any_element() };
    div().id("piece").size_full().overflow_y_scroll().child(body).into_any_element()
}
fn stage(room: &mut Room, p: &Piece, n: usize, wide: f32, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let (l, v) = (Look::of(cx), &p.versions[n]);
    if p.sort == Sort::Audio { return hear(v, l, cx); }
    let still = crate::cards::look(v.seen(), cx);
    // As wide as there is, and never so tall that what is done with it goes out of sight.
    let most = (f32::from(window.viewport_size().height) * 0.52).max(160.0);
    let high = (wide / still.as_ref().map_or(1.6, |s| s.1)).min(most).round();
    let frame = || div().relative().flex_none().w(px(wide)).h(px(high)).rounded(px(14.0)).bg(l.ink.opacity(0.05));
    let last = p.versions.len() - 1;
    let (old, new) = if n == last { (last.saturating_sub(1), last) } else { (n, last) };
    if old != new && room.parts.outputs.open.as_ref().is_some_and(|o| o.weigh.is_some()) {
        let mut both = [old, new].map(|n| (crate::cards::look(p.versions[n].seen(), cx).map(|s| s.0), p.versions[n].number)).into_iter();
        let (Some(a), Some(b)) = (both.next(), both.next()) else { return div().into_any_element() };
        return frame().children(weigh::stage(room, a, b, (wide, high), window, cx)).into_any_element();
    }
    let place = spot(&v.key);
    let away = crate::cards::out(&place, cx);
    let larger = files::glass("piece-larger", "maximize-2", t!("Ver en grande"), 28.0, { let me = cx.weak_entity(); move |window, cx| { let _ = me.update(cx, |room, cx| enlarge(room, window, cx)); } });
    let larger = div().absolute().top(px(8.0)).right(px(8.0)).opacity(0.0).group_hover("piece-stage", |s| s.opacity(1.0)).child(larger);
    let face = if p.sort == Sort::Video {
        let path = v.seen().to_path_buf();
        let film = room.parts.outputs.open.as_mut().map(|o| o.film.get_or_insert_with(|| cx.new(|cx| Film::new(path, cx))).clone());
        div().size_full().rounded(px(14.0)).bg(black()).children(film).into_any_element()
    } else {
        let sheet = v.file.clone();
        div().id("piece-picture").size_full().flex().items_center().justify_center().cursor_pointer().aria_label(t!("Ver en grande"))
            .map(|d| match still { Some((file, _)) => d.child(img(crate::shown::at(file, wide, high)).size_full().object_fit(ObjectFit::Contain).rounded(px(14.0)).id("moving")), None => d.child(files::sheet(&sheet, 56.0, cx)) })
            .on_click(cx.listener(|room, _, window, cx| enlarge(room, window, cx))).into_any_element()
    };
    frame().group("piece-stage").when(!away, |d| d.child(face).child(larger)).child(crate::cards::placed_whole(place, 14.0)).into_any_element()
}
fn hear(v: &Version, l: Look, cx: &mut Context<Room>) -> AnyElement {
    let at = v.seen().to_string_lossy().into_owned();
    let (sound, now) = (crate::sound::heard(&at, cx), crate::inbox::note::heard(&at, cx));
    let (on, long) = (now.is_some_and(|n| n.1), sound.as_ref().map(|s| files::clock(s.length)).unwrap_or_default());
    let play = crate::feel::tap("piece-hear", move |p, _, _| div().size(px(40.0 * p.scale)).rounded_full().bg(l.ink.opacity(0.1 + 0.06 * p.light)).flex().items_center().justify_center().child(glyph(if on { "pause" } else { "play" }, 16.0, l.ink)))
        .size(px(40.0)).aria_label(if on { t!("Pausar") } else { t!("Escuchar") }).on_click(move |_, _, cx| crate::sound::toggle(&at, cx));
    div().w_full().flex_none().h(px(72.0)).px(px(14.0)).flex().items_center().gap(px(12.0)).rounded(px(14.0)).bg(l.ink.opacity(0.05)).child(play)
        .child(div().flex_1().min_w_0().child(crate::sound::wave(sound, Some(now.map_or(0.0, |n| n.0)), l.ink, 34.0)))
        .child(div().flex_none().text_size(px(11.5)).text_color(l.soft).font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))).child(long)).into_any_element()
}
/// The line of buttons. `side` is the one that shows or puts away something of the page.
fn tools(room: &Room, p: &Piece, n: usize, weighs: bool, wide: f32, cx: &mut Context<Room>) -> Div {
    const FRAME: Frame = Frame { tall: 30.0, corner: Some(9.0), icon: 15.0, edge: false, ..Frame::TOOL };
    let (key, place) = (p.versions[n].key.clone(), p.versions[n].clone());
    let on = room.parts.outputs.open.as_ref().is_some_and(|o| o.weigh.is_some());
    let button = |id: &'static str, words: &'static str, icon: &'static str, on: bool| Button::new(id, words).frame(FRAME).icon(icon).tone(if on { Tone::Ink } else { Tone::Grey }).rounded(px(9.0));
    let still = cx.reduce_motion();
    let folder = if wide < 350.0 { "" } else if cfg!(windows) { t!("Explorador") } else { t!("Finder") };
    let mut folder = Button::new("piece-folder", folder).frame(if folder.is_empty() { Frame { least: 30.0, pad: 0.0, ..FRAME } } else { FRAME }).icon("folder-open").tone(Tone::Grey).rounded(px(9.0));
    if wide < 350.0 { folder = folder.says(files::folder_tip(), "").aria_label(files::folder_tip()); }
    div().w_full().flex_none().flex().items_center().gap(px(6.0))
        .child(button("piece-ask", t!("Pedir un cambio"), "pencil", false).on_click(cx.listener(move |room, _, window, cx| ask(room, &key, window, cx))))
        .when(weighs, |d| d.child(button("piece-weigh", t!("Comparar"), "columns-2", on).on_click(cx.listener(move |room, _, _, cx| {
            if let Some(o) = &mut room.parts.outputs.open {
                if let Some(film) = &o.film { film.update(cx, |f, cx| f.pause(cx)); }
                o.weigh = if o.weigh.is_some() { None } else { Some(Weigh::new(still)) };
            }
            cx.notify();
        }))))
        .child(div().flex_1()).child(folder.on_click(move |_, _, cx| cx.reveal_path(place.place())))
}
/// The versions, the last one first.
fn rows(room: &Room, p: &Piece, now: usize, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let l = Look::of(cx);
    let busy = room.live();
    (0..p.versions.len()).rev().map(|n| {
        let (v, last, on) = (&p.versions[n], n + 1 == p.versions.len(), n == now);
        let group = SharedString::from(format!("version {}", v.key));
        let tall = matches!(p.sort, Sort::Pdf | Sort::Document);
        let face = (!tall).then(|| if p.sort.seen() {
            let still = crate::cards::look(v.seen(), cx);
            div().flex_none().w(px(54.0)).h(px(36.0)).rounded(px(7.0)).bg(l.ink.opacity(0.08)).children(still.map(|(file, _)| img(crate::shown::at(file, 54.0, 36.0)).size_full().object_fit(ObjectFit::Cover).rounded(px(7.0)))).into_any_element()
        } else { div().flex_none().size(px(34.0)).rounded(px(9.0)).bg(l.ink.opacity(0.07)).flex().items_center().justify_center().child(glyph("music", 15.0, l.ink)).into_any_element() });
        let said = if last { tf!("v{n}, {when}, la actual", n = v.number, when = when(v.created)) } else { format!("v{}, {}", v.number, when(v.created)) };
        let (a, b, c) = (v.key.clone(), v.key.clone(), v.key.clone());
        let words = title(p, n);
        // Over the end of the words, which have the whole line until the pointer comes.
        let back = (!last && !busy).then(|| div().absolute().right(px(8.0)).opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0)).child(Button::new(SharedString::from(format!("back {}", v.key)), t!("Volver a esta")).frame(Frame { tall: 26.0, pad: 9.0, words: 12.0, corner: Some(8.0), ..Frame::TOOL }).tone(Tone::Outline).rounded(crate::look::corner::ROW)
            .on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); bring_back(room, &b, cx) }))));
        let (turns, asks) = (cx.listener(move |room, _: &ClickEvent, _, cx| turn(room, &a, cx)), cx.listener(move |room, e: &MouseDownEvent, window, cx| menu(room, &c, e.position, window, cx)));
        let line = move |face: AnyElement| div().id(group.clone()).group(group).relative().h(px(if tall { 52.0 } else { 48.0 })).mx(px(-8.0)).px(px(8.0)).flex().items_center().gap(px(11.0)).rounded(crate::look::corner::ROW).cursor_pointer()
            .map(|d| if on { d.bg(l.ink.opacity(0.09)) } else { d.hover(move |s| s.bg(l.ink.opacity(0.045))) })
            .child(face)
            .child(div().flex_1().min_w_0().flex().flex_col().child(div().truncate().text_size(px(13.0)).line_height(px(17.0)).child(words)).child(div().truncate().text_size(px(11.5)).line_height(px(15.0)).text_color(l.soft).child(said)))
            .children(back)
            .on_click(turns).on_mouse_down(MouseButton::Right, asks);
        match face { Some(face) => line(face).into_any_element(), None => sheets::leaf(SharedString::from(format!("leaf {}", v.key)), &v.file, sheets::LEAF, line).into_any_element() }
    }).collect()
}
/// Under a document that is a result: the same things, with its versions folded so that the page keeps its room.
pub(super) fn foot(room: &Room, wide: f32, cx: &mut Context<Room>) -> Option<AnyElement> {
    let (p, n) = room.parts.outputs.front()?;
    let (l, p, open) = (Look::of(cx), p.clone(), room.parts.outputs.foot);
    let many = p.versions.len() > 1;
    let tools = tools(room, &p, n, false, wide - PAD * 2.0, cx);
    let rows = if many { rows(room, &p, n, cx) } else { vec![] };
    let number = p.versions[n].number;
    let turn = many.then(|| crate::feel::stir("foot-versions", div().id("foot-versions").h(px(28.0)).flex().items_center().gap(px(6.0)).cursor_pointer().text_size(px(12.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft)
        .child(t!("Versiones")).child(pill(number, l)).child(Chevron::new("foot-chevron", open).size(9.0).ink(l.soft))
        .on_click(cx.listener(|room, _, _, cx| { room.parts.outputs.foot = !room.parts.outputs.foot; cx.notify(); }))));
    let list = many.then(|| drawer("foot-list", open, move |_, _| div().id("foot-rows").max_h(px(200.0)).overflow_y_scroll().px(px(PAD)).pb(px(4.0)).flex().flex_col().gap(px(2.0)).children(rows).into_any_element()));
    Some(div().flex_none().w_full().pt(px(8.0)).pb(px(12.0)).border_t_1().border_color(l.ink.opacity(0.07)).flex().flex_col().gap(px(4.0))
        .children(turn.map(|t| div().px(px(PAD)).child(t))).children(list).child(div().px(px(PAD)).child(tools)).into_any_element())
}
