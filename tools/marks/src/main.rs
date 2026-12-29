//! Makes the logos of apps and clients ready for the phones, out of the very files the computer embeds: the pictures of
//! `apps/desktop/assets/services`, the logos of languages in `apps/desktop/assets/languages` and the rules its code draws them by. Both apps run it when they build, so there is no copy to drift.
//!
//! `bruh_marks <the root of the repository> <folder to write>`: a PNG for each mark, named in small letters, `marks.json` and the
//! licenses. A drawing is made into a picture with the renderer of the window. With `BRUH_SCENERY` they go with the backgrounds of
//! the window: `scenery.metal` and `scenery.json`.
mod scenery;
use resvg::{tiny_skia, usvg};
use std::{collections::BTreeSet, fs, path::Path};

/// Pixels of the longer side of a drawing: the largest a phone shows one is 40 points, at three pixels each.
const SIDE: f32 = 144.0;

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(app), Some(out)) = (args.next(), args.next()) else { panic!("bruh_marks <root> <salida>") };
    if let Err(why) = make(Path::new(&app), Path::new(&out)) {
        eprintln!("error: las marcas: {why}");
        std::process::exit(1);
    }
}

fn make(app: &Path, out: &Path) -> Result<(), String> {
    let from = app.join("apps/desktop/assets/services");
    let read = |path: &Path| fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()));
    let brand = read(&app.join("apps/desktop/src/speech/brand.rs"))?;
    let mut rules = rules(&read(&app.join("apps/desktop/src/links/logo.rs"))?, &brand)?;
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut made = BTreeSet::new();
    for entry in fs::read_dir(&from).map_err(|e| format!("{}: {e}", from.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let (Some(stem), Some(kind)) = (path.file_stem().and_then(|s| s.to_str()), path.extension().and_then(|s| s.to_str())) else { continue };
        let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (name, picture) = match kind {
            "png" => (format!("{}.png", stem.to_lowercase()), bytes),
            "svg" => (format!("{}.png", stem.to_lowercase()), draw(&bytes).map_err(|e| format!("{stem}: {e}"))?),
            "txt" | "md" => (path.file_name().unwrap().to_string_lossy().into_owned(), bytes),
            _ => continue,
        };
        write(&out.join(&name), &picture)?;
        made.insert(name);
    }
    // The clients again as a single shape, for the island, where all of them are white: the knot of Codex without the disc behind it.
    for client in ["claude", "codex", "devin", "cursor", "grok", "antigravity", "opencode"] {
        let svg = read(&from.join(format!("{client}.svg")))?;
        let plain: String = svg.lines().filter(|l| !l.trim_start().starts_with("<circle")).collect::<Vec<_>>().join("\n");
        let name = format!("ink-{client}.png");
        write(&out.join(&name), &draw(plain.as_bytes()).map_err(|e| format!("{client}: {e}"))?)?;
        made.insert(name);
    }
    // The badge of each kind of file, with the logos it names.
    let languages = languages(&brand)?;
    for logo in languages.values().filter_map(|l| l["logo"].as_str()).filter(|l| !l.is_empty()).collect::<BTreeSet<_>>() {
        let path = app.join(format!("apps/desktop/assets/languages/{logo}.svg"));
        let svg = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let name = format!("lang-{logo}.png");
        write(&out.join(&name), &draw(&svg).map_err(|e| format!("{logo}: {e}"))?)?;
        made.insert(name);
    }
    rules["languages"] = serde_json::Value::Object(languages);
    write(&out.join("marks.json"), rules.to_string().as_bytes())?;
    made.insert("marks.json".into());
    if std::env::var_os("BRUH_SCENERY").is_some() {
        write(&out.join("scenery.metal"), scenery::shader(&app.join("apps/desktop/src/scenery"))?.as_bytes())?;
        write(&out.join("scenery.json"), scenery::table(app)?.to_string().as_bytes())?;
        made.extend(["scenery.metal".into(), "scenery.json".into()]);
    }
    // A mark that was taken away there goes away here too.
    for entry in fs::read_dir(out).map_err(|e| e.to_string())?.flatten() {
        if !made.contains(&*entry.file_name().to_string_lossy()) { fs::remove_file(entry.path()).map_err(|e| e.to_string())?; }
    }
    Ok(())
}

