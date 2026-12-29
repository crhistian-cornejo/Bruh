//! What a model sees and touches of a phone, whoever makes it: the things on its screen, each with a reference, and the tools that use
//! them. The simulator of iPhone and the emulator of Android tell their screens in different ways; from here on they are the same.
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

/// Something on the screen. Its frame is told in the units of its own `Screen`: x, y, width and height.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node { pub role: String, pub label: String, pub value: String, pub id: String, pub enabled: bool, pub touch: bool, pub frame: [f64; 4] }
impl Node {
    pub fn middle(&self) -> (f64, f64) { (self.frame[0] + self.frame[2] / 2.0, self.frame[1] + self.frame[3] / 2.0) }
    fn area(&self) -> f64 { self.frame[2] * self.frame[3] }
    fn holds(&self, x: f64, y: f64) -> bool { let [a, b, w, h] = self.frame; x >= a && x <= a + w && y >= b && y <= b + h }
    /// How it is told: «botón «Entrar»».
    pub fn title(&self) -> String {
        let said = [&self.label, &self.value, &self.id].into_iter().find(|t| !t.is_empty()).cloned().unwrap_or_default();
        if said.is_empty() { role(&self.role).into() } else { format!("{} «{}»", role(&self.role), short(&said, 120)) }
    }
}
fn short(text: &str, most: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= most { flat } else { flat.chars().take(most).chain(['…']).collect() }
}
/// The names of iOS (without its AX) and the classes of Android, as people call them.
fn role(raw: &str) -> &'static str {
    let last = raw.rsplit(['.', '$']).next().unwrap_or(raw);
    match last {
        "Button" | "ImageButton" | "PopUpButton" | "MenuButton" | "FloatingActionButton" => "botón",
        "TextField" | "TextArea" | "EditText" | "AutoCompleteTextView" | "SearchField" | "SecureTextField" => "campo",
        "Switch" | "CheckBox" | "RadioButton" | "ToggleButton" => "interruptor",
        "Slider" | "SeekBar" => "deslizador", "Link" => "enlace", "Image" | "ImageView" => "imagen",
        "Heading" => "título", "StaticText" | "TextView" => "texto", "Tab" | "TabGroup" => "pestaña",
        _ => "elemento",
    }
}

/// The screen as it was when it was looked at. References are of this one: after a touch it is another.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screen { pub size: (f64, f64), pub nodes: Vec<Node> }
impl Screen {
    /// Only what says something or can be touched is kept, once each: a phone tells many boxes that only hold others.
    pub fn new(size: (f64, f64), all: Vec<Node>) -> Screen {
        let mut nodes: Vec<Node> = vec![];
        for n in all {
            let [x, y, w, h] = n.frame;
            let seen = w > 1.0 && h > 1.0 && x < size.0 && y < size.1 && x + w > 0.0 && y + h > 0.0;
            let whole = w >= size.0 * 0.98 && h >= size.1 * 0.9;
            let mute = n.label.is_empty() && n.value.is_empty() && (n.id.is_empty() || !n.touch);
            if !seen || whole || mute && !n.touch { continue; }
            if nodes.iter().any(|o| o.label == n.label && o.value == n.value && o.frame.iter().zip(n.frame).all(|(a, b)| (a - b).abs() < 1.5)) { continue; }
            nodes.push(n);
        }
        nodes.truncate(220);
        Screen { size, nodes }
    }
    pub fn find(&self, key: &str) -> Option<&Node> { key.trim().trim_matches(['[', ']']).strip_prefix('e')?.parse::<usize>().ok()?.checked_sub(1).and_then(|i| self.nodes.get(i)) }
    /// The smallest one under a point: what a person means when they point at it.
    pub fn under(&self, x: f64, y: f64) -> Option<usize> { (0..self.nodes.len()).filter(|&i| self.nodes[i].holds(x, y)).min_by(|&a, &b| self.nodes[a].area().total_cmp(&self.nodes[b].area())) }
    pub fn describe(&self) -> String {
        if self.nodes.is_empty() { return "La pantalla no dice qué hay en ella: guíate por la imagen y toca por x e y.".into(); }
        self.nodes.iter().enumerate().map(|(i, n)| {
            let more = [(!n.label.is_empty() && !n.value.is_empty() && n.value != n.label).then(|| format!(" = {}", short(&n.value, 80))), (!n.enabled).then(|| " (apagado)".into())];
            format!("[e{}] {}{}", i + 1, n.title(), more.into_iter().flatten().collect::<String>())
        }).collect::<Vec<_>>().join("\n")
    }
}

