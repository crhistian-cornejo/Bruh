//! Pictures as an open hand of cards, sound and video (`ImageCards.swift`, `AudioCard.swift`, `VideoCard.swift`). There is no
//! player of its own that serves both systems: sound and video open with the app of the system.
use crate::speech::tip::Named as _;
use super::{Answer, Slide, Slides, placed, files::{self, Fact, Media, clock, folder_tip, glass, menu, open}};
use crate::{feel::{Moving, smooth, spring, tap}, look::*};
use gpui::{prelude::*, *};
use std::{path::{Path, PathBuf}, rc::Rc, time::Duration, sync::Arc};

const PAUSE: f32 = 2.6;

/// The cover next to the file.
pub fn neighbour(path: &Path) -> Option<PathBuf> {
    let folder = path.parent()?;
    let own = path.file_stem()?.to_string_lossy().into_owned();
    [own.as_str(), "cover", "Cover", "folder", "artwork", "portada", "Portada"].into_iter()
        .flat_map(|name| ["jpg", "png", "jpeg"].map(|end| folder.join(format!("{name}.{end}")))).find(|p| p.is_file())
}

/// `aside`: how far the triangle goes to the right to look centred.
fn play_face(side: f32, icon: f32, dark: f32, aside: f32, on: bool) -> Div {
    files::glass_face(side, dark).child(div().relative().left(px(aside)).child(glyph(if on { "pause" } else { "play" }, icon, white())))
}
/// The same song always gets the same colours.
pub fn hues(name: &str) -> (Hsla, Hsla) {
    let hue = (name.chars().fold(7u32, |a, c| a.wrapping_mul(31).wrapping_add(c as u32)) % 360) as f32 / 360.0;
    // hsv(h, 0.6, 0.95) and hsv(h + 0.14, 0.78, 0.6).
    (hsla(hue, 0.875, 0.665, 1.0), hsla((hue + 0.14) % 1.0, 0.639, 0.366, 1.0))
}

pub fn audio(n: usize, f: &Fact, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let path = f.path.clone();
    let stem = f.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let end = f.path.extension().map(|s| s.to_string_lossy().to_uppercase()).unwrap_or_default();
    let (cover, name) = (f.cover.clone(), f.name());
    let click = path.to_string_lossy().into_owned();
    let (sound, now) = (crate::sound::heard(&click, cx), crate::inbox::note::heard(&click, cx));
    let (on, length) = (now.is_some_and(|n| n.1), sound.as_ref().map_or(0.0, |s| s.length));
    let button = tap(("song", n), move |p, _, _| {
        let (a, b) = hues(&name);
        div().size(px(56.0 * p.scale * (1.0 + 0.03 * p.light))).relative().flex().items_center().justify_center().rounded(px(12.0)).overflow_hidden().shadow(vec![shadow(0.2, 4.0, 2.0)])
            .when(cover.is_none(), |d| d.bg(linear_gradient(135.0, linear_color_stop(a, 0.0), linear_color_stop(b, 1.0)))
                .child(div().absolute().right(px(-4.0)).bottom(px(-4.0)).child(glyph("music", 30.0, white().opacity(0.2)))))
            .when_some(cover.clone(), |d, c| d.child(img(crate::shown::at(c, 56.0, 56.0)).absolute().inset_0().size_full().object_fit(ObjectFit::Cover).rounded(px(12.0))))
            .child(play_face(26.0, 11.0, 0.3, 0.0, on))
    }).size(px(58.0)).says(if !cfg!(target_os = "macos") { t!("Abrir en su reproductor") } else if on { t!("Pausar") } else { t!("Escuchar") }, "").on_click(move |_, _, cx| crate::sound::toggle(&click, cx));
    let group = SharedString::from(format!("audio{n}"));
    let at = path.clone();
    let bars = crate::sound::wave(sound, Some(now.map_or(0.0, |n| n.0)), l.ink, 26.0);
    menu(div().id(("audio", n)).group(group.clone()).w_full().flex().items_center().gap(px(10.0))
        .child(button)
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0))
            .child(div().h(px(20.0)).flex().items_center().gap(px(5.0))
                .child(div().min_w_0().truncate().text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).child(stem))
                .child(div().flex_none().text_size(px(11.0)).text_color(l.soft).child(end))
                .child(div().flex_1())
                .child(div().opacity(0.0).group_hover(group, |s| s.opacity(1.0)).child(round(("song-folder", n), "folder-open", folder_tip(), cx).size(px(20.0)).on_click(move |_, _, cx| cx.reveal_path(&at)))))
            .child(div().flex().items_center().gap(px(8.0)).child(bars).when(length > 0.0, |d| d.child(div().flex_none().text_size(px(10.5)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(clock(length)))))), path).into_any_element()
}

