//! What an app tells about its own controls, through Accessibility.
use crate::platform::{Facts, Node, Place, Point, Rect, Spot, Stuck, Win};
use crate::sight::{cut, searches};
use objc2_application_services::{AXCopyMultipleAttributeOptions, AXError, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFAttributedString, CFBoolean, CFRetained, CFString, CFType, CFURL, CGPoint, CGSize};
use std::collections::HashSet;
use std::ffi::c_void;
use std::ptr::{NonNull, null};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

/// A control of another app.
#[derive(Clone)]
pub struct El(pub CFRetained<AXUIElement>);
// SAFETY: it is only a name for something in another process. It never changes, and every question about it is a message that may leave from any thread.
unsafe impl Send for El {}
unsafe impl Sync for El {}

const ASKED: [&str; 11] = [
    "AXRole",
    "AXTitle",
    "AXDescription",
    "AXValue",
    "AXHelp",
    "AXPlaceholderValue",
    "AXPosition",
    "AXSize",
    "AXSubrole",
    "AXSelectedText",
    // The last, because only a walk wants it.
    "AXChildren",
];
struct Names(CFRetained<CFArray>);
// SAFETY: an array of texts that nobody changes.
unsafe impl Send for Names {}
unsafe impl Sync for Names {}
fn names(all: &[&str]) -> Names {
    let texts: Vec<_> = all.iter().map(|n| CFString::from_str(n)).collect();
    let list = CFArray::<CFString>::from_retained_objects(&texts);
    // SAFETY: only the type of what is inside is forgotten.
    Names(unsafe { CFRetained::cast_unchecked(list) })
}
static ALL: LazyLock<Names> = LazyLock::new(|| names(&ASKED));
static FACTS: LazyLock<Names> = LazyLock::new(|| names(&ASKED[..10]));

/// Everything about a control in one trip, because each one goes to the other app and back.
struct Row(CFRetained<CFArray<CFType>>);
impl Row {
    fn at(&self, i: usize) -> Option<CFRetained<CFType>> {
        self.0.get(i)
    }
    fn text(&self, i: usize) -> Option<String> {
        self.at(i).and_then(|v| text(&v)).filter(|t| !t.is_empty())
    }
    fn role(&self) -> String {
        self.text(0).unwrap_or_default()
    }
    fn secret(&self) -> bool {
        self.text(8).as_deref() == Some("AXSecureTextField")
    }
    /// What is written in a password field never leaves it.
    fn label(&self) -> String {
        [1, 2, 3, 5, 4]
            .into_iter()
            .filter(|i| *i != 3 || !self.secret())
            .filter_map(|i| self.text(i))
            .map(|t| t.trim().to_owned())
            .find(|t| !t.is_empty())
            .unwrap_or_default()
    }
    fn rect(&self) -> Option<Rect> {
        frame(self.at(6)?, self.at(7)?)
    }
    fn kids(&self) -> Vec<El> {
        self.at(10).map(elements).unwrap_or_default()
    }
}
fn text(value: &CFType) -> Option<String> {
    // Some apps made for the iPad give what is written with its styles.
    value.downcast_ref::<CFString>().map(ToString::to_string).or_else(|| value.downcast_ref::<CFAttributedString>().and_then(|t| t.string()).map(|t| t.to_string()))
}
fn elements(value: CFRetained<CFType>) -> Vec<El> {
    let Ok(list) = value.downcast::<CFArray>() else { return Vec::new() };
    // SAFETY: what is inside is asked what it is before it is used.
    let list: CFRetained<CFArray<CFType>> = unsafe { CFRetained::cast_unchecked(list) };
    list.iter().filter_map(|k| k.downcast::<AXUIElement>().ok()).map(El).collect()
}
fn frame(place: CFRetained<CFType>, size: CFRetained<CFType>) -> Option<Rect> {
    let (place, size) = (place.downcast::<AXValue>().ok()?, size.downcast::<AXValue>().ok()?);
    let (mut at, mut area) = (CGPoint::ZERO, CGSize::ZERO);
    // SAFETY: each one is asked for the kind it is written into, and answers false when it holds another.
    let known = unsafe {
        place.value(AXValueType::CGPoint, NonNull::from(&mut at).cast()) && size.value(AXValueType::CGSize, NonNull::from(&mut area).cast())
    };
    (known && area.width > 1.0 && area.height > 1.0).then(|| Rect::new(at.x, at.y, area.width, area.height))
}

