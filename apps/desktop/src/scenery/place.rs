//! What can stand behind the window, the colours each one brings, and what the user chose. The scheme, the palettes and
//! the first themes are the ones of the Swift app.
use super::photo::Photo;
use crate::landscape::feast::Feast;
use bruh_system::prefs::Prefs;
use gpui::{Hsla, rgb};

/// The order is the one the shader knows them by: first the scenes, which move, and then the gradients, which do not.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Landscape { Aurora, Dunes, Mist, Tide, Nebula, Hills, City, Abyss, Rain, ChristmasEve, Glacier, Lighthouse, Fireflies, SaltFlats, Estuary, Volcano, Terraces, Summits,
    Canyon, Falls, LavenderField, Bamboo, Beach, Jacaranda,
    Meadow, Fluid, Sunset, Ember, Lagoon, Eclipse, Nacre, Bougainvillea, Dawn, Cobalt, Prism, Halo, Papaya, Jade, Amethyst, Lattice,
    LightCurtain, Iridescence, BlownGlass, Verdigris, Fan, Mercury }
use Landscape::*;
pub const PLACES: [Landscape; 46] = [Aurora, Dunes, Mist, Tide, Nebula, Hills, City, Abyss, Rain, ChristmasEve, Glacier, Lighthouse, Fireflies, SaltFlats, Estuary, Volcano, Terraces, Summits,
    Canyon, Falls, LavenderField, Bamboo, Beach, Jacaranda,
    Meadow, Fluid, Sunset, Ember, Lagoon, Eclipse, Nacre, Bougainvillea, Dawn, Cobalt, Prism, Halo, Papaya, Jade, Amethyst, Lattice,
    LightCurtain, Iridescence, BlownGlass, Verdigris, Fan, Mercury];
