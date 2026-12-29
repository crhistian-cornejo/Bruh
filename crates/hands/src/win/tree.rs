//! What an app tells about its own controls, through UI Automation, and its menus of always.
use super::eye;
use crate::platform::{App, Facts, Node, Page, Point, Rect, Spot, Win};
use crate::sight::{cut, searches};
use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoIncrementMTAUsage};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{
    GetMenu, GetMenuInfo, GetMenuItemCount, GetMenuItemID, GetMenuItemRect, GetMenuState, GetMenuStringW, GetSubMenu, HMENU, MENUINFO, MF_BYPOSITION,
    MF_DISABLED, MF_GRAYED, MIM_STYLE, MNS_NOTIFYBYPOS, PostMessageW, WM_COMMAND,
};
use windows::core::Interface;

struct Tree {
    uia: IUIAutomation,
    ask: IUIAutomationCacheRequest,
    all: IUIAutomationCondition,
}
// SAFETY: made in the apartment without a thread of its own, where any thread may call, and the requests do not change after.
unsafe impl Send for Tree {}
unsafe impl Sync for Tree {}
#[derive(Clone)]
struct El(IUIAutomationElement);
// SAFETY: as above.
unsafe impl Send for El {}
unsafe impl Sync for El {}
/// An item of a menu bar, which the app does not describe while it is closed.
#[derive(Clone, Copy)]
struct Item {
    window: u64,
    menu: isize,
    at: i32,
    /// Its place in the bar, and whether it is that place itself.
    top: i32,
    bar: bool,
}
enum Kind {
    El(El),
    Item(Item),
}
fn node(kind: Kind) -> Node {
    Node(Arc::new(kind))
}

fn tree() -> Option<&'static Tree> {
    static ONE: OnceLock<Option<Tree>> = OnceLock::new();
    let make = || -> windows::core::Result<Tree> {
        // SAFETY: it stays for the whole life of the program.
        unsafe {
            CoIncrementMTAUsage()?;
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                .or_else(|_| CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER))?;
            let ask = uia.CreateCacheRequest()?;
            for what in [
                UIA_NamePropertyId,
                UIA_ControlTypePropertyId,
                UIA_BoundingRectanglePropertyId,
                UIA_IsPasswordPropertyId,
                UIA_HelpTextPropertyId,
                UIA_IsOffscreenPropertyId,
                UIA_AriaRolePropertyId,
                UIA_IsValuePatternAvailablePropertyId,
                UIA_ValueValuePropertyId,
                UIA_ValueIsReadOnlyPropertyId,
            ] {
                ask.AddProperty(what)?;
            }
            Ok(Tree { all: uia.ControlViewCondition()?, uia, ask })
        }
    };
    // In a thread of its own, because the one that asks may be the one of the window.
    ONE.get_or_init(|| std::thread::spawn(move || make().ok()).join().ok().flatten()).as_ref()
}
impl Tree {
    /// How long an app that does not answer is waited for.
    fn patience(&self, millis: u32) {
        if let Ok(uia) = self.uia.cast::<IUIAutomation2>() {
            let _ = unsafe { uia.SetConnectionTimeout(millis).and_then(|_| uia.SetTransactionTimeout(millis)) };
        }
    }
    fn window(&self, window: HWND) -> Option<El> {
        unsafe { self.uia.ElementFromHandleBuildCache(window, &self.ask) }.ok().map(El)
    }
    /// All the children with everything about them, in one trip to the app and back.
    fn kids(&self, element: &El) -> Vec<El> {
        // SAFETY: the list is ours, and is only asked for what it says it has.
        unsafe {
            let Ok(list) = element.0.FindAllBuildCache(TreeScope_Children, &self.all, &self.ask) else { return Vec::new() };
            (0..list.Length().unwrap_or(0).min(250)).filter_map(|i| list.GetElement(i).ok().map(El)).collect()
        }
    }
    fn fresh(&self, element: &El) -> Option<El> {
        unsafe { element.0.BuildUpdatedCache(&self.ask) }.ok().map(El)
    }
}

