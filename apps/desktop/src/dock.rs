//! His icon in the Dock of the Mac, which says how things are with the window behind: he looks around while he works, tilts his head
//! when he needs the user, winks when he ends and sleeps when nothing has moved for a while. At rest it is the icon of the system
//! (`AppIcon.icon`), which follows light, dark, clear and tinted by itself; ours is only lent, and nothing asks for frames.
mod paint;
mod pose;
use crate::room::Room;
use gpui::{Context, Task, Window};
use paint::{SIDE, paint};
use pose::{Doing, JOY, Motion, Pose};
use std::{collections::HashSet, time::{Duration, Instant}};

pub const PREF: &str = "dockLive";
/// The seconds without anything before he sleeps.
const DOZE: f32 = 30.0 * 60.0;
const FRAME: f32 = 1.0 / 60.0;

#[derive(Default)]
pub struct State {
    doing: Doing,
    since: Option<Instant>,
    motion: Motion,
    /// When the last frame was, while something moves.
    tick: Option<Instant>,
    /// How much of the lists of tasks is done, if there is any.
    share: Option<f32>,
    asks: usize,
    working: HashSet<String>,
    ended: Option<Instant>,
    /// The last time something moved or the window came to the front.
    stirred: Option<Instant>,
    clock: Option<Task<()>>,
    /// What a script says, instead of what is going on.
    #[cfg(feature = "puppet")]
    forced: Option<Doing>,
}
impl State {
    fn age(&self) -> f32 { self.since.map_or(0.0, |t| t.elapsed().as_secs_f32()) }
    fn quiet(&self) -> f32 { self.stirred.map_or(0.0, |t| t.elapsed().as_secs_f32()) }
    /// What he should be doing now.
    fn due(&self) -> Doing {
        #[cfg(feature = "puppet")]
        if let Some(forced) = self.forced { return forced; }
        decide(self.asks, !self.working.is_empty(), self.ended.map(|t| t.elapsed().as_secs_f32()), self.quiet())
    }
}

/// What matters most of all that goes on.
fn decide(asks: usize, working: bool, ended: Option<f32>, quiet: f32) -> Doing {
    if asks > 0 { Doing::Asks }
    else if ended.is_some_and(|t| t < JOY) { Doing::Done }
    else if working { Doing::Works }
    else if quiet >= DOZE { Doing::Sleeps }
    else { Doing::Rest }
}

/// Whether the icons of the system keep their colours, and if so whether they are the dark ones. With clear or tinted icons there is
/// nothing of ours that would match, so only the number of what waits is shown.
fn grounds(theme: Option<&str>, dark: bool) -> Option<bool> {
    match theme.unwrap_or("Regular") {
        t if !t.starts_with("Regular") => None,
        t if t.ends_with("Dark") => Some(true),
        t if t.ends_with("Automatic") => Some(dark),
        _ => Some(false),
    }
}

pub fn start(_: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    cx.observe_window_activation(window, |room, window, cx| if window.is_window_active() { room.parts.dock.stirred = Some(Instant::now()); follow(room, cx) }).detach();
    cx.defer_in(window, |room, _, cx| follow(room, cx));
}
pub fn changed(room: &mut Room, cx: &mut Context<Room>) { follow(room, cx) }

