//! The canvas tools: what a model puts there, reads and changes by parts, looks at and lays out (`Desk.swift`). They run on the window.
use super::{shot, studio::{self, Aim}, team::Craft};
use crate::room::{BackIn, Room};
use bruh_core::{board::{art, Board, Kind, Piece, Wire, design, layers, sides, store}, door::Part};
use gpui::{AsyncWindowContext, WeakEntity};
use serde_json::{Value, json};
use std::{path::Path, time::Duration};

const NAMES: [&str; 7] = ["add_design", "read_canvas", "edit_design", "look_design", "arrange_canvas", "add_media", "make_art"];
pub fn answers(tool: &str) -> bool { NAMES.contains(&tool) }

/// What each one is told as. Short: every turn that loads them reads it.
pub fn offered() -> Vec<Value> {
    let tool = |name: &str, about: &str, fields: Value, need: &[&str], reads: bool| json!({"name": name, "description": about, "inputSchema": {"type": "object", "properties": fields, "required": need},
        "annotations": {"readOnlyHint": reads, "destructiveHint": false, "openWorldHint": false}});
    let text = |about: &str| json!({"type": "string", "description": about});
    let number = || json!({"type": "number"});
    let by = || json!({"type": "string", "enum": Craft::KEYS, "description": "Qué oficio lo hace: el usuario ve un cursor con ese nombre"});
    let map = |about: &str| json!({"type": "object", "description": about});
    let position = json!({"type": "string", "enum": ["before", "after", "start", "end"], "description": "Antes o después de la capa, o dentro al principio o al final"});
    vec![
        tool("add_design", "Pone en el lienzo de Bruh un diseño de una página, una pantalla de app o un componente, para que el usuario lo vea mientras lo escribes, lo edite con IA y lo exporte como HTML, TypeScript o Swift. Úsala siempre que pida diseñar o prototipar una interfaz, salvo que quiera los archivos en un proyecto. Un solo documento HTML con su CSS y su JavaScript dentro, sin nada de la red (las imágenes, del lienzo) y con un id en cada sección. En el modo Canvas, solo el armazón: el resto entra con edit_design, un grupo visual por llamada. Para cambiar uno que ya está, edit_design.",
            json!({"name": text("De dos a cuatro palabras"), "html": text("El documento completo"), "path": text("O la ruta de un archivo .html ya escrito"), "format": {"type": "string", "enum": ["page", "tablet", "phone", "component"]}, "by": by(),
                "replace": text("El id de un diseño que ya está en el lienzo, para guardar este documento como su versión nueva en vez de añadir otro")}), &["name"], false),
        tool("read_canvas", "Lo que hay en el lienzo de Bruh. Sin id, la lista de piezas, dónde están, cómo se conectan y cuál está seleccionada. Con el id de un diseño, su esquema de capas y sus variables de color, no el código. Úsala cuando el mensaje hable del lienzo, de un diseño o de una referencia visual.",
            json!({"id": text("El id de una pieza"), "layer": text("El id de una capa del esquema, para ver su código"), "find": text("Busca las capas que dicen o se llaman así"), "format": {"type": "string", "enum": ["html"], "description": "El documento entero. Solo si hace falta todo"}}), &[], true),
        tool("edit_design", "Cambia partes de un diseño del lienzo sin reescribirlo: todo o nada, y queda como versión nueva que el usuario puede deshacer. Las capas se nombran con los ids de read_canvas. set_text{layer,text} · set_styles{layer,styles} (valor vacío quita) · set_attributes{layer,attributes} · replace{layer,html} · insert{layer,position,html} · remove{layer} · move{layer,to,position} · duplicate{layer} (los id de la copia acaban en -2) · set_variables{variables}. Para CSS nuevo, insert al final de head>style.",
            json!({"id": text("El id del diseño"), "operations": {"type": "array", "minItems": 1, "maxItems": 60, "items": {"type": "object", "required": ["op"], "properties": {
                "op": {"type": "string", "enum": ["set_text", "set_styles", "set_attributes", "replace", "insert", "remove", "move", "duplicate", "set_variables"]}, "layer": text("El id de la capa"), "text": text("El texto nuevo"),
                "styles": map("Propiedades CSS y su valor"), "attributes": map("Atributos y su valor; null lo quita"), "html": text("El código que entra"), "to": text("Con move, la capa de destino"), "position": position, "variables": map("Variables de :root y su valor")}}},
                "said": text("En pocas palabras, qué cambia: así se llama la versión"), "by": by()}), &["id", "operations"], false),
        tool("look_design", "Una foto de un diseño del lienzo, para juzgar cómo quedó, con lo que falla de accesibilidad y en qué capa.", json!({"id": text("El id del diseño"), "width": {"type": "integer", "minimum": 240, "maximum": 1920, "description": "Colocado a este ancho en px (390 móvil, 820 tableta, 1280 ordenador). Sin él, el suyo"}, "compare": {"type": "boolean", "description": "Con las referencias del usuario al lado. La primera vez van solas"}}), &["id"], true),
        tool("arrange_canvas", "Coloca piezas del lienzo: posición, tamaño, nombre, alinear y repartir. No cambia su contenido.",
            json!({"items": {"type": "array", "minItems": 1, "maxItems": 100, "items": {"type": "object", "required": ["id"], "properties": {"id": text("El id de la pieza"), "x": number(), "y": number(), "w": number(), "h": number(), "name": text("Nombre nuevo")}}},
                "align": {"type": "string", "enum": ["left", "center", "right", "top", "middle", "bottom"], "description": "Alinea las de items entre sí"}, "distribute": {"type": "string", "enum": ["horizontal", "vertical"], "description": "Deja el mismo hueco entre las de items"}}), &["items"], false),
        tool("add_media", "Pone en el lienzo una imagen, un vídeo, un personaje o una nota con su texto. Con make true la crea ya con el generador que eligió el usuario y devuelve enseguida la dirección con la que va en un diseño: se rellena sola cuando acaba. Crear gasta cuota: solo en el modo Canvas o si lo pidió; sin make, lo decide él con el botón de la pieza.",
            json!({"kind": {"type": "string", "enum": ["image", "video", "character", "text"]}, "name": text("De dos a cuatro palabras"), "prompt": text("Con qué se creará, con todo detalle, o lo que dice la nota"), "ratio": text("«1:1», «16:9», «9:16»…"),
                "seconds": {"type": "integer", "description": "De un vídeo"}, "after": text("El id de la pieza a cuyo lado va y con la que se conecta"), "make": {"type": "boolean", "description": "Crearla ahora"},
                "path": text("Un archivo de imagen o vídeo que ya existe, en vez de crearla"), "by": by()}), &["kind", "name", "prompt"], false),
        tool("make_art", "Dibuja un material o un vector para los diseños del lienzo, al momento, sin gastar cuota y nítido a cualquier tamaño. Devuelve el background listo para el css. Cubren todo: mesh (malla de color), aurora, topography (curvas de nivel), halftone (semitono), rays, rings, blob, dunes, constellation. Se repiten: dots, grid, lines, crosses, waves, checks, hexagons, triangles, scales, grain. Con kind vector guarda un svg tuyo (ilustración, logo, motivo) para usarlo en varios sitios.",
            json!({"kind": {"type": "string", "enum": art::FULL.iter().chain(&art::TILES).chain(&["vector"]).collect::<Vec<_>>()}, "colors": {"type": "array", "maxItems": 8, "items": {"type": "string"}, "description": "En hex o rgb(). En una malla, la primera es el fondo; en una trama, el trazo"},
                "background": text("Color de detrás. Sin él, en una trama se ve lo que haya debajo"), "size": {"type": "number", "description": "Tamaño de lo que se repite, en px"}, "weight": {"type": "number", "description": "Grosor del trazo o del punto"}, "angle": number(),
                "grain": {"type": "number", "description": "De 0 a 1"}, "seed": {"type": "integer", "description": "Otro número, otra versión"}, "ratio": text("De lo que cubre todo: «16:9», «1:1»…"), "svg": text("Con kind vector: el dibujo completo, con viewBox"),
                "place": {"type": "boolean", "description": "Ponerlo también en el lienzo como imagen"}, "name": text("De dos a cuatro palabras"), "by": by()}), &["kind"], false),
    ]
}

