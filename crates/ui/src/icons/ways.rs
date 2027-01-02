//! How each icon moves once under the pointer, when a word is enough to say it. The ones that need a drawing of their own are in
//! `alive`. Everything is in the grid of 256 of Phosphor, over its Regular; a part is cut out of the lines and the rest stays.
use super::Weight;
use super::alive::{hill, swing};
use std::f32::consts::PI;

/// A part of the drawing: a rectangle, a circle or a shape.
#[derive(Clone, Copy)]
pub enum Cut { R(f32, f32, f32, f32), O(f32, f32, f32), P(&'static str) }
use Cut::*;
impl Cut {
    fn path(self) -> String {
        match self {
            R(x, y, w, h) => format!("M{x},{y}h{w}v{h}h-{w}Z"),
            O(x, y, r) => format!("M{},{y}a{r},{r},0,1,0,{},0a{r},{r},0,1,0,-{},0Z", x - r, 2.0 * r, 2.0 * r),
            P(p) => p.into(),
        }
    }
}
#[derive(Clone, Copy)]
pub enum Way {
    /// All of it: there and back.
    Go(f32, f32),
    /// All of it, hung from a point, to one side and the other.
    Swing(f32, f32, f32),
    /// All of it, round itself. The turn leaves it as it was.
    Round(f32),
    /// All of it, as a coin on its edge: only for what is the same on both sides.
    Coin,
    /// It says no.
    Shake,
    /// Written again, from left to right.
    Write,
    /// Only a part is written again: the frame stays.
    Fill(Cut),
    /// Parts that go there and back, one after the other.
    Parts(&'static [(Cut, f32, f32)]),
    /// Parts that go round a point.
    Spin(&'static [(Cut, f32, f32, f32)]),
    /// A part that leans on a point and comes back.
    Lean(Cut, f32, f32, f32),
    /// Parts that go off and on.
    Blink(&'static [Cut]),
    /// A part that is squashed against a height.
    Squash(Cut, f32, f32),
    /// A light goes over it.
    Shine(Cut),
}
use Way::*;

const LEFT: Cut = R(0.0, 0.0, 128.0, 256.0);
const RIGHT: Cut = R(128.0, 0.0, 128.0, 256.0);
const TOP: Cut = R(0.0, 0.0, 256.0, 128.0);
const FOOT: Cut = R(0.0, 128.0, 256.0, 128.0);
/// The four corners, each to its own side.
const CORNERS: Way = Parts(&[(R(0.0, 0.0, 128.0, 128.0), -9.0, -9.0), (R(128.0, 0.0, 128.0, 128.0), 9.0, -9.0), (R(0.0, 128.0, 128.0, 128.0), -9.0, 9.0), (R(128.0, 128.0, 128.0, 128.0), 9.0, 9.0)]);
const HALVES: Way = Parts(&[(LEFT, 0.0, -13.0), (RIGHT, 0.0, -13.0)]);
const PLUS: Way = Spin(&[(R(80.0, 80.0, 96.0, 96.0), 128.0, 128.0, 90.0)]);

pub fn way(key: &str) -> Option<Way> {
    Some(match key {
        "arrow-down-right" => Go(14.0, 14.0),
        "arrow-left-right" => Parts(&[(TOP, -16.0, 0.0), (FOOT, 16.0, 0.0)]),
        "chevrons-up-down" => Parts(&[(TOP, 0.0, -14.0), (FOOT, 0.0, 14.0)]),
        "corner-down-left" | "text-wrap" | "rewind" => Go(-14.0, 0.0),
        "corner-up-right" | "play" | "car" | "footprints" | "cloud" => Go(14.0, 0.0),
        "fold-vertical" => Parts(&[(R(64.0, 0.0, 128.0, 112.0), 0.0, 11.0), (R(64.0, 144.0, 128.0, 112.0), 0.0, -11.0)]),
        "unfold-vertical" => Parts(&[(R(64.0, 0.0, 128.0, 112.0), 0.0, -9.0), (R(64.0, 144.0, 128.0, 112.0), 0.0, 9.0)]),
        "maximize-2" => Parts(&[(R(128.0, 0.0, 128.0, 128.0), 13.0, -13.0), (R(0.0, 128.0, 128.0, 128.0), -13.0, 13.0)]),
        "minimize-2" => Parts(&[(R(128.0, 0.0, 128.0, 128.0), -11.0, 11.0), (R(0.0, 128.0, 128.0, 128.0), 11.0, -11.0)]),
        "move" => Parts(&[(R(88.0, 0.0, 80.0, 108.0), 0.0, -10.0), (R(148.0, 88.0, 108.0, 80.0), 10.0, 0.0), (R(88.0, 148.0, 80.0, 108.0), 0.0, 10.0), (R(0.0, 88.0, 108.0, 80.0), -10.0, 0.0)]),
        // What is a line or a row of them is written.
        "check" | "checks" | "minus" | "shuffle" | "menu" | "list" | "text-align-start" | "hash" | "git-branch-plus" | "volume" | "languages" | "workflow" | "route" | "bed" => Write,
        "panel-left" => Parts(&[(R(83.0, 57.0, 18.0, 142.0), -26.0, 0.0)]),
        "panel-right" => Parts(&[(R(155.0, 57.0, 18.0, 142.0), 26.0, 0.0)]),
        "panel-bottom" | "split-bottom" => Fill(R(48.0, 136.0, 160.0, 64.0)),
        "split-right" => Fill(R(136.0, 56.0, 64.0, 144.0)),
        "megaphone" => Swing(128.0, 208.0, 12.0),
        "panel-top" => Parts(&[(R(92.0, 113.0, 28.0, 82.0), 30.0, 0.0)]),
        "app-window" => Parts(&[(R(52.0, 70.0, 36.0, 28.0), 22.0, 0.0), (R(90.0, 70.0, 36.0, 28.0), 22.0, 0.0)]),
        "columns-2" | "pause" | "text-quote" | "utensils" | "book-open" => HALVES,
        "type" => Parts(&[(R(0.0, 0.0, 142.0, 256.0), 0.0, -13.0), (R(142.0, 0.0, 114.0, 256.0), 0.0, -13.0)]),
        "columns-3" => Spin(&[(R(180.0, 92.0, 76.0, 72.0), 216.0, 128.0, 90.0)]),
        "layout-grid" | "ratio" | "square-dashed" | "folder-dashed" => CORNERS,
        "layout-list" | "list-filter" => Parts(&[(TOP, 11.0, 0.0), (FOOT, -11.0, 0.0)]),
        "layers" => Parts(&[(P("M0,0H256V88L128,160L0,88Z"), 0.0, -12.0), (P("M0,136L128,208L256,136V256H0Z"), 0.0, 12.0)]),
        "square-stack" => Parts(&[(P("M0,0H256V118L128,188L0,118Z"), 0.0, -14.0)]),
        "monitor" => Shine(R(48.0, 56.0, 160.0, 128.0)),
        "laptop" => Shine(R(40.0, 56.0, 176.0, 120.0)),
        "devices" => Shine(R(32.0, 64.0, 192.0, 128.0)),
        "folders" => Shine(R(40.0, 56.0, 176.0, 152.0)),
        "monitor-dot" => Parts(&[(R(80.0, 72.0, 96.0, 96.0), 13.0, 0.0)]),
        "archive" => Parts(&[(R(12.0, 40.0, 232.0, 64.0), 0.0, -14.0)]),
        "bookmark" | "house" | "map-pin" | "user" | "glasses" => Go(0.0, -15.0),
        "droplet" | "pointer" => Go(0.0, 14.0),
        "mouse-pointer-2" => Go(-12.0, -12.0),
        "chart-column" => Squash(R(36.0, 0.0, 184.0, 199.0), 0.5, 208.0),
        "chart-line" => Fill(R(41.0, 40.0, 200.0, 156.0)),
        "clipboard" => Shine(R(56.0, 84.0, 144.0, 124.0)),
        "clipboard-list" => Fill(R(84.0, 106.0, 88.0, 60.0)),
        "code" => Parts(&[(R(0.0, 64.0, 88.0, 128.0), -11.0, 0.0), (R(168.0, 64.0, 88.0, 128.0), 11.0, 0.0)]),
        "copy" => Parts(&[(R(28.0, 76.0, 152.0, 160.0), -10.0, 10.0)]),
        "diff" => Spin(&[(R(20.0, 20.0, 102.0, 102.0), 71.0, 71.0, 90.0)]),
        "file" => Shine(R(56.0, 98.0, 144.0, 118.0)),
        "file-archive" | "file-spreadsheet" => Fill(R(28.0, 140.0, 200.0, 84.0)),
        "file-code" => Parts(&[(R(66.0, 108.0, 62.0, 88.0), -7.0, 0.0), (R(128.0, 108.0, 62.0, 88.0), 7.0, 0.0)]),
        "file-diff" => Parts(&[(P("M0,0H104V110L170,150L160,256H0Z"), 0.0, 9.0), (P("M104,0H256V256H160L170,150L104,110Z"), 0.0, -9.0)]),
        "git-merge" => Parts(&[(R(0.0, 0.0, 112.0, 256.0), 0.0, -9.0), (R(112.0, 0.0, 144.0, 256.0), -11.0, 0.0)]),
        "git-pull-request" => Parts(&[(R(112.0, 0.0, 144.0, 256.0), 0.0, -11.0), (R(0.0, 0.0, 112.0, 256.0), 0.0, 11.0)]),
        "file-music" => Parts(&[(R(116.0, 136.0, 42.0, 80.0), 11.0, 0.0)]),
        "file-plus" => Spin(&[(R(90.0, 114.0, 76.0, 76.0), 128.0, 152.0, 90.0)]),
        "folder-plus" => Spin(&[(R(90.0, 106.0, 76.0, 76.0), 128.0, 144.0, 90.0)]),
        "heart-pulse" => Spin(&[(R(90.0, 98.0, 76.0, 76.0), 128.0, 136.0, 90.0)]),
        "file-text" => Fill(R(84.0, 118.0, 88.0, 66.0)),
        "file-video-camera" => Parts(&[(R(114.0, 144.0, 42.0, 80.0), 12.0, 0.0)]),
        "files" => Fill(R(76.0, 138.0, 72.0, 62.0)),
        "folder" => Shine(R(40.0, 88.0, 176.0, 112.0)),
        "folder-open" => Shine(P("M76,116H228L202,200H46Z")),
        "folder-search" => Parts(&[(R(82.0, 106.0, 92.0, 92.0), 12.0, -8.0)]),
        "link" | "paperclip" | "plug" | "puzzle" | "ear" | "at-sign" | "circle-dot" => Swing(128.0, 128.0, 16.0),
        "network" => Swing(128.0, 112.0, 24.0),
        // Held by its neck and stirred.
        "flask" => Swing(128.0, 32.0, 14.0),
        "scissors" => Swing(60.0, 128.0, 14.0),
        "list-checks" => Fill(R(8.0, 0.0, 88.0, 256.0)),
        "newspaper" => Fill(R(82.0, 96.0, 112.0, 64.0)),
        "table" => Shine(R(40.0, 64.0, 176.0, 128.0)),
        "tag" => Swing(84.0, 84.0, 18.0),
        "lyrics" => Swing(60.0, 200.0, 11.0),
        "wrench" => Swing(60.0, 200.0, 13.0),
        "key" => Swing(168.0, 88.0, 18.0),
        "toolbox" => Parts(&[(R(80.0, 20.0, 96.0, 43.0), 0.0, -13.0)]),
        "circle-user-round" => Parts(&[(O(128.0, 128.0, 84.0), 0.0, -13.0)]),
        "square-user" => Parts(&[(R(49.0, 49.0, 158.0, 158.0), 0.0, -13.0)]),
        "face-slightly-smiling" => Squash(R(70.0, 92.0, 116.0, 32.0), 0.1, 108.0),
        // The flap opens.
        "mail" => Squash(R(41.0, 64.0, 174.0, 108.0), 0.25, 60.0),
        "message-circle" | "message-circle-fill" => Swing(48.0, 208.0, 9.0),
        "messages-square" => Swing(128.0, 176.0, 9.0),
        "message-square" => Fill(R(84.0, 98.0, 90.0, 60.0)),
        "message-circle-question-mark" => Parts(&[(R(84.0, 64.0, 88.0, 132.0), 0.0, -12.0)]),
        "circle-alert" | "info" => Parts(&[(R(96.0, 58.0, 64.0, 138.0), 0.0, -12.0)]),
        "triangle-alert" => Parts(&[(R(108.0, 84.0, 40.0, 112.0), 0.0, -11.0)]),
        "shield-alert" => Parts(&[(R(104.0, 76.0, 48.0, 112.0), 0.0, -11.0)]),
        "user-round-plus" => Spin(&[(R(188.0, 100.0, 68.0, 72.0), 224.0, 136.0, 90.0)]),
        // The shutter.
        "camera" => Squash(R(80.0, 84.0, 96.0, 96.0), 0.12, 132.0),
        "clapperboard" => Lean(P("M0,0H256V82H230L80,102H0Z"), 40.0, 104.0, 9.0),
        "film" => Parts(&[(R(100.0, 89.0, 56.0, 78.0), 30.0, 0.0)]),
        // The sun comes up.
        "image" => Parts(&[(R(138.0, 82.0, 36.0, 36.0), 0.0, -17.0)]),
        "mountain" => Parts(&[(R(130.0, 18.0, 68.0, 68.0), 0.0, -14.0)]),
        "list-music" => Lean(R(140.0, 92.0, 116.0, 140.0), 164.0, 208.0, -14.0),
        "tv" => Lean(R(60.0, 8.0, 136.0, 55.0), 128.0, 72.0, 13.0),
        "video" => Shine(R(33.0, 72.0, 150.0, 112.0)),
        "volume-x" | "ban" | "iphone-slash" | "lock" => Shake,
        "lock-open" => Lean(R(72.0, 0.0, 120.0, 79.0), 88.0, 80.0, -13.0),
        "circle" => Shine(O(128.0, 128.0, 88.0)),
        "circle-check" => Fill(R(74.0, 86.0, 110.0, 90.0)),
        "square-check" | "shield-check" | "seal-check" => Fill(R(74.0, 86.0, 108.0, 86.0)),
        "circle-minus" => Fill(R(76.0, 108.0, 104.0, 40.0)),
        "zoom-out" => Fill(R(66.0, 96.0, 92.0, 32.0)),
        "zoom-in" => Spin(&[(R(66.0, 66.0, 92.0, 92.0), 112.0, 112.0, 90.0)]),
        "circle-plus" | "circle-plus-fill" | "circle-x" | "circle-stop" => PLUS,
        "circle-dashed" => Round(120.0),
        "loader-circle" | "contrast" | "target" => Round(360.0),
        "command" | "square-stop" => Round(90.0),
        "ellipsis" => Parts(&[(R(40.0, 100.0, 40.0, 56.0), 0.0, -22.0), (R(108.0, 100.0, 40.0, 56.0), 0.0, -22.0), (R(176.0, 100.0, 40.0, 56.0), 0.0, -22.0)]),
        "square" => Shine(R(48.0, 48.0, 160.0, 160.0)),
        "calendar" => Shine(R(48.0, 97.0, 160.0, 111.0)),
        "calendar-clock" => Spin(&[(O(128.0, 128.0, 67.0), 128.0, 128.0, 360.0)]),
        "compass" => Spin(&[(O(128.0, 128.0, 82.0), 128.0, 128.0, 360.0)]),
        "timer" => Spin(&[(O(128.0, 136.0, 70.0), 128.0, 136.0, 360.0)]),
        "cpu" => Blink(&[R(90.0, 90.0, 76.0, 76.0)]),
        "credit-card" => Shine(R(33.0, 65.0, 190.0, 126.0)),
        "gauge" => Lean(R(96.0, 82.0, 90.0, 93.0), 110.0, 184.0, -46.0),
        "globe" | "star" => Coin,
        "heart" => Swing(128.0, 216.0, 11.0),
        "ipad" => Shine(R(57.0, 72.0, 142.0, 112.0)),
        "smartphone" => Shine(R(73.0, 66.0, 110.0, 126.0)),
        "palette" => Parts(&[(R(68.0, 140.0, 32.0, 32.0), 0.0, -11.0), (R(68.0, 84.0, 32.0, 32.0), 0.0, -11.0), (R(112.0, 60.0, 32.0, 32.0), 0.0, -11.0), (R(156.0, 84.0, 32.0, 32.0), 0.0, -11.0)]),
        "power" => Parts(&[(R(112.0, 28.0, 32.0, 110.0), 0.0, -16.0)]),
        "shield" => Shine(P("M48,56H208V112C208,170,170,200,128,214C86,200,48,170,48,112Z")),
        "sparkles" => Spin(&[(R(142.0, 4.0, 70.0, 68.0), 177.0, 39.0, 90.0), (R(190.0, 74.0, 66.0, 46.0), 224.0, 87.0, 180.0)]),
        "square-mouse-pointer" => Blink(&[R(76.0, 0.0, 62.0, 36.0), R(0.0, 84.0, 31.0, 62.0)]),
        "zap" => Blink(&[R(0.0, 0.0, 256.0, 256.0)]),
        "tram-front" => Blink(&[R(66.0, 153.0, 36.0, 36.0), R(154.0, 153.0, 36.0, 36.0)]),
        "building-2" => Blink(&[R(60.0, 98.0, 52.0, 44.0), R(60.0, 142.0, 52.0, 46.0)]),
        "keyboard" => Fill(R(33.0, 80.0, 190.0, 98.0)),
        "coffee" => Parts(&[(R(74.0, 0.0, 28.0, 72.0), 0.0, -12.0), (R(106.0, 0.0, 28.0, 72.0), 0.0, -12.0), (R(138.0, 0.0, 28.0, 72.0), 0.0, -12.0)]),
        "landmark" => Parts(&[(R(0.0, 0.0, 256.0, 104.0), 0.0, -12.0)]),
        "shopping-bag" => Swing(128.0, 48.0, 10.0),
        "trees" => Swing(128.0, 232.0, 8.0),
        "umbrella" => Swing(128.0, 24.0, 12.0),
        "wine" => Swing(128.0, 224.0, 12.0),
        _ => return None,
    })
}
impl Way {
    /// It moves whole, so it does in any weight. The parts are where Regular has them, and Duotone has the same lines.
    pub fn whole(self) -> bool { matches!(self, Go(..) | Swing(..) | Round(_) | Coin | Shake | Write) }
    /// The inside of the drawing, `p` of the way. `tint` is what Duotone has behind its lines.
    pub fn draw(self, weight: Weight, tint: &str, lines: &str, p: f32) -> Option<String> {
        if !self.whole() && !matches!(weight, Weight::Regular | Weight::Duotone) { return None; }
        let (turned, there) = (p * p * (3.0 - 2.0 * p), hill(p, 0.0, 1.0));
        let all = |how: String| format!("<g transform=\"{how}\">{tint}{lines}</g>");
        // One starts after the other, and the last ends with the whole.
        let mine = |i: usize, of: usize| { let late = 0.4 * i as f32 / of.max(2) as f32; hill(p, late, 1.0 - 0.4 * (of.max(2) - 1) as f32 / of.max(2) as f32) };
        let parts = |cuts: Vec<(Cut, String)>| {
            let holes: String = cuts.iter().map(|c| c.0.path()).collect();
            let rest = format!("<clipPath id=\"w\"><path clip-rule=\"evenodd\" d=\"M0,0H256V256H0Z{holes}\"/></clipPath><g clip-path=\"url(#w)\">{lines}</g>");
            cuts.iter().enumerate().fold(format!("{tint}{rest}"), |all, (i, (cut, how))| all + &format!("<clipPath id=\"w{i}\"><path d=\"{}\"/></clipPath><g {how}><g clip-path=\"url(#w{i})\">{lines}</g></g>", cut.path()))
        };
        Some(match self {
            Go(x, y) => all(format!("translate({:.2} {:.2})", x * there, y * there)),
            Swing(x, y, by) => all(format!("rotate({:.2} {x} {y})", by * swing(p, 1.5))),
            Round(by) => all(format!("rotate({:.2} 128 128)", by * turned)),
            Coin => { let k = (turned * PI).cos().abs().max(0.06); all(format!("translate({:.2} 0) scale({k:.3} 1)", 128.0 * (1.0 - k))) }
            Shake => all(format!("translate({:.2} 0)", 15.0 * swing(p, 2.0))),
            Write => format!("<g opacity=\"0.28\">{tint}{lines}</g><clipPath id=\"w\"><path d=\"M0,0H{:.1}V256H0Z\"/></clipPath><g clip-path=\"url(#w)\">{tint}{lines}</g>", 256.0 * turned),
            Fill(cut) => {
                let R(x, y, w, h) = cut else { return None };
                parts(vec![(cut, "opacity=\"0.22\"".into())]) + &format!("<clipPath id=\"k\"><path d=\"{}\"/></clipPath><g clip-path=\"url(#k)\">{lines}</g>", R(x, y, (w * turned).max(0.1), h).path())
            }
            Parts(all) => parts(all.iter().enumerate().map(|(i, (cut, x, y))| { let k = mine(i, all.len()); (*cut, format!("transform=\"translate({:.2} {:.2})\"", x * k, y * k)) }).collect()),
            Spin(all) => parts(all.iter().map(|(cut, x, y, by)| (*cut, format!("transform=\"rotate({:.2} {x} {y})\"", by * turned))).collect()),
            Lean(cut, x, y, by) => parts(vec![(cut, format!("transform=\"rotate({:.2} {x} {y})\"", by * there))]),
            Blink(all) => parts(all.iter().enumerate().map(|(i, cut)| {
                let late = 0.12 * i as f32;
                (*cut, format!("opacity=\"{:.3}\"", 1.0 - 0.85 * hill(p, late, 0.36).max(hill(p, late + 0.42, 0.36))))
            }).collect()),
            Squash(cut, to, around) => { let k = 1.0 - (1.0 - to) * there; parts(vec![(cut, format!("transform=\"translate(0 {:.2}) scale(1 {k:.3})\"", around * (1.0 - k)))]) }
            Shine(cut) => {
                let x = -120.0 + 400.0 * turned;
                format!("{tint}{lines}<clipPath id=\"w\"><path d=\"{}\"/></clipPath><g clip-path=\"url(#w)\"><path opacity=\"0.5\" fill=\"currentColor\" d=\"M{x:.1},256L{:.1},0h44L{:.1},256Z\"/></g>", cut.path(), x + 76.0, x + 44.0)
            }
        })
    }
}