/// The ones that were drawn without grain and are gone, and what stands in their place for who had chosen them.
const GONE: [(&str, Landscape); 7] = [("silk", Fluid), ("contour", Terraces), ("weave", Nacre), ("matrix", Fireflies), ("warp", Nebula), ("waves", Tide), ("circuit", City)];
struct Land { key: &'static str, title: &'static str, accent: (u32, u32), ground: (u32, u32) }
const fn land(key: &'static str, title: &'static str, accent: (u32, u32), ground: (u32, u32)) -> Land { Land { key, title, accent, ground } }
/// (in the dark, in the light)
const LANDS: [Land; PLACES.len()] = [
    land("aurora", mark!("Aurora"), (0x1D9F77, 0x0E7F60), (0x07131D, 0xF1F7F5)), land("dunes", mark!("Dunas"), (0xD2723B, 0xA9531F), (0x1A1326, 0xFDF3E7)),
    land("mist", mark!("Bruma"), (0x4A8DC2, 0x2F6C99), (0x0D1B2B, 0xF1F6FA)), land("tide", mark!("Marea"), (0xC97A78, 0x3A6CA8), (0x141A38, 0xF6F4F8)),
    land("nebula", mark!("Nebulosa"), (0x9A78F0, 0x7448CC), (0x0F0C24, 0xF8F3FB)), land("hills", mark!("Colinas"), (0x5A9843, 0x3A7530), (0x0F1C22, 0xF4F8F0)),
    land("city", mark!("Ciudad"), (0xC4822F, 0x95611A), (0x15132C, 0xF7F1EE)), land("abyss", mark!("Abismo"), (0x1B99A8, 0x137684), (0x06182A, 0xEEF7F8)),
    land("rain", mark!("Lluvia"), (0x7C86CC, 0x4F5F9C), (0x12172F, 0xF3F4F8)), land("christmas-eve", mark!("Nochebuena"), (0xDA8950, 0xA44632), (0x101C34, 0xF9F3F2)),
    land("glacier", mark!("Glaciar"), (0x469DBD, 0x246C94), (0x0B1B34, 0xEFF8FC)), land("lighthouse", mark!("Faro"), (0xDC7455, 0xAE492D), (0x1B172D, 0xFDF4EB)),
    land("fireflies", mark!("Luciérnagas"), (0x87A743, 0x417934), (0x071E20, 0xF3F8ED)), land("salt-flats", mark!("Salinas"), (0xD58974, 0xA54530), (0x211B2A, 0xFCF3EA)),
    land("estuary", mark!("Estuario"), (0x49B6AD, 0x14746F), (0x081D24, 0xF0F7F5)), land("volcano", mark!("Volcán"), (0xC9705A, 0x9E4A38), (0x1A172E, 0xFBF3EC)),
    land("terraces", mark!("Andenes"), (0x7C9A4C, 0x4C7230), (0x10262A, 0xF4F8EA)), land("summits", mark!("Cumbres"), (0x7C8AC8, 0x4C5CA4), (0x121A36, 0xF5F4FA)),
    land("canyon", mark!("Cañón"), (0xD2714A, 0xA34A28), (0x1F1430, 0xFCF3EB)), land("falls", mark!("Catarata"), (0x3F93B8, 0x1F6C8E), (0x0A1E2C, 0xF0F8F8)),
    land("lavender-field", mark!("Lavandal"), (0x9A72DC, 0x6D48B8), (0x1A1334, 0xF7F3FC)), land("bamboo", mark!("Bambú"), (0x6E9C48, 0x3D7434), (0x0B211C, 0xF3F9EC)),
    land("beach", mark!("Playa"), (0x2E9CA4, 0x14707C), (0x0A1E34, 0xF4F9F4)), land("jacaranda", mark!("Jacarandá"), (0x9478E0, 0x6A4CC0), (0x161634, 0xF6F4FC)),
    land("meadow", mark!("Pradera"), (0x7C9E3C, 0x4A7426), (0x0E2419, 0xF3F8EC)), land("fluid", mark!("Fluido"), (0xD9683F, 0xB4452F), (0x1B1020, 0xFDF4EE)),
    land("sunset", mark!("Ocaso"), (0xDC6E45, 0xB04A28), (0x1C1530, 0xFBF1EE)), land("ember", mark!("Brasa"), (0xDB5A28, 0xAE441A), (0x130D0B, 0xFBF4ED)),
    land("lagoon", mark!("Laguna"), (0x2F9C98, 0x14746F), (0x07242D, 0xEFF8F7)), land("eclipse", mark!("Eclipse"), (0xD37A44, 0x9A4E22), (0x0C0B15, 0xFAF6F2)),
    land("nacre", mark!("Nácar"), (0xB4749A, 0x8E4672), (0x1B1820, 0xFBF8F6)), land("bougainvillea", mark!("Buganvilla"), (0xD8457C, 0xA62A60), (0x220B1C, 0xFDF1F4)),
    land("dawn", mark!("Alba"), (0xD97A56, 0xA84C34), (0x17142E, 0xFAF3F5)), land("cobalt", mark!("Cobalto"), (0x5674E8, 0x3450C0), (0x0A0F2A, 0xF2F5FD)),
    land("prism", mark!("Prisma"), (0x7E6CD0, 0x5C48B4), (0x0E0E15, 0xF9F8F8)), land("halo", mark!("Halo"), (0xCF5C74, 0xA63C5C), (0x151430, 0xF8F5FB)),
    land("papaya", mark!("Papaya"), (0xD8603A, 0xAC4222), (0x26121A, 0xFDF5EA)), land("jade", mark!("Jade"), (0x3A9A74, 0x1C7450), (0x06201A, 0xF1F9F3)),
    land("amethyst", mark!("Amatista"), (0x9268D8, 0x6A40B4), (0x180D30, 0xF7F2FD)), land("lattice", mark!("Celosía"), (0x2C968E, 0x14706A), (0x0A1C2C, 0xF1F8F6)),
    land("light-curtain", mark!("Telón de luz"), (0x2FA0A6, 0x1A6E7C), (0x0A0C20, 0xF6F6FC)), land("iridescence", mark!("Iridiscencia"), (0xA878D4, 0x7A4AA8), (0x0E0D18, 0xFAF9FD)),
    land("blown-glass", mark!("Vidrio soplado"), (0x4C86D0, 0x2C62A4), (0x10161F, 0xF4F6F9)), land("verdigris", mark!("Cardenillo"), (0xD07A4C, 0x9C4F28), (0x081E1D, 0xF1F8F5)),
    land("fan", mark!("Abanico"), (0x93A83A, 0x5E6E16), (0x0F1510, 0xFAFBF1)), land("mercury", mark!("Mercurio"), (0x8492B4, 0x56658A), (0x141822, 0xF6F7F9)),
];
impl Landscape {
    fn land(self) -> &'static Land { &LANDS[self as usize] }
    pub fn kind(self) -> u32 { self as u32 }
    pub(super) fn name(self) -> &'static str { self.land().title }
    pub fn title(self) -> &'static str { bruh_lang::tr(self.name()) }
    pub fn accent(self, dark: bool) -> u32 { if dark { self.land().accent.0 } else { self.land().accent.1 } }
    pub fn ground(self, dark: bool) -> u32 { if dark { self.land().ground.0 } else { self.land().ground.1 } }
    /// Colour with nothing drawn in it. The gallery keeps them apart from the scenes, and nothing in them moves: they ask for no frames.
    pub fn gradient(self) -> bool { self.kind() >= Meadow.kind() }
    /// The colour of its air: a middle tone of its own, neither the white nor the black its panels are made of. It is what one sees
    /// before the print comes, and what the scene fades into.
    pub fn haze(self, dark: bool) -> u32 { mix(self.ground(dark), self.accent(dark), if dark { 0.24 } else { 0.22 }) }
    /// The print already protects the text. A page of words calms the colours a little more.
    pub fn focus(self, dark: bool, veil: f32, reading: f32) -> Hsla {
        // A smooth gradient needs less than a moving silhouette.
        let focus = reading * if self.gradient() { 0.06 } else { 0.13 };
        hsla(self.haze(dark)).opacity(veil + (1.0 - veil) * focus)
    }
    /// The brightest by night, and the darkest by day, that can be behind the words of a chat: what is coloured is chosen against it.
    pub fn reach(self, dark: bool) -> u32 { reach(dark) }
}

