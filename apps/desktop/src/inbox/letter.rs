//! A mail as it was sent: its page, its pictures and what is attached, over the room of the messages. The page is a view of the
//! system that runs nothing; it is in sight only while nothing of the window goes over it, since it covers whatever is drawn.
use super::*;
use crate::{cards, speech::tip::tip};
use bruh_core::inbox::letter::{self as mail, Letter};
use std::path::Path;
use wry::{PageLoadEvent, Rect, WebView, WebViewBuilder, dpi::{LogicalPosition, LogicalSize}};

const SCHEME: &str = if cfg!(windows) { "http://carta.localhost/" } else { "carta://localhost/" };
/// Fits a page made for a wider place, as mail apps do, and never so much that it cannot be read.
const FIT: &str = "(()=>{const c=document.getElementById('carta'),p=c&&c.firstElementChild;if(!p)return;p.style.zoom=1;const k=p.clientWidth/p.scrollWidth;if(k<.995)p.style.zoom=Math.max(.5,k)})()";
const ESCAPE: &str = "addEventListener('keydown',e=>{if(e.key==='Escape')window.ipc.postMessage('esc')},true)";

/// How a mail is.
pub enum Whole { Coming(Arc<Hand>), Here(Arc<Letter>), Failed(String) }
#[derive(Default)]
pub struct Mails {
    all: HashMap<String, Whole>,
    /// What of each is being brought, and what went wrong with it.
    bringing: HashMap<String, (Vec<usize>, Arc<Hand>)>, lost: HashMap<String, String>,
    page: Option<Shown>,
    /// Where the view could not be made: its words are drawn by the window.
    broken: bool,
}
#[cfg(feature = "puppet")]
impl Mails { pub fn pretend(&mut self, id: &str, how: Result<(), String>) { self.all.insert(id.into(), match how { Ok(()) => Whole::Coming(Arc::new(Hand::default())), Err(why) => Whole::Failed(why) }); } }
struct Shown { of: String, key: u64, view: WebView, at: Option<(Bounds<Pixels>, f32)>, seen: bool, ready: bool, _said: Task<()> }
enum Told { Ready, Link(String), Escape }

/// The one being read alone, when it is a mail.
fn reading(room: &Room) -> Option<String> {
    let d = room.parts.inbox.detail.as_ref().filter(|d| d.kind.is_none() && d.ids.len() == 1)?;
    let id = &d.ids[0];
    room.parts.inbox.found.get(&Source::Mail)?.iter().any(|i| &i.id == id).then(|| id.clone())
}
fn item(room: &Room, id: &str) -> Option<Item> { room.parts.inbox.found.get(&Source::Mail)?.iter().find(|i| i.id == id).cloned() }
pub fn of(room: &Room, id: &str) -> Option<Arc<Letter>> { match room.parts.inbox.mails.all.get(id)? { Whole::Here(letter) => Some(letter.clone()), _ => None } }