pub(crate) fn between(text: &str, from: &str, to: &str) -> Result<String, String> {
    let at = text.find(from).ok_or(format!("no encuentro «{from}»"))? + from.len();
    let end = text[at..].find(to).ok_or(format!("no encuentro el final de «{from}»"))?;
    Ok(text[at..at + end].to_owned())
}

/// Only what changed is touched, so that a build with nothing new signs nothing again.
fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if fs::read(path).is_ok_and(|old| old == bytes) { return Ok(()); }
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn draw(svg: &[u8]) -> Result<Vec<u8>, String> {
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).map_err(|e| e.to_string())?;
    let scale = SIDE / tree.size().width().max(tree.size().height());
    let size = |side: f32| (side * scale).round().max(1.0) as u32;
    let mut picture = tiny_skia::Pixmap::new(size(tree.size().width()), size(tree.size().height())).ok_or("sin tamaño")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut picture.as_mut());
    picture.encode_png().map_err(|e| e.to_string())
}

/// What the window does with each, read from its own code: which fill their square, which are one ink and take the colour of
/// the text, and which are drawn a little larger for the air they carry. A change there that this cannot read stops the build.
fn rules(logo: &str, brand: &str) -> Result<serde_json::Value, String> {
    // Past the type, which has a bracket of its own.
    let filled = between(&logo[logo.find("const FILLED:").ok_or("no encuentro «FILLED»")?..], "= [", "]")?;
    let filled: Vec<&str> = filled.split(',').filter_map(|one| one.trim().strip_prefix('"')?.strip_suffix('"')).collect();
    let clients = |words: &str| -> Vec<String> { words.split("Client::").skip(1).map(|w| w.chars().take_while(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()).collect() };
    let mono = clients(&between(brand, "pub fn mono(client: Client) -> bool { matches!(client, ", ")")?);
    let large = clients(&between(brand, "let drawn = self.size * if matches!(self.client, ", ")")?);
    if filled.is_empty() || mono.is_empty() || large.is_empty() { return Err("las reglas salieron vacías".into()); }
    Ok(serde_json::json!({"filled": filled, "mono": mono, "large": large}))
}

/// The table of `language` in the window: which logo, two letters and colour each ending takes.
fn languages(brand: &str) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let at = brand.find("fn language(kind: &str)").ok_or("no encuentro «language»")?;
    let end = brand[at..].find("_ => return None").ok_or("no encuentro el final de «language»")?;
    let quoted = |text: &str| -> Vec<String> { text.split('"').skip(1).step_by(2).map(str::to_owned).collect() };
    let mut parts = brand[at..at + end].split("=> (");
    let first = parts.next().unwrap_or("");
    let mut endings = quoted(&first[first.rfind('{').map_or(0, |i| i + 1)..]);
    let mut all = serde_json::Map::new();
    for part in parts {
        let cut = part.rfind("),").ok_or("un lenguaje sin cerrar")?;
        let (value, next) = part.split_at(cut);
        let logo = value.split_once("logo!(\"").and_then(|(_, rest)| rest.split_once('"')).map_or("", |(name, _)| name);
        let mark = quoted(value).into_iter().nth(usize::from(!logo.is_empty())).ok_or("un lenguaje sin letras")?;
        let tone = value.rsplit_once("0x").and_then(|(_, hex)| u32::from_str_radix(hex.trim(), 16).ok()).ok_or(format!("un lenguaje sin color: {value}"))?;
        for ending in &endings { all.insert(ending.clone(), serde_json::json!({"logo": logo, "mark": mark, "tone": tone})); }
        endings = quoted(next);
    }
    if all.len() < 20 { return Err("la tabla de lenguajes salió corta".into()); }
    Ok(all)
}