// MARK: Themes

pub struct Theme { pub key: &'static str, pub title: &'static str, night: (u32, u32, u32), day: (u32, u32, u32) }
/// Ground, text and colour.
#[derive(Clone, Copy)]
pub struct Tones { pub ground: u32, pub ink: u32, pub accent: u32 }
impl Theme {
    /// Behind the window its ground takes some of its own colour, more towards the foot. Its panels and its code keep the ground as it is.
    pub fn wash(&self, dark: bool) -> [u32; 2] { let t = self.tones(dark); [0.05, 0.13].map(|part| mix(t.ground, t.accent, part)) }
    pub fn tones(&self, dark: bool) -> Tones { let t = if dark { self.night } else { self.day }; Tones { ground: t.0, ink: t.1, accent: t.2 } }
}
impl Tones {
    /// The few that are too faint for a chat go towards black or white, only as much as it takes to read them well.
    pub fn text(&self) -> u32 { readable(self.ink, self.ground, 7.0) }
}
pub fn readable(colour: u32, ground: u32, least: f64) -> u32 {
    let end = if light(ground) < 0.18 { 0xFFFFFF } else { 0 };
    (0..=25).map(|i| mix(colour, end, i as f64 * 0.04)).find(|c| contrast(*c, ground) >= least).unwrap_or(end)
}
const fn theme(key: &'static str, title: &'static str, night: (u32, u32, u32), day: (u32, u32, u32)) -> Theme { Theme { key, title, night, day } }
/// The ones of the editors come first here; the gallery shows Bruh's own before them.
const BRUH_THEMES: std::ops::Range<usize> = 14..THEMES.len();
pub const THEMES: [Theme; 28] = [
    theme("catppuccin", "Catppuccin", (0x1E1E2E, 0xCDD6F4, 0xCBA6F7), (0xEFF1F5, 0x4C4F69, 0x8839EF)),
    theme("tokyoNight", "Tokyo Night", (0x1A1B26, 0xC0CAF5, 0x7AA2F7), (0xE1E2E7, 0x3760BF, 0x2E7DE9)),
    theme("dracula", "Dracula", (0x282A36, 0xF8F8F2, 0xBD93F9), (0xFFFBEB, 0x1F1F1F, 0x644AC9)),
    theme("nord", "Nord", (0x2E3440, 0xD8DEE9, 0x88C0D0), (0xECEFF4, 0x2E3440, 0x5E81AC)),
    theme("gruvbox", "Gruvbox", (0x282828, 0xEBDBB2, 0xFE8019), (0xFBF1C7, 0x3C3836, 0xAF3A03)),
    theme("one", "One", (0x282C34, 0xABB2BF, 0x61AFEF), (0xFAFAFA, 0x383A42, 0x4078F2)),
    theme("solarized", "Solarized", (0x002B36, 0x839496, 0x268BD2), (0xFDF6E3, 0x657B83, 0x268BD2)),
    theme("rosePine", "Rosé Pine", (0x191724, 0xE0DEF4, 0xEBBCBA), (0xFAF4ED, 0x575279, 0xD7827E)),
    theme("everforest", "Everforest", (0x2D353B, 0xD3C6AA, 0xA7C080), (0xFDF6E3, 0x5C6A72, 0x8DA101)),
    theme("github", "GitHub", (0x0D1117, 0xF0F6FC, 0x1F6FEB), (0xFFFFFF, 0x1F2328, 0x0969DA)),
    theme("monokai", "Monokai", (0x272822, 0xF8F8F2, 0xF92672), (0xFAF4F2, 0x29242A, 0xE14775)),
    theme("ayu", "Ayu", (0x0B0E14, 0xBFBDB6, 0xE6B450), (0xFCFCFC, 0x5C6166, 0xF29718)),
    theme("nightOwl", "Night Owl", (0x011627, 0xD6DEEB, 0x82AAFF), (0xFBFBFB, 0x403F53, 0x2A7FA8)),
    theme("kanagawa", "Kanagawa", (0x1F1F28, 0xDCD7BA, 0x7E9CD8), (0xF2ECBC, 0x545464, 0x4D699B)),
    theme("sillar", "Sillar", (0x29241F, 0xF0E6D6, 0xF5AB71), (0xFCF6EC, 0x37291F, 0xA34820)),
    theme("totora", "Totora", (0x182623, 0xDCEBE0, 0x8FD6AD), (0xF1F6E9, 0x1E362F, 0x22694C)),
    theme("chicha", "Chicha", (0x2C1A2A, 0xF6DFED, 0xEE92B4), (0xFCF2F7, 0x401E35, 0x9B2D5D)),
    theme("garua", "Garúa", (0x15212E, 0xDDEBF4, 0x90CDF1), (0xEDF4FA, 0x1D3144, 0x205F95)),
    theme("obsidiana", "Obsidiana", (0x050506, 0xEDEDEF, 0xA8A8B4), (0xFFFFFF, 0x111113, 0x55555F)),
    theme("barro", "Barro", (0x241C18, 0xF1E4DA, 0xE08A62), (0xF8EFE8, 0x3B2920, 0xB05632)),
    theme("rocoto", "Rocoto", (0x141B2D, 0xE6EAF4, 0xFF7A6B), (0xFFF5F3, 0x24283A, 0xC93A2E)),
    theme("lucuma", "Lúcuma", (0x16130D, 0xF5ECDA, 0xF2B24C), (0xFFF9EA, 0x352A14, 0x946010)),
    theme("quinua", "Quinua", (0x1B1E1A, 0xE8EBE1, 0x86C06A), (0xFAFAF4, 0x262B22, 0x3F7A2C)),
    theme("selva", "Selva", (0x0B1F17, 0xDFF2E4, 0xB4DC58), (0xEFF7EE, 0x15342A, 0x4C7A12)),
    theme("maizMorado", "Maíz morado", (0x1D1826, 0xECE4F5, 0xB493F2), (0xF7F3FC, 0x2D2340, 0x6D40BE)),
    theme("anil", "Añil", (0x0E1020, 0xE2E5F6, 0x7C87F5), (0xF4F5FE, 0x1E2140, 0x4448C8)),
    theme("fosforo", "Fósforo", (0x07100A, 0xBFF5CB, 0x3FDC78), (0xF1F8F0, 0x14301C, 0x1C7A3C)),
    theme("cochinilla", "Cochinilla", (0x240F17, 0xF8E1E7, 0xF0587C), (0xFDF2F4, 0x3E1420, 0xB01E48)),
];