/// Looks at what goes on, and changes the icon if it is another thing.
pub fn follow(room: &mut Room, cx: &mut Context<Room>) {
    let was = std::mem::take(&mut room.parts.dock.working);
    let (working, asks, share, ended) = room.desk.read(|s| {
        let working: HashSet<String> = s.live.keys().cloned().collect();
        // One that was stopped or that failed is not an ending to be glad about.
        let ended = was.iter().any(|id| !working.contains(id) && s.chat(id).and_then(|c| c.items.last()).is_some_and(|i| !i.mine && !i.failed && !i.cut));
        let lists: Vec<f64> = working.iter().filter_map(|id| s.todos.get(id)).filter(|l| !l.is_empty()).map(|l| bruh_core::todo::share(l)).collect();
        let share = (!lists.is_empty()).then(|| (lists.iter().sum::<f64>() / lists.len() as f64) as f32);
        (working, s.approvals.len(), share, ended)
    });
    let now = Instant::now();
    let s = &mut room.parts.dock;
    if ended { s.ended = Some(now) }
    if s.stirred.is_none() || !working.is_empty() || asks > 0 || ended { s.stirred = Some(now) }
    let same = s.asks == asks && s.share == share && s.clock.is_some();
    (s.working, s.asks, s.share) = (working, asks, share);
    if same && s.due() == s.doing { return; }
    if !room.body.prefs.on(PREF, true) {
        s.doing = s.due();
        room.parts.dock.clock = Some(Task::ready(()));
        return system::show(None, 0);
    }
    // One clock at a time: the one of before goes away, and this one goes on from the pose it left.
    room.parts.dock.clock = Some(cx.spawn(async move |this, cx| loop {
        let began = Instant::now();
        let Ok((picture, asks, wait)) = this.update(cx, frame) else { return };
        // Drawn apart, so that it never holds the window back.
        let picture = match picture { Some((dark, pose)) => Some(cx.background_executor().spawn(async move { paint(dark, &pose) }).await), None => None };
        system::show(picture.as_deref(), asks);
        let Some(wait) = wait else { return };
        cx.background_executor().timer(Duration::from_secs_f32(wait).saturating_sub(began.elapsed())).await;
    }));
}

/// Moves him on. What to draw, or none for the icon of the system, the number of what waits, and the seconds until it looks different.
fn frame(room: &mut Room, cx: &mut Context<Room>) -> (Option<(bool, Pose)>, usize, Option<f32>) {
    let ground = system::theme();
    // Without a picture of ours there is nothing to move.
    let still = ground.is_none() || cx.reduce_motion() || crate::scenery::power::saving();
    let s = &mut room.parts.dock;
    let (now, due) = (Instant::now(), s.due());
    if s.doing != due { (s.doing, s.since) = (due, Some(now)); s.motion.turn() }
    // After a rest, or a frame that came very late, he goes on as if nothing had happened.
    let dt = s.tick.map_or(FRAME, |t| (now - t).as_secs_f32().min(0.05));
    let age = s.age();
    let moving = s.motion.step(due, age, dt, still, s.share);
    s.tick = moving.then_some(now);
    let wait = if moving { Some(FRAME) } else if due == Doing::Rest { Some((DOZE - s.quiet()).max(1.0)) } else { pose::next(due, age, still) };
    // At rest he gives the place back to the icon of the system, once he is just as it is.
    (ground.filter(|_| moving || due != Doing::Rest).map(|dark| (dark, s.motion.pose)), s.asks, wait)
}

/// The user turned it on or off.
pub fn choose(room: &mut Room, on: bool, cx: &mut Context<Room>) { room.body.prefs.set(PREF, on); room.parts.dock.clock = None; follow(room, cx) }

mod system {
    use super::SIDE;
    use std::cell::RefCell;
    use objc2::{AnyThread, MainThreadMarker, rc::Retained};
    use objc2_app_kit::{NSApplication, NSBitmapFormat, NSBitmapImageRep, NSDeviceRGBColorSpace, NSImage, NSImageView, NSView};
    use objc2_foundation::{NSSize, NSString, NSUserDefaults, ns_string};

