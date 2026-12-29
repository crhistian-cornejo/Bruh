//! The emulator of Android beside the chat: the phones made in Android Studio, one of them on, and its screen painted here. It runs hidden, so
//! this is its only window. Every tool runs in a thread of its own.
use super::{Failure, Work};
use crate::room::Room;
use bruh_core::{android as core, simulator::{Device, State as Power, last}};
use bruh_system::android::{self as system, Hand, Kit, Live, News};
use futures::{StreamExt, channel::{mpsc, oneshot}};
use gpui::{prelude::*, *};
use std::{collections::{HashMap, HashSet}, path::PathBuf, sync::{Arc, atomic::AtomicU32}, time::{Duration, Instant}};

#[derive(Default, PartialEq, Debug)]
pub enum Phase { #[default] Asleep, Ready, /** There is no Android on this computer. */ Bare }
/// The keys that phones of Android have, by their number.
pub const HOME: u32 = 3; pub const BACK: u32 = 4; pub const LOCK: u32 = 26; pub const RECENT: u32 = 187;

#[derive(Default)]
pub struct State {
    pub phase: Phase,
    pub kit: Option<Kit>,
    pub phones: Vec<core::Phone>,
    doors: HashMap<String, core::Door>,
    pub chosen: Option<String>,
    /// The ones that Bruh turned on. They are turned off with him.
    ours: HashSet<String>,
    /// Being turned on or off, since when.
    moving: HashMap<String, (Power, Instant)>,
    /// The ones whose system has finished starting.
    awake: HashSet<String>,
    watching: bool,
    pub glass: Option<Entity<Glass>>,
    held: HashMap<String, i32>,
    pub project: Option<PathBuf>,
    followed: Option<Option<PathBuf>>,
    pub work: Option<Work>,
    /// The project opens as soon as the phone has started.
    pub waits: bool,
    pub failure: Option<Failure>,
    pid: Arc<AtomicU32>,
    job: u64,
    /// A phone is being made: how much of its system has come, and nothing until it begins to come.
    pub making: Option<Option<f32>>,
    maker: Arc<AtomicU32>,
}
impl State {
    pub fn device(&self) -> Option<&Device> { self.phones.iter().map(|p| &p.device).find(|d| Some(&d.id) == self.chosen.as_ref()) }
    pub fn on(&self) -> bool { self.device().is_some_and(|d| d.state == Power::On) }
    fn door(&self) -> Option<&core::Door> { self.doors.get(self.chosen.as_ref()?) }
    /// How to reach one that has finished starting, whether it is in sight or not.
    pub fn way(&self, id: &str) -> Option<core::Door> { self.doors.get(id).filter(|_| self.awake.contains(id)).cloned() }
    /// Open by Android Studio with a key that is only its own.
    pub fn shut(&self) -> bool { self.on() && self.door().is_some_and(|d| d.shut || d.port == 0) }
}

/// Something that waits, in a thread of its own; what it gives comes back to the window.
fn apart<T: Send + 'static>(cx: &mut Context<Room>, work: impl FnOnce() -> T + Send + 'static, then: impl FnOnce(&mut Room, T, &mut Context<Room>) + 'static) {
    let (send, hear) = oneshot::channel();
    std::thread::spawn(move || { let _ = send.send(work()); });
    cx.spawn(async move |room, cx| { if let Ok(found) = hear.await { let _ = room.update(cx, |room, cx| { then(room, found, cx); cx.notify(); }); } }).detach();
}
/// Looks for Android and its phones, and goes on looking while the panel is open: another program may turn one on.
pub fn open(room: &mut Room, cx: &mut Context<Room>) {
    let s = &mut room.parts.simulator.droid;
    s.kit = system::kit();
    if s.kit.is_none() { s.phase = Phase::Bare; return; }
    if s.watching { return; }
    s.watching = true;
    cx.spawn(async move |room, cx| loop {
        let (kit, awake) = match room.update(cx, |room, _| { let s = &room.parts.simulator.droid; (s.kit.clone(), s.awake.clone()) }) { Ok((Some(k), a)) => (k, a), _ => break };
        let look = cx.background_executor().spawn(async move {
            let (phones, doors) = (core::phones(&system::phones()), system::running());
            let awake: HashSet<String> = doors.iter().filter(|(id, door)| awake.contains(*id) || system::run(&kit, &kit.adb, &["-s", &door.serial, "shell", "getprop", "sys.boot_completed"].map(str::to_owned), None, None, None).1.trim() == "1").map(|(id, _)| id.clone()).collect();
            (phones, doors, awake)
        }).await;
        let Ok(go) = room.update(cx, |room, cx| { found(room, look.0, look.1, look.2, cx); let wanted = room.parts.simulator.wanted > 0; let s = &mut room.parts.simulator.droid; let go = wanted || room.side == Some(crate::room::Side::Simulator) || !s.moving.is_empty(); s.watching = go; go }) else { break };
        if !go { break; }
        let Ok(wait) = room.update(cx, |room, _| {
            let s = &room.parts.simulator;
            // Often while something is expected, or while the touch of the other phone has to be noticed. Else it only looks for one turned on elsewhere.
            if s.wanted > 0 || !s.droid.moving.is_empty() || s.droid.waits { 700 } else if s.resting { 5_000 } else if s.both() || s.droid.device().is_some_and(|d| d.state == Power::Starting) { 700 } else { 2_000 }
        }) else { break };
        // What is asked meanwhile does not wait for the end of a long pause.
        let mut left = wait;
        while left > 0 {
            let step = left.min(700);
            cx.background_executor().timer(Duration::from_millis(step)).await;
            left -= step;
            let Ok(hurry) = room.update(cx, |room, _| { let s = &room.parts.simulator; s.wanted > 0 || !s.droid.moving.is_empty() || s.droid.waits }) else { return };
            if hurry { break; }
        }
    }).detach();
}
fn found(room: &mut Room, mut phones: Vec<core::Phone>, doors: HashMap<String, core::Door>, awake: HashSet<String>, cx: &mut Context<Room>) {
    // The screen of the iPhone is a view of Xcode that keeps its touches: the one that has the keyboard is the one chosen.
    #[cfg(target_os = "macos")]
    if room.parts.simulator.both() && room.parts.simulator.family() != super::Family::Ios && room.parts.simulator.ios.screen.as_ref().is_some_and(|m| m.screen.focused()) { super::turn_to(room, super::Family::Ios); cx.notify(); }
    let resting = room.parts.simulator.resting;
    let s = &mut room.parts.simulator.droid;
    let mut late = None;
    s.moving.retain(|id, (to, since)| match to {
        Power::Starting => { if since.elapsed() > Duration::from_secs(180) { late = Some(id.clone()); } !awake.contains(id) && since.elapsed() <= Duration::from_secs(180) }
        _ => doors.contains_key(id) && since.elapsed() < Duration::from_secs(40),
    });
    for p in &mut phones {
        let id = &p.device.id;
        p.device.state = match s.moving.get(id) { Some((to, _)) => *to, None if awake.contains(id) => Power::On, None if doors.contains_key(id) => Power::Starting, None => Power::Off };
        if p.device.state == Power::Off { s.held.remove(id); }
    }
    let gone: Vec<String> = s.awake.iter().filter(|id| !awake.contains(*id)).cloned().collect();
    let same = s.phase == Phase::Ready && s.phones == phones && s.doors == doors;
    (s.phones, s.doors, s.awake, s.phase) = (phones, doors, awake, Phase::Ready);
    if s.device().is_none() { s.chosen = s.phones.iter().find(|p| p.device.state == Power::On).or_else(|| s.phones.iter().max_by_key(|p| p.device.system.clone())).map(|p| p.device.id.clone()); }
    if let Some(id) = late { s.failure = Some(Failure { title: tf!("No se pudo encender {name}", name = id.replace('_', " ")), lines: vec![] }); }
    for id in gone { room.parts.simulator.hands.forget(&id); }
    let s = &mut room.parts.simulator.droid;
    // The screen belongs to one phone that is on. Another one, or none, leaves it.
    // One that wakes up where it was left has its screen seconds before Android says that it is ready.
    let soon = s.device().is_some_and(|d| d.state == Power::Starting && system::phones().join(format!("{}.avd/snapshots/default_boot", d.id)).is_dir());
    let door = (s.on() || soon).then(|| s.door().cloned()).flatten().filter(|d| !d.shut && d.port > 0);
    if s.glass.as_ref().is_some_and(|g| door.as_ref() != Some(&g.read(cx).door)) { s.glass = None; }
    if let (None, Some(door), Some(kit), false) = (&s.glass, door, s.kit.clone(), resting) {
        let size = s.phones.iter().find(|p| Some(&p.device.id) == s.chosen.as_ref()).map_or((1080, 2400), |p| p.size);
        s.glass = Some(cx.new(|cx| Glass::new(kit, door, size, cx)));
    }
    if s.waits && s.on() { s.waits = false; run(room, cx); }
    if !same { cx.notify(); }
}
/// With the window out of sight the emulator stops drawing and sending pictures that nobody sees.
pub(super) fn rest(room: &mut Room, on: bool, cx: &mut Context<Room>) {
    if let Some(glass) = &room.parts.simulator.droid.glass { glass.update(cx, |g, cx| if on { g.live = None; } else { g.listen(cx); }); }
}
/// The panel was closed or changed: the screen is let go, and nothing is asked of the phone until it comes back.
pub fn over(room: &mut Room, here: bool, folder: Option<PathBuf>, cx: &mut Context<Room>) {
    let shown = here && room.parts.simulator.shows(super::Family::Droid);
    let s = &mut room.parts.simulator.droid;
    if !shown { s.glass = None; if s.phase == Phase::Ready && !s.watching { s.phase = Phase::Asleep; } }
    if !here { s.followed = None; return; }
    if s.followed.as_ref() == Some(&folder) { return; }
    s.followed = Some(folder.clone());
    s.waits = false;
    let Some(folder) = folder else { s.project = None; return };
    apart(cx, move || core::find(&folder), |room, found, _| room.parts.simulator.droid.project = found);
}
pub fn choose(room: &mut Room, id: &str) {
    let s = &mut room.parts.simulator.droid;
    if s.chosen.as_deref() == Some(id) { return; }
    (s.chosen, s.failure, s.glass) = (Some(id.into()), None, None);
    room.body.prefs.set("simulatorAndroid", id);
}
pub fn turn_on(room: &mut Room, cx: &mut Context<Room>) {
    if let Some(id) = room.parts.simulator.droid.chosen.clone() { turn_on_one(room, &id, cx); }
}
/// Makes a phone, and brings the system of Android first if it is not here. Leaves it chosen, and off.
pub fn make(room: &mut Room, cx: &mut Context<Room>) {
    let s = &mut room.parts.simulator.droid;
    let (Some(kit), None) = (s.kit.clone(), s.making) else { return };
    (s.making, s.failure) = (Some(None), None);
    let (tell, mut heard) = mpsc::unbounded();
    cx.spawn(async move |room, cx| while let Some(part) = heard.next().await {
        if room.update(cx, |room, cx| { if let Some(m) = &mut room.parts.simulator.droid.making { *m = Some(part); cx.notify(); } }).is_err() { break; }
    }).detach();
    let child = s.maker.clone();
    apart(cx, move || system::make::make(&kit, |p| { let _ = tell.unbounded_send(p); }, &child), |room, made, cx| {
        room.parts.simulator.droid.making = None;
        match made {
            Ok(id) => { choose(room, &id); open(room, cx); }
            // Stopped by the user, it has nothing to say.
            Err(why) if why.is_empty() => {}
            Err(why) => room.parts.simulator.droid.failure = Some(Failure { title: t!("No se pudo crear el teléfono").into(), lines: last(&why) }),
        }
    });
    cx.notify();
}
pub fn stop_making(room: &mut Room) { system::stop(&room.parts.simulator.droid.maker); }
/// Whether a phone can be made here, and whether its system is already here.
pub fn makes(s: &State) -> (bool, bool) { s.kit.as_ref().map_or((false, false), |k| (system::make::able(k), system::make::system(k).is_some())) }
/// The same for one that may not be the one in sight.
pub fn turn_on_one(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    let s = &mut room.parts.simulator.droid;
    let (Some(kit), Some(id)) = (s.kit.clone(), s.phones.iter().find(|p| p.device.id == id && p.device.state == Power::Off).map(|p| p.device.id.clone())) else { return };
    s.failure = None;
    s.moving.insert(id.clone(), (Power::Starting, Instant::now()));
    s.ours.insert(id.clone());
    if let Some(p) = s.phones.iter_mut().find(|p| p.device.id == id) { p.device.state = Power::Starting; }
    let named = id.clone();
    // It stays until the phone is turned off: only one that leaves at once has something to say.
    apart(cx, move || { let since = Instant::now(); let run = system::turn_on(&kit, &id).and_then(|mut c| c.wait()); (run.is_ok_and(|r| r.success()), since.elapsed()) }, move |room, (fine, took), _| {
        let s = &mut room.parts.simulator.droid;
        s.ours.remove(&named);
        if !fine { s.waits = false; }
        if s.moving.remove(&named).is_some_and(|(to, _)| to == Power::Starting) && !fine && took < Duration::from_secs(170) {
            s.failure = Some(Failure { title: tf!("No se pudo encender {name}", name = named.replace('_', " ")), lines: vec![t!("Ábrelo una vez en Android Studio para ver qué le falta.").into()] });
        }
    });
    open(room, cx);
}
pub fn turn_off(room: &mut Room, cx: &mut Context<Room>) {
    if let Some(id) = room.parts.simulator.droid.chosen.clone() { turn_off_one(room, &id, cx); }
}
pub fn turn_off_one(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    let s = &mut room.parts.simulator.droid;
    let (Some(kit), Some(door), id) = (&s.kit, s.way(id), id.to_owned()) else { return };
    system::turn_off(kit, &door.serial);
    s.moving.insert(id.clone(), (Power::Stopping, Instant::now()));
    if let Some(p) = s.phones.iter_mut().find(|p| p.device.id == id) { p.device.state = Power::Stopping; }
    if s.chosen.as_ref() == Some(&id) { s.glass = None; }
    open(room, cx);
}
/// Bruh closes: what he turned on does not stay behind, using memory.
pub fn close(room: &mut Room) {
    let s = &mut room.parts.simulator.droid;
    system::stop(&s.pid);
    system::stop(&s.maker);
    s.glass = None;
    if let Some(kit) = &s.kit { for id in s.ours.drain() { if let Some(door) = s.doors.get(&id) { system::turn_off(kit, &door.serial); } } }
}
pub fn press(room: &mut Room, code: u32, cx: &mut Context<Room>) { if let Some(g) = &room.parts.simulator.droid.glass { g.update(cx, |g, _| g.press(code)); } }
pub fn turn(room: &mut Room, step: i32, cx: &mut Context<Room>) {
    let s = &mut room.parts.simulator.droid;
    let (Some(glass), Some(id)) = (&s.glass, s.chosen.clone()) else { return };
    let next = (s.held.get(&id).copied().unwrap_or(0) + step).rem_euclid(360);
    glass.update(cx, |g, _| { g.touched = Instant::now(); if let Some(live) = &g.live { live.turn(next); } });
    s.held.insert(id, next);
}
pub fn switch_look(room: &mut Room, cx: &mut Context<Room>) { if let Some(g) = &room.parts.simulator.droid.glass { g.update(cx, |g, _| { if let Some(h) = &mut g.hand { h.switch_look(); } }); } }
/// The screen as it is now, attached to the chat.
pub fn capture(room: &mut Room, cx: &mut Context<Room>) {
    let s = &room.parts.simulator.droid;
    let (Some(kit), Some(door), true) = (s.kit.clone(), s.door().cloned(), s.on()) else { return };
    let folder = std::env::temp_dir().join(format!("bruh-{}-{}", std::process::id(), std::time::UNIX_EPOCH.elapsed().map(|d| d.as_nanos()).unwrap_or(0)));
    let file = folder.join("captura.png");
    apart(cx, { let file = file.clone(); move || std::fs::create_dir_all(file.parent().unwrap_or(&file)).map_err(|e| e.to_string()).and_then(|_| system::capture(&kit, &door.serial, &file)) }, move |room, done, cx| {
        match done { Ok(()) => { room.attach(std::slice::from_ref(&file), cx); } Err(why) => room.parts.simulator.droid.failure = Some(Failure { title: t!("No se pudo capturar la pantalla").into(), lines: last(&why) }) }
        let _ = std::fs::remove_dir_all(&folder);
    });
}