/// The whole page a model hands over, written or read from a file it made.
fn document(home: &Path, input: &Value) -> Result<String, String> {
    let mut html = input["html"].as_str().unwrap_or("").to_owned();
    if html.is_empty() && !input["path"].is_null() {
        let file = crate::tools::readable(home, &input["path"])?;
        if !file.extension().is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm")) { return Err("path tiene que ser un archivo .html.".into()); }
        if std::fs::metadata(&file).is_ok_and(|m| m.len() < 2_000_000) { html = std::fs::read_to_string(&file).unwrap_or_default(); }
    }
    design::page(&html, true).filter(|p| p.len() < 2_000_000).ok_or_else(|| "Falta el documento HTML completo, de <!doctype html> a </html>, en html o en path.".into())
}

fn word<'a>(input: &'a Value, key: &str) -> &'a str { input[key].as_str().unwrap_or("").trim() }
/// Models write numbers as text now and then.
fn number(value: &Value) -> Option<f64> { value.as_f64().or_else(|| value.as_str()?.trim().parse().ok()).filter(|n| n.is_finite()) }

/// A design read by parts: its layers, one of them, what is found or, when asked, the whole of it.
fn page(p: &Piece, input: &Value) -> String {
    let (name, layer, find) = (&p.name, word(input, "layer"), word(input, "find"));
    if p.html.is_empty() { return format!("«{name}» todavía está vacío."); }
    if word(input, "format") == "html" { return format!("«{name}»:\n```html\n{}\n```", p.html); }
    if !layer.is_empty() {
        let Some(code) = layers::source(&p.html, layer) else { return format!("No hay ninguna capa «{layer}» en «{name}». Lee su esquema con read_canvas, solo con id.") };
        // One that is most of the page is better read by what it holds.
        if code.len() > 30_000 { return format!("«{layer}» es muy larga ({} caracteres). Estas son sus capas:\n{}", code.len(), layers::outline(&p.html, Some(layer), layers::DEPTH)); }
        return format!("«{layer}» de «{name}»:\n```html\n{code}\n```");
    }
    if !find.is_empty() {
        let found = layers::find(&p.html, find);
        return if found.is_empty() { format!("Nada en «{name}» dice «{find}».") } else { format!("En «{name}»:\n{}", found.join("\n")) };
    }
    let version = if p.label().is_empty() { String::new() } else { format!(", versión {}", p.number()) };
    let locked = if p.locked { ", bloqueado por el usuario: no lo cambies" } else { "" };
    let variables: Vec<String> = layers::variables(&p.html).into_iter().take(60).map(|(k, v)| format!("{k}: {}", v.chars().take(80).collect::<String>())).collect();
    let variables = if variables.is_empty() { String::new() } else { format!("\nVariables: {}", variables.join("; ")) };
    format!("«{name}», {}×{}{version}{locked}. Sus capas (id <etiqueta.clase> «texto»):\n{}{variables}\nCon layer ves el código de una y con edit_design la cambias; el CSS está en head>style.", p.w as i64, p.h as i64, layers::outline(&p.html, None, layers::DEPTH))
}

