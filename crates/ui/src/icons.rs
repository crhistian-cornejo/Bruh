//! Global icon system for Bruh on macOS and Windows, powered by Phosphor Icons (`phosphor-svgs`, MIT).
//! Every UI icon shares one normalized 256×256 optical grid across platforms and switches live between Regular and Duotone.
mod alive;
mod ways;
pub use alive::LONG;
use gpui::{prelude::*, *};
use std::{borrow::Cow, cell::Cell, f32::consts::{FRAC_PI_2, FRAC_PI_3, FRAC_PI_4, PI, TAU}, sync::atomic::{AtomicU8, Ordering}};

/// Global icon style chosen by the user in Settings → General → Appearance.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Style {
    #[default]
    Regular,
    Duotone,
}
impl Style {
    pub fn key(self) -> &'static str {
        match self {
            Style::Regular => "regular",
            Style::Duotone => "duotone",
        }
    }
    pub fn from_key(key: &str) -> Style {
        if key == "duotone" { Style::Duotone } else { Style::Regular }
    }
}

static STYLE: AtomicU8 = AtomicU8::new(0);
pub fn style() -> Style {
    if STYLE.load(Ordering::Relaxed) == 1 { Style::Duotone } else { Style::Regular }
}
pub fn set_style(next: Style) {
    STYLE.store(if next == Style::Duotone { 1 } else { 0 }, Ordering::Relaxed);
}

/// Specific Phosphor stroke/fill weight.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weight { Regular, Duotone, Bold, Fill, Light }
impl Weight {
    fn tag(self) -> &'static str {
        match self {
            Weight::Regular => "regular",
            Weight::Duotone => "duotone",
            Weight::Bold => "bold",
            Weight::Fill => "fill",
            Weight::Light => "light",
        }
    }
    fn from_tag(tag: &str) -> Option<Weight> {
        match tag {
            "regular" => Some(Weight::Regular),
            "duotone" => Some(Weight::Duotone),
            "bold" => Some(Weight::Bold),
            "fill" => Some(Weight::Fill),
            "light" | "ultralight" => Some(Weight::Light),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
struct Pack {
    regular: &'static str,
    duotone: &'static str,
    bold: &'static str,
    fill: &'static str,
    light: Option<&'static str>,
}
impl Pack {
    fn get(self, w: Weight) -> &'static str {
        match w {
            Weight::Regular => self.regular,
            Weight::Duotone => self.duotone,
            Weight::Bold => self.bold,
            Weight::Fill => self.fill,
            Weight::Light => self.light.unwrap_or(self.regular),
        }
    }
}

// Product design rule 4.2a: rounded collapsed-sidebar icons matching Phosphor's 256×256 grid and 16px stroke
// without the sharp 8px outer corners of stock `sidebar-simple`.
const PANEL_LEFT: Pack = Pack {
    regular: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" fill="none"><rect x="32" y="48" width="192" height="160" rx="30" stroke="currentColor" stroke-width="16"/><line x1="92" y1="48" x2="92" y2="208" stroke="currentColor" stroke-width="16"/></svg>"#,
    duotone: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" fill="none"><path d="M92,48H62A30,30,0,0,0,32,78V178a30,30,0,0,0,30,30H92Z" fill="currentColor" opacity="0.2"/><rect x="32" y="48" width="192" height="160" rx="30" stroke="currentColor" stroke-width="16"/><line x1="92" y1="48" x2="92" y2="208" stroke="currentColor" stroke-width="16"/></svg>"#,
    bold: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" fill="none"><rect x="32" y="48" width="192" height="160" rx="30" stroke="currentColor" stroke-width="22"/><line x1="92" y1="48" x2="92" y2="208" stroke="currentColor" stroke-width="22"/></svg>"#,
    fill: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" fill="none"><path d="M92,48H62A30,30,0,0,0,32,78V178a30,30,0,0,0,30,30H92Z" fill="currentColor"/><rect x="32" y="48" width="192" height="160" rx="30" stroke="currentColor" stroke-width="16"/></svg>"#,
    light: None,
};
const PANEL_RIGHT: Pack = Pack {
    regular: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" fill="none"><rect x="32" y="48" width="192" height="160" rx="30" stroke="currentColor" stroke-width="16"/><line x1="164" y1="48" x2="164" y2="208" stroke="currentColor" stroke-width="16"/></svg>"#,
    duotone: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" fill="none"><path d="M164,48h30a30,30,0,0,1,30,30V178a30,30,0,0,1-30,30H164Z" fill="currentColor" opacity="0.2"/><rect x="32" y="48" width="192" height="160" rx="30" stroke="currentColor" stroke-width="16"/><line x1="164" y1="48" x2="164" y2="208" stroke="currentColor" stroke-width="16"/></svg>"#,
    bold: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" fill="none"><rect x="32" y="48" width="192" height="160" rx="30" stroke="currentColor" stroke-width="22"/><line x1="164" y1="48" x2="164" y2="208" stroke="currentColor" stroke-width="22"/></svg>"#,
    fill: r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" fill="none"><path d="M164,48h30a30,30,0,0,1,30,30V178a30,30,0,0,1-30,30H164Z" fill="currentColor"/><rect x="32" y="48" width="192" height="160" rx="30" stroke="currentColor" stroke-width="16"/></svg>"#,
    light: None,
};

macro_rules! ph {
    ($id:ident) => {
        Pack {
            regular: phosphor_svgs::style::regular::$id,
            duotone: phosphor_svgs::style::duotone::$id,
            bold: phosphor_svgs::style::bold::$id,
            fill: phosphor_svgs::style::fill::$id,
            light: None,
        }
    };
    ($id:ident, light) => {
        Pack {
            regular: phosphor_svgs::style::regular::$id,
            duotone: phosphor_svgs::style::duotone::$id,
            bold: phosphor_svgs::style::bold::$id,
            fill: phosphor_svgs::style::fill::$id,
            light: Some(phosphor_svgs::style::light::$id),
        }
    };
}

struct Entry {
    key: &'static str,
    pack: Pack,
    /// Small directional glyphs and marks stay crisp at bold weight.
    bold: bool,
    /// Semantic solid marks (play, stop, star, pinned) use fill in Regular mode.
    filled: bool,
    aliases: &'static [&'static str],
}

