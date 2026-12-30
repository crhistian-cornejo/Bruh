//! What some icons do once when the pointer comes to them: the bars of the voice speak, a commit climbs the branch, the bell rings.
//! It is the inside of the drawing that moves, in its own grid of 256, and it ends as it began: at rest it is the icon of Phosphor.
use super::Weight;
use std::f32::consts::{PI, TAU};

/// How long it lasts, in seconds, and in how many drawings: they are kept by the window, so there is an end to them.
pub const LONG: f32 = 0.9;
pub const FRAMES: u32 = 48;

/// The ones with a drawing of their own; the rest are in `ways`.
const ALL: &[&str] = &[
    "audio-lines", "mic", "mic-off", "phone", "brain", "git-branch", "git-fork", "inbox", "music", "volume-1", "volume-2", "bell-dot", "users", "shapes",
    "clock", "eye", "search", "message-circle-more", "activity", "terminal", "sliders-horizontal", "binoculars",
];

/// A part of the drawing, cut by a shape of the grid, moved on its own.
fn piece(n: usize, body: &str, cut: &str, how: &str) -> String {
    // The cut stays with the part, so it is inside what moves.
    format!("<clipPath id=\"c{n}\"><path d=\"{cut}\"/></clipPath><g {how}><g clip-path=\"url(#c{n})\">{body}</g></g>")
}
fn boxed(x: f32, y: f32, w: f32, h: f32) -> String { format!("M{x},{y}h{w}v{h}h-{w}Z") }
/// Taller or shorter around a height.
fn tall(k: f32, around: f32) -> String { format!("transform=\"translate(0 {:.2}) scale(1 {k:.3})\"", around * (1.0 - k)) }
/// From nothing to nothing within its own stretch of the whole.
pub(super) fn hill(p: f32, from: f32, long: f32) -> f32 { let t = ((p - from) / long).clamp(0.0, 1.0); (t * PI).sin() }
/// To one side and the other, less each time.
pub(super) fn swing(p: f32, times: f32) -> f32 { (p * TAU * times).sin() * (1.0 - p) }

/// Whether it does something once under the pointer.
pub fn moves(key: &str) -> bool { ALL.contains(&key) || super::ways::way(key).is_some() }