/// The name under which a file of an answer says where its thumbnail is.
pub fn spot(answer: &str, n: usize) -> SharedString { format!("{answer}·{n}").into() }
/// Looks large at one of the pictures and videos an answer handed, among the rest of them.
fn look_at(all: &[Slide], at: usize, answer: &str, window: &mut Window, cx: &mut App) {
    let by = super::whose(answer, cx);
    super::enlarge(Slides { all: all.to_vec(), at, by, follow: None }, window, cx)
}

/// How long a video lasts, over its corner.
fn lasts(length: f64) -> Option<Div> {
    (length > 0.0).then(|| div().absolute().right_0().bottom_0().p(px(11.0)).child(div().px(px(8.0)).py(px(3.0)).rounded(crate::look::corner::SMALL).bg(black().opacity(0.5)).text_color(white()).text_size(px(11.0)).line_height(px(14.0)).font_weight(FontWeight::SEMIBOLD).font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)]))).child(clock(length))))
}
/// Which version it is, when there are several: at the other corner. It leaves its place to the buttons.
fn version(spot: &str, path: &Path, cx: &App) -> Option<Div> { let answer = spot.rsplit_once('·')?.0; crate::outputs::number(answer, path, cx).map(|n| div().absolute().left_0().bottom_0().p(px(11.0)).child(crate::outputs::over_pill(format!("v{n}")))) }
/// `all`: the pictures and videos of the answer, and which of them this is.
pub fn video(n: usize, f: &Fact, all: Rc<Vec<Slide>>, at: usize, cx: &mut Context<Answer>) -> AnyElement {
    let path = f.path.clone();
    let group = SharedString::from(format!("video{n}"));
    let (a, b) = (path.clone(), path.clone());
    let spot = all[at].spot.clone();
    // Out in the viewer its place stays empty.
    let away = super::out(&spot, cx);
    // Its first picture, in its own shape: the one the system makes, or the image left beside it.
    let still = super::thumbs::still(&path, cx);
    let ratio = still.as_ref().map_or(f.ratio, |s| s.1).clamp(0.5, 2.4);
    let cover = still.map(|s| s.0).or(f.cover.clone());
    let face = tap(("video", n), move |p, _, _| {
        div().size_full().relative().flex().items_center().justify_center().rounded(px(15.0)).overflow_hidden()
            .when(!away, |d| d.bg(black())
                .when_some(cover.clone(), |d, c| d.child(img(crate::shown::at(c, 444.0, 444.0 / ratio)).absolute().inset_0().size_full().object_fit(ObjectFit::Cover).rounded(px(15.0))))
                .child(play_face(46.0 * p.scale * (1.0 + 0.08 * p.light), 17.0, 0.2, 2.0, false)))
    }).w_full().aria_label(tf!("Vídeo: {}", f.name())).on_click(cx.listener(move |a, _, window, cx| look_at(&all, at, &a.id, window, cx)));
    let buttons = div().absolute().left_0().bottom_0().p(px(10.0)).flex().gap(px(6.0)).opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0))
        .child(glass(("video-open", n), "external-link", t!("Abrir"), 28.0, move |_, cx| open(&a, cx)))
        .child(glass(("video-folder", n), "folder-open", folder_tip(), 28.0, move |_, cx| cx.reveal_path(&b)));
    let long = lasts(f.length);
    let which = version(&spot, &path, cx).map(|d| d.group_hover(group.clone(), |s| s.opacity(0.0)));
    // As wide as there is, in the shape of the video.
    let title = f.name();
    let card = menu(div().id(("video-card", n)).says(title.clone(), "").group(group).relative().w_full().aspect_ratio(ratio).flex().rounded(px(15.0))
        .when(!away, |d| d.shadow(vec![shadow(0.2, 4.0, 2.0)])).when(away, |d| d.bg(Look::of(cx).ink.opacity(0.06)))
        .child(face).when(!away, |d| d.children(which).child(buttons).children(long)).child(placed(spot, 15.0)), path).into_any_element();
    // Held by a box of that width: the shape counts its height from the width it is given, before any limit of its own.
    div().w_full().max_w(px((330.0 * ratio).min(444.0))).child(card).into_any_element()
}