const fn entry(key: &'static str, pack: Pack, bold: bool, filled: bool, aliases: &'static [&'static str]) -> Entry {
    Entry { key, pack, bold, filled, aliases }
}

/// Complete icon catalog. Lookup accepts canonical names, historical SF Symbol names, and composer names.
#[rustfmt::skip]
const ALL: &[Entry] = &[
    // Navigation, arrows, chevrons, checks, crosses
    entry("arrow-down", ph!(ARROW_DOWN), false, false, &["arrow.down"]),
    entry("arrow-down-right", ph!(ARROW_DOWN_RIGHT), false, false, &["arrow.down.right"]),
    entry("arrow-left-right", ph!(ARROWS_LEFT_RIGHT), false, false, &["arrow.left.and.right", "arrow.left.arrow.right"]),
    entry("arrow-left", ph!(ARROW_LEFT), false, false, &["arrow.left"]),
    entry("arrow-right", ph!(ARROW_RIGHT), false, false, &["arrow.right"]),
    entry("arrow-right-to-line", ph!(ARROW_LINE_RIGHT), false, false, &["arrow.right.to.line"]),
    entry("arrow-up", ph!(ARROW_UP), true, false, &["arrow.up", "arrow"]),
    entry("arrow-up-right", ph!(ARROW_UP_RIGHT), true, false, &["arrow.up.right"]),
    entry("checks", ph!(CHECKS), false, false, &[]),
    entry("check", ph!(CHECK), true, false, &["checkmark"]),
    entry("chevron-down", ph!(CARET_DOWN), true, false, &["chevron.down", "chevron"]),
    entry("chevron-left", ph!(CARET_LEFT), true, false, &["chevron.left"]),
    entry("chevron-right", ph!(CARET_RIGHT), true, false, &["chevron.right"]),
    entry("chevron-up", ph!(CARET_UP), true, false, &["chevron.up"]),
    entry("chevrons-up-down", ph!(CARET_UP_DOWN), true, false, &["chevron.up.chevron.down", "rectangle.expand.vertical"]),
    entry("corner-down-left", ph!(ARROW_ELBOW_DOWN_LEFT), false, false, &["arrow.turn.down.left"]),
    entry("corner-down-right", ph!(ARROW_ELBOW_DOWN_RIGHT), false, false, &["arrow.turn.down.right"]),
    entry("corner-up-right", ph!(ARROW_ELBOW_UP_RIGHT), false, false, &["arrow.turn.up.right"]),
    entry("external-link", ph!(ARROW_SQUARE_OUT), false, false, &["arrow.up.forward.app"]),
    entry("fold-vertical", ph!(ARROWS_IN_LINE_VERTICAL), false, false, &["rectangle.compress.vertical"]),
    entry("maximize-2", ph!(ARROWS_OUT_SIMPLE), false, false, &["arrow.up.left.and.arrow.down.right"]),
    entry("minimize-2", ph!(ARROWS_IN_SIMPLE), false, false, &["arrow.down.right.and.arrow.up.left"]),
    entry("minus", ph!(MINUS), true, false, &[]),
    entry("move", ph!(ARROWS_OUT_CARDINAL), false, false, &["arrow.up.and.down.and.arrow.left.and.right"]),
    entry("plus", ph!(PLUS), false, false, &[]),
    entry("redo-2", ph!(ARROW_U_UP_RIGHT), false, false, &["arrow.uturn.forward"]),
    entry("refresh-cw", ph!(ARROWS_CLOCKWISE), false, false, &["arrow.triangle.2.circlepath"]),
    entry("repeat", ph!(REPEAT), false, false, &[]),
    entry("reply", ph!(ARROW_BEND_UP_LEFT), false, false, &["arrowshape.turn.up.left"]),
    entry("rotate-ccw", ph!(ARROW_COUNTER_CLOCKWISE), false, false, &["arrow.counterclockwise", "rotate.left"]),
    entry("rotate-ccw-clock", ph!(CLOCK_COUNTER_CLOCKWISE), false, false, &["clock.arrow.circlepath"]),
    entry("rotate-cw", ph!(ARROW_CLOCKWISE), false, false, &["arrow.clockwise", "rotate.right"]),
    entry("shuffle", ph!(SHUFFLE), false, false, &[]),
    entry("undo", ph!(ARROW_U_UP_LEFT), false, false, &["arrow.uturn.backward"]),
    entry("undo-2", ph!(ARROW_ARC_LEFT), false, false, &[]),
    entry("unfold-vertical", ph!(ARROWS_OUT_LINE_VERTICAL), false, false, &["arrow.up.and.line.horizontal.and.arrow.down"]),
    entry("x", ph!(X), true, false, &["xmark"]),

    // Panels, layout, windows
    entry("panel-left", PANEL_LEFT, false, false, &["sidebar.left"]),
    entry("panel-right", PANEL_RIGHT, false, false, &["sidebar.right", "rectangle.righthalf.inset.filled.arrow.right"]),
    entry("panel-bottom", ph!(SQUARE_HALF_BOTTOM), false, false, &["rectangle.bottomhalf.inset.filled"]),
    // Where a second thread goes: the solid drawing paints that half of the window.
    entry("split-right", ph!(SQUARE_HALF), false, true, &[]),
    entry("split-bottom", ph!(SQUARE_HALF_BOTTOM), false, true, &[]),
    entry("panel-top", ph!(LAYOUT), false, false, &["rectangle.tophalf.inset.filled"]),
    entry("app-window", ph!(APP_WINDOW), false, false, &["macwindow", "app.dashed"]),
    entry("columns-2", ph!(COLUMNS), false, false, &["rectangle.split.2x1"]),
    entry("columns-3", ph!(COLUMNS_PLUS_RIGHT), false, false, &["rectangle.split.3x1"]),
    entry("layout-grid", ph!(SQUARES_FOUR), false, false, &["layout-dashboard", "square.grid.2x2"]),
    entry("layout-list", ph!(ROWS), false, false, &["list.bullet.rectangle"]),
    entry("layers", ph!(STACK), false, false, &["square.2.layers.3d", "square.2.layers.3d.fill"]),
    entry("menu", ph!(LIST), false, false, &["line.3.horizontal"]),
    entry("monitor", ph!(MONITOR), false, false, &["display"]),
    entry("laptop", ph!(LAPTOP), false, false, &["laptopcomputer"]),
    entry("devices", ph!(DEVICES), false, false, &[]),
    entry("monitor-dot", ph!(MONITOR_PLAY), false, false, &["macwindow.badge.plus"]),
    entry("ratio", ph!(CORNERS_OUT), false, false, &["aspectratio"]),

    // Files, folders, editing, code, git, charts
    entry("archive", ph!(ARCHIVE), false, false, &["archivebox"]),
    entry("book-open", ph!(BOOK_OPEN), false, false, &["book"]),
    entry("bookmark", ph!(BOOKMARK_SIMPLE), false, false, &[]),
    entry("chart-column", ph!(CHART_BAR), false, false, &["chart.bar"]),
    entry("chart-line", ph!(CHART_LINE), false, false, &["chart.xyaxis.line"]),
    entry("clipboard", ph!(CLIPBOARD), false, false, &["doc.on.clipboard"]),
    entry("clipboard-list", ph!(CLIPBOARD_TEXT), false, false, &["list.bullet.clipboard"]),
    entry("code", ph!(CODE), false, false, &["chevron.left.forwardslash.chevron.right"]),
    entry("copy", ph!(COPY), false, false, &["doc.on.doc", "square.on.square"]),
    entry("diff", ph!(PLUS_MINUS), false, false, &["plus.forwardslash.minus"]),
    entry("file", ph!(FILE), false, false, &["doc"]),
    entry("file-archive", ph!(FILE_ZIP), false, false, &["doc.zipper"]),
    entry("file-code", ph!(FILE_CODE), false, false, &[]),
    entry("file-diff", ph!(GIT_DIFF), false, false, &[]),
    entry("file-music", ph!(FILE_AUDIO), false, false, &[]),
    entry("file-plus", ph!(FILE_PLUS), false, false, &["doc.badge.plus"]),
    entry("file-spreadsheet", ph!(FILE_XLS), false, false, &[]),
    entry("file-text", ph!(FILE_TEXT), false, false, &["doc.text"]),
    entry("file-video-camera", ph!(FILE_VIDEO), false, false, &[]),
    entry("files", ph!(FILES), false, false, &[]),
    entry("flask", ph!(FLASK), false, false, &[]),
    entry("folder", ph!(FOLDER_SIMPLE), false, false, &[]),
    entry("folder-fill", ph!(FOLDER_SIMPLE), false, true, &[]),
    entry("folder-open", ph!(FOLDER_OPEN), false, false, &[]),
    entry("folder-dashed", ph!(FOLDER_SIMPLE_DASHED), false, false, &[]),
    entry("folders", ph!(FOLDERS), false, false, &[]),
    entry("folder-plus", ph!(FOLDER_SIMPLE_PLUS), false, false, &["folder.badge.plus"]),
    entry("folder-search", ph!(FILE_MAGNIFYING_GLASS), false, false, &["questionmark.folder"]),
    entry("git-branch", ph!(GIT_BRANCH), false, false, &["arrow.triangle.branch", "branch"]),
    entry("git-branch-plus", ph!(TREE_STRUCTURE), false, false, &[]),
    entry("git-fork", ph!(GIT_FORK), false, false, &[]),
    entry("git-merge", ph!(GIT_MERGE), false, false, &["arrow.triangle.merge"]),
    entry("git-pull-request", ph!(GIT_PULL_REQUEST), false, false, &["arrow.triangle.pull"]),
    entry("hash", ph!(HASH), false, false, &["number"]),
    entry("inbox", ph!(TRAY), false, false, &["tray"]),
    entry("link", ph!(LINK), false, false, &[]),
    entry("list", ph!(LIST_BULLETS), false, false, &["list.bullet"]),
    entry("list-filter", ph!(FUNNEL_SIMPLE), false, false, &["line.3.horizontal.decrease"]),
    entry("list-checks", ph!(LIST_CHECKS), false, false, &["checklist"]),
    entry("newspaper", ph!(NEWSPAPER), false, false, &["doc.richtext"]),
    entry("paperclip", ph!(PAPERCLIP), false, false, &[]),
    entry("pencil", ph!(PENCIL_SIMPLE), false, false, &[]),
    entry("save", ph!(FLOPPY_DISK), false, false, &["square.and.arrow.down"]),
    entry("scissors", ph!(SCISSORS), false, false, &[]),
    entry("square-pen", ph!(NOTE_PENCIL), false, false, &["square.and.pencil"]),
    entry("presentation", ph!(PRESENTATION_CHART), false, false, &[]),
    entry("table", ph!(TABLE), false, false, &["sheet", "tablecells"]),
    entry("tag", ph!(TAG), false, false, &[]),
    entry("terminal", ph!(TERMINAL_WINDOW), false, false, &["square-terminal"]),
    entry("text-align-start", ph!(TEXT_ALIGN_LEFT), false, false, &["text.alignleft"]),
    entry("lyrics", ph!(MICROPHONE_STAGE), false, false, &[]),
    entry("at-sign", ph!(AT), false, false, &[]),
    entry("text-quote", ph!(QUOTES), false, false, &["quote", "text.quote"]),
    entry("text-wrap", ph!(ARROW_U_DOWN_LEFT), false, false, &[]),
    entry("toolbox", ph!(TOOLBOX), false, false, &[]),
    entry("trash", ph!(TRASH), false, false, &[]),
    entry("type", ph!(TEXT_AA), false, false, &["textformat"]),

    // Chat, users, communication
    entry("bell-dot", ph!(BELL_RINGING), false, false, &["bell.badge"]),
    entry("circle-user-round", ph!(USER_CIRCLE), false, false, &["person.crop.circle"]),
    entry("face-slightly-smiling", ph!(SMILEY), false, false, &["face.smiling", "face-full"]),
    entry("mail", ph!(ENVELOPE_SIMPLE), false, false, &["envelope"]),
    entry("megaphone", ph!(MEGAPHONE_SIMPLE), false, false, &[]),
    entry("message-circle", ph!(CHAT_TEARDROP), false, false, &["bubble.left"]),
    entry("message-circle-fill", ph!(CHAT_TEARDROP), false, true, &["bubble.left.fill"]),
    entry("message-circle-more", ph!(CHAT_TEARDROP_DOTS), false, false, &["ellipsis.bubble", "message.badge"]),
    entry("message-circle-question-mark", ph!(QUESTION), false, false, &["questionmark.bubble", "circle-question-mark"]),
    entry("message-square", ph!(CHAT_TEARDROP_TEXT), false, false, &["text.bubble", "message-square-plus", "plus.bubble.fill", "message-square-text", "text.bubble.fill"]),
    entry("messages-square", ph!(CHATS_TEARDROP), false, false, &["bubble.left.and.bubble.right"]),
    entry("phone", ph!(PHONE), false, false, &["phone.fill"]),
    entry("send", ph!(PAPER_PLANE_TILT), false, false, &["paperplane.fill"]),
    entry("share", ph!(EXPORT), false, false, &["square.and.arrow.up"]),
    entry("square-user", ph!(USER_SQUARE), false, false, &["person.crop.square"]),
    entry("user", ph!(USER), false, false, &["person.fill"]),
    entry("user-round-plus", ph!(USER_PLUS), false, false, &["person.crop.circle.badge.plus"]),
    entry("users", ph!(USERS), false, false, &["person.2", "bot"]),

    // Audio, media, voice, video, camera
    entry("activity", ph!(PULSE), false, false, &["waveform.path.ecg"]),
    entry("audio-lines", ph!(WAVEFORM), false, false, &["waveform", "wave", "audio-waveform"]),
    entry("camera", ph!(CAMERA), false, false, &["camera.viewfinder"]),
    entry("clapperboard", ph!(FILM_SLATE), false, false, &["film.stack"]),
    entry("disc", ph!(VINYL_RECORD), false, false, &["opticaldisc"]),
    entry("ear", ph!(EAR), false, false, &[]),
    entry("film", ph!(FILM_STRIP), false, false, &[]),
    entry("image", ph!(IMAGE), false, false, &["photo"]),
    entry("list-music", ph!(PLAYLIST), false, false, &["music.note.list"]),
    entry("mic", ph!(MICROPHONE), false, false, &["mic.fill", "mic-fill"]),
    entry("mic-off", ph!(MICROPHONE_SLASH), false, false, &["mic.slash.fill"]),
    entry("music", ph!(MUSIC_NOTES), false, false, &["music.note"]),
    entry("pause", ph!(PAUSE), false, true, &["pause.fill"]),
    entry("play", ph!(PLAY), false, true, &["play.fill"]),
    entry("rewind", ph!(REWIND), false, true, &["backward.fill"]),
    entry("skip-back", ph!(SKIP_BACK), false, true, &[]),
    entry("skip-forward", ph!(SKIP_FORWARD), false, true, &["forward.fill"]),
    entry("tv", ph!(TELEVISION), false, false, &["sparkles.tv"]),
    entry("video", ph!(VIDEO_CAMERA), false, false, &["video.fill"]),
    entry("volume", ph!(SPEAKER_NONE), false, false, &["speaker.fill"]),
    entry("volume-1", ph!(SPEAKER_LOW), false, false, &["speaker.wave.1.fill"]),
    entry("volume-2", ph!(SPEAKER_HIGH), false, false, &["speaker.wave.2.fill", "volume-3", "speaker.wave.3.fill"]),
    entry("volume-x", ph!(SPEAKER_SLASH), false, false, &["speaker.slash.fill"]),

    // Status, circles, squares, alerts, controls
    entry("ban", ph!(PROHIBIT), false, false, &["circle.slash"]),
    entry("circle", ph!(CIRCLE), false, false, &[]),
    entry("circle-alert", ph!(WARNING_CIRCLE), false, false, &["exclamationmark.circle.fill"]),
    entry("circle-check", ph!(CHECK_CIRCLE), false, false, &["checkmark.circle.fill"]),
    entry("circle-dashed", ph!(CIRCLE_DASHED), false, false, &["circle.dashed", "circle-dot-dashed", "circle.dotted"]),
    entry("circle-dot", ph!(RECORD), false, false, &["largecircle.fill.circle"]),
    entry("circle-minus", ph!(MINUS_CIRCLE), false, false, &["minus.circle.fill"]),
    entry("circle-plus", ph!(PLUS_CIRCLE), false, false, &["plus.circle"]),
    entry("circle-plus-fill", ph!(PLUS_CIRCLE), false, true, &["plus.circle.fill"]),
    entry("circle-stop", ph!(STOP_CIRCLE), false, false, &["stop.circle"]),
    entry("circle-x", ph!(X_CIRCLE), false, false, &["xmark.circle.fill"]),
    entry("contrast", ph!(CIRCLE_HALF), false, false, &["circle.lefthalf.filled"]),
    entry("ellipsis", ph!(DOTS_THREE), false, false, &[]),
    entry("info", ph!(INFO), false, false, &["info.circle"]),
    entry("loader-circle", ph!(SPINNER_GAP), false, false, &[]),
    entry("square", ph!(SQUARE), false, false, &[]),
    entry("square-check", ph!(CHECK_SQUARE), false, false, &["checkmark.square.fill"]),
    entry("square-dashed", ph!(SELECTION), false, false, &["rectangle.dashed.badge.record"]),
    entry("square-stack", ph!(STACK_SIMPLE), false, false, &["square.on.square.dashed"]),
    entry("square-stop", ph!(STOP), false, true, &["stop.circle.fill", "stop.fill", "stop"]),
    entry("triangle-alert", ph!(WARNING), false, false, &["exclamationmark.triangle"]),

    // Tools, settings, permissions, intelligence, devices
    entry("brain", ph!(BRAIN), false, false, &[]),
    entry("calendar", ph!(CALENDAR_BLANK), false, false, &[]),
    entry("calendar-clock", ph!(CLOCK_COUNTDOWN), false, false, &[]),
    entry("clock", ph!(CLOCK), false, false, &[]),
    entry("cloud", ph!(CLOUD), false, false, &["icloud.fill"]),
    entry("command", ph!(COMMAND), false, false, &[]),
    entry("compass", ph!(COMPASS), false, false, &["safari"]),
    entry("cpu", ph!(CPU), false, false, &[]),
    entry("credit-card", ph!(CREDIT_CARD), false, false, &[]),
    entry("droplet", ph!(DROP_HALF_BOTTOM), false, false, &["drop.halffull"]),
    entry("eye", ph!(EYE), false, false, &["eye.fill"]),
    entry("gauge", ph!(GAUGE), false, false, &["gauge.with.dots.needle.50percent"]),
    entry("glasses", ph!(EYEGLASSES), false, false, &[]),
    entry("globe", ph!(GLOBE), false, false, &[]),
    entry("hand", ph!(HAND_PALM), false, false, &["hand.raised", "hand.raised.fill"]),
    entry("heart", ph!(HEART), false, true, &["heart.fill"]),
    entry("hourglass", ph!(HOURGLASS), false, false, &[]),
    entry("house", ph!(HOUSE), false, false, &[]),
    entry("ipad", ph!(DEVICE_TABLET, light), false, false, &[]),
    entry("iphone-slash", ph!(DEVICE_MOBILE_SLASH), false, false, &["iphone.slash"]),
    entry("key", ph!(KEY), false, false, &[]),
    entry("languages", ph!(TRANSLATE), false, false, &["character.bubble"]),
    entry("lock", ph!(LOCK_KEY), false, false, &["lock.fill"]),
    entry("lock-open", ph!(LOCK_KEY_OPEN), false, false, &["lock.open.fill"]),
    entry("mountain", ph!(MOUNTAINS), false, false, &["mountain.2.fill"]),
    entry("mouse-pointer-2", ph!(CURSOR), false, false, &["cursorarrow"]),
    entry("network", ph!(GRAPH), false, false, &[]),
    entry("palette", ph!(PALETTE), false, false, &["paintbrush"]),
    entry("pin", ph!(PUSH_PIN), false, false, &[]),
    entry("pin-fill", ph!(PUSH_PIN), false, true, &["pin.fill"]),
    entry("pin-off", ph!(PUSH_PIN_SLASH), false, false, &["pin.slash"]),
    entry("pointer", ph!(HAND_TAP), false, false, &["hand.tap"]),
    entry("plug", ph!(PLUG), false, false, &[]),
    entry("power", ph!(POWER), false, false, &[]),
    entry("puzzle", ph!(PUZZLE_PIECE), false, false, &["puzzlepiece.extension"]),
    entry("binoculars", ph!(BINOCULARS), false, false, &[]),
    entry("search", ph!(MAGNIFYING_GLASS), false, false, &["magnifyingglass"]),
    entry("settings", ph!(GEAR_SIX), false, false, &["gearshape"]),
    entry("shapes", ph!(SHAPES), false, false, &["square.on.circle", "canvas"]),
    entry("shield", ph!(SHIELD), false, false, &[]),
    entry("shield-alert", ph!(SHIELD_WARNING), false, false, &["exclamationmark.shield"]),
    entry("shield-check", ph!(SHIELD_CHECK), false, false, &["checkmark.shield"]),
    entry("sliders-horizontal", ph!(SLIDERS_HORIZONTAL), false, false, &["slider.horizontal.3", "settings-2"]),
    entry("smartphone", ph!(DEVICE_MOBILE, light), false, false, &["iphone"]),
    entry("sparkles", ph!(SPARKLE), false, false, &["sparkle"]),
    entry("square-mouse-pointer", ph!(CURSOR_CLICK), false, false, &["cursorarrow.rays", "mouse-pointer-click", "cursorarrow.click.2"]),
    entry("star", ph!(STAR), false, true, &["star.fill"]),
    entry("target", ph!(TARGET), false, false, &["goal"]),
    entry("timer", ph!(TIMER), false, false, &[]),
    entry("wand-sparkles", ph!(MAGIC_WAND), false, false, &["wand.and.sparkles"]),
    entry("workflow", ph!(FLOW_ARROW), false, false, &["square.stack.3d.up.fill"]),
    entry("wrench", ph!(WRENCH), false, false, &["wrench.and.screwdriver", "hammer"]),
    entry("zap", ph!(LIGHTNING), false, false, &["bolt.fill", "bolt"]),
    entry("keyboard", ph!(KEYBOARD), false, false, &[]),
    entry("scales", ph!(SCALES), false, false, &[]),
    entry("seal-check", ph!(SEAL_CHECK), false, false, &["checkmark.seal"]),
    entry("sun", ph!(SUN), false, false, &[]),
    entry("zoom-out", ph!(MAGNIFYING_GLASS_MINUS), false, false, &["minus.magnifyingglass"]),
    entry("zoom-in", ph!(MAGNIFYING_GLASS_PLUS), false, false, &["plus.magnifyingglass"]),

    entry("eye-off", ph!(EYE_SLASH), false, false, &["eye.slash"]),
    entry("frame-corners", ph!(FRAME_CORNERS), false, false, &[]),
    entry("align-left", ph!(ALIGN_LEFT), false, false, &[]),
    entry("align-center-horizontal", ph!(ALIGN_CENTER_HORIZONTAL), false, false, &[]),
    entry("align-right", ph!(ALIGN_RIGHT), false, false, &[]),
    entry("align-top", ph!(ALIGN_TOP), false, false, &[]),
    entry("align-center-vertical", ph!(ALIGN_CENTER_VERTICAL), false, false, &[]),
    entry("align-bottom", ph!(ALIGN_BOTTOM), false, false, &[]),
    entry("distribute-horizontal", ph!(SQUARE_SPLIT_HORIZONTAL), false, false, &[]),
    entry("distribute-vertical", ph!(SQUARE_SPLIT_VERTICAL), false, false, &[]),

    // Places & travel
    entry("bed", ph!(BED), false, false, &["bed.double"]),
    entry("building-2", ph!(BUILDINGS), false, false, &["building.2"]),
    entry("car", ph!(CAR), false, false, &["car.fill"]),
    entry("coffee", ph!(COFFEE), false, false, &["cup.and.saucer"]),
    entry("footprints", ph!(PERSON_SIMPLE_WALK), false, false, &["figure.walk"]),
    entry("heart-pulse", ph!(FIRST_AID_KIT), false, false, &["cross.case"]),
    entry("landmark", ph!(BANK), false, false, &["building.columns"]),
    entry("map-pin", ph!(MAP_PIN), false, false, &["mappin.and.ellipse", "mappin"]),
    entry("route", ph!(PATH), false, false, &["arrow.triangle.turn.up.right.diamond"]),
    entry("shopping-bag", ph!(SHOPPING_BAG), false, false, &["bag"]),
    entry("tram-front", ph!(TRAM), false, false, &["tram"]),
    entry("trees", ph!(TREE), false, false, &["tree"]),
    entry("umbrella", ph!(UMBRELLA), false, false, &["beach.umbrella"]),
    entry("utensils", ph!(FORK_KNIFE), false, false, &["fork.knife"]),
    entry("wine", ph!(WINE), false, false, &["wineglass"]),
];

fn lookup(raw: &str) -> Option<&'static Entry> {
    let name = raw.strip_prefix("sf:").unwrap_or(raw);
    ALL.iter().find(|e| e.key == name || e.aliases.contains(&name))
}

