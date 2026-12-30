//! What the rules need from the system, and nothing else. `mac` and `win` answer it; the tests answer it with a pretend one.
use crate::keys::Chord;
use serde_json::Value;
use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Places count from the top left corner of the first screen: in points on the Mac, in real pixels on Windows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f64 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }
    pub fn middle(&self) -> Point {
        Point { x: self.x + self.w / 2.0, y: self.y + self.h / 2.0 }
    }
    pub fn area(&self) -> f64 {
        self.w * self.h
    }
    pub fn grown(&self, dx: f64, dy: f64) -> Self {
        Self::new(self.x - dx, self.y - dy, self.w + 2.0 * dx, self.h + 2.0 * dy)
    }
    pub fn moved(&self, dx: f64, dy: f64) -> Self {
        Self::new(self.x + dx, self.y + dy, self.w, self.h)
    }
    pub fn has(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }
    pub fn meets(&self, other: &Rect) -> bool {
        self.x < other.right() && other.x < self.right() && self.y < other.bottom() && other.y < self.bottom()
    }
    pub fn shared(&self, other: &Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let (w, h) = (self.right().min(other.right()) - x, self.bottom().min(other.bottom()) - y);
        (w > 0.0 && h > 0.0).then(|| Rect::new(x, y, w, h))
    }
    pub fn with(&self, other: &Rect) -> Rect {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Rect::new(x, y, self.right().max(other.right()) - x, self.bottom().max(other.bottom()) - y)
    }
}

/// An app that is running. `id` is what tells it apart: the bundle on the Mac, the name of its program on Windows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    pub pid: u32,
    pub id: String,
    pub name: String,
    pub path: Option<PathBuf>,
    /// Its window in front, on Windows.
    pub handle: u64,
}
/// An app that can be opened, by the names the user may call it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub others: Vec<String>,
    pub path: PathBuf,
}

/// A control of another app, kept as the system gives it.
#[derive(Clone)]
pub struct Node(pub Arc<dyn Any + Send + Sync>);
impl std::fmt::Debug for Node {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Node")
    }
}

/// Something on the screen that can be pointed at. The roles have the names of the Mac on both systems, so the rules are one.
#[derive(Clone, Debug, Default)]
pub struct Spot {
    pub label: String,
    pub rect: Rect,
    pub role: String,
    /// The control itself, when the app describes it.
    pub node: Option<Node>,
    /// The way to an item of a menu that is closed. The place is then the menu in the bar.
    pub path: Vec<String>,
    /// The words of a line that was read in the picture, each with its place.
    pub words: Vec<(String, Rect)>,
}
impl Spot {
    pub fn pressable(&self) -> bool {
        const ROLES: [&str; 16] = [
            "AXButton",
            "AXLink",
            "AXMenuItem",
            "AXMenuBarItem",
            "AXMenuButton",
            "AXPopUpButton",
            "AXCheckBox",
            "AXRadioButton",
            "AXTab",
            "AXDisclosureTriangle",
            "AXTextField",
            "AXTextArea",
            "AXSearchField",
            "AXComboBox",
            "AXSlider",
            "AXSwitch",
        ];
        ROLES.contains(&self.role.as_str())
    }
}
/// Everything about one control, asked in one trip.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub label: String,
    pub role: String,
    pub rect: Option<Rect>,
    /// What it holds. Never filled for a password.
    pub value: Option<String>,
    /// The text chosen in it.
    pub chosen: String,
    /// What a field is for, without what is written in it.
    pub tag: String,
    pub secret: bool,
    pub search: bool,
}
impl Facts {
    /// Where words can be written.
    pub fn writes(&self) -> bool {
        ["AXTextField", "AXTextArea", "AXSearchField", "AXComboBox"].contains(&self.role.as_str())
    }
}
#[derive(Clone, Debug, Default)]
pub struct Win {
    pub title: String,
    pub rect: Rect,
    /// Its number in the system, to take its picture.
    pub number: u64,
    pub node: Option<Node>,
}
/// A picture of a window: four bytes for each pixel, blue first.
#[derive(Clone, Default)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub bytes: Vec<u8>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub url: String,
    pub title: String,
}
/// What the user does with their own hands, counted, so that nothing is missed between two looks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub mouse: Point,
    pub clicks: u32,
    pub escapes: u32,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Copied {
    Nothing,
    /// A password manager marked it as one.
    Secret,
    Text(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Left,
    Right,
    Full,
    Center,
    Minimized,
}
/// Why a window could not be placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuck {
    Lost,
    Minimize,
    Size,
    Move,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grant {
    Accessibility,
    Screen,
}
impl Grant {
    pub const ALL: [Grant; 2] = [Grant::Accessibility, Grant::Screen];
    pub fn name(self) -> &'static str {
        if self == Grant::Accessibility { t!("Accesibilidad") } else { t!("Grabación de pantalla") }
    }
    pub fn why(self) -> &'static str {
        if self == Grant::Accessibility { t!("Para señalar y pulsar en tus apps.") } else { t!("Para ver la ventana que tienes delante.") }
    }
}
/// A file that was found.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub path: PathBuf,
    /// Seconds since 1970.
    pub changed: i64,
    pub bytes: Option<u64>,
    pub title: Option<String>,
    pub by: Option<String>,
    pub album: Option<String>,
    pub seconds: Option<f64>,
}