/// Runs a tool on the phone chosen; what comes from one that was stopped is not heard.
fn launch(room: &mut Room, adb: bool, words: Vec<String>, folder: Option<PathBuf>, cx: &mut Context<Room>, then: impl FnOnce(&mut Room, bool, String, &mut Context<Room>) + 'static) {
    let s = &mut room.parts.simulator.droid;
    let (Some(kit), Some(door)) = (s.kit.clone(), s.door().cloned()) else { s.work = None; return };
    let (pid, job) = (s.pid.clone(), s.job);
    apart(cx, move || {
        let gradle = folder.as_ref().map(|f| f.join(if cfg!(windows) { "gradlew.bat" } else { "gradlew" }));
        let program = if adb { kit.adb.clone() } else { gradle.unwrap_or_default() };
        system::run(&kit, &program, &words, folder.as_deref(), Some(&door.serial), Some(pid))
    }, move |room, (fine, said), cx| if room.parts.simulator.droid.job == job { then(room, fine, said, cx) });
}
fn words(all: &[&str]) -> Vec<String> { all.iter().map(|w| w.to_string()).collect() }
/// Builds the project of the chat with its own Gradle and opens it.
pub fn run(room: &mut Room, cx: &mut Context<Room>) {
    let s = &mut room.parts.simulator.droid;
    // Off, it is turned on first.
    if s.project.is_some() && s.work.is_none() && !s.on() { s.waits = true; return turn_on(room, cx); }
    let (Some(project), true, None) = (s.project.clone(), s.on(), &s.work) else { return };
    let name = core::title(&project);
    (s.failure, s.work, s.job) = (None, Some(Work::Building(name.clone())), s.job + 1);
    launch(room, false, words(&["installDebug", "--console=plain"]), Some(project.clone()), cx, move |room, done, said, cx| {
        if !done {
            let lines = core::errors(&said, &project);
            let s = &mut room.parts.simulator.droid;
            (s.work, s.failure) = (None, Some(Failure { title: tf!("«{scheme}» no compila", scheme = name), lines: if lines.is_empty() { last(&said) } else { lines } }));
            return;
        }
        start_latest(room, name, cx);
    });
}
pub fn stop(room: &mut Room) {
    let s = &mut room.parts.simulator.droid;
    system::stop(&s.pid);
    (s.job, s.work) = (s.job + 1, None);
}
/// Puts an app in the phone and opens it.
pub fn install(room: &mut Room, file: PathBuf, cx: &mut Context<Room>) {
    let s = &mut room.parts.simulator.droid;
    if !s.on() || s.work.is_some() { return; }
    let name = file.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    (s.failure, s.work, s.job) = (None, Some(Work::Installing(name.clone())), s.job + 1);
    launch(room, true, words(&["install", "-r", "-t", &file.to_string_lossy()]), None, cx, move |room, done, said, cx| {
        if done { return start_latest(room, name, cx); }
        let s = &mut room.parts.simulator.droid;
        (s.work, s.failure) = (None, Some(Failure { title: tf!("No se pudo instalar {name}", name = name), lines: last(&said) }));
    });
}
fn start_latest(room: &mut Room, name: String, cx: &mut Context<Room>) {
    launch(room, true, words(&["shell", "dumpsys", "package", "packages"]), None, cx, move |room, _, said, cx| {
        let Some(id) = core::latest(&said) else { return room.parts.simulator.droid.work = None };
        // The one that was open is the old version.
        launch(room, true, words(&["shell", &format!("am force-stop {id}; monkey -p {id} -c android.intent.category.LAUNCHER 1")]), None, cx, move |room, done, said, _| {
            let s = &mut room.parts.simulator.droid;
            s.work = None;
            if !done || said.contains("No activities found") { s.failure = Some(Failure { title: tf!("{name} no se abre", name = name), lines: last(&said) }); }
        });
    });
}