/// Signs made only of strokes: there is no body to tint, and the Duotone of Phosphor puts a gray square behind them or closes their
/// arrow heads. In Duotone they stay as they are in Regular.
const STROKES: &[&str] = &[
    "arrow-down", "arrow-down-right", "arrow-left", "arrow-left-right", "arrow-right", "arrow-right-to-line", "corner-down-left", "corner-down-right", "corner-up-right", "fold-vertical", "unfold-vertical",
    "maximize-2", "minimize-2", "minus", "move", "plus", "redo-2", "undo", "undo-2", "refresh-cw", "rotate-ccw", "rotate-cw", "repeat", "reply", "shuffle", "text-wrap",
    "menu", "list", "list-checks", "text-align-start", "code", "diff", "hash", "ratio", "ellipsis", "loader-circle", "power", "activity",
    "audio-lines", "chart-line", "command",
];

/// How much each drawing is grown inside its box so that all look the same size. Phosphor draws most of them 208 to 232 wide on its
/// grid of 256; a bare sign is smaller and a few that are very wide or tall are larger. The box, and so the layout, does not change.
fn optical(key: &str) -> f32 {
    match key {
        "ellipsis" => 1.3,
        "arrow-down-right" => 1.25,
        "arrow-up-right" => 1.2,
        "x" => 1.12,
        "plus" => 1.08,
        "maximize-2" | "minimize-2" | "ratio" | "arrow-left-right" => 1.15,
        "layout-grid" | "panel-bottom" | "split-right" | "split-bottom" | "command" => 1.1,
        "zap" | "tram-front" | "fold-vertical" | "unfold-vertical" | "users" => 0.94,
        "mountain" => 0.9,
        _ => 1.0,
    }
}