// MARK: Palettes

pub struct Palette { pub key: &'static str, pub title: &'static str, pub tint: u32, dark: [u32; 2], light: [u32; 2] }
impl Palette {
    /// From top to bottom, and of a colour one can tell: by day it is not white paper, nor a black hole by night.
    pub fn ground(&self, dark: bool) -> [u32; 2] { if dark { self.dark } else { self.light } }
}
const fn palette(key: &'static str, title: &'static str, tint: u32, dark: [u32; 2], light: [u32; 2]) -> Palette { Palette { key, title, tint, dark, light } }
pub const PALETTES: [Palette; 6] = [
    palette("graphite", mark!("Grafito"), 0x52545C, [0x3A3C43, 0x27282D], [0xE4E6EA, 0xCACED5]), palette("midnight", mark!("Medianoche"), 0x1A295C, [0x22335C, 0x141E3D], [0xDAE5F8, 0xBBCDEC]),
    palette("forest", mark!("Bosque"), 0x1F5238, [0x1F4030, 0x132A1D], [0xDAECE0, 0xB9D8C3]), palette("sand", mark!("Arena"), 0xC7A87A, [0x443929, 0x2C251B], [0xF1E6D2, 0xE0CBA8]),
    palette("lavender", mark!("Lavanda"), 0x8570C7, [0x382F58, 0x221C3E], [0xE6DFF9, 0xCFC2F0]), palette("rose", mark!("Rosa"), 0xCC6B85, [0x4D2F3D, 0x331E28], [0xF9E2E8, 0xECC3CE]),
];