/// The screen of the phone: its last picture, and the fingers and keys that go to it.
pub struct Glass {
    door: core::Door,
    /// The pixels of the phone, upright.
    size: (u32, u32),
    /// Nothing while the window is out of sight.
    live: Option<Live>,
    /// Since when nobody has touched it.
    touched: Instant,
    hand: Option<Hand>,
    picture: Option<Arc<RenderImage>>,
    seen: (u32, u32),
    turned: u32,
    room: Bounds<Pixels>,
    asked: (u32, u32),
    /// Where a finger is, and where the wheel has taken the one it makes.
    down: bool,
    wheel: Option<(Point<f32>, u64)>,
    count: u64,
    focus: FocusHandle,
    _hear: Option<Task<()>>,
}
/// Between two pictures while nobody touches the phone: thirty a second. Each is a drawing of the whole window, and a finger gets all of them.
const CALM: Duration = Duration::from_millis(33);
const TOUCH: Duration = Duration::from_millis(1_500);
/// The edge of the body around the glass, of its short side, and what the body adds to it in all.
const RIM: f32 = 0.037;
const BODY: f32 = 0.09;
impl Glass {
    fn new(kit: Kit, door: core::Door, size: (u32, u32), cx: &mut Context<Self>) -> Glass {
        let hand = Hand::new(&kit, &door.serial).ok();
        let mut made = Glass { door, size, live: None, touched: Instant::now(), hand, picture: None, seen: size, turned: 0, room: Bounds::default(), asked: (480, 1000), down: false, wheel: None, count: 0, focus: cx.focus_handle(), _hear: None };
        made.listen(cx);
        made
    }
    /// The pictures start to come, at the size they are seen with.
    fn listen(&mut self, cx: &mut Context<Self>) {
        if self.live.is_some() { return; }
        let (tell, mut heard) = mpsc::unbounded();
        self.live = Some(Live::open(&self.door, self.asked, move |news| { let _ = tell.unbounded_send(news); }));
        self._hear = Some(cx.spawn(async move |me, cx| {
            let mut last: Option<Instant> = None;
            while let Some(mut news) = heard.next().await {
                let calm = me.read_with(cx, |me, _| !me.down && me.wheel.is_none() && me.touched.elapsed() > TOUCH).unwrap_or(false);
                if let Some(wait) = last.filter(|_| calm).and_then(|l| CALM.checked_sub(l.elapsed())) { cx.background_executor().timer(wait).await; }
                last = Some(Instant::now());
                // Several pictures may have come while the window was busy: only the last one is there.
                while let Ok(more) = heard.try_recv() { news = more; }
                let gone = matches!(news, News::Gone(_));
                if me.update(cx, |me, cx| { me.take(cx); if gone { me.picture = None; cx.notify(); } }).is_err() || gone { break; }
            }
        }));
    }
    fn take(&mut self, cx: &mut Context<Self>) {
        let Some(f) = self.live.as_ref().and_then(Live::frame) else { return };
        self.count += 1;
        (self.seen, self.turned) = ((f.width, f.height), f.turned);
        let Some(whole) = image::RgbaImage::from_raw(f.width, f.height, f.pixels) else { return };
        if let Some(old) = self.picture.replace(Arc::new(RenderImage::new(vec![image::Frame::new(whole)]))) { cx.drop_image(old, None); }
        cx.notify();
    }
    fn press(&mut self, code: u32) { self.touched = Instant::now(); if let Some(h) = &mut self.hand { h.key(code); } }
    /// Where the glass goes in the room there is, with the body of the phone around it.
    fn seat(&self) -> (Bounds<Pixels>, f32) {
        let (w, h) = (f32::from(self.room.size.width), f32::from(self.room.size.height));
        let (a, b) = (self.seen.0.max(1) as f32, self.seen.1.max(1) as f32);
        // The body is a part of the short side, and its buttons go out of it a little.
        let k = (w / (a + a.min(b) * BODY)).min(h / (b + a.min(b) * BODY)).max(0.0);
        let rim = a.min(b) * RIM * k;
        (Bounds::centered_at(self.room.center(), size(px(a * k), px(b * k))), rim)
    }
    /// The pixel of the phone, held upright, that is under a point of the window.
    fn at(&self, p: Point<Pixels>) -> Point<f32> {
        let (glass, _) = self.seat();
        let part = |v: Pixels, from: Pixels, long: Pixels| (f32::from(v - from) / f32::from(long).max(1.0)).clamp(0.0, 1.0);
        let (u, v) = (part(p.x, glass.origin.x, glass.size.width), part(p.y, glass.origin.y, glass.size.height));
        upright(self.turned, u, v, self.size)
    }
    fn finger(&mut self, p: Point<f32>, down: bool) { self.touched = Instant::now(); if let Some(live) = &self.live { live.touch(p.x as i32, p.y as i32, down); } }
    /// The wheel is a finger that drags from where the pointer is and leaves when it stops.
    fn roll(&mut self, e: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let by = e.delta.pixel_delta(px(28.0));
        let (glass, _) = self.seat();
        let k = self.seen.0 as f32 / f32::from(glass.size.width).max(1.0) * self.size.0.min(self.size.1) as f32 / self.seen.0.min(self.seen.1).max(1) as f32;
        let (dx, dy) = (f32::from(by.x) * k, f32::from(by.y) * k);
        let (dx, dy) = match self.turned { 1 => (-dy, dx), 2 => (-dx, -dy), 3 => (dy, -dx), _ => (dx, dy) };
        let from = match self.wheel { Some((p, _)) => p, None => { let p = self.at(e.position); self.finger(p, true); p } };
        let mut to = point(from.x + dx, from.y + dy);
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        // At the edge of the glass the finger is lifted and put in the middle again, as a hand does.
        if !(w * 0.04..w * 0.96).contains(&to.x) || !(h * 0.06..h * 0.94).contains(&to.y) { self.finger(from, false); to = point(w / 2.0, h / 2.0); }
        self.finger(to, true);
        let turn = self.wheel.map_or(0, |w| w.1) + 1;
        self.wheel = Some((to, turn));
        cx.spawn_in(window, async move |me, cx| {
            cx.background_executor().timer(Duration::from_millis(110)).await;
            let _ = me.update(cx, |me, _| if let Some((p, _)) = me.wheel.filter(|w| w.1 == turn) { me.finger(p, false); me.wheel = None; });
        }).detach();
    }
    fn key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        self.touched = Instant::now();
        let Some(hand) = &mut self.hand else { return };
        if k.modifiers.secondary(cx) {
            if k.key != "v" { return; }
            if let Some(words) = cx.read_from_clipboard().and_then(|c| c.text()) { hand.text(&words, self.live.as_ref()); }
            return cx.stop_propagation();
        }
        let code = match k.key.as_str() { "enter" => 66, "backspace" => 67, "delete" => 112, "tab" => 61, "escape" => BACK, "up" => 19, "down" => 20, "left" => 21, "right" => 22, "home" => 122, "end" => 123, "pageup" => 92, "pagedown" => 93, _ => 0 };
        if code > 0 { hand.key(code); } else if let Some(c) = k.key_char.as_deref().filter(|c| !c.is_empty()) { hand.text(c, self.live.as_ref()); } else { return; }
        cx.stop_propagation();
    }
    /// The pictures come at the pixels they are seen with, so none is made bigger or smaller here.
    fn measured(&mut self, b: Bounds<Pixels>, scale: f32, cx: &mut Context<Self>) {
        if self.room == b { return; }
        self.room = b;
        let part = |v: Pixels| ((f32::from(v) * scale / (1.0 + BODY) / 16.0).round() as u32 * 16).max(160);
        // The whole room: it is the phone who knows how it is held.
        let ask = (part(b.size.width).min(self.size.0.max(self.size.1)), part(b.size.height).min(self.size.0.max(self.size.1)));
        if ask != self.asked { self.asked = ask; if let Some(live) = &self.live { live.size(ask.0, ask.1); } }
        // While the window draws nobody hears a notice.
        let me = cx.entity();
        cx.defer(move |cx| me.update(cx, |_, cx| cx.notify()));
    }
}
/// From a part of what is seen to the pixel of the phone, which counts them as if it was always upright. `turned` are quarters to the left.
fn upright(turned: u32, u: f32, v: f32, (w, h): (u32, u32)) -> Point<f32> {
    let (w, h) = (w as f32 - 1.0, h as f32 - 1.0);
    match turned { 1 => point(w * (1.0 - v), h * u), 2 => point(w * (1.0 - u), h * (1.0 - v)), 3 => point(w * v, h * (1.0 - u)), _ => point(w * u, h * v) }
}
impl Focusable for Glass { fn focus_handle(&self, _: &App) -> FocusHandle { self.focus.clone() } }
impl Render for Glass {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.weak_entity();
        let (glass, rim) = self.seat();
        let origin = self.room.origin;
        let short = f32::from(glass.size.width.min(glass.size.height));
        let round = short * 0.115;
        let l = crate::look::Look::of(cx);
        div().size_full().relative().child(canvas(move |b, window, cx| { let scale = window.scale_factor(); let _ = me.update(cx, |me, cx| me.measured(b, scale, cx)); }, |_, _, _, _| {}).absolute().size_full())
            .when(self.picture.is_none(), |d| d.child(div().absolute().inset_0().flex().items_center().justify_center().child(crate::scenery::loops::spinner("droid-first", l.ink).sized(16.0, 2.0))))
            .when_some(self.picture.clone(), |d, picture| {
                let (w, h) = (f32::from(glass.size.width) + rim * 2.0, f32::from(glass.size.height) + rim * 2.0);
                let (left, top) = (f32::from(glass.origin.x - origin.x) - rim, f32::from(glass.origin.y - origin.y) - rim);
                d.child(div().absolute().left(px(left)).top(px(top)).w(px(w)).h(px(h)).children(body(self.turned, w, h, short, rim, round, l.paper.l < 0.5))
                    .child(div().id("droid-glass").track_focus(&self.focus).absolute().left(px(rim)).top(px(rim)).w(glass.size.width).h(glass.size.height).rounded(px(round)).overflow_hidden().cursor_default()
                        .child(img(ImageSource::Render(picture)).size_full().rounded(px(round)))
                        .on_mouse_down(MouseButton::Left, cx.listener(|me, e: &MouseDownEvent, window, cx| { me.focus.focus(window, cx); me.down = true; me.finger(me.at(e.position), true); cx.stop_propagation(); }))
                        .on_scroll(cx.listener(|me, e, window, cx| { me.roll(e, window, cx); cx.stop_propagation(); }))
                        .on_key_down(cx.listener(|me, e, _, cx| me.key(e, cx))))
                    .child(eye(self.turned, w, h, short, rim)))
            })
            // A finger that leaves the glass goes on until it is lifted.
            .on_mouse_move(cx.listener(|me, e: &MouseMoveEvent, _, _| if me.down { me.finger(me.at(e.position), e.pressed_button == Some(MouseButton::Left)); me.down = e.pressed_button == Some(MouseButton::Left); }))
            .on_mouse_up(MouseButton::Left, cx.listener(|me, e: &MouseUpEvent, _, _| if std::mem::take(&mut me.down) { me.finger(me.at(e.position), false); }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|me, e: &MouseUpEvent, _, _| if std::mem::take(&mut me.down) { me.finger(me.at(e.position), false); }))
    }
}