pub fn picture(n: usize, f: &Fact, all: Rc<Vec<Slide>>, at: usize, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let path = f.path.clone();
    let group = SharedString::from(format!("picture{n}"));
    let high = 230.0;
    let wide = (high * f.ratio).min(600.0);
    let ratio = f.ratio;
    let at_path = path.clone();
    let spot = all[at].spot.clone();
    let away = super::out(&spot, cx);
    let which = version(&spot, &path, cx);
    menu(div().id(("picture", n)).group(group.clone()).relative().w(px(wide)).h(px(wide / f.ratio)).max_w_full().rounded(px(15.0)).bg(l.ink.opacity(0.06)).when(!away, |d| d.shadow(vec![shadow(0.2, 4.0, 2.0)])).cursor_pointer()
        .aria_label(tf!("Imagen: {}", f.name()))
        .when(!away, |d| d.child(img(crate::shown::at(path.clone(), wide, wide / ratio)).size_full().object_fit(ObjectFit::Cover).rounded(px(15.0)).id("moving"))
            .child(div().absolute().top_0().right_0().p(px(10.0)).opacity(0.0).group_hover(group, |s| s.opacity(1.0)).child(glass(("picture-folder", n), "folder-open", folder_tip(), 28.0, move |_, cx| cx.reveal_path(&at_path)))).children(which))
        .child(placed(spot, 15.0)).on_click(cx.listener(move |a, _, window, cx| look_at(&all, at, &a.id, window, cx))), path).into_any_element()
}

/// Where each one sits: 0 in front, negative to the left and positive to the right.
pub fn place(i: usize, front: usize, count: usize) -> i32 {
    if count <= 1 { return 0; }
    let ahead = (i + count - front % count) % count;
    if ahead <= count / 2 { ahead as i32 } else { ahead as i32 - count as i32 }
}
/// The image as large as it fits, leaving room for the ones at the sides.
pub fn fit(ratio: f32, width: f32) -> (f32, f32) {
    let (w, h) = ((width - 112.0).max(80.0), 200.0);
    if w / ratio <= h { (w, w / ratio) } else { (h * ratio, h) }
}

/// Left, top, width, height and shade of each card with that one in front, and how wide they are together. The pile starts at the
/// left, where the words do, whatever the shape of the one that shows most to that side.
fn lay(ratios: &[f32], front: usize, width: f32) -> (Vec<[f32; 5]>, f32) {
    let count = ratios.len();
    let lead = fit(ratios[front], width);
    let tall = height(ratios, width);
    let mut cards: Vec<[f32; 5]> = ratios.iter().enumerate().map(|(i, &ratio)| {
        let p = place(i, front, count);
        let far = p.abs().min(2) as f32;
        let side = if p < 0 { -1.0 } else { 1.0 };
        let (bw, bh) = fit(ratio, width);
        let scale = (1.0 - far * 0.09).min((1.02 - far * 0.05) * lead.1 / bh);
        // Its outer edge always shows past the front one, whatever the shape of both.
        let x = if p == 0 { 0.0 } else { side * (16.0 * far).max(lead.0 / 2.0 + 4.0 + 13.0 * far - bw * scale / 2.0) };
        // No turning of pictures in GPUI: the fan is made with the offsets, the sizes and the shade.
        [x - bw * scale / 2.0, (tall - bh * scale) / 2.0 + far * 3.0, bw * scale, bh * scale, far * 0.14]
    }).collect();
    let seen = || (0..count).filter(|&i| shows(place(i, front, count), count));
    let left = seen().map(|i| cards[i][0]).fold(f32::MAX, f32::min);
    let right = seen().map(|i| cards[i][0] + cards[i][2]).fold(f32::MIN, f32::max);
    for card in &mut cards { card[0] -= left; }
    (cards, right - left)
}
fn height(ratios: &[f32], width: f32) -> f32 { ratios.iter().map(|&r| fit(r, width).1).fold(0.0, f32::max) + 10.0 }
fn shows(place: i32, count: usize) -> bool { place.abs() <= if count > 4 { 2 } else { 1 } }