fn active_weight(entry: &Entry, bold: Option<bool>, weight: Option<Weight>) -> Weight {
    if let Some(w) = weight { return w; }
    if let Some(true) = bold { return Weight::Bold; }
    if entry.bold && bold != Some(false) { return Weight::Bold; }
    if entry.filled && (style() == Style::Regular || entry.key == "square-stop") { return Weight::Fill; }
    match style() {
        Style::Regular => Weight::Regular,
        // The Duotone of a cross or an arrow is a square or a triangle behind it.
        Style::Duotone if entry.bold || STROKES.contains(&entry.key) => Weight::Regular,
        Style::Duotone => Weight::Duotone,
    }
}

/// Asset path of an icon in the active global style, for callers that paint SVGs directly (`paint_svg`).
pub fn path(name: &str) -> SharedString {
    match lookup(name) {
        Some(e) => format!("ph/{}/{}.svg", active_weight(e, None, None).tag(), e.key).into(),
        None => format!("icons/{}.svg", name.strip_prefix("sf:").unwrap_or(name)).into(),
    }
}

/// What an icon does under the pointer, `(dx, dy)` in points and a turn in radians, `t` of the way there. Only what moves in life
/// moves here, and as it does: a gear turns, an arrow goes where it points, a bell swings. The rest stays still; nothing beats.
/// The turns end where the drawing looks the same, so no icon is left crooked, but for the things one tilts to use.
fn gesture(key: &str, t: f32) -> (f32, f32, f32) {
    match key {
        "settings" => (0.0, 0.0, t * FRAC_PI_3),
        // Eight rays.
        "sun" => (0.0, 0.0, t * FRAC_PI_4),
        "plus" | "x" => (0.0, 0.0, t * FRAC_PI_2),
        "refresh-cw" | "disc" | "repeat" | "hourglass" => (0.0, 0.0, t * PI),
        "rotate-cw" => (0.0, 0.0, t * TAU),
        "rotate-ccw" | "rotate-ccw-clock" => (0.0, 0.0, -t * TAU),
        "arrow-left" | "chevron-left" | "undo" | "undo-2" | "reply" => (-1.5 * t, 0.0, 0.0),
        "chevron-right" | "redo-2" | "skip-forward" | "corner-down-right" | "arrow-right" | "arrow-right-to-line" => (1.5 * t, 0.0, 0.0),
        "skip-back" => (-1.5 * t, 0.0, 0.0),
        // The board is lifted on its legs.
        "chevron-up" | "arrow-up" | "share" | "presentation" => (0.0, -1.5 * t, 0.0),
        "chevron-down" | "arrow-down" | "save" => (0.0, 1.5 * t, 0.0),
        "external-link" | "arrow-up-right" | "send" => (1.2 * t, -1.2 * t, 0.0),
        "square-pen" | "pencil" => (0.0, 0.0, -t * 0.2),
        "trash" => (0.0, 0.0, t * 0.2),
        "pin" | "pin-fill" | "pin-off" => (0.0, 0.0, -t * 0.3),
        // Solid, it has no line for a light to go along: it is picked up a little.
        "folder-fill" => (0.0, -1.2 * t, 0.0),
        "hand" => (0.0, 0.0, t * 0.24),
        "scales" | "frame-corners" | "eye-off" => (0.0, 0.0, t * 0.14),
        // Each goes to where it will send the pieces.
        "align-left" => (-1.5 * t, 0.0, 0.0),
        "align-right" | "align-center-horizontal" | "distribute-horizontal" => (1.5 * t, 0.0, 0.0),
        "align-top" => (0.0, -1.5 * t, 0.0),
        "align-bottom" | "align-center-vertical" | "distribute-vertical" => (0.0, 1.5 * t, 0.0),
        "wand-sparkles" => (0.0, 0.0, -t * 0.24),
        _ => (0.0, 0.0, 0.0),
    }
}