/// A part of the body, placed as if the phone was upright: `x` from its left, `y` from its top.
fn held(turned: u32, (x, y, w, h): (f32, f32, f32, f32), (wide, tall): (f32, f32)) -> Div {
    // `wide` and `tall` are those of the body as it is seen.
    let (x, y, w, h) = match turned { 1 => (y, tall - x - w, h, w), 2 => (wide - x - w, tall - y - h, w, h), 3 => (wide - y - h, x, h, w), _ => (x, y, w, h) };
    div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h))
}
/// The phone itself, as the one of Xcode is drawn: a band of metal with its buttons, and the black edge of the glass.
fn body(turned: u32, w: f32, h: f32, short: f32, rim: f32, round: f32, dark: bool) -> Vec<AnyElement> {
    let (lit, deep) = if dark { (rgb(0x8d8f96), rgb(0x3b3c41)) } else { (rgb(0xb9bbc1), rgb(0x62646a)) };
    let metal = move || linear_gradient(135.0, linear_color_stop(lit, 0.0), linear_color_stop(deep, 1.0));
    let (long, across) = if turned % 2 == 1 { (w, h) } else { (h, w) };
    let out = (short * 0.009).max(1.2);
    let button = |from: f32, part: f32| held(turned, (across - out, long * from, out * 2.0, long * part), (w, h)).rounded(px(out)).bg(metal()).into_any_element();
    let band = short * 0.011;
    vec![button(0.235, 0.075), button(0.345, 0.135),
        div().absolute().inset_0().rounded(px(round + rim)).bg(metal()).shadow(vec![crate::look::shadow(if dark { 0.45 } else { 0.2 }, 18.0, 7.0)]).into_any_element(),
        div().absolute().inset(px(band)).rounded(px(round + rim - band)).bg(rgb(0x08080a)).into_any_element()]
}
/// The camera, in its hole at the top of the glass.
fn eye(turned: u32, w: f32, h: f32, short: f32, rim: f32) -> Div {
    let (across, size) = (if turned % 2 == 1 { h } else { w }, short * 0.042);
    held(turned, ((across - size) / 2.0, rim + short * 0.032, size, size), (w, h)).rounded_full().bg(rgb(0x050507)).flex().items_center().justify_center()
        .child(div().size(relative(0.38)).rounded_full().bg(rgb(0x1c2540)))
}