/// Everything about a control, as it came with it.
struct Row {
    name: String,
    help: String,
    value: Option<String>,
    role: &'static str,
    rect: Option<Rect>,
    secret: bool,
    away: bool,
    search: bool,
}
impl El {
    fn flag(&self, what: UIA_PROPERTY_ID) -> bool {
        unsafe { self.0.GetCachedPropertyValue(what) }.ok().and_then(|v| bool::try_from(&v).ok()).unwrap_or(false)
    }
    fn text(&self, what: UIA_PROPERTY_ID) -> String {
        unsafe { self.0.GetCachedPropertyValue(what) }
            .ok()
            .and_then(|v| windows::core::BSTR::try_from(&v).ok())
            .map(|t| t.to_string())
            .unwrap_or_default()
    }
    fn row(&self) -> Row {
        // If it does not say whether it is a password, it is taken for one.
        let secret = unsafe { self.0.CachedIsPassword() }.map_or(true, |s| s.as_bool());
        let holds = self.flag(UIA_IsValuePatternAvailablePropertyId);
        let fixed = holds && self.flag(UIA_ValueIsReadOnlyPropertyId);
        let kind = unsafe { self.0.CachedControlType() }.unwrap_or(UIA_CustomControlTypeId);
        let rect = unsafe { self.0.CachedBoundingRectangle() }.ok().map(eye::plain).filter(|r| r.w > 1.0 && r.h > 1.0);
        Row {
            name: self.text(UIA_NamePropertyId).trim().to_owned(),
            help: self.text(UIA_HelpTextPropertyId).trim().to_owned(),
            // What is written in a password field never leaves it.
            value: (holds && !secret).then(|| self.text(UIA_ValueValuePropertyId)),
            role: role(kind, holds, fixed),
            rect,
            secret,
            away: unsafe { self.0.CachedIsOffscreen() }.is_ok_and(|o| o.as_bool()),
            search: self.text(UIA_AriaRolePropertyId).contains("search"),
        }
    }
    fn spot(&self) -> Option<Spot> {
        let row = self.row();
        Some(Spot { label: row.label(), rect: row.rect?, role: row.role.into(), node: Some(node(Kind::El(self.clone()))), ..Spot::default() })
    }
}
impl Row {
    fn label(&self) -> String {
        [&self.name, self.value.as_ref().unwrap_or(&self.help), &self.help]
            .into_iter()
            .map(|t| t.trim())
            .find(|t| !t.is_empty())
            .unwrap_or_default()
            .to_owned()
    }
    /// Some fields have for a name what is written in them.
    fn tag(&self) -> String {
        if self.name.is_empty() || self.value.as_ref() == Some(&self.name) { self.help.clone() } else { self.name.clone() }
    }
}
/// With the names of the Mac, so the rules are the same.
fn role(kind: UIA_CONTROLTYPE_ID, holds: bool, fixed: bool) -> &'static str {
    match kind {
        k if k == UIA_ButtonControlTypeId => "AXButton",
        k if k == UIA_CheckBoxControlTypeId => "AXCheckBox",
        k if k == UIA_ComboBoxControlTypeId => {
            if holds && !fixed {
                "AXComboBox"
            } else {
                "AXPopUpButton"
            }
        }
        k if k == UIA_EditControlTypeId => "AXTextField",
        k if k == UIA_HyperlinkControlTypeId => "AXLink",
        k if k == UIA_ImageControlTypeId => "AXImage",
        k if k == UIA_ListItemControlTypeId || k == UIA_TreeItemControlTypeId || k == UIA_DataItemControlTypeId => "AXRow",
        k if k == UIA_ListControlTypeId => "AXList",
        k if k == UIA_MenuControlTypeId => "AXMenu",
        k if k == UIA_MenuBarControlTypeId => "AXMenuBar",
        k if k == UIA_MenuItemControlTypeId => "AXMenuItem",
        k if k == UIA_RadioButtonControlTypeId => "AXRadioButton",
        k if k == UIA_ScrollBarControlTypeId || k == UIA_ThumbControlTypeId => "AXScrollBar",
        k if k == UIA_SliderControlTypeId => "AXSlider",
        k if k == UIA_SplitButtonControlTypeId => "AXMenuButton",
        k if k == UIA_TabItemControlTypeId => "AXTab",
        k if k == UIA_TabControlTypeId => "AXTabGroup",
        k if k == UIA_TextControlTypeId => "AXStaticText",
        k if k == UIA_ToolBarControlTypeId || k == UIA_AppBarControlTypeId => "AXToolbar",
        k if k == UIA_TreeControlTypeId => "AXOutline",
        k if k == UIA_TableControlTypeId || k == UIA_DataGridControlTypeId => "AXTable",
        // A page cannot be written in; the paper of an editor can.
        k if k == UIA_DocumentControlTypeId => {
            if fixed {
                "AXWebArea"
            } else {
                "AXTextArea"
            }
        }
        k if k == UIA_WindowControlTypeId => "AXWindow",
        _ => "AXGroup",
    }
}
/// These have nothing of interest inside, or only their own name again.
fn whole(row: &Row) -> bool {
    ["AXStaticText", "AXImage", "AXScrollBar", "AXSlider", "AXTextField"].contains(&row.role)
        || (!row.name.is_empty() && ["AXButton", "AXLink", "AXCheckBox", "AXRadioButton"].contains(&row.role))
}