/// What was read before is here at once. The rest is brought only for the ones the user opens, since each costs of their plan; and
/// going through several with the keys, only the one where they stop.
pub fn want(room: &mut Room, asked: bool, cx: &mut Context<Room>) {
    let id = reading(room);
    // The one left half way is let go.
    room.parts.inbox.mails.all.retain(|k, w| match w { Whole::Coming(hand) if Some(k) != id.as_ref() => { hand.stop(); false } _ => true });
    let Some(id) = id else { return };
    if matches!(room.parts.inbox.mails.all.get(&id), Some(Whole::Here(_) | Whole::Coming(_))) { return; }
    let Some(item) = item(room, &id) else { return };
    if let Some(letter) = mail::kept(&room.desk.home, &item) { return here(room, &item, letter, asked, cx); }
    if !asked || room.parts.inbox.fake { return; }
    let hand = Arc::new(Hand::default());
    room.parts.inbox.mails.all.insert(id.clone(), Whole::Coming(hand.clone()));
    let desk = room.desk.clone();
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(Duration::from_millis(450)).await;
        if hand.stopped() { return; }
        let (by, of) = (hand.clone(), item.clone());
        let read = cx.background_executor().spawn(async move { desk.inbox_letter(&of, &by) }).await;
        let _ = this.update(cx, |room, cx| {
            // Another took its place meanwhile.
            if !matches!(room.parts.inbox.mails.all.get(&item.id), Some(Whole::Coming(h)) if Arc::ptr_eq(h, &hand)) { return; }
            match read {
                Ok(letter) => here(room, &item, letter, true, cx),
                Err(why) => { room.parts.inbox.mails.all.insert(item.id.clone(), Whole::Failed(why)); }
            }
            cx.notify();
        });
    }).detach();
    cx.notify();
}
pub fn here(room: &mut Room, item: &Item, letter: Letter, asked: bool, cx: &mut Context<Room>) {
    // The pictures of the page itself come by themselves: without them it is not the mail that was sent.
    let inner: Vec<usize> = letter.inner().into_iter().filter(|n| letter.files[*n].path.is_empty()).collect();
    room.parts.inbox.mails.all.insert(item.id.clone(), Whole::Here(Arc::new(letter)));
    if asked && !inner.is_empty() { bring(room, &item.id, inner, None, cx); }
    cx.notify();
}
/// Brings some of what is attached, and opens the one that was pressed.
fn bring(room: &mut Room, id: &str, which: Vec<usize>, then: Option<(usize, AnyWindowHandle)>, cx: &mut Context<Room>) {
    let Some((item, letter)) = item(room, id).zip(of(room, id)) else { return };
    let mails = &mut room.parts.inbox.mails;
    if mails.bringing.contains_key(id) { return; }
    mails.lost.remove(id);
    if room.parts.inbox.fake { return; }
    let hand = Arc::new(Hand::default());
    mails.bringing.insert(id.to_owned(), (which.clone(), hand.clone()));
    let desk = room.desk.clone();
    cx.spawn(async move |this, cx| {
        let (of, one) = (item.clone(), letter.clone());
        let brought = cx.background_executor().spawn(async move { desk.inbox_enclosed(&of, &one, &which, &hand) }).await;
        let _ = this.update(cx, |room, cx| {
            let mails = &mut room.parts.inbox.mails;
            mails.bringing.remove(&item.id);
            match brought {
                Ok(letter) => {
                    let path = then.and_then(|(n, window)| Some((letter.files.get(n)?.clone(), window))).filter(|f| !f.0.path.is_empty());
                    mails.all.insert(item.id.clone(), Whole::Here(Arc::new(letter)));
                    // Only if it is still what is being read: nothing opens by surprise.
                    if let Some((file, window)) = path && reading(room).as_deref() == Some(&item.id) { cx.defer(move |cx| { let _ = window.update(cx, |_, window, cx| look(&file.path, file.picture(), window, cx)); }); }
                }
                Err(why) => { mails.lost.insert(item.id.clone(), why); }
            }
            cx.notify();
        });
    }).detach();
    cx.notify();
}
fn look(path: &str, picture: bool, window: &mut Window, cx: &mut App) {
    if !picture || !matches!(cards::files::kind(Path::new(path)), cards::files::Media::Image) { return cards::peruse(path.into(), window, cx); }
    let ratio = image::image_dimensions(path).map_or(1.4, |(w, h)| w as f32 / h.max(1) as f32);
    cards::enlarge(cards::Slides { all: vec![cards::Slide { path: path.into(), ratio, spot: SharedString::from(format!("correo·{path}")) }], at: 0, by: Source::Mail.name().into(), follow: None }, window, cx)
}
/// Mail was turned off: nothing of it stays here.
pub fn forget(room: &mut Room, cx: &mut Context<Room>) {
    for (_, whole) in room.parts.inbox.mails.all.drain() { if let Whole::Coming(hand) = whole { hand.stop(); } }
    for (_, (_, hand)) in room.parts.inbox.mails.bringing.drain() { hand.stop(); }
    room.parts.inbox.mails.page = None;
    if room.parts.inbox.fake { return; }
    let home = room.desk.home.clone();
    cx.background_executor().spawn(async move { mail::forget(&home) }).detach();
}