/// The canvas as a model reads it: the list of what there is, or one piece.
fn survey(home: &Path, board: &Board, picked: Option<&str>, making: &[String], input: &Value) -> String {
    let id = word(input, "id");
    let file = |f: &str| store::folder(home, &board.id).join(f).to_string_lossy().into_owned();
    if !id.is_empty() {
        let Some(p) = board.piece(id) else { return "Esa pieza ya no está en el lienzo.".into() };
        if p.kind == Kind::Page { return page(p, input); }
        return format!("«{}», {}.{} Texto: {}", p.name, p.kind.named(), p.file.as_deref().map(|f| format!(" Archivo: {}. En un diseño: {}.", file(f), store::address(f, &board.id))).unwrap_or_default(), p.prompt);
    }
    if board.pieces.is_empty() { return "El lienzo está vacío.".into(); }
    let rows: Vec<String> = board.pieces.iter().map(|p| {
        let version = if p.label().is_empty() { String::new() } else { format!(" {}", p.label()) };
        let at = format!(" · en {},{} · {}×{}", p.x as i64, p.y as i64, p.w as i64, p.h as i64);
        let marks: String = [(making.contains(&p.id), "creándose"), (p.empty() && !making.contains(&p.id), "sin crear"), (p.locked, "bloqueada"), (p.hidden, "oculta"), (picked == Some(p.id.as_str()), "seleccionada")].iter().filter(|m| m.0).map(|m| format!(" · {}", m.1)).collect();
        let note = if p.kind == Kind::Text { format!(": {}", p.prompt.chars().take(300).collect::<String>()) } else { String::new() };
        format!("- {} · {} «{}»{version}{at}{marks}{note}", p.id, p.kind.named(), p.name)
    }).collect();
    let project = board.project.as_deref().and_then(|p| Path::new(p).file_name()).map_or("libre".into(), |n| format!("del proyecto {}", n.to_string_lossy()));
    let name = |id: &str| board.piece(id).map_or(String::new(), |p| p.name.clone());
    let wires = board.links.iter().map(|w| format!("«{}» → «{}»", name(&w.from), name(&w.to))).collect::<Vec<_>>().join(", ");
    let wires = if wires.is_empty() { wires } else { format!("\nConexiones: {wires}") };
    format!("Lienzo «{}», {project}:\n{}{wires}", board.title(), rows.join("\n"))
}

/// The design a model may change.
fn editable<'a>(board: &'a Board, id: &str) -> Result<&'a Piece, String> {
    let p = board.piece(id).ok_or("Ese diseño no está en el lienzo. Míralo con read_canvas.")?;
    if p.kind != Kind::Page || p.html.is_empty() { return Err(format!("«{}» no es un diseño con código que se pueda cambiar.", p.name)); }
    if p.locked { return Err(format!("«{}» está bloqueado por el usuario: no lo cambies. Si hace falta, pídele que lo desbloquee.", p.name)); }
    Ok(p)
}
/// The source with the operations made, and what they were.
fn rewrite(html: &str, input: &Value) -> Result<(String, String), String> {
    // Some clients send a list as the text of a list.
    let sent = match &input["operations"] { Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null), other => other.clone() };
    let all = sent.as_array().filter(|a| (1..=60).contains(&a.len())).ok_or("operations tiene que ser una lista de 1 a 60 operaciones.")?;
    let ops = all.iter().enumerate().map(|(n, op)| serde_json::from_value::<layers::Op>(op.clone()).map_err(|e| format!("Operación {}: no se entiende ({e}). No se cambió nada.", n + 1))).collect::<Result<Vec<_>, _>>()?;
    let next = layers::edit(html, &ops)?;
    if next.len() >= 2_000_000 { return Err("El diseño quedaría demasiado grande. No se cambió nada.".into()); }
    let mut told = ops.iter().map(layers::Op::told).collect::<Vec<_>>().join("; ");
    if told.chars().count() > 500 { told = format!("{}…", told.chars().take(500).collect::<String>()); }
    Ok((next, format!("{} {}: {told}", ops.len(), if ops.len() == 1 { "cambio" } else { "cambios" })))
}
/// One new version with that source. The SwiftUI was made from the one before.
fn renew(p: &mut Piece, html: String, said: &str) {
    let said: String = if said.is_empty() { "El modelo del chat".into() } else { said.chars().take(200).collect() };
    p.renew(&said, |p| { p.html = html; p.swift = None; });
}

/// Puts pieces where they are asked, all or none.
fn arrange(board: &mut Board, input: &Value) -> Result<String, String> {
    let items = input["items"].as_array().filter(|a| !a.is_empty() && a.len() <= 100).ok_or("Falta items: una lista con el id de cada pieza.")?;
    let (mut moved, mut tall): (Vec<Piece>, bool) = (vec![], false);
    for item in items {
        let id = word(item, "id");
        let mut p = board.piece(id).ok_or_else(|| format!("No hay ninguna pieza «{id}». No se movió nada."))?.clone();
        if p.locked { return Err(format!("«{}» está bloqueada por el usuario: no la muevas. No se movió nada.", p.name)); }
        let at = |key: &str| number(&item[key]).map(|n| n.clamp(-1_000_000.0, 1_000_000.0).round());
        let side = |key: &str| number(&item[key]).map(|n| n.clamp(40.0, 8_000.0).round());
        if let Some(x) = at("x") { p.x = x; }
        if let Some(y) = at("y") { p.y = y; }
        // A design is as tall as what it holds; a picture given one side keeps its shape.
        let (w, mut h) = (side("w"), side("h"));
        if p.kind == Kind::Page && h.take().is_some() { tall = true; }
        let shape = if p.w > 0.0 && p.h > 0.0 { p.h / p.w } else { 1.0 };
        let kept = matches!(p.kind, Kind::Image | Kind::Video | Kind::Character);
        match (w, h) {
            (Some(w), Some(h)) => (p.w, p.h) = (w, h),
            (Some(w), None) => { p.w = w; if kept { p.h = (w * shape).round(); } }
            (None, Some(h)) => { p.h = h; if kept { p.w = (h / shape).round(); } }
            (None, None) => {}
        }
        let name = store::name(word(item, "name"));
        if !name.is_empty() { p.name = name; }
        moved.retain(|m| m.id != p.id);
        moved.push(p);
    }
    let align = word(input, "align");
    if !align.is_empty() {
        let least = |f: fn(&Piece) -> f64| moved.iter().map(f).fold(f64::MAX, f64::min);
        let most = |f: fn(&Piece) -> f64| moved.iter().map(f).fold(f64::MIN, f64::max);
        let (left, right, top, bottom) = (least(|p| p.x), most(|p| p.x + p.w), least(|p| p.y), most(|p| p.y + p.h));
        for p in &mut moved {
            match align {
                "left" => p.x = left, "right" => p.x = right - p.w, "center" => p.x = ((left + right - p.w) / 2.0).round(),
                "top" => p.y = top, "bottom" => p.y = bottom - p.h, "middle" => p.y = ((top + bottom - p.h) / 2.0).round(),
                _ => return Err(format!("align «{align}» no existe.")),
            }
        }
    }
    let distribute = word(input, "distribute");
    if !distribute.is_empty() {
        let across = match distribute { "horizontal" => true, "vertical" => false, _ => return Err(format!("distribute «{distribute}» no existe.")) };
        let span = |p: &Piece| if across { (p.x, p.w) } else { (p.y, p.h) };
        moved.sort_by(|a, b| span(a).0.total_cmp(&span(b).0));
        if moved.len() > 1 {
            let start = span(&moved[0]).0;
            let end = moved.iter().map(|p| span(p).0 + span(p).1).fold(f64::MIN, f64::max);
            // With no room for all of them they are set one after another, as the canvas leaves them.
            let gap = (end - start - moved.iter().map(|p| span(p).1).sum::<f64>()) / (moved.len() - 1) as f64;
            let gap = if gap < 0.0 { 90.0 } else { gap };
            let mut next = start;
            for p in &mut moved { if across { p.x = next.round(); next += p.w + gap; } else { p.y = next.round(); next += p.h + gap; } }
        }
    }
    let told: Vec<String> = moved.iter().map(|p| format!("- «{}»: en {},{} · {}×{}", p.name, p.x as i64, p.y as i64, p.w as i64, p.h as i64)).collect();
    for p in moved { if let Some(old) = board.piece_mut(&p.id) { *old = p; } }
    let note = if tall { "\nLa altura de un diseño sale de su contenido y no se cambia." } else { "" };
    Ok(format!("Colocadas:\n{}{note}", told.join("\n")))
}