thread_local! {
    /// How far the button being laid out is in its movement, for the icons in it. See `feel::Stirred`.
    static STIR: Cell<f32> = const { Cell::new(0.0) };
    /// How far what the icon does once is, from 0 to 1. See `alive`.
    static PLAY: Cell<f32> = const { Cell::new(0.0) };
}
/// Lays out what is inside a button with its icons moved this much.
pub fn stirred<T>(by: f32, play: f32, inside: impl FnOnce() -> T) -> T {
    let (before, played) = (STIR.replace(by), PLAY.replace(play));
    let done = inside();
    STIR.set(before);
    PLAY.set(played);
    done
}

/// An icon at its size in points, in the ink of the text around it unless told another.
#[derive(IntoElement)]
pub struct Symbol {
    base: Div,
    name: SharedString,
    bold: Option<bool>,
    weight: Option<Weight>,
    turn: Option<Radians>,
    fixed: bool,
}
impl Symbol {
    /// Bold or regular, overriding the default for this icon.
    pub fn bold(mut self, on: bool) -> Symbol { self.bold = Some(on); self }
    /// Force a specific Phosphor weight regardless of the global setting.
    pub fn weight(mut self, weight: Weight) -> Symbol { self.weight = Some(weight); self }
    pub fn rotate(mut self, turn: Radians) -> Symbol { self.turn = Some(turn); self }
    /// It does not move with its button: the button is off, or moves it in its own way.
    pub fn fixed(mut self, on: bool) -> Symbol { self.fixed = on; self }
}
impl Styled for Symbol { fn style(&mut self) -> &mut StyleRefinement { self.base.style() } }