/// Before anything is drawn: out of sight when what is under it is, and gone with what it showed.
pub fn sync(room: &mut Room, window: &Window, cx: &mut Context<Room>) {
    if room.parts.inbox.mails.page.is_none() { return; }
    let id = reading(room);
    let gone = room.parts.stage.page != Page::Inbox || room.parts.inbox.mails.page.as_ref().is_some_and(|p| Some(&p.of) != id.as_ref());
    if gone { room.parts.inbox.mails.page = None; return; }
    let s = &room.parts.inbox;
    let turning = s.detail.as_ref().is_some_and(|d| d.turn.moving(&s.clock));
    // It is looked at before the rest is drawn: what ends in between asks for no other frame, and the page would stay out of sight.
    if turning || s.sheet_moves() { window.request_animation_frame(); }
    let over = turning || room.parts.stage.lay.is_some() || (s.toast.is_some() && !s.view.wide()) || s.choosing.is_some() || s.sheeted() || !room.parts.sides.clear() || cards::over_page(cx) || crate::parts::covered(room, cx);
    if let Some(p) = room.parts.inbox.mails.page.as_mut() { p.show(!over && p.ready); }
}
#[cfg(feature = "puppet")]
pub fn seen(room: &Room) -> bool { room.parts.inbox.mails.page.as_ref().is_some_and(|p| p.seen) }
impl Shown {
    fn show(&mut self, yes: bool) { if self.seen != yes { let _ = self.view.set_visible(yes); self.seen = yes; } }
    fn place(&mut self, at: Bounds<Pixels>) {
        let here = Some((at, crate::zoom::now()));
        if self.at == here { return; }
        let wide = self.at.is_none_or(|(b, _)| b.size.width != at.size.width);
        crate::zoom::seat(&self.view, at);
        self.at = here;
        if wide && self.ready { let _ = self.view.evaluate_script(FIT); }
    }
}
fn hex(c: Hsla) -> String { let c = Rgba::from(c); format!("#{:02x}{:02x}{:02x}", (c.r * 255.0).round() as u8, (c.g * 255.0).round() as u8, (c.b * 255.0).round() as u8) }

/// The page made again only when what it says or its ink changes.
fn make(room: &mut Room, id: &str, letter: &Arc<Letter>, ink: Hsla, window: &mut Window, cx: &mut Context<Room>) {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    (id, Arc::as_ptr(letter) as usize, hex(ink)).hash(&mut h);
    let key = h.finish();
    let mails = &mut room.parts.inbox.mails;
    if mails.broken || mails.page.as_ref().is_some_and(|p| p.key == key) { return; }
    let (tell, mut told) = mpsc::unbounded::<Told>();
    let (ready, link, blank, escape) = (tell.clone(), tell.clone(), tell.clone(), tell);
    let files: Vec<(String, String)> = letter.files.iter().map(|f| (f.path.clone(), f.mime.clone())).collect();
    let goes = |url: &str| ["https://", "http://", "mailto:"].iter().any(|s| url.starts_with(s)) && !url.starts_with("http://wry.localhost") && !url.starts_with(SCHEME);
    let view = WebViewBuilder::new().with_html(mail::page(letter, &hex(ink), SCHEME)).with_javascript_disabled().with_initialization_script(ESCAPE)
        .with_incognito(true).with_transparent(true).with_visible(false).with_focused(false).with_accept_first_mouse(true)
        .with_bounds(Rect { position: LogicalPosition::new(-30000.0, 0.0).into(), size: LogicalSize::new(640.0, 400.0).into() })
        .with_custom_protocol("carta".into(), move |_, request| {
            let n = request.uri().path().trim_matches('/').parse::<usize>().ok();
            let bytes = n.and_then(|n| files.get(n)).and_then(|f| Some((std::fs::read(&f.0).ok()?, f.1.clone())));
            let (status, (bytes, mime)) = if let Some(b) = bytes { (200, b) } else { (404, Default::default()) };
            let mime = if mime.starts_with("image/") { mime } else { "image/png".into() };
            wry::http::Response::builder().status(status).header("Content-Type", mime).body(bytes.into()).unwrap_or_default()
        })
        // It never goes anywhere: a link that is pressed opens in the browser of the user.
        .with_navigation_handler(move |url| {
            if goes(&url) { let _ = link.unbounded_send(Told::Link(url)); return false; }
            url.starts_with("about:") || url.starts_with("data:") || url.starts_with("http://wry.localhost") || url.starts_with("wry:")
        })
        .with_new_window_req_handler(move |url, _| { if goes(&url) { let _ = blank.unbounded_send(Told::Link(url)); } wry::NewWindowResponse::Deny })
        .with_download_started_handler(|_, _| false)
        .with_on_page_load_handler(move |event, _| if matches!(event, PageLoadEvent::Finished) { let _ = ready.unbounded_send(Told::Ready); })
        .with_ipc_handler(move |m| if m.body() == "esc" { let _ = escape.unbounded_send(Told::Escape); })
        .build_as_child(window);
    let Ok(view) = view else { mails.broken = true; return };
    let said = cx.spawn_in(window, async move |this, cx| while let Some(said) = told.next().await {
        let done = this.update_in(cx, |room, window, cx| match said {
            Told::Ready => {
                if let Some(p) = room.parts.inbox.mails.page.as_mut().filter(|p| p.key == key) { p.ready = true; let _ = p.view.evaluate_script(FIT); }
                cx.notify();
            }
            Told::Link(url) => cx.open_url(&url),
            Told::Escape => {
                if let Some(p) = &room.parts.inbox.mails.page { let _ = p.view.focus_parent(); }
                if let Some(focus) = room.parts.inbox.focus.clone() { focus.focus(window, cx); }
                super::back(room, window, cx);
            }
        });
        if done.is_err() { return; }
    });
    // The one before stays where it was until this is ready, so nothing blinks: they are the same mail with its pictures.
    room.parts.inbox.mails.page = Some(Shown { of: id.to_owned(), key, view, at: None, seen: false, ready: false, _said: said });
}