/// The plain colours, as the gallery shows them: the plain panel, the palettes, Bruh's own themes and the ones of the editors.
pub fn colours() -> impl Iterator<Item = Backdrop> {
    std::iter::once(Backdrop::Natural).chain((0..PALETTES.len()).map(Backdrop::Palette)).chain(BRUH_THEMES.chain(0..BRUH_THEMES.start).map(Backdrop::Theme))
}

/// The plain colour of the window, for the solid material.
pub fn plain(dark: bool) -> u32 { if dark { 0x1E1E1E } else { 0xF5F5F5 } }
/// The limit of what is printed behind words, the same for every scene.
pub fn reach(dark: bool) -> u32 { if dark { 0x545454 } else { 0xB0B0B0 } }
/// The same colour as a background of its own, with a little light at the top: flat, it was a sheet of white or a black one.
pub fn plain_wash(dark: bool) -> [u32; 2] { if dark { [0x2E2E31, 0x212123] } else { [0xF0F0F2, 0xE3E4E7] } }

// MARK: What is chosen

/// «Natural» is the plain panel, without anything behind.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Backdrop { #[default] Natural, Palette(usize), Theme(usize), Place(Landscape), Picture(Photo) }
impl Backdrop {
    pub const OWN: Self = Self::Picture(Photo::Own);
    pub fn key(self) -> &'static str {
        match self { Backdrop::Natural => "natural", Backdrop::Palette(i) => PALETTES[i].key, Backdrop::Theme(i) => THEMES[i].key, Backdrop::Place(p) => p.land().key, Backdrop::Picture(photo) => photo.key() }
    }
    pub fn from_key(key: &str) -> Backdrop {
        if let Some(photo) = Photo::GALLERY.into_iter().chain([Photo::Own]).find(|p| p.key() == key) { return Backdrop::Picture(photo); }
        if let Some(p) = PLACES.into_iter().find(|p| p.land().key == key) { return Backdrop::Place(p); }
        if let Some((_, heir)) = GONE.into_iter().find(|(gone, _)| *gone == key) { return Backdrop::Place(heir); }
        if let Some(i) = PALETTES.iter().position(|p| p.key == key) { return Backdrop::Palette(i); }
        THEMES.iter().position(|t| t.key == key).map_or(Backdrop::Natural, Backdrop::Theme)
    }
    pub fn title(self) -> &'static str {
        match self { Backdrop::Natural => t!("Natural"), Backdrop::Palette(i) => bruh_lang::tr(PALETTES[i].title), Backdrop::Theme(i) => THEMES[i].title, Backdrop::Place(p) => p.title(), Backdrop::Picture(photo) => photo.title() }
    }
    pub fn place(self) -> Option<Landscape> { if let Backdrop::Place(p) = self { Some(p) } else { None } }
    /// Only a theme dyes controls. A landscape keeps its own colours in the artwork.
    pub fn accent(self, dark: bool) -> Option<u32> {
        match self { Backdrop::Theme(i) => Some(fit(THEMES[i].tones(dark).accent, dark)), _ => None }
    }
    /// The colour of the light of a message and of what shines: whatever is chosen has one. A palette gives the hue of its tint,
    /// strong enough to be seen over its own ground; the plain panel and a picture take the violet of Bruh.
    pub fn light(self, dark: bool) -> u32 {
        if let Self::Place(p) = self { return p.accent(dark); }
        if let Some(own) = self.accent(dark) { return own; }
        let Backdrop::Palette(i) = self else { return 0x7B78FB };
        let c = hsla(PALETTES[i].tint);
        // Graphite is a grey: its light is the cold one its shadows have.
        let (h, s) = if c.s < 0.12 { (0.62, 0.42) } else { (c.h, c.s.max(0.62)) };
        let c: gpui::Rgba = gpui::hsla(h, s, if dark { 0.62 } else { 0.52 }, 1.0).into();
        let part = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        part(c.r) << 16 | part(c.g) << 8 | part(c.b)
    }
    /// The two colours of a palette or a theme, from top to bottom.
    pub fn wash(self, dark: bool) -> Option<[u32; 2]> {
        match self { Backdrop::Palette(i) => Some(PALETTES[i].ground(dark)), Backdrop::Theme(i) => Some(THEMES[i].wash(dark)), _ => None }
    }
}
/// Light, dark, or as the computer.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Scheme { #[default] System, Light, Dark }
impl Scheme {
    pub const ALL: [Scheme; 3] = [Scheme::System, Scheme::Light, Scheme::Dark];
    pub fn key(self) -> &'static str { match self { Scheme::System => "system", Scheme::Light => "light", Scheme::Dark => "dark" } }
    pub fn title(self) -> &'static str { match self { Scheme::System => if cfg!(windows) { t!("Como el sistema") } else { t!("Como el Mac") }, Scheme::Light => t!("Claro"), Scheme::Dark => t!("Oscuro") } }
}
/// `solid` is the material: without it the window is of glass and the desktop shows through. `dim` is how much of the ground goes
/// over the user's picture, and `picture` changes with each new one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Choice { pub backdrop: Backdrop, pub presence: f32, pub motion: bool, pub depth: bool, pub scheme: Scheme, pub solid: bool, pub dim: f32, pub picture: u64,
    /// Out of focus around the words.
    pub blur: bool,
    /// Saved separately so switching blur off doesn't lose its last non-zero strength.
    pub blur_amount: u8,
    /// How much of the paper's grain is seen, out of 100. It is apart from the blur: none of them changes the other.
    pub grain: u8,
    /// The letters in the corners of a background of plain colour.
    pub letters: bool,
    /// The theme of the engraved land of an empty chat.
    pub landscape: crate::landscape::Landscape,
    /// Keep the engraved land softly behind active conversations too.
    pub landscape_in_chat: bool,
    /// Celebrations put their own land for their days.
    pub feasts: bool,
    /// The celebration during which another land was chosen: until it is over, that one stays.
    pub aside: Option<Feast> }