/// Puppet: `simulator android say|on|off|home|back|turn|look|run|tap 0.5 0.3|type …`.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, window: &mut Window, cx: &mut Context<Room>) {
    let (word, more) = what.split_once(' ').unwrap_or((what, ""));
    match word {
        "say" => { let s = &room.parts.simulator.droid; eprintln!("android: {:?}, elegido {:?}, proyecto {:?}, pantalla {:?}, fallo {:?}", s.phase, s.device(), s.project, s.glass.as_ref().map(|g| { let g = g.read(cx); (g.seen, g.turned, g.count) }), s.failure.as_ref().map(|f| (&f.title, &f.lines))); }
        "choose" => choose(room, more),
        "on" => turn_on(room, cx), "off" => turn_off(room, cx),
        "home" => press(room, HOME, cx), "back" => press(room, BACK, cx),
        "turn" => turn(room, more.parse().unwrap_or(90), cx), "look" => switch_look(room, cx), "run" => run(room, cx), "shot" => capture(room, cx),
        "none" => { let s = &mut room.parts.simulator.droid; (s.phase, s.kit, s.glass) = (Phase::Bare, None, None); s.phones.clear(); }
        "fail" => room.parts.simulator.droid.failure = Some(Failure { title: "«Demo» no compila".into(), lines: vec!["app/src/main/java/Main.kt:12:9 Unresolved reference 'saluda'".into()] }),
        "tap" | "type" => if let Some(g) = room.parts.simulator.droid.glass.clone() { g.update(cx, |g, cx| {
            if word == "type" { g.focus.focus(window, cx); if let Some(h) = &mut g.hand { h.text(more, g.live.as_ref()); } return; }
            let v: Vec<f32> = more.split(' ').filter_map(|n| n.parse().ok()).collect();
            if let [x, y] = v[..] { let p = upright(g.turned, x, y, g.size); g.finger(p, true); g.finger(p, false); }
        }) },
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::upright;
    #[test]
    fn what_the_body_carries_turns_with_it() {
        // The camera is at the top, in the middle; the buttons, at the right.
        let at = |turned, wide, tall| { let mut d = super::held(turned, (45.0, 5.0, 10.0, 10.0), (wide, tall)); let s = gpui::Styled::style(&mut d); (s.inset.left, s.inset.top) };
        let px = |n: f32| Some(gpui::Length::from(gpui::px(n)));
        assert_eq!([at(0, 100.0, 200.0), at(1, 200.0, 100.0), at(2, 100.0, 200.0), at(3, 200.0, 100.0)], [(px(45.0), px(5.0)), (px(5.0), px(45.0)), (px(45.0), px(185.0)), (px(185.0), px(45.0))]);
    }
    #[test]
    fn a_finger_lands_where_it_is_seen_however_the_phone_is_held() {
        let s = (101, 201);
        let top_left = [(0, (0.0, 0.0)), (1, (100.0, 0.0)), (2, (100.0, 200.0)), (3, (0.0, 200.0))];
        for (turned, (x, y)) in top_left { let p = upright(turned, 0.0, 0.0, s); assert_eq!((p.x, p.y), (x, y), "{turned}"); }
        let p = upright(1, 1.0, 0.0, s);
        assert_eq!((p.x, p.y), (100.0, 200.0));
    }
}