/// The whole mail under its header: what it is about, to whom, what is attached and its page. `None` while it is not here.
pub fn body(room: &mut Room, item: &Item, time: f64, wide: f32, l: &Look, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let letter = of(room, &item.id)?;
    make(room, &item.id, &letter, l.ink, window, cx);
    let to = letter.to.split(',').next().unwrap_or("").trim().to_owned();
    let more = letter.to.split(',').filter(|t| !t.trim().is_empty()).count().saturating_sub(1);
    let to = if more > 0 { tf!("Para {to} y {n} más", to = to, n = more) } else { tf!("Para {to}", to = to) };
    let when = core::age(item.date, time);
    let top = div().flex_none().w_full().flex().flex_col().gap(px(2.0)).px(px(16.0)).pt(px(12.0)).pb(px(8.0))
        .when(!item.subject.is_empty(), |d| d.child(div().text_size(px(15.0)).line_height(px(20.0)).font_weight(FontWeight::SEMIBOLD).line_clamp(3).text_ellipsis().child(item.subject.clone())))
        .child(div().flex().gap(px(5.0)).text_size(px(11.5)).line_height(px(15.0)).text_color(l.faint)
            .when(!letter.to.trim().is_empty(), |d| d.child(div().min_w_0().truncate().child(to)).child("·")).child(div().flex_none().child(when)));
    let me = cx.entity().downgrade();
    let page: AnyElement = if room.parts.inbox.mails.broken {
        // Without its page, its words.
        let words = if letter.text.trim().is_empty() { item.body.clone() } else { letter.text.clone() };
        div().id("correo-texto").size_full().overflow_y_scroll().px(px(16.0)).pb(px(16.0)).text_size(px(13.5)).line_height(px(20.0)).child(words).into_any_element()
    } else {
        let ready = room.parts.inbox.mails.page.as_ref().is_some_and(|p| p.ready);
        div().relative().size_full().px(px(14.0)).pb(px(8.0))
            .when(!ready, |d| d.child(bones(l)))
            .child(crate::web::hole(move |b, cx| { let _ = me.update(cx, |room, _| if let Some(p) = room.parts.inbox.mails.page.as_mut() { p.place(b) }); })).into_any_element()
    };
    Some(div().flex_1().min_h_0().w_full().max_w(px(wide)).mx_auto().flex().flex_col()
        .child(top).children(files(room, item, &letter, l, window, cx)).child(div().flex_1().min_h(px(60.0)).w_full().child(page)).into_any_element())
}
/// Lines where the words will be.
fn bones(l: &Look) -> impl IntoElement + use<> {
    let ink = l.ink.opacity(0.055);
    div().absolute().inset_0().px(px(16.0)).pt(px(6.0)).flex().flex_col().gap(px(11.0)).overflow_hidden()
        .children([0.62, 0.94, 0.88, 0.97, 0.45].map(|w| div().flex_none().h(px(9.0)).w(relative(w)).rounded_full().bg(ink)))
}