/// A picture, a clip, a character or a note, waiting for the user to have it made. Its id and what to tell.
fn media(board: &mut Board, input: &Value, making: bool) -> Result<(String, String), String> {
    let kind = match word(input, "kind") { "image" => Kind::Image, "video" => Kind::Video, "character" => Kind::Character, "text" => Kind::Text, _ => return Err("kind es image, video, character o text.".into()) };
    let prompt: String = word(input, "prompt").chars().take(8_000).collect();
    if prompt.is_empty() { return Err("Falta prompt.".into()); }
    let after = word(input, "after");
    if !after.is_empty() && board.piece(after).is_none() { return Err(format!("No hay ninguna pieza «{after}» junto a la que ponerla.")); }
    let after = Some(after).filter(|a| !a.is_empty());
    let name = store::name(word(input, "name")).chars().take(40).collect::<String>();
    let mut p = Piece::new(kind, if name.is_empty() { bruh_lang::tr(kind.named()) } else { &name }, 0.0, 0.0, 320.0, 180.0);
    if kind != Kind::Text {
        let ratio = word(input, "ratio");
        if !ratio.is_empty() && sides(ratio).is_none() { return Err(format!("ratio «{ratio}» no se entiende: es como «16:9».")); }
        p.shape(if !ratio.is_empty() { ratio } else { match kind { Kind::Video => "16:9", Kind::Character => "4:3", _ => "1:1" } });
    }
    // Only the lengths the makers take.
    if kind == Kind::Video && let Some(n) = number(&input["seconds"]) { p.seconds = design::SECONDS.into_iter().min_by(|a, b| (*a as f64 - n).abs().total_cmp(&(*b as f64 - n).abs())).unwrap_or(p.seconds); }
    p.prompt = prompt;
    (p.x, p.y) = board.place(p.w, p.h, after, after.is_some());
    (p.x, p.y) = (p.x.round(), p.y.round());
    let (id, name, note) = (p.id.clone(), p.name.clone(), kind == Kind::Text);
    board.pieces.push(p);
    let joined = after.filter(|a| board.allows(a, &id)).map(str::to_owned);
    let mut told = if note { format!("Puse la nota «{name}» en el lienzo") } else if making { format!("Puse «{name}» en el lienzo") } else { format!("Puse «{name}» en el lienzo, sin generar: generar gasta cuota, así que lo decide el usuario con el botón de la pieza. Díselo así") };
    if let Some(from) = joined {
        told += &format!(". Conectada con «{}»", board.piece(&from).map_or("", |p| &p.name));
        board.links.push(Wire::of(&from, &id));
    }
    Ok((id.clone(), format!("{told}. Su id: {id}.")))
}

/// The canvas of whoever asks: the one of its conversation, which gets one if it had none. Nothing opens by itself.
fn canvas_of(room: &mut Room, chat: &str) -> (String, Option<String>) {
    // An agent draws for the conversation that called it, or on one of its own.
    let chat = match chat.strip_prefix(bruh_core::crew::ASKS) { Some(agent) => room.desk.read(|s| s.crew.live.get(agent).and_then(|l| l.task.talk.clone())).unwrap_or_else(|| crate::crew::front(agent)), None => chat.to_owned() };
    let place = room.desk.read(|s| s.chat(&chat).and_then(|c| c.project.as_ref().map(|p| p.to_string())));
    let board = room.desk.lend_canvas(&chat).unwrap_or_else(|| room.parts.canvas.lent.entry(chat).or_insert_with(bruh_core::model::id).clone());
    (board, place)
}
/// Runs with that canvas in front.
fn at<R>(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, board: &str, run: impl FnOnce(&mut Room, &mut gpui::Context<Room>) -> R) -> Result<R, String> {
    super::within(this, cx, board, run).ok_or_else(|| "La ventana de Bruh está cerrada.".into())
}