impl El {
    pub fn app(pid: u32, patience: f32) -> El {
        // SAFETY: any number is allowed; one that is not of an app only gives errors later.
        let root = El(unsafe { AXUIElement::new_application(pid as i32) });
        unsafe { root.0.set_messaging_timeout(patience) };
        root
    }
    pub fn get(&self, name: &str) -> Option<CFRetained<CFType>> {
        let mut found: *const CFType = null();
        // SAFETY: on success it leaves one value that is ours.
        let done = unsafe { self.0.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut found)) };
        (done == AXError::Success).then(|| NonNull::new(found.cast_mut())).flatten().map(|p| unsafe { CFRetained::from_raw(p) })
    }
    pub fn text(&self, name: &str) -> Option<String> {
        self.get(name).and_then(|v| text(&v)).filter(|t| !t.is_empty())
    }
    pub fn one(&self, name: &str) -> Option<El> {
        self.get(name)?.downcast().ok().map(El)
    }
    pub fn set(&self, name: &str, value: &CFType) -> bool {
        unsafe { self.0.set_attribute_value(&CFString::from_str(name), value) == AXError::Success }
    }
    pub fn turn(&self, name: &str, on: bool) -> bool {
        self.set(name, CFBoolean::new(on))
    }
    pub fn rect(&self) -> Option<Rect> {
        frame(self.get("AXPosition")?, self.get("AXSize")?)
    }
    fn row(&self, names: &Names) -> Option<Row> {
        let mut found: *const CFArray = null();
        // The patience given to the app does not reach its controls: one that is stuck would hold the walk for six seconds.
        unsafe { self.0.set_messaging_timeout(0.4) };
        // SAFETY: on success it leaves one array that is ours, with one value for each name.
        let done = unsafe { self.0.copy_multiple_attribute_values(&names.0, AXCopyMultipleAttributeOptions::empty(), NonNull::from(&mut found)) };
        let list = NonNull::new(found.cast_mut()).filter(|_| done == AXError::Success)?;
        let row = Row(unsafe { CFRetained::cast_unchecked(CFRetained::from_raw(list)) });
        (row.0.len() == names.0.len()).then_some(row)
    }
    fn node(&self) -> Node {
        Node(Arc::new(self.clone()))
    }
    fn window(&self) -> Option<El> {
        self.one("AXFocusedWindow")
            .or_else(|| self.one("AXMainWindow"))
            // One opened behind the others is neither yet.
            .or_else(|| self.get("AXWindows").map(elements)?.into_iter().next())
    }
    fn spot(&self) -> Option<Spot> {
        let row = self.row(&FACTS)?;
        Some(Spot { label: row.label(), rect: row.rect()?, role: row.role(), node: Some(self.node()), ..Spot::default() })
    }
}
pub fn el(node: &Node) -> Option<&El> {
    node.0.downcast_ref()
}