/// Any UI icon by its canonical or historical name.
pub fn icon(name: &str) -> Symbol {
    Symbol { base: div(), name: name.to_owned().into(), bold: None, weight: None, turn: None, fixed: false }
}

/// Solid tile/badge icon: Phosphor Fill in Regular mode and Duotone in Duotone mode, uniformly sized to its box. The Fill of a sign made
/// of strokes is a square with the sign cut out, which inside a tile is a box in a box: those go in Bold.
pub fn solid(name: &str, wide: f32, tall: f32, color: Hsla) -> Symbol {
    let w = match style() {
        _ if lookup(name).is_some_and(|e| STROKES.contains(&e.key)) => Weight::Bold,
        Style::Regular => Weight::Fill,
        Style::Duotone => Weight::Duotone,
    };
    icon(name).weight(w).size(px(wide.min(tall))).text_color(color)
}

impl RenderOnce for Symbol {
    fn render(mut self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let color = self.base.style().text.color.unwrap_or_else(|| window.text_style().color);
        if self.base.style().size.width.is_none() {
            let side = window.text_style().font_size.to_pixels(window.rem_size());
            self.base = self.base.size(side);
        }
        let entry = lookup(&self.name);
        // A cross is bold where it is small, on a chip or a badge; as large as the buttons beside it, it is drawn like them.
        let side = self.base.style().size.width.map(|w| match w { Length::Definite(DefiniteLength::Absolute(a)) => f32::from(a.to_pixels(window.rem_size())), _ => 0.0 });
        if entry.is_some_and(|e| e.key == "x") && side.is_some_and(|s| s >= 16.0) { self.bold = self.bold.or(Some(false)); }
        let path: SharedString = match entry {
            Some(e) => {
                let tag = active_weight(e, self.bold, self.weight).tag();
                let frame = if self.fixed || !alive::moves(e.key) { 0 } else { (PLAY.get() * alive::FRAMES as f32) as u32 % alive::FRAMES };
                if frame == 0 { format!("ph/{tag}/{}.svg", e.key).into() } else { format!("ph/{tag}/{}~{frame}.svg", e.key).into() }
            }
            None => format!("icons/{}.svg", self.name.strip_prefix("sf:").unwrap_or(&self.name)).into(),
        };
        let key = entry.map_or("", |e| e.key);
        let stir = if self.fixed { 0.0 } else { STIR.get() };
        let (dx, dy, spin) = gesture(key, stir);
        let already = self.turn.map_or(0.0, |r| r.0);
        // One that is turned, as the arrow of an open list, goes where it points now.
        let (dx, dy) = (dx * already.cos() - dy * already.sin(), dx * already.sin() + dy * already.cos());
        let art = svg().path(path).size(relative(optical(key))).flex_none().text_color(color)
            .when(dx.abs() > 0.01 || dy.abs() > 0.01, |s| s.relative().left(px(dx)).top(px(dy)))
            .when((already + spin).abs() > 0.0001, |s| s.with_transformation(Transformation::rotate(radians(already + spin))));
        self.base.flex_none().flex().items_center().justify_center().child(art)
    }
}