/// The hand of pictures: which one is in front, and where each card is on its way to.
#[derive(Default)]
pub struct Stack {
    front: usize,
    turns: usize,
    hot: bool,
    held: bool,
    pull: f32,
    drag: Option<f32>,
    width: f32,
    /// Left, top, width, height and shade of each card.
    cards: Vec<[Moving; 5]>,
    /// Where the front one is, for the buttons over it, and how much they show.
    frame: [Moving; 4],
    light: Moving,
    /// The clock of its one turn around, and how long the front one has been there.
    clock: Option<Task<()>>,
    since: Option<std::time::Instant>,
}
impl Stack {
    fn show(&mut self, i: i64, count: usize) {
        if count == 0 { return; }
        self.front = i.rem_euclid(count as i64) as usize;
        (self.pull, self.since) = (0.0, None);
    }
}
pub fn arrived(a: &mut Answer) {
    a.files.stack = Stack { width: 340.0, ..Stack::default() };
}

/// It goes round once by itself and rests.
fn run(a: &mut Answer, count: usize, cx: &mut Context<Answer>) {
    let s = &mut a.files.stack;
    if cx.reduce_motion() || s.hot || s.held || s.turns >= count { s.clock = None; s.since = None; return; }
    if s.clock.is_some() { return; }
    s.since = Some(std::time::Instant::now());
    s.clock = Some(cx.spawn(async move |this, cx| {
        cx.background_executor().timer(Duration::from_secs_f32(PAUSE)).await;
        let _ = this.update(cx, |a, cx| {
            let s = &mut a.files.stack;
            s.clock = None;
            s.turns += 1;
            s.show(s.front as i64 + 1, count);
            cx.notify();
        });
    }));
}