pub async fn answer(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, chat: &str, tool: &str, input: &Value) -> Result<Vec<Part>, String> {
    // A canvas not opened yet is read from the disk first.
    let board = this.update(cx, |room, cx| { let (board, place) = canvas_of(room, chat); super::load(room, &board, place, cx); board }).map_err(gone)?;
    let mut ready = false;
    for _ in 0..100 {
        ready = super::within(this, cx, &board, |room, _| room.parts.canvas.studio.as_ref().is_some_and(|s| s.ready)).unwrap_or(false);
        if ready { break; }
        cx.background_executor().timer(Duration::from_millis(50)).await;
    }
    if !ready { return Err("No pude abrir el lienzo.".into()); }
    let craft = Craft::guess(tool, input);
    match tool {
        "look_design" => look(this, cx, &board, chat, input).await,
        "read_canvas" => {
            let (home, kept, picked, making) = at(this, cx, &board, |room, cx| { let s = super::studio(room, cx); (s.home.clone(), s.board.clone(), s.pick.as_ref().map(|p| p.piece.clone()), s.works.iter().filter(|w| !w.1.bad).map(|w| w.0.clone()).collect::<Vec<_>>()) })?;
            let asked = input.clone();
            Ok(vec![Part::Text(cx.background_executor().spawn(async move { survey(&home, &kept, picked.as_deref(), &making, &asked) }).await)])
        }
        "edit_design" => change(this, cx, &board, craft, input).await.map(|said| vec![Part::Text(said)]),
        "arrange_canvas" => at(this, cx, &board, |room, cx| {
            let s: &mut studio::Studio = super::studio(room, cx);
            let mut done = Ok(String::new());
            s.edit(t!("Mover"), |b| done = arrange(b, input));
            if done.is_ok() { s.touched = true; super::write_now(room); cx.notify(); }
            done
        })?.map(|said| vec![Part::Text(said)]),
        "make_art" => paint(this, cx, &board, craft, input).map(|said| vec![Part::Text(said)]),
        "add_media" => put(this, cx, &board, craft, input).await.map(|said| vec![Part::Text(said)]),
        _ => add(this, cx, &board, craft, input).await.map(|said| vec![Part::Text(said)]),
    }
}
fn gone<E>(_: E) -> String { "La ventana de Bruh está cerrada.".into() }

/// What was asked to be drawn, with only colours where a colour goes.
fn material(input: &Value) -> Result<art::Art, String> {
    let kind = word(input, "kind");
    if !art::FULL.contains(&kind) && !art::TILES.contains(&kind) { return Err(format!("kind «{kind}» no existe.")); }
    let sent = match &input["colors"] { Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null), other => other.clone() };
    let colours = sent.as_array().into_iter().flatten().filter_map(Value::as_str).take(8).map(|c| art::colour(c).ok_or_else(|| format!("El color «{c}» no se entiende: en hex o rgb()."))).collect::<Result<Vec<_>, _>>()?;
    if colours.is_empty() && kind != "grain" { return Err("Faltan colors: los de la paleta del diseño.".into()); }
    let ground = match word(input, "background") { "" => None, c => Some(art::colour(c).ok_or_else(|| format!("El color «{c}» no se entiende: en hex o rgb()."))?) };
    let at = |key: &str| number(&input[key]).unwrap_or(0.0);
    let (w, h) = sides(word(input, "ratio")).unwrap_or((16.0, 10.0));
    Ok(art::Art { kind: kind.into(), colours, ground, size: at("size"), weight: at("weight"), angle: at("angle"), grain: at("grain").clamp(0.0, 1.0), seed: at("seed").abs() as u64 + 1, wide: if w >= h { 1600.0 } else { (1600.0 * w / h).round() }, tall: if w >= h { (1600.0 * h / w).round() } else { 1600.0 } })
}
/// Draws a material or keeps a vector, and says how it is used.
fn paint(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, board: &str, craft: Craft, input: &Value) -> Result<String, String> {
    let made = if word(input, "kind") == "vector" { None } else { Some(material(input)?) };
    let svg = match &made { Some(a) => a.svg().ok_or("Eso no se puede dibujar.")?, None => art::vector(word(input, "svg"))? };
    at(this, cx, board, |room, cx| {
        let s: &mut studio::Studio = super::studio(room, cx);
        let file = store::draw(&s.home, board, &svg)?;
        let address = store::address(&file, board);
        let mut said = match &made {
            Some(a) => format!("Hecho. En el css: background: {};{}", a.css(&address), if a.repeats() { " Se repite: puedes cambiar su tamaño en background-size, y ponerlo delante de otro fondo separándolos con una coma." } else { "" }),
            None => format!("Guardado. En el html: <img src=\"{address}\" alt=\"\">; en el css: url(\"{address}\")."),
        };
        if input["place"].as_bool().unwrap_or(false) {
            let (w, h) = art::extent(&svg).unwrap_or((400.0, 400.0));
            let name = store::name(word(input, "name")).chars().take(40).collect::<String>();
            let mut p = Piece::new(Kind::Image, if name.is_empty() { t!("Dibujo") } else { &name }, 0.0, 0.0, 480.0, (480.0 * h / w).round().clamp(40.0, 1600.0));
            (p.file, p.prompt) = (Some(file), format!("{} dibujado en el lienzo", word(input, "kind")));
            (p.x, p.y) = s.board.place(p.w, p.h, None, false);
            let id = p.id.clone();
            s.edit(t!("Añadir un dibujo"), |b| b.pieces.push(p));
            s.touched = true;
            s.point(craft, &id, None);
            said += &format!(" En el lienzo, con id {id}.");
            super::write_now(room);
        }
        cx.notify();
        Ok(said)
    })?
}