    pub fn theme() -> Option<bool> {
        let kept = NSUserDefaults::standardUserDefaults();
        let text = |key: &NSString| kept.stringForKey(key).map(|s| s.to_string());
        super::grounds(text(ns_string!("AppleIconAppearanceTheme")).as_deref(), text(ns_string!("AppleInterfaceStyle")).is_some_and(|s| s == "Dark"))
    }
    thread_local!(static VIEW: RefCell<Option<Retained<NSImageView>>> = const { RefCell::new(None) });
    /// A picture of ours, or none for the icon of the system, and how many things wait for the user.
    pub fn show(picture: Option<&[u8]>, asks: usize) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let tile = NSApplication::sharedApplication(mtm).dockTile();
        let view = picture.and_then(|picture| {
            // SAFETY: a bitmap of its own memory, filled with exactly its size.
            let rep = unsafe {
                let rep = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bitmapFormat_bytesPerRow_bitsPerPixel(
                    NSBitmapImageRep::alloc(), std::ptr::null_mut(), SIDE as isize, SIDE as isize, 8, 4, true, false, NSDeviceRGBColorSpace, NSBitmapFormat::empty(), (SIDE * 4) as isize, 32)?;
                std::ptr::copy_nonoverlapping(picture.as_ptr(), rep.bitmapData(), picture.len());
                rep
            };
            let size = NSSize::new(SIDE as f64 / 2.0, SIDE as f64 / 2.0);
            rep.setSize(size);
            let image = NSImage::initWithSize(NSImage::alloc(), size);
            image.addRepresentation(&rep);
            // One view for all the frames: the tile only has to be given another when it had none.
            Some(VIEW.with_borrow_mut(|view| match view {
                Some(view) => { view.setImage(Some(&image)); view.clone() }
                None => view.insert(NSImageView::imageViewWithImage(&image, mtm)).clone(),
            }))
        });
        if view.is_some() != tile.contentView(mtm).is_some() { tile.setContentView(view.as_deref().map(|v| -> &NSView { v })) }
        tile.setBadgeLabel((asks > 0).then(|| NSString::from_str(&asks.to_string())).as_deref());
        tile.display();
    }
    /// Whether the Dock has a picture of ours, and its number: for the scripts.
    #[cfg(feature = "puppet")]
    pub fn sight() -> (bool, String) {
        let Some(mtm) = MainThreadMarker::new() else { return Default::default() };
        let tile = NSApplication::sharedApplication(mtm).dockTile();
        (tile.contentView(mtm).is_some(), tile.badgeLabel().map(|s| s.to_string()).unwrap_or_default())
    }
}

/// `dock works 0.6`, `dock asks`, `dock done`, `dock sleeps`, `dock rest`, `dock real`, `dock state` and `dock shot <file>`.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, cx: &mut Context<Room>) -> bool {
    if what != "dock" { return false; }
    let (word, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    let forced = match word {
        "rest" => Some(Doing::Rest), "works" => Some(Doing::Works), "asks" => Some(Doing::Asks), "done" => { room.parts.dock.ended = Some(Instant::now()); None } "sleeps" => Some(Doing::Sleeps),
        "state" => { let s = &room.parts.dock; println!("dock {:?} {:.1}s share={:?} asks={} (ours, badge)={:?}", s.doing, s.age(), s.share, s.asks, system::sight()); return true; }
        "shot" => {
            let mut pose = room.parts.dock.motion.pose;
            if let Some(share) = rest.split_once(' ').and_then(|r| r.1.parse().ok()) { (pose[pose::BAR], pose[pose::SHARE]) = (1.0, share) }
            let pixels = paint(system::theme().unwrap_or(true) && std::env::var("BRUH_LOOK").as_deref() != Ok("claro"), &pose);
            let path = rest.split(' ').next().unwrap_or_default();
            println!("dock foto {path}: {:?}", image::RgbaImage::from_raw(SIDE as u32, SIDE as u32, pixels).map(|p| p.save(path)));
            return true;
        }
        _ => None,
    };
    room.parts.dock.forced = forced;
    room.parts.dock.clock = None;
    follow(room, cx);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_needs_the_user_goes_first() {
        assert_eq!(decide(1, true, Some(0.0), 0.0), Doing::Asks);
        assert_eq!(decide(0, true, Some(1.0), 0.0), Doing::Done);
        assert_eq!(decide(0, true, Some(JOY), 0.0), Doing::Works);
        assert_eq!(decide(0, false, None, DOZE - 1.0), Doing::Rest);
        assert_eq!(decide(0, false, Some(DOZE), DOZE), Doing::Sleeps);
    }
    #[test]
    fn the_look_of_the_icons_of_the_system_is_kept() {
        assert_eq!(grounds(None, true), Some(false));
        assert_eq!(grounds(Some("RegularDark"), false), Some(true));
        assert_eq!(grounds(Some("RegularAutomatic"), true), Some(true));
        for theirs in ["ClearLight", "ClearDark", "TintedAutomatic"] { assert_eq!(grounds(Some(theirs), true), None); }
    }
}