/// The bytes of one drawing. Phosphor tints its Duotone at a fifth, for large icons: at the 14 to 18 points of a button that is lost,
/// so here it is a third, and both tones are seen in light and in dark.
fn art(entry: &Entry, w: Weight) -> Cow<'static, [u8]> {
    let svg = entry.pack.get(w);
    if w == Weight::Duotone { Cow::Owned(svg.replace("opacity=\"0.2\"", "opacity=\"0.34\"").into_bytes()) } else { Cow::Borrowed(svg.as_bytes()) }
}

/// Resolves virtual `"ph/{weight}/{key}.svg"` asset paths (plus legacy `"icons/*.svg"` and `"sf/*/*.svg"`) directly to static SVG bytes.
pub fn load(path: &str) -> Option<Cow<'static, [u8]>> {
    if let Some(rest) = path.strip_prefix("ph/") {
        let (tag, file) = rest.split_once('/')?;
        let name = file.strip_suffix(".svg")?;
        let weight = Weight::from_tag(tag)?;
        let (name, frame) = name.split_once('~').map_or((name, 0), |(n, f)| (n, f.parse().unwrap_or(0)));
        let entry = lookup(name)?;
        let still = art(entry, weight);
        let moved = alive::at(entry.key, weight, std::str::from_utf8(&still).ok()?, frame as f32 / alive::FRAMES as f32);
        return Some(moved.map_or(still, |m| Cow::Owned(m.into_bytes())));
    }
    if let Some(rest) = path.strip_prefix("sf/") {
        let (tag, file) = rest.split_once('/')?;
        let name = file.strip_suffix(".svg")?;
        let entry = lookup(name)?;
        let weight = match tag {
            "ultralight" => Weight::Light,
            "bold" => Weight::Bold,
            _ => active_weight(entry, None, None),
        };
        return Some(art(entry, weight));
    }
    if let Some(rest) = path.strip_prefix("icons/") {
        let name = rest.strip_suffix(".svg")?;
        let entry = lookup(name)?;
        return Some(art(entry, active_weight(entry, None, None)));
    }
    None
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` attribute of its own.
    use super::{ALL, STROKES, Style, Weight, alive, gesture, load, optical};
    use std::collections::HashSet;

    #[test]
    fn each_name_and_alias_is_unique() {
        let mut seen = HashSet::new();
        for e in ALL {
            assert!(seen.insert(e.key), "duplicate canonical key: {}", e.key);
            for &alias in e.aliases {
                assert!(seen.insert(alias), "duplicate alias: {alias} (on {})", e.key);
            }
        }
    }

    #[test]
    fn every_icon_loads_in_every_weight() {
        for e in ALL {
            for w in [Weight::Regular, Weight::Duotone, Weight::Bold, Weight::Fill] {
                let p = format!("ph/{}/{}.svg", w.tag(), e.key);
                let bytes = load(&p).unwrap_or_else(|| panic!("missing {p}"));
                let svg = std::str::from_utf8(&bytes).unwrap();
                assert!(svg.contains("<svg") && svg.contains("viewBox=\"0 0 256 256\""), "bad svg for {p}");
            }
        }
    }

    #[test]
    fn collapsed_sidebar_icons_use_rounded_corners_and_duotone_fill() {
        for name in ["panel-left", "panel-right"] {
            let reg = std::str::from_utf8(&load(&format!("ph/regular/{name}.svg")).unwrap()).unwrap().to_owned();
            let duo = std::str::from_utf8(&load(&format!("ph/duotone/{name}.svg")).unwrap()).unwrap().to_owned();
            assert!(reg.contains("rx=\"30\""), "{name} regular should have rounded corners");
            assert!(duo.contains("rx=\"30\"") && duo.contains("opacity=\"0.34\""), "{name} duotone should have rounded corners and a tint that is seen");
        }
    }

    #[test]
    fn all_look_the_same_size() {
        use resvg::{tiny_skia, usvg};
        for e in ALL {
            let bytes = load(&format!("ph/{}/{}.svg", if e.bold { "bold" } else { "regular" }, e.key)).unwrap();
            let tree = usvg::Tree::from_data(&bytes, &usvg::Options::default()).unwrap();
            let k = 128.0 / tree.size().width();
            let mut pixels = tiny_skia::Pixmap::new(128, 128).unwrap();
            resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pixels.as_mut());
            let (mut low, mut high) = ([128u32; 2], [0u32; 2]);
            for (i, p) in pixels.pixels().iter().enumerate() { if p.alpha() > 40 { let at = [i as u32 % 128, i as u32 / 128]; for n in 0..2 { low[n] = low[n].min(at[n]); high[n] = high[n].max(at[n] + 1); } } }
            // A chevron and a pause are marks, meant to be smaller than a drawing.
            let seen = (high[0] - low[0]).max(high[1] - low[1]) as f32 / 128.0 * optical(e.key);
            assert!((0.67..=0.95).contains(&seen), "{} takes {seen:.2} of its box", e.key);
        }
    }
    #[test]
    fn signs_have_no_square_behind_and_turns_end_straight() {
        for key in STROKES { assert!(ALL.iter().any(|e| e.key == *key), "{key} is not in the catalog"); }
        // A quarter for the ones with four equal sides, a sixth for the gear; at rest none is moved.
        assert!((gesture("plus", 1.0).2 - std::f32::consts::FRAC_PI_2).abs() < 1e-5 && (gesture("settings", 1.0).2 - std::f32::consts::FRAC_PI_3).abs() < 1e-5);
        assert!(ALL.iter().all(|e| { let (x, y, turn) = gesture(e.key, 0.0); x == 0.0 && y == 0.0 && turn == 0.0 }));
    }

    /// Every drawing of the ones that move by themselves is a good SVG with something in it, and at both ends they are the icon.
    #[test]
    fn what_moves_is_drawn_and_ends_as_it_began() {
        for key in ALL.iter().map(|e| e.key).filter(|k| alive::moves(k)) {
            for w in ["regular", "duotone"] {
                let still = load(&format!("ph/{w}/{key}.svg")).unwrap();
                assert!(load(&format!("ph/{w}/{key}~0.svg")).unwrap() == still);
                for frame in 1..alive::FRAMES {
                    let moved = String::from_utf8(load(&format!("ph/{w}/{key}~{frame}.svg")).unwrap().into_owned()).unwrap();
                    assert!(moved.as_bytes() != &*still && !moved.contains("NaN"), "{key} {w} {frame}");
                    assert_eq!(moved.matches("<g").count(), moved.matches("</g>").count(), "{key} {w} {frame}");
                }
            }
        }
    }
    /// Whatever is under the pointer answers, and with a movement of its own.
    #[test]
    fn no_icon_stays_still() {
        let still: Vec<_> = ALL.iter().map(|e| e.key).filter(|k| !alive::moves(k) && (1..20).all(|i| gesture(k, i as f32 / 20.0) == (0.0, 0.0, 0.0))).collect();
        assert!(still.is_empty(), "{still:?}");
    }
    /// One drawing means one thing: two names with the same one end up saying two things with it. Only the solid twin of an icon repeats it.
    #[test]
    fn no_drawing_goes_by_two_names() {
        for (i, a) in ALL.iter().enumerate() {
            for b in &ALL[i + 1..] {
                assert!(a.pack.regular != b.pack.regular || a.filled != b.filled, "{} and {} are the same drawing", a.key, b.key);
            }
        }
    }
    /// A name that is in no catalog draws nothing, and nobody notices: every one written in the code has to be here.
    #[test]
    fn no_button_is_left_without_its_icon() {
        fn read(dir: &std::path::Path, all: &mut Vec<(String, String)>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() { read(&p, all) } else if p.extension().is_some_and(|e| e == "rs") { all.push((p.display().to_string(), std::fs::read_to_string(&p).unwrap())); }
            }
        }
        let mut all = Vec::new();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap();
        for part in ["crates/ui/src", "apps/desktop/src"] { read(&root.join(part), &mut all); }
        let calls = regex::Regex::new(r#"(?:\b(?:glyph|solid|symbols::icon|icons::icon|sym|Mark::Icon)\(|\.icon\(|\.sf\("[^"]*", |\("[a-z0-9]+(?:\.[a-z0-9]+)+", )"([a-z][a-z0-9.-]+)""#).unwrap();
        let mut lost: Vec<String> = Vec::new();
        for (file, text) in all.iter().filter(|(f, _)| !f.ends_with("icons.rs") && !f.ends_with("tests.rs")) {
            lost.extend(calls.captures_iter(text).filter(|c| super::lookup(&c[1]).is_none() && c[0].matches(&c[1]).count() == 1).map(|c| format!("{file}: {}", &c[1])));
        }
        assert!(lost.is_empty(), "icons that draw nothing: {lost:#?}");
    }

    #[test]
    fn style_roundtrips_and_defaults_to_regular() {
        assert_eq!(Style::from_key("regular"), Style::Regular);
        assert_eq!(Style::from_key("duotone"), Style::Duotone);
        assert_eq!(Style::from_key(""), Style::Regular);
        assert_eq!(Style::from_key("unknown"), Style::Regular);
        assert_eq!(Style::Regular.key(), "regular");
        assert_eq!(Style::Duotone.key(), "duotone");
    }

    #[test]
    fn legacy_sf_and_icons_paths_resolve_to_phosphor() {
        for sample in [
            "icons/folder.svg",
            "icons/chevron-right.svg",
            "icons/smartphone.svg",
            "sf/medium/macwindow.svg",
            "sf/ultralight/iphone.svg",
            "sf/ultralight/ipad.svg",
        ] {
            let bytes = load(sample).unwrap_or_else(|| panic!("legacy path failed: {sample}"));
            assert!(std::str::from_utf8(&bytes).unwrap().contains("viewBox=\"0 0 256 256\""));
        }
    }
}