impl Default for Choice {
    fn default() -> Choice { Choice { backdrop: Backdrop::Natural, presence: 0.7, motion: true, depth: true, blur: false, blur_amount: 50, grain: 90, scheme: Scheme::System, solid: false, dim: 0.55, picture: 0, letters: true, landscape: Default::default(), landscape_in_chat: true, feasts: true, aside: None } }
}
impl Choice {
    pub fn set_blur(&mut self, percent: f32) {
        let amount = percent.round().clamp(0.0, 100.0) as u8;
        self.blur = amount > 0;
        if self.blur { self.blur_amount = amount; }
    }
    /// How much of its air goes over a scene. It grows slowly at first: near the top of the slider the scene is seen as it is.
    pub fn veil(&self) -> f32 { (1.0 - self.presence).powf(1.3) * 0.9 }
    pub fn read(prefs: &Prefs) -> Choice {
        let plain = Choice::default();
        Choice {
            backdrop: Backdrop::from_key(&prefs.text("backdrop")),
            presence: (prefs.number("presence", plain.presence as f64) as f32).clamp(0.2, 1.0),
            motion: prefs.on("motion", true), depth: prefs.on("depth", true), blur: prefs.on("blur", false),
            blur_amount: prefs.number("blurAmount", plain.blur_amount as f64).round().clamp(1.0, 100.0) as u8,
            grain: prefs.number("grain", plain.grain as f64).round().clamp(0.0, 100.0) as u8,
            scheme: Scheme::ALL.into_iter().find(|s| s.key() == prefs.text("scheme")).unwrap_or_default(),
            solid: prefs.text("material") == "solid",
            dim: (prefs.number("dim", plain.dim as f64) as f32).clamp(0.0, 0.85),
            picture: prefs.number("picture", 0.0) as u64,
            letters: prefs.on("letters", true),
            landscape: crate::landscape::Landscape::from_key(&prefs.text("landscape")),
            landscape_in_chat: prefs.on("landscapeInChat", true),
            feasts: prefs.on("feasts", true),
            aside: Feast::from_key(&prefs.text("feastAside")),
        }
    }
    pub fn write(&self, prefs: &Prefs) {
        prefs.set("backdrop", self.backdrop.key());
        // Two decimals: a slider dragged does not fill the file with noise.
        prefs.set("presence", (self.presence as f64 * 100.0).round() / 100.0);
        prefs.set("motion", self.motion);
        prefs.set("depth", self.depth);
        prefs.set("blur", self.blur);
        prefs.set("blurAmount", self.blur_amount);
        prefs.set("grain", self.grain);
        prefs.set("scheme", self.scheme.key());
        prefs.set("material", if self.solid { "solid" } else { "glass" });
        prefs.set("dim", (self.dim as f64 * 100.0).round() / 100.0);
        prefs.set("picture", self.picture as f64);
        prefs.set("letters", self.letters);
        prefs.set("landscape", self.landscape.key());
        prefs.set("landscapeInChat", self.landscape_in_chat);
        prefs.set("feasts", self.feasts);
        prefs.set("feastAside", self.aside.map(Feast::key).unwrap_or_default());
    }
    /// The engraved land of `day`: the one of what is celebrated, unless the user does not want it, or the one chosen.
    pub fn land(&self, day: chrono::NaiveDate) -> crate::landscape::Landscape {
        Feast::on(day).filter(|f| self.feasts && self.aside != Some(*f)).map_or(self.landscape, |f| f.land)
    }
    /// Chooses a land on `day`. What one picks is what is seen: a celebration that was on steps aside until the next one.
    pub fn pick_land(&mut self, which: crate::landscape::Landscape, day: chrono::NaiveDate) {
        // A full-window picture hides the engraving. Keep the picture on disk for later.
        if matches!(self.backdrop, Backdrop::Place(_) | Backdrop::Picture(_)) { self.backdrop = Backdrop::Natural; }
        self.landscape = which;
        self.aside = Feast::on(day).filter(|f| f.land != which);
    }
}