/// What `uiautomator dump` writes: a node for each view, with its bounds in the pixels of the screen as it is held.
pub fn android(xml: &str) -> Vec<Node> {
    static NODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<node ([^>]*?)/?>").unwrap());
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"([\w-]+)="([^"]*)""#).unwrap());
    static EDGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]").unwrap());
    let plain = |t: &str| t.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&#10;", "\n").replace("&amp;", "&");
    NODE.captures_iter(xml).filter_map(|c| {
        let all: std::collections::HashMap<&str, &str> = WORD.captures_iter(c.get(1)?.as_str()).map(|w| (w.get(1).unwrap().as_str(), w.get(2).unwrap().as_str())).collect();
        let of = |k: &str| all.get(k).map(|v| plain(v)).unwrap_or_default();
        let edge = EDGE.captures(all.get("bounds")?)?;
        let n = |i: usize| edge[i].parse::<f64>().unwrap_or(0.0);
        let (text, about, secret) = (of("text"), of("content-desc"), all.get("password") == Some(&"true"));
        let (label, value) = if about.is_empty() { (text, String::new()) } else { (about, text) };
        Some(Node { role: of("class"), label: if secret { "contraseña".into() } else { label }, value: if secret { String::new() } else { value }, id: of("resource-id").rsplit('/').next().unwrap_or("").into(),
            enabled: all.get("enabled") != Some(&"false"), touch: all.get("clickable") == Some(&"true") || all.get("long-clickable") == Some(&"true"), frame: [n(1), n(2), n(3) - n(1), n(4) - n(2)] })
    }).collect()
}

/// What is done with a phone, once its place is known.
#[derive(Clone, Debug, PartialEq)]
pub enum Act { Look, Tap { x: f64, y: f64, long: bool }, Type { at: Option<(f64, f64)>, text: String, enter: bool }, Swipe { from: (f64, f64), to: (f64, f64) }, Button(String) }
/// From what a model asked to a place on the screen. `picture` is the size of the last image it was given, whose pixels it may use.
pub fn act(tool: &str, input: &Value, screen: Option<&Screen>, picture: (f64, f64)) -> Result<Act, String> {
    let word = |k: &str| input[k].as_str().unwrap_or("").trim().to_owned();
    let first = || "Mira antes la pantalla con phone_look.".to_owned();
    let place = || -> Result<Option<(f64, f64)>, String> {
        let key = word("ref");
        if !key.is_empty() { return screen.ok_or_else(first)?.find(&key).map(|n| Some(n.middle())).ok_or_else(|| "Esa referencia ya no está: vuelve a mirar con phone_look.".into()); }
        let (Some(x), Some(y)) = (input["x"].as_f64(), input["y"].as_f64()) else { return Ok(None) };
        let s = screen.ok_or_else(first)?;
        if picture.0 < 1.0 || !(0.0..=picture.0).contains(&x) || !(0.0..=picture.1).contains(&y) { return Err(format!("Ese punto se sale de la imagen, que mide {} × {}.", picture.0, picture.1)); }
        Ok(Some((x / picture.0 * s.size.0, y / picture.1 * s.size.1)))
    };
    Ok(match tool {
        "phone_look" => Act::Look,
        "phone_tap" => { let (x, y) = place()?.ok_or("Di qué tocar: una ref de phone_look, o x e y.")?; Act::Tap { x, y, long: input["long"] == true } }
        "phone_type" => Act::Type { at: place()?, text: input["text"].as_str().unwrap_or("").into(), enter: input["enter"] == true },
        "phone_swipe" => {
            let (w, h) = screen.ok_or_else(first)?.size;
            let (x, y) = place()?.unwrap_or((w / 2.0, h / 2.0));
            // It stays away from the edges, where the system has gestures of its own.
            let (dx, dy) = (w * 0.3, h * 0.24);
            let held = |x: f64, y: f64| (x.clamp(w * 0.08, w * 0.92), y.clamp(h * 0.12, h * 0.88));
            let (from, to) = match word("to").as_str() { "up" => ((x, y + dy), (x, y - dy)), "down" => ((x, y - dy), (x, y + dy)), "left" => ((x + dx, y), (x - dx, y)), "right" => ((x - dx, y), (x + dx, y)), _ => return Err("Di hacia dónde va el dedo: up, down, left o right.".into()) };
            Act::Swipe { from: held(from.0, from.1), to: held(to.0, to.1) }
        }
        "phone_button" => Act::Button(word("name")),
        _ => return Err("No conozco esa herramienta.".into()),
    })
}

pub const TOOLS: [&str; 5] = ["phone_look", "phone_tap", "phone_type", "phone_swipe", "phone_button"];
/// The hands of a model on a phone of Bruh.
pub fn tools() -> Vec<Value> {
    let which = json!({"type": "string", "enum": ["android", "iphone"], "description": "Cuál, si tienes los dos encendidos"});
    let make = |name: &str, about: &str, mut fields: Value, need: Value| { fields["system"] = which.clone(); json!({"name": name, "description": about, "inputSchema": {"type": "object", "properties": fields, "required": need}}) };
    let (key, x, y) = (json!({"type": "string", "description": "La de phone_look: «e4»"}), json!({"type": "number", "description": "En vez de ref: píxeles de la última imagen"}), json!({"type": "number"}));
    vec![
        make("phone_look", "Mira el teléfono que encendiste con phone_open: una imagen de su pantalla y lo que hay en ella, cada cosa con su referencia. Úsala para comprobar con tus ojos la app que haces.", json!({}), json!([])),
        make("phone_tap", "Toca algo del teléfono por su referencia, o un punto, y dice cómo queda la pantalla. No hace falta adb, simctl ni idb.", json!({"ref": key, "x": x, "y": y, "long": {"type": "boolean", "description": "Mantener pulsado"}}), json!([])),
        make("phone_type", "Escribe en el teléfono, en cualquier idioma. Con ref, antes toca ese campo. Con enter, además lo envía.", json!({"text": {"type": "string"}, "ref": key, "enter": {"type": "boolean"}}), json!(["text"])),
        make("phone_swipe", "Desliza el dedo por el teléfono: up muestra lo que hay más abajo. Con ref, empieza sobre ese elemento.", json!({"to": {"type": "string", "enum": ["up", "down", "left", "right"]}, "ref": key}), json!(["to"])),
        make("phone_button", "Un botón del teléfono: home, lock, rotate, y en Android también back y recents.", json!({"name": {"type": "string", "enum": ["home", "back", "recents", "lock", "rotate"]}}), json!(["name"])),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn node(role: &str, label: &str, frame: [f64; 4]) -> Node { Node { role: role.into(), label: label.into(), enabled: true, frame, ..Node::default() } }
    fn screen() -> Screen { Screen::new((400.0, 800.0), vec![node("Application", "Demo", [0.0, 0.0, 400.0, 800.0]), node("Group", "", [0.0, 0.0, 300.0, 300.0]), node("Button", "Entrar", [100.0, 200.0, 200.0, 40.0]), node("Button", "Entrar", [100.0, 200.0, 200.0, 40.0]), node("StaticText", "Hola", [0.0, 100.0, 400.0, 200.0])]) }
    #[test]
    fn only_what_says_something_has_a_reference() {
        let s = screen();
        assert_eq!(s.describe(), "[e1] botón «Entrar»\n[e2] texto «Hola»");
        assert_eq!((s.find("e1").map(Node::middle), s.find("[e2]").is_some(), s.find("e3"), s.find("e0")), (Some((200.0, 220.0)), true, None, None));
        assert_eq!((s.under(150.0, 210.0), s.under(10.0, 150.0), s.under(10.0, 700.0)), (Some(0), Some(1), None));
    }
    #[test]
    fn a_tap_is_said_by_its_reference_or_by_the_pixels_of_the_picture() {
        let s = screen();
        assert_eq!(act("phone_tap", &json!({"ref": "e1"}), Some(&s), (0.0, 0.0)), Ok(Act::Tap { x: 200.0, y: 220.0, long: false }));
        assert_eq!(act("phone_tap", &json!({"x": 100, "y": 100}), Some(&s), (200.0, 400.0)), Ok(Act::Tap { x: 200.0, y: 200.0, long: false }));
        for (input, seen) in [(json!({"ref": "e9"}), Some(&s)), (json!({"ref": "e1"}), None), (json!({"x": 900, "y": 1}), Some(&s)), (json!({}), Some(&s))] { assert!(act("phone_tap", &input, seen, (200.0, 400.0)).is_err(), "{input}"); }
        let Ok(Act::Swipe { from, to }) = act("phone_swipe", &json!({"to": "up"}), Some(&s), (1.0, 1.0)) else { panic!() };
        assert!(from.1 > to.1 && from.0 == to.0);
    }
    #[test]
    fn the_views_of_android() {
        let xml = r#"<?xml version='1.0'?><hierarchy rotation="0"><node index="0" text="" resource-id="" class="android.widget.FrameLayout" content-desc="" clickable="false" enabled="true" password="false" bounds="[0,0][1080,2400]"><node text="Entrar &amp; ver" resource-id="com.demo:id/go" class="android.widget.Button" content-desc="" clickable="true" enabled="false" password="false" bounds="[100,200][300,260]" /><node text="hola123" class="android.widget.EditText" content-desc="" clickable="true" enabled="true" password="true" bounds="[0,300][500,400]" /></node></hierarchy>UI hierchary dumped to: /dev/tty"#;
        let s = Screen::new((1080.0, 2400.0), android(xml));
        assert_eq!(s.describe(), "[e1] botón «Entrar & ver» (apagado)\n[e2] campo «contraseña»");
        assert_eq!(s.nodes[0].frame, [100.0, 200.0, 200.0, 60.0]);
    }
}