/// The drawing `p` of the way through, none when it does not move or is one of the solid ones.
pub fn at(key: &str, weight: Weight, svg: &str, p: f32) -> Option<String> {
    if !(p > 0.0 && p < 1.0) { return None; }
    let open = svg.find('>')? + 1;
    let close = svg.rfind("</svg>")?;
    let (head, body) = (&svg[..open], &svg[open..close]);
    // The tint of Duotone comes first, and stays whole under a part of the lines that moves inside it.
    let (tint, lines) = body.split_at(if weight == Weight::Duotone { body.rfind("<path").unwrap_or(0) } else { 0 });
    if !ALL.contains(&key) { return Some(format!("{head}{}</svg>", super::ways::way(key)?.draw(weight, tint, lines, p)?)); }
    if !matches!(weight, Weight::Regular | Weight::Duotone) { return None; }
    let whole = |how: String| format!("<g transform=\"{how}\">{body}</g>");
    let inside = match key {
        // Each bar at its own pace, as a voice.
        "audio-lines" => (0..5).map(|i| {
            let k = 1.0 - (p * PI).sin() * (0.32 + 0.30 * (p * TAU * 2.0 + i as f32 * 2.1).sin());
            piece(i, body, &boxed(28.0 + 40.0 * i as f32, 0.0, 40.0, 256.0), &tall(k, 128.0))
        }).collect(),
        // The voice fills it and goes down.
        "mic" => {
            let level = 120.0 * (p * PI).sin() * (0.62 + 0.38 * (p * TAU * 2.5).sin());
            format!("{body}<clipPath id=\"c\"><path d=\"M96,64a32,32,0,0,1,64,0v64a32,32,0,0,1-64,0Z\"/></clipPath><rect x=\"96\" y=\"{:.1}\" width=\"64\" height=\"{level:.1}\" clip-path=\"url(#c)\"/>", 160.0 - level)
        }
        // It says no.
        "mic-off" => whole(format!("translate({:.2} 0)", 16.0 * swing(p, 2.0))),
        "phone" => whole(format!("rotate({:.2} 128 128)", 15.0 * (p * TAU * 4.0).sin() * (p * PI).sin())),
        "bell-dot" => whole(format!("rotate({:.2} 128 24)", 16.0 * swing(p, 2.0))),
        "music" => whole(format!("rotate({:.2} 128 216)", 12.0 * swing(p, 1.5))),
        // It opens a little, in its two halves, to take something in.
        "brain" => { let d = 14.0 * (p * PI).sin(); [(0.0, -d), (128.0, d)].iter().enumerate().map(|(n, (x, d))| piece(n, body, &boxed(*x, 0.0, 128.0, 256.0), &format!("transform=\"translate({d:.2} 0)\""))).collect() }
        // A commit goes up from the first one to the end of the branch.
        "git-branch" => {
            const WAY: [(f32, f32); 4] = [(80.0, 192.0), (80.0, 128.0), (200.0, 128.0), (200.0, 64.0)];
            let long = |i: usize| (WAY[i + 1].0 - WAY[i].0).abs() + (WAY[i + 1].1 - WAY[i].1).abs();
            let eased = p * p * (3.0 - 2.0 * p);
            let (mut left, mut i) = (eased * (long(0) + long(1) + long(2)), 0);
            while i < 2 && left > long(i) { left -= long(i); i += 1; }
            let t = (left / long(i)).min(1.0);
            let (x, y) = (WAY[i].0 + (WAY[i + 1].0 - WAY[i].0) * t, WAY[i].1 + (WAY[i + 1].1 - WAY[i].1) * t);
            format!("{body}<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{:.1}\"/>", 22.0 * (p * PI).sin().powf(0.4))
        }
        // One goes up from the first and parts in two, one for each side.
        "git-fork" => {
            let eased = p * p * (3.0 - 2.0 * p) * 192.0;
            let up = |from: f32, gone: f32| from - gone.clamp(0.0, 64.0);
            let (aside, y) = ((eased - 64.0).clamp(0.0, 64.0), if eased < 64.0 { up(192.0, eased) } else { up(128.0, eased - 128.0) });
            let r = 22.0 * (p * PI).sin().powf(0.4);
            [128.0 - aside, 128.0 + aside].iter().fold(body.to_owned(), |all, x| all + &format!("<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{r:.1}\"/>"))
        }
        // A letter falls into the tray.
        "inbox" => {
            let y = 52.0 + 124.0 * p * p;
            format!("{body}<clipPath id=\"t\"><path d=\"M48,48H208V152H180L148,176H108L76,152H48Z\"/></clipPath><g clip-path=\"url(#t)\"><rect x=\"88\" y=\"{y:.1}\" width=\"80\" height=\"16\" rx=\"8\" opacity=\"{:.3}\"/></g>", (p * 6.0).min(1.0))
        }
        // The waves leave it, first the near one.
        "volume-1" | "volume-2" => [(0.0, 170.0, 1.0), (170.0, 39.0, 1.0 - hill(p, 0.0, 0.6)), (209.0, 47.0, 1.0 - hill(p, 0.25, 0.75))].iter().enumerate()
            .map(|(n, (x, w, seen))| piece(n, body, &boxed(*x, 0.0, *w, 256.0), &format!("opacity=\"{seen:.3}\""))).collect(),
        // They greet: the one in front, and then the one behind.
        "users" => ["M0,0H144V140L152,172L172,186V256H0Z", "M144,0H256V256H172V186L152,172L144,140Z"].iter().enumerate()
            .map(|(n, cut)| piece(n, body, cut, &format!("transform=\"translate(0 {:.2})\"", -22.0 * hill(p, 0.35 * n as f32, 0.55)))).collect(),
        // One jumps after the other.
        "shapes" => ["M0,0H102V130H122V256H0Z", "M102,0H256V136H122V130H102Z", "M122,136H256V256H122Z"].iter().enumerate()
            .map(|(n, cut)| piece(n, body, cut, &format!("transform=\"translate(0 {:.2})\"", -20.0 * hill(p, 0.22 * n as f32, 0.5)))).collect(),
        // The hands go round once.
        "clock" => {
            let turn = 360.0 * p * p * (3.0 - 2.0 * p);
            let hands = "M50,128a78,78,0,1,0,156,0a78,78,0,1,0,-156,0Z";
            format!("<clipPath id=\"r\"><path clip-rule=\"evenodd\" d=\"M0,0H256V256H0Z{hands}\"/></clipPath><g clip-path=\"url(#r)\">{body}</g>") + &piece(1, body, hands, &format!("transform=\"rotate({turn:.2} 128 128)\""))
        }
        "eye" => format!("<g {}>{body}</g>", tall(1.0 - 0.88 * hill(p, 0.05, 0.5), 128.0)),
        // It looks around.
        "search" => { let a = p * TAU; whole(format!("translate({:.2} {:.2})", 18.0 * a.sin(), 18.0 * (a.cos() - 1.0) * 0.6)) }
        // They look to one side and to the other.
        "binoculars" => { let a = swing(p, 1.0); whole(format!("translate({:.2} 0) rotate({:.2} 128 56)", 12.0 * a, 7.0 * a)) }
        // Somebody is writing.
        "message-circle-more" => {
            let rest = "M0,0H256V108H0ZM0,148H256V256H0ZM0,108H68V148H0ZM196,108H256V148H196Z";
            tint.to_owned() + &piece(9, lines, rest, "") + &(0..3).map(|i| piece(i, lines, &boxed(66.0 + 44.0 * i as f32, 112.0, 44.0, 32.0), &format!("transform=\"translate(0 {:.2})\"", -22.0 * hill(p, 0.18 * i as f32, 0.5)))).collect::<String>()
        }
        // The line is written again, as on a screen of a hospital.
        "activity" => { let x = -56.0 + 312.0 * p; piece(0, body, &boxed(-60.0, 0.0, (x + 60.0).max(0.1), 256.0), "") + &piece(1, body, &boxed(x + 56.0, 0.0, 320.0, 256.0), "") }
        // Its cursor blinks; the screen behind it does not.
        "terminal" => {
            let out = (0.15..0.4).contains(&p) || (0.6..0.85).contains(&p);
            let cursor = boxed(130.0, 146.0, 52.0, 26.0);
            let rest = "M0,0H256V146H0ZM0,172H256V256H0ZM0,146H130V172H0ZM182,146H256V172H182Z";
            tint.to_owned() + &piece(0, lines, rest, "") + &if out { String::new() } else { piece(1, lines, &cursor, "") }
        }
        // Each knob slides along its line and comes back.
        "sliders-horizontal" => [(104.0, 80.0, 56.0), (168.0, 176.0, -56.0)].iter().map(|(x, y, far)| {
            let x = x + far * (p * PI).sin();
            let tone = if weight == Weight::Duotone { format!("<circle cx=\"{x:.1}\" cy=\"{y}\" r=\"24\" opacity=\"0.34\"/>") } else { String::new() };
            format!("{tone}<path fill=\"none\" stroke=\"currentColor\" stroke-width=\"16\" stroke-linecap=\"round\" d=\"M40,{y}H{:.1}M{:.1},{y}H216\"/><circle cx=\"{x:.1}\" cy=\"{y}\" r=\"24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"16\"/>", x - 24.0, x + 24.0)
        }).collect(),
        _ => return None,
    };
    Some(format!("{head}{inside}</svg>"))
}