pub fn window(pid: u32) -> Option<Win> {
    let window = El::app(pid, 0.4).window()?;
    Some(Win { title: window.text("AXTitle").unwrap_or_default(), rect: window.rect()?, number: 0, node: Some(window.node()) })
}
/// A long table only tells about the rows in sight, instead of thousands.
fn kids(element: &El, row: &Row) -> Vec<El> {
    let all = row.kids();
    if all.len() > 40
        && ["AXTable", "AXOutline", "AXList"].contains(&row.role().as_str())
        && let Some(seen) = ["AXVisibleRows", "AXVisibleChildren"].iter().find_map(|name| element.get(name).map(elements).filter(|v| !v.is_empty()))
    {
        return element.one("AXHeader").into_iter().chain(seen).collect();
    }
    all
}
pub fn controls(pid: u32, unnamed: bool) -> Vec<Spot> {
    let (root, end) = (El::app(pid, 0.4), Instant::now() + Duration::from_millis(900));
    // Browsers and apps made with web pages only describe themselves when somebody asks.
    root.turn("AXManualAccessibility", true);
    let Some(window) = root.window() else { return Vec::new() };
    let edge = window.rect().unwrap_or(Rect::new(-1e6, -1e6, 2e6, 2e6));
    let (mut queue, mut at, mut found) = (vec![window], 0, Vec::new());
    while at < queue.len() && at < 1500 && Instant::now() < end {
        let element = queue[at].clone();
        at += 1;
        let Some(row) = element.row(&ALL) else { continue };
        let rect = row.rect();
        // What has scrolled out of the window cannot be pointed at.
        let seen = rect.and_then(|r| r.shared(&edge));
        if let Some(rect) = seen.filter(|_| at > 1) {
            let label = row.label();
            if unnamed || !label.is_empty() {
                found.push(Spot { label: cut(&label, 160).into(), rect, role: row.role(), node: Some(element.node()), ..Spot::default() });
            }
        }
        if rect.is_none() || seen.is_some() {
            queue.extend(kids(&element, &row).into_iter().take(250));
        }
    }
    found
}
/// What shares a corner of the window with a control: its row, and the rows around it. Climbing from it is much shorter than
/// walking down a window full of messages.
/// Only the fields where one writes, in any window of the app. What the rows of a list hold is not looked at: a long conversation
/// would use up the time before reaching the field under it.
pub fn fields(pid: u32) -> Vec<Node> {
    let (root, end) = (El::app(pid, 0.4), Instant::now() + Duration::from_millis(1500));
    root.turn("AXManualAccessibility", true);
    let windows: Vec<El> = root.window().into_iter().chain(root.get("AXWindows").map(elements).unwrap_or_default()).collect();
    let writes = |role: &str| ["AXTextField", "AXTextArea", "AXComboBox"].contains(&role);
    let mut found: Vec<Node> = Vec::new();
    // The field of a chat is at the foot of its window: what is there is asked first, whatever the size of the rest.
    for rect in windows.iter().filter_map(El::rect) {
        for (across, up) in [(0.6, 26.0), (0.6, 44.0), (0.75, 26.0), (0.45, 26.0), (0.75, 60.0)] {
            if let Some(spot) = under(pid, Point { x: rect.x + rect.w * across, y: rect.bottom() - up }).filter(|s| writes(&s.role)) { found.extend(spot.node); }
        }
    }
    let (mut queue, mut at) = (std::collections::VecDeque::from(windows), 0);
    while let Some(element) = queue.pop_front().filter(|_| at < 4000 && Instant::now() < end) {
        at += 1;
        let Some(row) = element.row(&ALL) else { continue };
        let role = row.role();
        if writes(&role) { found.push(element.node()); }
        if !["AXRow", "AXCell", "AXMenuBar"].contains(&role.as_str()) { queue.extend(kids(&element, &row).into_iter().take(250)); }
    }
    found
}
pub fn around(node: &Node) -> Vec<Spot> {
    let Some(mut up) = el(node).cloned() else { return Vec::new() };
    let end = Instant::now() + Duration::from_millis(700);
    let mut found: Vec<Spot> = Vec::new();
    for _ in 0..4 {
        let Some(parent) = up.one("AXParent") else { break };
        up = parent;
        let (mut queue, mut at) = (vec![up.clone()], 0);
        found.clear();
        while at < queue.len() && at < 120 && Instant::now() < end {
            let element = queue[at].clone();
            at += 1;
            let Some(row) = element.row(&ALL) else { continue };
            // The messages over the field are not looked at.
            if at > 1 && ["AXTable", "AXList", "AXScrollArea", "AXWindow"].contains(&row.role().as_str()) {
                continue;
            }
            if let Some(rect) = row.rect().filter(|_| at > 1) {
                found.push(Spot { label: cut(&row.label(), 160).into(), rect, role: row.role(), node: Some(element.node()), ..Spot::default() });
            }
            queue.extend(row.kids().into_iter().take(40));
        }
        if up.text("AXRole").as_deref() == Some("AXWindow") || found.iter().filter(|s| s.role == "AXButton").count() >= 2 {
            break;
        }
    }
    found
}
/// The items of the menu bar, also while the menus are closed.
pub fn menus(pid: u32) -> Vec<Spot> {
    fn walk(menu: &El, path: &[String], rect: Rect, depth: u8, end: Instant, found: &mut Vec<Spot>) {
        let items = menu.get("AXChildren").map(elements).unwrap_or_default();
        for item in items {
            if Instant::now() >= end {
                return;
            }
            let Some(row) = item.row(&ALL) else { continue };
            if row.role() == "AXMenu" {
                walk(&item, path, rect, depth, end, found);
                continue;
            }
            let label = row.label();
            if label.is_empty() {
                continue;
            }
            let path = [path, std::slice::from_ref(&label)].concat();
            found.push(Spot { label, rect, role: "AXMenuItem".into(), node: Some(item.node()), path: path.clone(), ..Spot::default() });
            if depth < 2 {
                row.kids().iter().for_each(|kid| walk(kid, &path, rect, depth + 1, end, found));
            }
        }
    }
    let (root, end, mut found) = (El::app(pid, 0.3), Instant::now() + Duration::from_millis(500), Vec::new());
    let Some(bar) = root.one("AXMenuBar") else { return found };
    // The first one is the Apple menu, which is of the Mac.
    for top in bar.get("AXChildren").map(elements).unwrap_or_default().iter().skip(1) {
        let Some(row) = top.row(&ALL) else { continue };
        let (label, Some(rect)) = (row.label(), row.rect()) else { continue };
        if label.is_empty() {
            continue;
        }
        found.push(Spot { label: label.clone(), rect, role: "AXMenuBarItem".into(), node: Some(top.node()), ..Spot::default() });
        row.kids().iter().for_each(|kid| walk(kid, std::slice::from_ref(&label), rect, 0, end, &mut found));
    }
    found
}
pub fn under(pid: u32, at: Point) -> Option<Spot> {
    let (root, mut found) = (El::app(pid, 0.4), null::<AXUIElement>());
    // SAFETY: on success it leaves one element that is ours.
    let done = unsafe { root.0.copy_element_at_position(at.x as f32, at.y as f32, NonNull::from(&mut found)) };
    NonNull::new(found.cast_mut()).filter(|_| done == AXError::Success).and_then(|p| El(unsafe { CFRetained::from_raw(p) }).spot())
}
pub fn facts(node: &Node) -> Option<Facts> {
    let row = el(node)?.row(&FACTS)?;
    let (role, secret) = (row.role(), row.secret());
    let tag = [1, 2, 5].into_iter().find_map(|i| row.text(i)).unwrap_or_default();
    Some(Facts {
        label: row.label(),
        rect: row.rect(),
        // An empty field says so. A control without words says nothing.
        value: if secret { None } else { row.at(3).and_then(|v| text(&v)) },
        chosen: if secret { String::new() } else { row.text(9).unwrap_or_default() },
        search: row.text(8).as_deref() == Some("AXSearchField") || role == "AXSearchField" || searches(&tag),
        role,
        tag,
        secret,
    })
}
pub fn focused(pid: u32) -> Option<Node> {
    El::app(pid, 0.4).one("AXFocusedUIElement").map(|e| e.node())
}
/// Presses it, only if it says that it can be pressed.
pub fn press(node: &Node) -> bool {
    let Some(element) = el(node) else { return false };
    let (name, mut list) = (CFString::from_str("AXPress"), null::<CFArray>());
    // SAFETY: on success it leaves one array that is ours.
    unsafe {
        if element.0.copy_action_names(NonNull::from(&mut list)) != AXError::Success {
            return false;
        }
        let Some(list) = NonNull::new(list.cast_mut()) else { return false };
        let list: CFRetained<CFArray<CFType>> = CFRetained::cast_unchecked(CFRetained::from_raw(list));
        if !list.iter().any(|a| text(&a).as_deref() == Some("AXPress")) {
            return false;
        }
        element.0.set_messaging_timeout(6.0);
        // An app that opens a dialog does not answer until it closes. The press did arrive, so it is not done again with the mouse.
        [AXError::Success, AXError::CannotComplete].contains(&element.0.perform_action(&name))
    }
}
/// `area` is the part of the screen that is free for windows.
pub fn place(pid: u32, place: Place, area: &dyn Fn(Rect) -> Rect) -> Result<(), Stuck> {
    let window = El::app(pid, 0.25).one("AXFocusedWindow").ok_or(Stuck::Lost)?;
    if place == Place::Minimized {
        return if window.turn("AXMinimized", true) { Ok(()) } else { Err(Stuck::Minimize) };
    }
    let now = window.rect().ok_or(Stuck::Lost)?;
    let mut to = area(now);
    match place {
        Place::Left => to.w /= 2.0,
        Place::Right => to = Rect::new(to.x + to.w / 2.0, to.y, to.w / 2.0, to.h),
        Place::Center => to = Rect::new(to.middle().x - now.w / 2.0, to.middle().y - now.h / 2.0, now.w, now.h),
        _ => {}
    }
    let (at, size) = (CGPoint { x: to.x, y: to.y }, CGSize { width: to.w, height: to.h });
    // SAFETY: each value is copied from something of its own kind.
    let (at, size) = unsafe {
        let of = |kind, from: *const c_void| AXValue::new(kind, NonNull::new_unchecked(from.cast_mut()));
        (of(AXValueType::CGPoint, (&raw const at).cast()), of(AXValueType::CGSize, (&raw const size).cast()))
    };
    let (Some(at), Some(size)) = (at, size) else { return Err(Stuck::Move) };
    if place != Place::Center && !window.set("AXSize", &size) {
        return Err(Stuck::Size);
    }
    if window.set("AXPosition", &at) { Ok(()) } else { Err(Stuck::Move) }
}