pub fn window(app: &App) -> Option<Win> {
    eye::shown(app)
}
pub fn controls(app: &App, unnamed: bool) -> Vec<Spot> {
    let (Some(tree), Some(main)) = (tree(), eye::window(app)) else { return Vec::new() };
    let (end, mut found, mut count) = (Instant::now() + Duration::from_millis(900), Vec::new(), 0);
    tree.patience(500);
    // What is open over the window goes first: it is what the user has in front.
    let mut queue: VecDeque<(El, Rect, bool)> =
        eye::popups(app, main).into_iter().chain([main]).filter_map(|w| Some((tree.window(w)?, eye::rect(w)?, true))).collect();
    while let Some((element, edge, root)) = queue.pop_front() {
        count += 1;
        if count > 1500 || Instant::now() >= end {
            break;
        }
        let row = element.row();
        // What has scrolled out of the window cannot be pointed at.
        let seen = row.rect.and_then(|r| r.shared(&edge)).filter(|_| !row.away || root);
        if let Some(rect) = seen.filter(|_| !root) {
            let label = row.label();
            if unnamed || !label.is_empty() {
                found.push(Spot {
                    label: cut(&label, 160).into(),
                    rect,
                    role: row.role.into(),
                    node: Some(node(Kind::El(element.clone()))),
                    ..Spot::default()
                });
            }
        }
        if (row.rect.is_none() || seen.is_some()) && !whole(&row) {
            queue.extend(tree.kids(&element).into_iter().map(|kid| (kid, edge, false)));
        }
    }
    found
}
pub fn under(app: &App, at: Point) -> Option<Spot> {
    let tree = tree()?;
    tree.patience(500);
    let point = POINT { x: at.x.round() as i32, y: at.y.round() as i32 };
    eye::owner(at, &[]).filter(|pid| *pid == app.pid)?;
    El(unsafe { tree.uia.ElementFromPointBuildCache(point, &tree.ask) }.ok()?).spot()
}
/// Only while its app is in front: the system has one focus for everybody.
pub fn focused(app: &App) -> Option<Node> {
    let tree = tree()?;
    tree.patience(500);
    eye::front().filter(|w| eye::pid(*w) == app.pid)?;
    unsafe { tree.uia.GetFocusedElementBuildCache(&tree.ask) }.ok().map(|e| node(Kind::El(El(e))))
}
pub fn facts(node: &Node) -> Option<Facts> {
    let element = match node.0.downcast_ref::<Kind>()? {
        Kind::El(element) => element,
        Kind::Item(item) => return Some(Facts { label: item.label(), role: item.role().into(), rect: item.rect(), ..Facts::default() }),
    };
    let element = tree()?.fresh(element)?;
    let mut row = element.row();
    let mut chosen = String::new();
    // SAFETY: each thing is asked to what the one before gave.
    if !row.secret
        && let Ok(text) = unsafe { element.0.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) }
    {
        unsafe {
            chosen =
                text.GetSelection().and_then(|all| all.GetElement(0)).and_then(|one| one.GetText(20_000)).map(|t| t.to_string()).unwrap_or_default();
            // The paper of an editor has no value of its own.
            if row.value.is_none() && row.role == "AXTextArea" {
                row.value = text.DocumentRange().and_then(|all| all.GetText(200_000)).ok().map(|t| t.to_string());
            }
        }
    }
    let tag = row.tag();
    Some(Facts {
        label: row.label(),
        role: row.role.into(),
        rect: row.rect,
        chosen,
        search: row.search || searches(&tag),
        tag,
        secret: row.secret,
        value: row.value,
    })
}
pub fn rect(node: &Node) -> Option<Rect> {
    match node.0.downcast_ref::<Kind>()? {
        Kind::El(element) => unsafe { element.0.CurrentBoundingRectangle() }.ok().map(eye::plain).filter(|r| r.w > 1.0 && r.h > 1.0),
        Kind::Item(item) => item.rect(),
    }
}
pub fn focus(node: &Node) {
    if let Some(Kind::El(element)) = node.0.downcast_ref() {
        let _ = unsafe { element.0.SetFocus() };
    }
}
/// Presses it, only if it says that it can be pressed. For the rest there is the mouse.
pub fn press(node: &Node) -> bool {
    let element = match node.0.downcast_ref::<Kind>() {
        Some(Kind::El(element)) => element,
        Some(Kind::Item(item)) => return item.press(),
        None => return false,
    };
    let Some((tree, now)) = tree().and_then(|t| Some((t, t.fresh(element)?))) else { return false };
    let role = now.row().role;
    // In a list «invoke» opens the file, and what is wanted is a click.
    if ["AXRow", "AXTextField", "AXTextArea", "AXComboBox", "AXWebArea", "AXStaticText"].contains(&role) {
        return false;
    }
    tree.patience(6000);
    // An app that opens a dialog does not answer until it closes. The press did arrive, so it is not done again with the mouse.
    let done = |said: windows::core::Result<()>| said.map_or_else(|e| e.code().0 as u32 == UIA_E_TIMEOUT, |_| true);
    // SAFETY: each pattern is only used when the control gives it.
    unsafe {
        if let Ok(one) = now.0.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
            return done(one.Invoke());
        }
        if let Ok(one) = now.0.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
            return done(one.Toggle());
        }
        if let Ok(one) = now.0.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId) {
            return done(one.Select());
        }
        if let Ok(one) = now.0.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId) {
            let open = one.CurrentExpandCollapseState().is_ok_and(|s| s == ExpandCollapseState_Expanded);
            return done(if open { one.Collapse() } else { one.Expand() });
        }
    }
    false
}