pub trait Platform: Send + Sync {
    // Permissions of the system.
    fn has(&self, grant: Grant) -> bool;
    /// Asks the system for it. Only after the user pressed the button.
    fn request(&self, _grant: Grant) {}

    // Apps.
    fn front(&self) -> Option<App>;
    /// The ones with windows of their own, Bruh aside.
    fn apps(&self) -> Vec<App>;
    fn alive(&self, app: &App) -> bool;
    fn version(&self, _app: &App) -> String {
        String::new()
    }
    fn installed(&self) -> Vec<Installed>;
    fn launch(&self, app: &Installed) -> bool;
    /// Brings it back to the front.
    fn raise(&self, _app: &App) {}
    /// Asks it to close. The app itself asks about what is not saved.
    fn quit(&self, app: &App) -> bool;
    /// Why nothing can be pressed there, if the system would not let it.
    fn barred(&self, _app: &App) -> Option<String> {
        None
    }

    // What the app tells about its controls.
    fn window(&self, app: &App) -> Option<Win>;
    fn controls(&self, app: &App, unnamed: bool) -> Vec<Spot>;
    fn menus(&self, app: &App) -> Vec<Spot>;
    fn under(&self, app: &App, at: Point) -> Option<Spot>;
    fn facts(&self, node: &Node) -> Option<Facts>;
    /// The ones where one writes, wherever they are in the app.
    fn fields(&self, app: &App) -> Vec<Node> {
        self.controls(app, true).into_iter().filter_map(|s| s.node).filter(|n| self.facts(n).is_some_and(|f| f.writes())).collect()
    }
    /// What is beside a control, where the system can say it without walking the whole window.
    fn around(&self, _node: &Node) -> Vec<Spot> {
        Vec::new()
    }
    fn rect(&self, node: &Node) -> Option<Rect>;
    fn focused(&self, app: &App) -> Option<Node>;
    fn focus(&self, node: &Node);
    /// True when the control said it was pressed.
    fn press(&self, node: &Node) -> bool;
    /// Asks a browser to describe its page, and waits until it begins.
    fn wake(&self, _app: &App) {}
    /// Leaves the browsers as they were.
    fn rest(&self) {}

    // What can be seen.
    fn shown(&self, app: &App) -> Option<Win>;
    fn shoot(&self, window: &Win, limit: usize) -> Option<Picture>;
    fn words(&self, picture: &Picture, place: Rect) -> Vec<Spot>;
    /// The lines written in a picture, or `None` if they could not be looked for: that says nothing of the picture.
    fn lines(&self, picture: &Picture) -> Option<Vec<String>> {
        Some(self.words(picture, Rect::new(0.0, 0.0, 1.0, 1.0)).into_iter().map(|s| s.label).collect())
    }

    // The mouse and the keyboard.
    /// The windows of Bruh that let the mouse through. Without knowing them, a click under one is refused.
    fn ghosts(&self, _windows: &[u64]) {}
    /// Whether a click there would go to that app.
    fn covers(&self, app: &App, at: Point) -> bool;
    /// A real click that leaves the user's pointer where it was.
    fn click(&self, app: &App, at: Point, right: bool, twice: bool) -> bool;
    fn write(&self, app: &App, text: &str) -> bool;
    /// Whether this keyboard has a key for the letter.
    fn writes(&self, _letter: char) -> bool {
        true
    }
    fn keys(&self, app: &App, chord: &Chord) -> bool;
    /// Moves what is under that point, and leaves the pointer where it was.
    fn scroll(&self, app: &App, at: Point, up: bool, distance: f64) -> bool;
    fn input(&self) -> Input;
    fn place(&self, app: &App, place: Place) -> Result<(), Stuck>;
    fn copied(&self) -> Copied;
    fn copy(&self, text: &str) -> bool;

    // The browser.
    fn browser(&self, id: &str) -> bool;
    /// The one the user chose in the system.
    fn standard(&self) -> Option<Installed>;
    fn page(&self, app: &App) -> Option<Page>;
    fn read(&self, app: &App, limit: usize) -> String;
    fn visit(&self, url: &str, app: Option<&Installed>) -> bool;

    // Files and the computer.
    fn open(&self, path: &Path) -> bool;
    fn reveal(&self, path: &Path) -> bool;
    fn panes(&self) -> &'static [(&'static str, &'static str)];
    fn settings(&self, pane: &str) -> bool;
    /// What the index of the system knows. Nothing when there is none that can be asked.
    fn search(&self, _words: &[String], _kind: &str, _days: Option<u32>) -> Vec<Found> {
        Vec::new()
    }
    /// The name, the size and the free space of the disk of the system.
    fn disk(&self) -> Option<(String, u64, u64)>;
    /// What the system itself takes there.
    fn taken(&self) -> u64 {
        0
    }
    fn status(&self) -> Value;
    /// A level from 0 to 100, or a change over the one there is.
    fn volume(&self, level: Option<u8>, change: i32) -> bool;
    /// The brightness of the built-in screen, from 0 to 100. False where it cannot be changed.
    fn set_brightness(&self, _level: u8) -> bool { false }
    fn dark_mode(&self, _on: bool) -> bool { false }
    fn lock(&self) -> bool;
}