/// `group`: the pictures and videos of the pile, in its order.
pub fn stack(a: &mut Answer, mut all: Vec<Fact>, group: Rc<Vec<Slide>>, window: &mut Window, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let count = all.len();
    // A video is seen by its first picture, in its own shape: the one the system makes, or the image left beside it.
    for f in all.iter_mut().filter(|f| f.kind == Media::Video) {
        if let Some((cover, ratio)) = super::thumbs::still(&f.path, cx) { (f.cover, f.ratio) = (Some(cover), ratio.clamp(0.5, 2.4)); }
    }
    let entity = cx.entity();
    run(a, count, cx);
    let still = cx.reduce_motion();
    let s = &mut a.files.stack;
    s.front %= count;
    // Until it is dragged, `pull` only keeps where the mouse went down.
    let (front, width, pull) = (s.front, if s.width > 0.0 { s.width } else { 340.0 }, if s.drag.is_some() { s.pull } else { 0.0 });
    let ratios: Vec<f32> = all.iter().map(|f| f.ratio).collect();
    let (goals, span) = lay(&ratios, front, width);
    let tall = height(&ratios, width);
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(place(i, front, count).abs()));
    let fresh = s.cards.len() != count;
    if fresh { s.cards = (0..count).map(|_| [Moving::new(0.0); 5]).collect(); }
    let mut moving = false;
    let mut drawn = vec![];
    for &i in &order {
        let p = place(i, front, count);
        let (bw, bh) = fit(all[i].ratio, width);
        let mut goals = goals[i];
        if p == 0 { goals[0] += pull; }
        let card = &mut s.cards[i];
        for (m, goal) in card.iter_mut().zip(goals) { if fresh || still { m.jump(goal) } else if s.drag.is_some() && p == 0 { m.jump(goal) } else { m.to(goal, spring(0.2, 0.2)) } moving |= m.moving(); }
        if !shows(p, count) { continue; }
        let [x, y, w, h, shade] = card.map(|m| m.value());
        let path = all[i].path.clone();
        let group = group.clone();
        let spot = group[i].spot.clone();
        let away = super::out(&spot, cx);
        let film = all[i].kind == Media::Video;
        drawn.push(menu(div().id(("stack", i)).absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h)).rounded(px(15.0)).bg(crate::feel::tint(l.paper, l.ink, 0.08)).when(!away, |d| d.shadow(vec![shadow(0.26, 9.0, 4.0)])).cursor_pointer().occlude()
            .aria_label(if film { tf!("Vídeo: {}", all[i].name()) } else { tf!("Imagen {} de {count}: {}", i + 1, all[i].name(), count = count) })
            .when(!away, |d| d.when(film, |d| d.bg(black()))
                .when_some(if film { all[i].cover.clone() } else { Some(path.clone()) }, |d, face| d.child(img(crate::shown::at(face, bw, bh)).size_full().object_fit(ObjectFit::Cover).rounded(px(15.0)).id("moving")))
                // Behind, they would show cut by the edge of the front one.
                .when(film && p == 0, |d| d.child(div().absolute().inset_0().flex().items_center().justify_center().child(play_face(46.0, 17.0, 0.2, 2.0, false))).children(lasts(all[i].length)))
                .child(div().absolute().inset_0().rounded(px(15.0)).bg(black().opacity(shade)).border_1().border_color(white().opacity(0.16))))
            .child(placed(spot, 15.0))
            .on_click(cx.listener(move |a, _, window, cx| {
                let s = &mut a.files.stack;
                s.held = true;
                if s.drag.is_some() { return; }
                if place(i, s.front, count) != 0 { s.show(i as i64, count); } else {
                    // While the viewer goes from one to another the pile turns with it, to have that one in front on the way back.
                    let pile = cx.entity().downgrade();
                    let follow: crate::cards::viewer::Follow = Rc::new(move |at, cx| { let _ = pile.update(cx, |a, cx| if at < count && a.files.stack.front != at { a.files.stack.show(at as i64, count); cx.notify(); }); });
                    let by = super::whose(&a.id, cx);
                    super::enlarge(Slides { all: group.to_vec(), at: i, by, follow: Some(follow) }, window, cx);
                }
                cx.notify();
            })), path));
    }
    for (m, goal) in s.frame.iter_mut().zip(goals[front]) { if fresh || still { m.jump(goal) } else { m.to(goal, spring(0.2, 0.2)) } moving |= m.moving(); }
    let lit = if s.hot { 1.0 } else { 0.0 };
    if still { s.light.jump(lit) } else { s.light.to(lit, smooth(if s.hot { 0.18 } else { 0.14 })) }
    moving |= s.light.moving();
    if moving { window.request_animation_frame(); }
    let ([left, top, wide, high], light) = (s.frame.map(|m| m.value()), s.light.value().clamp(0.0, 1.0));
    let running = s.since.is_some();
    let filled = s.since.map_or(0.0, |t| (t.elapsed().as_secs_f32() / PAUSE).min(1.0));
    if running { window.request_animation_frame(); }
    let dragged = s.drag;
    let step = move |a: &mut Answer, way: i64, cx: &mut Context<Answer>| { let s = &mut a.files.stack; s.held = true; s.show(s.front as i64 + way, count); cx.notify(); };
    let over = || div().absolute().left(px(left)).top(px(top)).w(px(wide)).opacity(light);
    let arrows = (light > 0.01).then(|| over().h(px(high)).px(px(8.0)).flex().items_center().justify_between()
        .child(glass("stack-back", "chevron-left", t!("Anterior"), 34.0, { let e = entity.clone(); move |_, cx| e.update(cx, |a, cx| step(a, -1, cx)) }))
        .child(glass("stack-on", "chevron-right", t!("Siguiente"), 34.0, { let e = entity.clone(); move |_, cx| e.update(cx, |a, cx| step(a, 1, cx)) })));
    // On a low picture they go beside the arrow, which would be under them.
    let aside = if goals[front][3] < 116.0 { 48.0 } else { 8.0 };
    let tools = (light > 0.01).then(|| { let all_paths: Vec<PathBuf> = all.iter().map(|f| f.path.clone()).collect(); let shown = all[front].path.clone();
        over().pt(px(8.0)).pr(px(aside)).flex().justify_end().gap(px(6.0))
            .child(glass("stack-open", "arrow-up-right", t!("Abrir todas"), 28.0, move |_, cx| for p in &all_paths { open(p, cx) }))
            .child(glass("stack-folder", "folder-open", folder_tip(), 28.0, move |_, cx| cx.reveal_path(&shown))) });
    let measure = { let e = entity.clone(); canvas(move |b, _, cx| { let w = f32::from(b.size.width); e.update(cx, |a, cx| if (a.files.stack.width - w).abs() > 0.5 { a.files.stack.width = w; cx.notify(); }) }, {
        // The pictures and the buttons over them each take the mouse for themselves, so the whole pile listens to where it is.
        let (e, held) = (entity.clone(), entity.clone());
        move |b: Bounds<Pixels>, _: (), window: &mut Window, _: &mut App| {
            let row = b.intersect(&window.content_mask().bounds);
            let seen = Bounds::new(b.origin, size(px(span), b.size.height)).intersect(&row);
            let over = move |on: bool, cx: &mut App| if e.read(cx).files.stack.hot != on { e.update(cx, |a, cx| { a.files.stack.hot = on; if !on { a.files.stack.drag = None; a.files.stack.pull = 0.0; } cx.notify(); }) };
            let (gone, held) = (over.clone(), held.clone());
            window.on_mouse_event(move |m: &MouseMoveEvent, phase, _, cx| if phase == DispatchPhase::Capture {
                // One being dragged may leave the pile, not its row.
                let dragged = m.pressed_button.is_some() && held.read(cx).files.stack.drag.is_some();
                over(if dragged { row } else { seen }.contains(&m.position), cx)
            });
            window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| if phase == DispatchPhase::Capture { gone(false, cx) });
        }
    }).absolute().inset_0() };
    let hand = div().id("stack").relative().w_full().h(px(tall)).child(measure).children(drawn).children(arrows).children(tools)
        .on_mouse_down(MouseButton::Left, cx.listener(|a, e: &MouseDownEvent, _, _| { if !a.files.stack.hot { return; } a.files.stack.drag = None; a.files.stack.since = None; a.files.stack.pull = f32::from(e.position.x); }))
        .on_mouse_move(cx.listener(move |a, e: &MouseMoveEvent, _, cx| {
            if e.pressed_button != Some(MouseButton::Left) { return; }
            let s = &mut a.files.stack;
            let start = s.drag.unwrap_or(s.pull);
            let far = f32::from(e.position.x) - start;
            if s.drag.is_none() && far.abs() < 6.0 { return; }
            (s.drag, s.pull, s.held) = (Some(start), far, true);
            cx.notify();
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(move |a, _, _, cx| {
            let s = &mut a.files.stack;
            if dragged.is_none() && s.drag.is_none() { s.pull = 0.0; return; }
            let far = s.pull;
            s.drag = None;
            if far.abs() > 70.0 { s.show(s.front as i64 + if far < 0.0 { 1 } else { -1 }, count) } else { s.pull = 0.0 }
            cx.notify();
        }));
    let under = div().ml(px(left)).w(px(wide)).flex().justify_center();
    let dots = if count <= 14 {
        under.gap(px(5.0)).children((0..count).map(|i| {
            let on = i == front;
            div().id(("dot", i)).w(px(if on { 24.0 } else { 6.0 })).h(px(6.0)).rounded_full().bg(l.ink.opacity(0.18)).cursor_pointer()
                .when(on, |d| d.child(div().h_full().rounded_full().bg(l.ink.opacity(0.75)).w(px(if running { 6.0 + 18.0 * filled } else { 24.0 }))))
                .on_click(cx.listener(move |a, _, _, cx| { let s = &mut a.files.stack; s.held = true; s.show(i as i64, count); cx.notify(); }))
        }))
    } else { under.text_size(px(11.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(tf!("{} de {count}", front + 1, count = count)) };
    div().w_full().flex().flex_col().gap(px(8.0)).child(hand).child(dots).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{fit, lay, place, shows};
    #[test]
    fn the_pile_starts_at_the_left_and_fits_whatever_is_in_front() {
        for ratios in [&[1.5, 1.5, 1.5][..], &[0.5, 3.0], &[0.5, 3.0, 1.0, 2.4, 0.7, 1.6]] {
            for width in [260.0, 340.0, 700.0] {
                for front in 0..ratios.len() {
                    let (cards, span) = lay(ratios, front, width);
                    let left = (0..ratios.len()).filter(|&i| shows(place(i, front, ratios.len()), ratios.len())).map(|i| cards[i][0]).fold(f32::MAX, f32::min);
                    assert!(left.abs() < 0.01 && span <= width, "{ratios:?} {front} {width}: {left} {span}");
                }
            }
        }
    }
    #[test]
    fn the_hand_opens_to_both_sides() {
        assert_eq!((0..5).map(|i| place(i, 0, 5)).collect::<Vec<_>>(), [0, 1, 2, -2, -1]);
        assert_eq!((place(0, 3, 4), place(0, 0, 1)), (1, 0));
        assert_eq!((fit(1.0, 340.0), fit(3.0, 340.0)), ((200.0, 200.0), (228.0, 76.0)));
    }
}