/// A picture, a clip or a note, and its making when it is asked for.
async fn put(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, board: &str, craft: Craft, input: &Value) -> Result<String, String> {
    let given = if word(input, "path").is_empty() { None } else {
        let home = this.update(cx, |room, _| room.desk.home.clone()).map_err(gone)?;
        let (path, id, kind) = (input["path"].clone(), board.to_owned(), word(input, "kind").to_owned());
        Some(cx.background_executor().spawn(async move {
            let from = crate::tools::readable(&home, &path)?;
            let video = kind == "video";
            let fits = from.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).is_some_and(|e| if video { matches!(e.as_str(), "mp4" | "mov") } else { matches!(e.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif") });
            if !fits || kind == "text" { return Err("path tiene que ser una imagen (png, jpg, webp, gif) o un vídeo (mp4, mov), según kind.".to_owned()); }
            let file = store::keep(&home, &id, &from)?;
            let folder = store::folder(&home, &id);
            let (poster, size) = if video { super::making::still_of(&folder, &file).map_or((None, None), |(p, s)| (Some(p), Some(s))) } else { (None, image::image_dimensions(folder.join(&file)).ok()) };
            Ok((file, poster, size))
        }).await?)
    };
    let make = input["make"].as_bool().unwrap_or(false) && given.is_none() && word(input, "kind") != "text";
    at(this, cx, board, |room, cx| {
        let s: &mut studio::Studio = super::studio(room, cx);
        let mut next = s.board.clone();
        let (id, mut said) = media(&mut next, input, make || given.is_some())?;
        let what = next.piece(&id).map_or(Kind::Image, |p| p.kind);
        if let (Some((file, poster, size)), Some(p)) = (given, next.piece_mut(&id)) {
            said += &format!(" En un diseño va con esta dirección: {}", store::address(&file, board));
            (p.file, p.poster) = (Some(file), poster);
            if let Some((w, h)) = size { p.h = (p.w * h.max(1) as f64 / w.max(1) as f64).round(); }
        }
        s.edit(&tf!("Añadir {what}", what = bruh_lang::tr(what.named()).to_lowercase()), |b| *b = next);
        s.touched = true;
        s.aim = Some(Aim::Fit(false));
        if !make { s.point(craft, &id, None); }
        if make {
            s.notice.clear();
            let prompt = word(input, "prompt").to_owned();
            super::making::paint(room, &id, prompt, vec![], cx);
            let s: &mut studio::Studio = super::studio(room, cx);
            // It says by itself why it could not begin: the piece stays, to be made by hand.
            if !s.busy(&id) {
                let why = std::mem::take(&mut s.notice);
                super::write_now(room);
                cx.notify();
                return Err(format!("La pieza {id} está en el lienzo, pero no se pudo crear: {why} Sigue sin ella y díselo al usuario."));
            }
            let address = s.board.piece(&id).map(|p| store::promise(p, board)).unwrap_or_default();
            said += &format!(" Se está creando. En un diseño ponla ya con esta dirección, que se rellena sola cuando acaba: {address}");
        }
        super::write_now(room);
        cx.notify();
        Ok(said)
    })?
}

async fn add(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, board: &str, craft: Craft, input: &Value) -> Result<String, String> {
    let home = this.update(cx, |room, _| room.desk.home.clone()).map_err(gone)?;
    let said = |key: &str| word(input, key).to_owned();
    let (from, asked) = (home, input.clone());
    let page = cx.background_executor().spawn(async move { document(&from, &asked) }).await?;
    let format = design::Format::told(&said("format"));
    let name: String = Some(said("name")).filter(|n| !n.is_empty()).or_else(|| design::title(&page)).unwrap_or_else(|| t!("Diseño").into()).chars().take(40).collect();
    let old = said("replace");
    // Little is written in it yet: what goes inside comes after.
    let frame = page.len() < 6000 && format != design::Format::Component;
    at(this, cx, board, |room, cx| {
        let s: &mut studio::Studio = super::studio(room, cx);
        let next = if frame { " Es el armazón: rellénalo ahora con edit_design, un grupo visual por llamada (insert dentro de su sección), para que el usuario lo vea crecer." } else { "" };
        let mut made = old.clone();
        let done = if old.is_empty() {
            // It takes the place it had while it was being written.
            let place = s.claim();
            // Nobody saw it come: everything is seen whole again with it.
            let first = place.is_none();
            let id = s.insert(page, &name, format, None, true, place);
            if first { s.aim = Some(Aim::Fit(false)); }
            s.point(craft, &id, None);
            made = id.clone();
            format!("«{name}» está en el lienzo, con el id {id}. El usuario lo ve ahí y lo edita o lo exporta como HTML, TypeScript o Swift.{next}")
        } else {
            let Some(was) = s.board.piece(&old).filter(|p| p.kind == Kind::Page) else { return Err("Ese diseño ya no está en el lienzo. Míralo con read_canvas o llama sin replace.".to_owned()) };
            if was.locked { return Err(format!("«{}» está bloqueado por el usuario: no lo cambies.", was.name)); }
            let was = was.name.clone();
            // An empty place becomes the design it was waiting for: there is no version before it.
            if s.board.piece(&old).is_some_and(|p| p.html.is_empty()) {
                s.update(&old, Some(&tf!("Diseñar «{name}»", name = name)), |p| (p.html, p.name) = (page, name.clone()));
                s.touched = true;
                s.point(craft, &old, None);
                super::live::applied(room, &old, "", input, cx);
                super::write_now(room);
                cx.notify();
                return Ok(format!("«{name}» está en su sitio del lienzo, con el id {old}.{next}"));
            }
            s.update(&old, Some(t!("Nueva versión")), |p| renew(p, page, ""));
            s.point(craft, &old, None);
            format!("«{was}» tiene una versión nueva en el lienzo. El usuario puede volver a la anterior cuando quiera.")
        };
        s.touched = true;
        let home = s.home.clone();
        // A picture may have arrived while the page that waited for it was being written.
        s.adjust(|b| store::arrived(&home, b));
        super::live::applied(room, &made, "", input, cx);
        super::write_now(room);
        cx.notify();
        Ok(done)
    })?
}

async fn change(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, board: &str, craft: Craft, input: &Value) -> Result<String, String> {
    let id = word(input, "id").to_owned();
    // Several work at once on the same design, each on its part: when another one got there first, it is done again over that.
    for _ in 0..4 {
        let was = at(this, cx, board, |room, cx| {
            let s = super::studio(room, cx);
            let p = editable(&s.board, &id)?;
            if s.busy(&id) { return Err(format!("«{}» se está creando ahora. Espera a que acabe.", p.name)); }
            let html = p.html.clone();
            s.point_edit(craft, &id, input);
            cx.notify();
            Ok(html)
        })??;
        let (from, asked) = (was.clone(), input.clone());
        let (next, told) = cx.background_executor().spawn(async move { rewrite(&from, &asked) }).await?;
        let done = at(this, cx, board, |room, cx| {
            let s: &mut studio::Studio = super::studio(room, cx);
            let p = editable(&s.board, &id)?;
            if p.html != was { return Ok(None); }
            let name = p.name.clone();
            if next == was { return Ok(Some(format!("No cambió nada: «{name}» ya estaba así."))); }
            let said = word(input, "said");
            s.update(&id, Some(t!("Nueva versión")), |p| renew(p, next, said));
            s.touched = true;
            let home = s.home.clone();
            s.adjust(|b| store::arrived(&home, b));
            let version = s.board.piece(&id).map_or(1, Piece::number);
            super::live::applied(room, &id, &was, input, cx);
            super::write_now(room);
            cx.notify();
            Ok::<_, String>(Some(format!("«{name}», versión {version}. {told}. Míralo con look_design.")))
        })??;
        if let Some(said) = done { return Ok(said); }
    }
    Err("El diseño cambió mientras tanto. Vuelve a leerlo con read_canvas.".into())
}

/// The longest a picture is waited for.
const PATIENCE: usize = 100;
/// The design as it looks, laid out at its width or at the one asked.
/// The pictures the user gave to be followed: the ones of their last message that had any, and if none did, the ones they put on the canvas.
fn references(room: &Room, board: &Board, home: &Path, chat: &str) -> Vec<std::path::PathBuf> {
    let picture = |f: &Path| f.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif"));
    let sent = room.desk.read(|s| {
        let c = s.chat(chat)?;
        c.items.iter().rev().filter(|i| i.mine).map(|i| i.files.iter().map(std::path::PathBuf::from).filter(|f| picture(f)).take(3).collect::<Vec<_>>()).find(|all| !all.is_empty())
    });
    sent.unwrap_or_else(|| board.pieces.iter().filter(|p| brought(p)).filter_map(|p| p.file.as_deref()).map(|f| store::folder(home, &board.id).join(f)).filter(|f| picture(f)).take(3).collect())
}
/// Whether the user put that picture there: what is made has the words it was made with.
fn brought(p: &Piece) -> bool { p.kind == Kind::Image && p.file.is_some() && p.prompt.is_empty() && p.client.is_none() }

async fn look(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, board: &str, chat: &str, input: &Value) -> Result<Vec<Part>, String> {
    let id = word(input, "id").to_owned();
    let (name, html, width) = at(this, cx, board, |room, cx| {
        let p = super::studio(room, cx).board.piece(&id).filter(|p| p.kind == Kind::Page && !p.html.is_empty()).ok_or("Ese diseño no está en el lienzo o está vacío. Míralo con read_canvas.".to_owned())?;
        Ok::<_, String>((p.name.clone(), p.html.clone(), number(&input["width"]).unwrap_or(p.w).clamp(240.0, 1920.0).round()))
    })??;
    let mut said = this.update(cx, |room, _| shot::look(room, html.clone(), width, shot::Take::Look)).map_err(gone)?;
    let mut taken = Err("La foto del diseño tardó demasiado. Prueba otra vez.".to_owned());
    for _ in 0..PATIENCE {
        match said.try_recv() {
            Ok(Some(png)) => { taken = png.ok_or_else(|| "En este equipo no pude hacer la foto del diseño.".into()); break; }
            Err(_) => { taken = Err("No pude hacer la foto del diseño.".into()); break; }
            Ok(None) => {}
        }
        // The canvas may not be on screen: its work is pushed from here.
        this.back_in(cx, |room, window, cx| shot::work(room, window, cx)).map_err(gone)?;
        cx.background_executor().timer(Duration::from_millis(100)).await;
    }
    this.update(cx, |room, _| shot::rest(room)).map_err(gone)?;
    let png = taken?;
    let review = at(this, cx, board, |room, _| room.parts.canvas.ui.shots.reviewed.take().and_then(|all| super::parts::report(&html, &all)))?;
    // The first look at a design has beside it what it was asked to look like; the next ones, when they ask for it.
    let asked = input["compare"].as_bool();
    let beside = at(this, cx, board, |room, cx| {
        let s = super::studio(room, cx);
        let first = s.compared.insert(id.clone());
        if !asked.unwrap_or(first) { return vec![]; }
        let (kept, home) = (s.board.clone(), s.home.clone());
        references(room, &kept, &home, chat)
    })?;
    let (jpeg, beside) = cx.background_executor().spawn(async move {
        (jpeg(&png, 1280, 2000), beside.iter().filter_map(|f| jpeg(&std::fs::read(f).ok()?, 900, 1100)).collect::<Vec<_>>())
    }).await;
    let jpeg = jpeg.ok_or("No pude hacer la foto del diseño.")?;
    let told = (!beside.is_empty()).then(|| format!("Primero tu diseño y después {} del usuario. Compáralos con dureza: color y cuánto ocupa, letra, composición, aire, materiales y detalle. Corrige las diferencias que se noten.", if beside.len() == 1 { "la referencia".to_owned() } else { format!("las {} referencias", beside.len()) }));
    let words = [format!("«{name}» a {} px de ancho.", width as i64)].into_iter().chain(review).chain(told).collect::<Vec<_>>().join("\n\n");
    Ok([Part::Text(words), Part::Jpeg(jpeg)].into_iter().chain(beside.into_iter().map(Part::Jpeg)).collect())
}
/// No wider than it is worth to a model, and no taller than a model takes among other pictures.
fn jpeg(png: &[u8], wide: u32, tall: u32) -> Option<String> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let mut picture = image::load_from_memory(png).ok()?;
    if picture.width() > wide || picture.height() > tall { picture = picture.resize(wide, tall, image::imageops::FilterType::Triangle); }
    let rgb = picture.into_rgb8();
    let mut out = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82).encode(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8).ok()?;
    Some(STANDARD.encode(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn design(name: &str, html: &str) -> Piece { let mut p = Piece::new(Kind::Page, name, 0.0, 0.0, 1280.0, 800.0); p.html = html.into(); p }
    const HTML: &str = "<!doctype html><html><head><style>:root{--acento:#c60}</style></head><body><h1 id=\"titulo\" class=\"grande\">Hola</h1><p>adiós</p></body></html>";

    #[test]
    fn a_canvas_is_told_in_words() {
        let home = std::path::Path::new("/h");
        let mut board = Board::default();
        assert_eq!(survey(home, &board, None, &[], &json!({})), "El lienzo está vacío.");
        let page = design("Inicio", HTML);
        let mut note = Piece::new(Kind::Text, "Nota", 0.0, 0.0, 200.0, 100.0);
        note.prompt = "en azul".into();
        note.locked = true;
        let (a, b) = (page.id.clone(), note.id.clone());
        board.pieces = vec![page, note];
        let all = survey(home, &board, Some(&a), &[], &json!({}));
        assert!(all.starts_with("Lienzo «Inicio», libre:\n") && all.contains("1280×800 · seleccionada") && all.contains("200×100 · bloqueada: en azul"), "{all}");
        // A design is told by its layers, not by its code.
        let read = survey(home, &board, None, &[], &json!({"id": a}));
        assert!(read.contains("titulo <h1.grande> «Hola»") && read.contains("Variables: --acento: #c60") && !read.contains("<!doctype"), "{read}");
        assert!(survey(home, &board, None, &[], &json!({"id": a, "layer": "titulo"})).contains("```html\n<h1 id=\"titulo\" class=\"grande\">Hola</h1>\n```"));
        assert!(survey(home, &board, None, &[], &json!({"id": a, "layer": "nada"})).starts_with("No hay ninguna capa «nada»"));
        assert_eq!(survey(home, &board, None, &[], &json!({"id": a, "find": "adiós"})), "En «Inicio»:\np <p> «adiós»");
        assert!(survey(home, &board, None, &[], &json!({"id": a, "format": "html"})).contains(HTML));
        assert_eq!(survey(home, &board, None, &[], &json!({"id": "x"})), "Esa pieza ya no está en el lienzo.");
        assert!(survey(home, &board, None, &[], &json!({"id": b})).ends_with("Texto: en azul"));
    }
    #[test]
    fn an_edit_is_one_new_version_and_a_locked_design_is_left_alone() {
        let mut board = Board { pieces: vec![design("Inicio", HTML)], ..Board::default() };
        let id = board.pieces[0].id.clone();
        board.pieces[0].swift = Some("viejo".into());
        let input = json!({"id": id, "operations": [{"op": "set_text", "layer": "titulo", "text": "Buenas"}, {"op": "set_variables", "variables": {"--acento": "#06c"}}]});
        let (next, told) = rewrite(&editable(&board, &id).unwrap().html, &input).unwrap();
        assert_eq!(told, "2 cambios: texto de titulo; variables --acento");
        renew(&mut board.pieces[0], next, "Saludo");
        let p = &board.pieces[0];
        assert!(p.html == HTML.replace("Hola", "Buenas").replace("#c60", "#06c") && p.swift.is_none());
        assert_eq!((p.versions.len(), p.number(), p.versions[1].said.as_str(), p.versions[0].html.as_str()), (2, 2, "Saludo", HTML));
        // The list may come written as text.
        assert!(rewrite(HTML, &json!({"operations": "[{\"op\":\"remove\",\"layer\":\"p\"}]"})).unwrap().0.ends_with("</h1></body></html>"));
        assert!(rewrite(HTML, &json!({"operations": []})).unwrap_err().contains("1 a 60"));
        assert!(rewrite(HTML, &json!({"operations": [{"op": "remove", "layer": "p"}, {"op": "paint"}]})).unwrap_err().starts_with("Operación 2:"));
        assert!(rewrite(HTML, &json!({"operations": [{"op": "remove", "layer": "p"}, {"op": "remove", "layer": "h9"}]})).unwrap_err().starts_with("Operación 2 (quitada h9)"));
        board.pieces[0].locked = true;
        assert!(editable(&board, &id).unwrap_err().contains("bloqueado"));
        assert!(editable(&board, "x").is_err());
    }
    #[test]
    fn pieces_are_placed_aligned_and_spread_all_or_none() {
        let mut board = Board::default();
        for (i, x) in [0.0, 500.0, 2000.0].into_iter().enumerate() { let mut p = Piece::new(Kind::Image, &format!("{i}"), x, i as f64 * 10.0, 400.0, 200.0); p.id = i.to_string(); board.pieces.push(p); }
        arrange(&mut board, &json!({"items": [{"id": "0"}, {"id": "1", "w": 200, "name": " Dos "}, {"id": "2"}], "align": "top", "distribute": "horizontal"})).unwrap();
        let at: Vec<_> = board.pieces.iter().map(|p| (p.x, p.y, p.w, p.h)).collect();
        assert_eq!(at, [(0.0, 0.0, 400.0, 200.0), (1100.0, 0.0, 200.0, 100.0), (2000.0, 0.0, 400.0, 200.0)]);
        assert_eq!(board.pieces[1].name, "Dos");
        let was = board.clone();
        board.pieces[2].locked = true;
        assert!(arrange(&mut board, &json!({"items": [{"id": "0", "x": 9}, {"id": "2", "x": 9}]})).unwrap_err().contains("bloqueada"));
        assert!(arrange(&mut board, &json!({"items": [{"id": "0", "x": 9}, {"id": "7"}]})).is_err() && board.pieces[0] == was.pieces[0]);
        // A design keeps the height of what it holds.
        board.pieces.push(design("Página", HTML));
        let id = board.pieces[3].id.clone();
        assert!(arrange(&mut board, &json!({"items": [{"id": id, "w": "390", "h": 100}]})).unwrap().contains("sale de su contenido"));
        assert_eq!((board.pieces[3].w, board.pieces[3].h), (390.0, 800.0));
    }
    #[test]
    fn media_waits_for_the_user_to_have_it_made() {
        let mut board = Board::default();
        let (note, _) = media(&mut board, &json!({"kind": "text", "name": "Idea", "prompt": "un gato"}), false).unwrap();
        let (clip, told) = media(&mut board, &json!({"kind": "video", "name": "Gato", "prompt": "un gato que salta", "seconds": 9, "after": note}), false).unwrap();
        let p = board.piece(&clip).unwrap();
        assert!(p.empty() && p.ratio == "16:9" && p.seconds == 8 && p.x > board.piece(&note).unwrap().x);
        assert!(told.contains("sin generar") && told.contains("Conectada con «Idea»") && board.links == [Wire::of(&note, &clip)], "{told}");
        for bad in [json!({"kind": "page", "prompt": "x"}), json!({"kind": "image", "prompt": " "}), json!({"kind": "image", "prompt": "x", "ratio": "ancho"}), json!({"kind": "image", "prompt": "x", "after": "nada"})] {
            assert!(media(&mut board, &bad, false).is_err(), "{bad}");
        }
        assert_eq!(board.pieces.len(), 2);
    }
    #[test]
    fn every_canvas_tool_is_answered_and_none_is_loaded_whole() {
        let all = offered();
        assert_eq!(all.iter().map(|t| t["name"].as_str().unwrap()).collect::<Vec<_>>(), NAMES);
        assert!(all.iter().all(|t| answers(t["name"].as_str().unwrap()) && t["_meta"].is_null()));
    }
}