// Pages.

static WOKEN: Mutex<Option<HashSet<u32>>> = Mutex::new(None);
/// The page itself: the largest one, because browsers have panels that are pages too.
fn area(pid: u32) -> Option<El> {
    let (window, end) = (El::app(pid, 0.4).window()?, Instant::now() + Duration::from_millis(600));
    let (mut queue, mut at, mut best) = (vec![window], 0, None::<(El, f64)>);
    while at < queue.len() && at < 1200 && Instant::now() < end {
        let element = queue[at].clone();
        at += 1;
        let Some(row) = element.row(&ALL) else { continue };
        if row.role() == "AXWebArea" {
            let size = row.rect().map_or(1.0, |r| r.area());
            if best.as_ref().is_none_or(|b| size > b.1) {
                best = Some((element, size));
            }
            continue;
        }
        queue.extend(row.kids().into_iter().take(120));
    }
    best.map(|b| b.0)
}
/// Browsers made with Chromium describe their pages only to who asks for it, and need a moment to begin.
pub fn wake(pid: u32) {
    let ready = || area(pid).is_some_and(|page| page.get("AXChildren").is_some_and(|k| !elements(k).is_empty()));
    // Asked already and still mute: it is not going to speak.
    if ready() || !WOKEN.lock().unwrap().get_or_insert_default().insert(pid) {
        return;
    }
    El::app(pid, 0.4).turn("AXEnhancedUserInterface", true);
    let end = Instant::now() + Duration::from_millis(2600);
    while Instant::now() < end && !ready() {
        std::thread::sleep(Duration::from_millis(50));
    }
}
/// While it is on, the browser moves its windows strangely and works more. It is turned off when the task ends.
pub fn rest() {
    for pid in WOKEN.lock().unwrap().take().unwrap_or_default() {
        El::app(pid, 0.4).turn("AXEnhancedUserInterface", false);
    }
}
/// The address and the title of the page in sight.
pub fn page(pid: u32) -> Option<(String, String)> {
    let page = area(pid);
    let url = page.as_ref().and_then(|p| p.get("AXURL")).and_then(|u| u.downcast::<CFURL>().ok()).map(|u| u.string().to_string()).unwrap_or_default();
    let title = page.and_then(|p| p.text("AXTitle")).or_else(|| El::app(pid, 0.4).window()?.text("AXTitle")).unwrap_or_default();
    (!url.is_empty() || !title.is_empty()).then_some((url, title))
}
/// What the web area of the window says, in reading order.
pub fn words(pid: u32, limit: usize) -> String {
    fn walk(element: &El, depth: u8, limit: usize, end: Instant, out: &mut Vec<String>, size: &mut usize) {
        if depth >= 60 || *size >= limit || Instant::now() >= end {
            return;
        }
        let Some(row) = element.row(&ALL) else { return };
        if row.role() == "AXStaticText"
            && let Some(text) = row.text(3)
        {
            *size += text.chars().count();
            out.push(text);
        }
        row.kids().iter().for_each(|kid| walk(kid, depth + 1, limit, end, out, size));
    }
    let (mut out, mut size) = (Vec::new(), 0);
    if let Some(page) = area(pid) {
        walk(&page, 0, limit, Instant::now() + Duration::from_millis(1200), &mut out, &mut size);
    }
    out.join(" ")
}