// MARK: Light and contrast

pub fn hsla(hex: u32) -> Hsla { rgb(hex).into() }
/// How much light a colour has, as the contrast rules count it.
pub fn light(colour: u32) -> f64 {
    let part = |c: u32| { let v = (c & 255) as f64 / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    0.2126 * part(colour >> 16) + 0.7152 * part(colour >> 8) + 0.0722 * part(colour)
}
pub fn contrast(a: u32, b: u32) -> f64 { let (x, y) = (light(a), light(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) }
pub fn mix(a: u32, b: u32, t: f64) -> u32 {
    [16u32, 8, 0].into_iter().fold(0, |all, shift| {
        let (x, y) = (((a >> shift) & 255) as f64, ((b >> shift) & 255) as f64);
        all | (((x + (y - x) * t).round() as u32) << shift)
    })
}
/// The same colour, only as much lighter or darker as it takes for white to be read over it and for it to be seen over the background.
pub fn fit(colour: u32, dark: bool) -> u32 {
    let (lowest, highest) = if dark { (0.16, 0.29) } else { (0.05, 0.16) };
    let now = light(colour);
    if (lowest..=highest).contains(&now) { return colour; }
    let over = now > highest;
    let end = if over { 0 } else { 0xFFFFFF };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..12 {
        let middle = (low + high) / 2.0;
        let tried = light(mix(colour, end, middle));
        if if over { tried > highest } else { tried < lowest } { low = middle } else { high = middle }
    }
    mix(colour, end, high)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_key_comes_back() {
        let all = [Backdrop::Natural].into_iter().chain((0..PALETTES.len()).map(Backdrop::Palette)).chain((0..THEMES.len()).map(Backdrop::Theme)).chain(PLACES.map(Backdrop::Place))
            .chain([Backdrop::OWN]).chain(Photo::GALLERY.map(Backdrop::Picture)).collect::<Vec<_>>();
        for b in all.iter().copied() { assert_eq!(Backdrop::from_key(b.key()), b); }
        assert_eq!(Backdrop::from_key("nada"), Backdrop::Natural);
        // Two with the same key would be one for the file.
        let keys: std::collections::HashSet<_> = all.iter().map(|b| b.key()).collect();
        assert_eq!(keys.len(), all.len());
        for (i, p) in PLACES.into_iter().enumerate() { assert_eq!(p.kind(), i as u32); }
    }
    #[test]
    fn who_had_one_that_is_gone_gets_its_heir() {
        for (key, heir) in GONE {
            assert!(PLACES.into_iter().all(|p| p.land().key != key), "{key}");
            let prefs = Prefs::memory();
            prefs.set("backdrop", key);
            let read = Choice::read(&prefs);
            assert_eq!(read.backdrop, Backdrop::Place(heir));
            read.write(&prefs);
            assert_eq!(prefs.text("backdrop"), heir.land().key);
        }
    }
    #[test]
    fn the_gallery_shows_each_colour_once() {
        let shown: Vec<_> = colours().collect();
        assert_eq!(shown.len(), 1 + PALETTES.len() + THEMES.len());
        assert!(shown.iter().enumerate().all(|(i, b)| !shown[..i].contains(b)));
        assert_eq!(shown[1 + PALETTES.len()].key(), "sillar");
    }
    #[test]
    fn what_is_chosen_is_kept() {
        let prefs = Prefs::memory();
        assert_eq!(Choice::read(&prefs), Choice::default());
        let chosen = Choice { backdrop: Backdrop::Place(Tide), presence: 0.45, motion: false, depth: false, blur: true, blur_amount: 74, grain: 35, scheme: Scheme::Light, solid: true, dim: 0.3, picture: 7, letters: false, landscape: crate::landscape::Landscape::Christmas, landscape_in_chat: false, feasts: false, aside: Feast::from_key("newyear-2027") };
        assert!(chosen.aside.is_some());
        chosen.write(&prefs);
        assert_eq!(Choice::read(&prefs), chosen);
    }
    #[test]
    fn blur_remembers_its_strength_and_reads_old_preferences() {
        let prefs = Prefs::memory();
        prefs.set("blur", true);
        let mut choice = Choice::read(&prefs);
        assert!(choice.blur && choice.blur_amount == 50);
        choice.set_blur(29.8);
        choice.set_blur(0.0);
        choice.write(&prefs);
        let mut kept = Choice::read(&prefs);
        assert!(!kept.blur && kept.blur_amount == 30);
        kept.set_blur(107.0);
        assert!(kept.blur && kept.blur_amount == 100);
        prefs.set("blurAmount", -40);
        assert_eq!(Choice::read(&prefs).blur_amount, 1);
    }
    #[test]
    fn what_was_kept_before_the_themes_keeps_the_mountains() {
        let prefs = Prefs::memory();
        prefs.set("backdrop", "sand");
        prefs.set("scheme", "dark");
        let read = Choice::read(&prefs);
        assert_eq!((read.landscape, read.scheme, read.backdrop.key()), (crate::landscape::Landscape::Usual, Scheme::Dark, "sand"));
    }
    #[test]
    fn a_celebration_comes_by_itself_and_gives_back_what_was_chosen() {
        use crate::landscape::Landscape::*;
        let day = |d: &str| d.parse::<chrono::NaiveDate>().unwrap();
        // Also for who kept a land before there were celebrations.
        let prefs = Prefs::memory();
        prefs.set("landscape", "usual");
        let mut c = Choice::read(&prefs);
        c.landscape = Autumn;
        assert_eq!(["2026-12-22", "2026-12-23", "2026-12-26", "2026-12-30", "2027-01-02"].map(|d| c.land(day(d))), [Autumn, Christmas, Autumn, NewYear, Autumn]);
        // Another one chosen in the middle of it stays, and the next celebration comes all the same.
        c.pick_land(Summer, day("2026-12-24"));
        assert_eq!(["2026-12-24", "2026-12-25", "2026-12-30", "2027-12-24"].map(|d| c.land(day(d))), [Summer, Summer, NewYear, Christmas]);
        // The one of the day can be chosen again, and then it stays afterwards too.
        c.pick_land(Christmas, day("2026-12-25"));
        assert_eq!((c.aside, c.land(day("2026-12-25")), c.land(day("2026-12-27"))), (None, Christmas, Christmas));
        c.feasts = false;
        assert_eq!(c.land(day("2026-12-31")), Christmas);
    }
    #[test]
    fn a_print_keeps_the_colours_and_can_be_seen_after_a_picture() {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 6, 12).unwrap();
        for backdrop in [Backdrop::OWN, Backdrop::Place(Estuary), Backdrop::Natural, Backdrop::Theme(0), Backdrop::Palette(0)] {
            let mut c = Choice { backdrop, picture: 7, ..Choice::default() };
            c.pick_land(crate::landscape::Landscape::Forest, day);
            let expected = match backdrop { Backdrop::Picture(_) | Backdrop::Place(_) => Backdrop::Natural, _ => backdrop };
            assert_eq!((c.backdrop, c.picture, c.land(day)), (expected, 7, crate::landscape::Landscape::Forest));
            let prefs = Prefs::memory();
            c.write(&prefs);
            assert_eq!(Choice::read(&prefs), c);
        }
    }
    #[test]
    fn the_veil_and_the_colour_of_controls() {
        assert!((Choice::default().veil() - 0.188).abs() < 1e-3);
        for p in PLACES { for dark in [false, true] {
            assert_eq!(Backdrop::Place(p).accent(dark), Backdrop::Natural.accent(dark));
            assert_eq!(Backdrop::Place(p).light(dark), p.accent(dark));
        } }
        assert_eq!(mix(0x000000, 0xFFFFFF, 0.5), 0x808080);
    }
    #[test]
    fn accents_and_text_can_be_read() {
        for t in &THEMES {
            for dark in [true, false] {
                let tones = t.tones(dark);
                assert!(contrast(tones.text(), tones.ground) >= 6.9, "{}", t.title);
                let l = light(fit(tones.accent, dark));
                let (low, high) = if dark { (0.155, 0.30) } else { (0.045, 0.17) };
                assert!(l >= low && l <= high, "{} {l}", t.title);
            }
        }
        for p in PLACES { for dark in [true, false] {
            let l = light(p.accent(dark));
            let (low, high) = if dark { (0.12, 0.38) } else { (0.045, 0.21) };
            assert!(l >= low && l <= high, "{} {l}", p.name());
        } }
    }
}