// The menus of always, which Windows itself keeps, also while they are closed.

impl Item {
    fn handle(&self) -> HMENU {
        HMENU(self.menu as *mut _)
    }
    fn role(&self) -> &'static str {
        if self.bar { "AXMenuBarItem" } else { "AXMenuItem" }
    }
    /// Without the mark of its letter and without its shortcut.
    fn label(&self) -> String {
        let mut text = [0u16; 256];
        let size = unsafe { GetMenuStringW(self.handle(), self.at as u32, Some(&mut text), MF_BYPOSITION) };
        let text = String::from_utf16_lossy(&text[..size.max(0) as usize]);
        text.split('\t').next().unwrap_or_default().replace("&&", "\u{1}").replace('&', "").replace('\u{1}', "&").trim().to_owned()
    }
    fn rect(&self) -> Option<Rect> {
        let (window, mut place) = (eye::hwnd(self.window), RECT::default());
        unsafe { GetMenuItemRect(Some(window), GetMenu(window), self.top as u32, &mut place) }.ok()?;
        Some(eye::plain(place)).filter(|r| r.w > 1.0)
    }
    fn press(&self) -> bool {
        // SAFETY: a menu that is no longer there only gives errors.
        unsafe {
            let state = GetMenuState(self.handle(), self.at as u32, MF_BYPOSITION);
            let mut facts = MENUINFO { cbSize: size_of::<MENUINFO>() as u32, fMask: MIM_STYLE, ..Default::default() };
            // One that opens another, or that wants to be told in a different way, is for the mouse.
            let odd = GetMenuInfo(self.handle(), &mut facts).is_err() || facts.dwStyle.0 & MNS_NOTIFYBYPOS.0 != 0;
            let id = GetMenuItemID(self.handle(), self.at);
            if self.bar || odd || state == u32::MAX || state & (MF_GRAYED | MF_DISABLED).0 != 0 || id == u32::MAX || id == 0 {
                return false;
            }
            PostMessageW(Some(eye::hwnd(self.window)), WM_COMMAND, WPARAM(id as usize), LPARAM(0)).is_ok()
        }
    }
}
pub fn menus(app: &App) -> Vec<Spot> {
    fn walk(window: u64, menu: HMENU, path: &[String], rect: Rect, top: i32, depth: u8, found: &mut Vec<Spot>) {
        for at in 0..unsafe { GetMenuItemCount(Some(menu)) }.clamp(0, 200) {
            let item = Item { window, menu: menu.0 as isize, at, top, bar: false };
            let label = item.label();
            if label.is_empty() {
                continue;
            }
            let path = [path, std::slice::from_ref(&label)].concat();
            found.push(Spot { label, rect, role: "AXMenuItem".into(), node: Some(node(Kind::Item(item))), path: path.clone(), ..Spot::default() });
            let inside = unsafe { GetSubMenu(menu, at) };
            if depth < 2 && !inside.is_invalid() {
                walk(window, inside, &path, rect, top, depth + 1, found);
            }
        }
    }
    let (Some(window), mut found) = (eye::window(app), Vec::new()) else { return Vec::new() };
    let bar = unsafe { GetMenu(window) };
    if bar.is_invalid() {
        return found;
    }
    for at in 0..unsafe { GetMenuItemCount(Some(bar)) }.clamp(0, 40) {
        let item = Item { window: eye::number(window), menu: bar.0 as isize, at, top: at, bar: true };
        let (label, Some(rect)) = (item.label(), item.rect()) else { continue };
        if label.is_empty() {
            continue;
        }
        found.push(Spot { label: label.clone(), rect, role: "AXMenuBarItem".into(), node: Some(node(Kind::Item(item))), ..Spot::default() });
        let inside = unsafe { GetSubMenu(bar, at) };
        if !inside.is_invalid() {
            walk(item.window, inside, &[label], rect, at, 0, &mut found);
        }
    }
    found
}

