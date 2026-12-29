//! The backgrounds of the window, for the phone: the very scenes of `apps/desktop/src/scenery`, turned from the language of its shaders
//! into the one of the iPhone's chip, and the table of their names and colours. What cannot be read stops the build.
use crate::between;
use naga::{back::msl, front::wgsl, valid};
use serde_json::{Value, json};
use std::{collections::HashMap, fs, path::Path};

/// The files of the shader are the ones `press.rs` puts together, in its order.
pub fn shader(folder: &Path) -> Result<String, String> {
    let read = |name: &str| fs::read_to_string(folder.join(name)).map_err(|e| format!("{name}: {e}"));
    let press = read("press.rs")?;
    let joined = between(&press, "pub const SHADER: &str = concat!(", ");")?;
    let mut source = String::new();
    for part in joined.split("include_str!(\"").skip(1) { source += &read(part.split('"').next().unwrap_or(""))?; }
    let module = wgsl::parse_str(&source).map_err(|e| e.emit_to_string(&source))?;
    let info = valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty()).validate(&module).map_err(|e| format!("las escenas no valen: {e:?}"))?;
    // A buffer for each group and one sampler, whichever way of drawing it is.
    let slot = |group, binding, target| (naga::ResourceBinding { group, binding }, target);
    let resources = [
        slot(0, 0, msl::BindTarget { buffer: Some(0), ..Default::default() }),
        slot(0, 1, msl::BindTarget { sampler: Some(msl::BindSamplerTarget::Resource(0)), ..Default::default() }),
        slot(1, 0, msl::BindTarget { buffer: Some(1), ..Default::default() }),
        slot(1, 1, msl::BindTarget { texture: Some(0), ..Default::default() }),
    ];
    let mut options = msl::Options { lang_version: (2, 4), fake_missing_bindings: false, force_loop_bounding: false, ..Default::default() };
    for entry in &module.entry_points {
        options.per_entry_point_map.insert(entry.name.clone(), msl::EntryPointResources { resources: resources.iter().cloned().collect(), ..Default::default() });
    }
    let (text, told) = msl::write_string(&module, &info, &options, &msl::PipelineOptions::default()).map_err(|e| format!("las escenas en Metal: {e}"))?;
    // The phone asks for them by these names.
    for (entry, name) in module.entry_points.iter().zip(&told.entry_point_names) {
        if !name.as_ref().is_ok_and(|n| *n == entry.name) { return Err(format!("«{}» cambió de nombre", entry.name)); }
    }
    for name in ["scene_vertex", "scene_fragment", "life_fragment"] {
        if !module.entry_points.iter().any(|e| e.name == name) { return Err(format!("falta «{name}»")); }
    }
    Ok(text)
}

/// Every background in the order the shader knows them by, and the washes of two colours. Colours go (in the dark, in the light).
pub fn table(app: &Path) -> Result<Value, String> {
    let read = |path: &Path| fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()));
    let words = words(&app.join("crates/lang/words"))?;
    let place = read(&app.join("apps/desktop/src/scenery/place.rs"))?;
    let press = read(&app.join("apps/desktop/src/scenery/press.rs"))?;
    let kinds: Vec<String> = between(&place, "pub enum Landscape {", "}")?.split(',').map(|k| k.trim().to_owned()).filter(|k| !k.is_empty()).collect();
    let still = between(&place, "self.kind() >= ", ".kind()")?;
    let still = kinds.iter().position(|k| *k == still).ok_or("no sé dónde empiezan los gradientes")?;
    let (aside, share) = between(&press, "match PLACES[self.kind as usize] {", "* ")?.split_once("=> (1.0 - width)").map(|(names, _)| names.to_owned()).zip(between(&press, "(1.0 - width) * ", ",").ok()).ok_or("no sé qué escenas van a un lado")?;
    let share: f64 = share.trim().parse().map_err(|_| "el desvío no es un número")?;
    let aside: Vec<&str> = aside.split('|').filter_map(|n| n.trim().strip_prefix("Landscape::")).map(str::trim).collect();
    let lands = rows(&between(&place, "const LANDS:", "\n];")?, "land(\"")?;
    if lands.len() != kinds.len() || kinds.len() < 40 { return Err(format!("{} fondos con nombre y {} dibujados", lands.len(), kinds.len())); }
    let named = |title: &str| -> Result<Value, String> {
        let other = words.get(title).ok_or(format!("«{title}» no está traducido"))?;
        Ok(json!({"es": title, "en": other.0, "zh": other.1}))
    };
    let mut places = Vec::new();
    for (at, land) in lands.iter().enumerate() {
        let [a, b, c, d] = land.colours[..] else { return Err(format!("«{}» no tiene cuatro colores", land.key)) };
        places.push(json!({"key": land.key, "name": named(&land.title)?, "accent": [a, b], "ground": [c, d], "still": at >= still, "aside": if aside.contains(&kinds[at].as_str()) { share } else { 0.0 }}));
    }
    let mut washes = Vec::new();
    for one in rows(&between(&place, "pub const PALETTES:", "\n];")?, "palette(\"")? {
        let [tint, a, b, c, d] = one.colours[..] else { return Err(format!("«{}» no tiene cinco colores", one.key)) };
        washes.push(json!({"key": one.key, "name": named(&one.title)?, "tint": tint, "dark": [a, b], "light": [c, d]}));
    }
    if washes.is_empty() { return Err("no hay paletas".into()); }
    Ok(json!({"places": places, "washes": washes}))
}

struct Line { key: String, title: String, colours: Vec<u32> }
/// `land("key", mark!(title), (0x…, 0x…), …)`, one after another.
fn rows(text: &str, each: &str) -> Result<Vec<Line>, String> {
    text.split(each).skip(1).map(|one| {
        let mut quoted = one.split('"');
        let (key, title) = (quoted.next().unwrap_or("").to_owned(), quoted.nth(1).ok_or("un fondo sin nombre")?.to_owned());
        let colours = one.split("0x").skip(1).map(|hex| u32::from_str_radix(&hex.chars().take_while(char::is_ascii_hexdigit).collect::<String>(), 16).map_err(|_| format!("un color de «{key}» no se entiende"))).collect::<Result<_, _>>()?;
        Ok(Line { key, title, colours })
    }).collect()
}

/// What each text of the window says in English and in Chinese.
fn words(folder: &Path) -> Result<HashMap<String, (String, String)>, String> {
    let mut all = HashMap::new();
    for entry in fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "json") { continue; }
        let table: HashMap<String, Value> = serde_json::from_slice(&fs::read(&path).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", path.display()))?;
        for (key, value) in table { if let (Some(en), Some(zh)) = (value[0].as_str(), value[1].as_str()) { all.insert(key, (en.to_owned(), zh.to_owned())); } }
    }
    Ok(all)
}