/// What is attached, each with the sheet of its kind, in one row that slides: the room is for the mail. The pictures of the page
/// are seen in it.
fn files(room: &mut Room, item: &Item, letter: &Letter, l: &Look, _: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let inner = letter.inner();
    let all: Vec<usize> = (0..letter.files.len()).filter(|n| !inner.contains(n)).collect();
    let mails = &room.parts.inbox.mails;
    let bringing: Vec<usize> = mails.bringing.get(&item.id).map(|b| b.0.clone()).unwrap_or_default();
    let lost = mails.lost.get(&item.id).cloned();
    if all.is_empty() && lost.is_none() { return None; }
    let cells: Vec<AnyElement> = all.iter().map(|&n| {
        let file = &letter.files[n];
        let coming = bringing.contains(&n);
        let path = file.path.clone();
        let under = if coming { t!("Bajando…").to_owned() } else if file.size > 0 { cards::files::weight(file.size) } else { file.name.rsplit_once('.').map_or(String::new(), |e| e.1.to_uppercase()) };
        // A picture that is here is its own sign.
        let sign = if file.picture() && !path.is_empty() {
            let shot = pictures::shot(&path, pictures::SHOT, cx);
            div().relative().size(px(30.0)).flex_none().rounded(px(7.0)).overflow_hidden().bg(l.ink.opacity(0.08))
                .children(match shot { pictures::Shot::Ready(image, _) => Some(img(image).size_full().object_fit(ObjectFit::Cover).rounded(px(7.0))), _ => None })
                .child(cards::placed(SharedString::from(format!("correo·{path}")), 7.0)).into_any_element()
        } else { cards::files::sheet(Path::new(&file.name), 30.0, cx) };
        let (id, picture) = (item.id.clone(), file.picture());
        let chip = div().id(SharedString::from(format!("correo-adjunto-{n}"))).flex_none().max_w(px(230.0)).h(px(46.0)).pl(px(8.0)).pr(px(12.0)).flex().items_center().gap(px(9.0)).rounded(px(12.0)).cursor_pointer()
            .bg(l.ink.opacity(0.05)).hover(|d| d.bg(l.ink.opacity(0.09))).when(coming, |d| d.opacity(0.6)).aria_label(file.name.clone())
            .child(sign)
            .child(div().min_w_0().flex().flex_col()
                .child(div().truncate().text_size(px(12.5)).line_height(px(16.0)).font_weight(FontWeight::MEDIUM).child(cards::files::middle(&file.name, 26)))
                .when(!under.is_empty(), |d| d.child(div().truncate().text_size(px(10.5)).line_height(px(14.0)).text_color(l.soft).child(under))))
            .on_click(cx.listener(move |room, _, window, cx| {
                if !path.is_empty() && Path::new(&path).is_file() { let path = path.clone(); return window.defer(cx, move |window, cx| look(&path, picture, window, cx)); }
                bring(room, &id, vec![n], Some((n, window.window_handle())), cx)
            }));
        if file.path.is_empty() && !coming { tip(format!("tip correo-adjunto-{n}"), t!("Bajar y abrir")).child(chip).into_any_element() } else { chip.into_any_element() }
    }).collect();
    Some(div().flex_none().w_full().px(px(16.0)).pb(px(10.0)).flex().flex_col().gap(px(6.0))
        .when(!cells.is_empty(), |d| d.child(div().id("correo-adjuntos").w_full().overflow_x_scroll().flex().gap(px(7.0)).children(cells)))
        .children(lost.map(|why| div().text_size(px(12.0)).line_height(px(17.0)).text_color(l.bad).child(why))).into_any_element())
}

/// Under the first lines of a mail that is not whole: that it is coming, why it did not, or how to ask for it.
pub fn note(room: &Room, item: &Item, l: &Look, cx: &mut Context<Room>) -> Option<AnyElement> {
    if item.source != Source::Mail { return None; }
    let ask = |words: &str, cx: &mut Context<Room>| compose::button("correo-entero".into(), Some("mail"), words, false, false, l, cx).on_click(cx.listener(|room, _, _, cx| want(room, true, cx)));
    Some(match room.parts.inbox.mails.all.get(&item.id) {
        Some(Whole::Here(_)) => return None,
        Some(Whole::Coming(_)) => div().pl(px(6.0)).text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(crate::speech::shimmer(t!("Trayendo el correo entero…"))).into_any_element(),
        Some(Whole::Failed(why)) => div().flex().flex_col().items_start().gap(px(7.0)).child(div().text_size(px(12.0)).line_height(px(17.0)).text_color(l.bad).child(why.clone())).child(ask(t!("Reintentar"), cx)).into_any_element(),
        None => div().flex().child(ask(t!("Ver el correo entero"), cx)).into_any_element(),
    })
}

/// The page of the mail as the system draws it, for the photos of a script: the window cannot take what is over it.
#[cfg(feature = "puppet")]
pub fn photo(room: &Room, to: String) {
    let Some(p) = room.parts.inbox.mails.page.as_ref() else { return eprintln!("sin página de correo") };
    let (at, zoom) = p.at.unwrap_or_default();
    eprintln!("página {} {} {} {} · lista {} · a la vista {}", f32::from(at.origin.x), f32::from(at.origin.y), f32::from(at.size.width), f32::from(at.size.height), p.ready, p.seen);
    crate::canvas::picture(&p.view, (f32::from(at.size.width) * zoom) as f64, move |png| { if let Some(png) = png { let _ = std::fs::write(&to, png); eprintln!("foto {to}"); } });
}