// Pages.

/// The page itself: the largest one, because browsers have panels that are pages too.
fn area(app: &App) -> Option<El> {
    let (tree, end) = (tree()?, Instant::now() + Duration::from_millis(600));
    tree.patience(500);
    let mut queue = VecDeque::from([tree.window(eye::window(app)?)?]);
    let (mut best, mut count) = (None::<(El, f64)>, 0);
    while let Some(element) = queue.pop_front() {
        count += 1;
        if count > 1200 || Instant::now() >= end {
            break;
        }
        let row = element.row();
        if row.role == "AXWebArea" {
            let size = row.rect.map_or(1.0, |r| r.area());
            if !row.away && best.as_ref().is_none_or(|b| size > b.1) {
                best = Some((element, size));
            }
        } else if !whole(&row) {
            queue.extend(tree.kids(&element));
        }
    }
    best.map(|b| b.0)
}
/// Browsers begin to describe the page when somebody asks, and need a moment.
pub fn wake(app: &App) {
    static WOKEN: Mutex<Option<HashSet<u32>>> = Mutex::new(None);
    let ready = || area(app).is_some_and(|page| tree().is_some_and(|t| !t.kids(&page).is_empty()));
    // Asked already and still mute: it is not going to speak.
    if ready() || !WOKEN.lock().unwrap().get_or_insert_default().insert(app.pid) {
        return;
    }
    let end = Instant::now() + Duration::from_millis(2600);
    while Instant::now() < end && !ready() {
        std::thread::sleep(Duration::from_millis(50));
    }
}
/// The page says its own address, which is surer than the bar where the user may be writing.
pub fn page(app: &App) -> Option<Page> {
    let row = area(app).map(|page| page.row());
    let url = row.as_ref().and_then(|r| r.value.clone()).filter(|v| v.contains("://")).unwrap_or_default();
    let title = row.map(|r| r.name).filter(|n| !n.is_empty()).or_else(|| eye::window(app).map(eye::title)).unwrap_or_default();
    (!url.is_empty() || !title.is_empty()).then_some(Page { url, title })
}
pub fn read(app: &App, limit: usize) -> String {
    let Some(page) = area(app) else { return String::new() };
    // SAFETY: each thing is asked to what the one before gave.
    unsafe {
        let text = page
            .0
            .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
            .and_then(|t| t.DocumentRange())
            .and_then(|all| all.GetText(limit.min(i32::MAX as usize) as i32));
        text.map(|t| t.to_string()).unwrap_or_default()
    }
}
