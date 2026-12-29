//! Only for the scripts that look at the window: answers with everything an answer can carry, without asking any model.
use super::{Score, shelf};
use crate::room::Room;
use bruh_core::{desk::New, model::{Client, Item}};
use gpui::*;
use std::path::{Path, PathBuf};
use serde_json::json;

const CODE: &str = "Te lo dejo resumido. Primero el **código** que cambié y después las cifras.\n\n```swift\n/// Adds what was sold.\nfunc total(_ sales:[Double]) -> Double {\n    sales.reduce(0, +) // in euros\n}\nlet title = \"Ventas de 2026\", rows = 12\n```\n\nY los resultados, por tienda:\n\n| Tienda | Fecha | Puntuación | Total | Estado |\n|---|---|---|---|---|\n| **Centro** | 3 de marzo | 82 % | $1.240 | Al día |\n| Norte | 9 de marzo | 7/10 | $980 | Falta revisar el inventario de la semana |\n| Sur | 12 de marzo | 2,5 / 10 | $310 | Cerrada |\n\n- Lo primero sube.\n- Lo segundo [se lee aquí](/README.md).";
const CHARTS: &str = "Así va el año:\n\n```chart\n{\"kind\":\"area\",\"title\":\"Ventas\",\"subtitle\":\"Por mes\",\"unit\":\"$\",\"labels\":[\"2026-01\",\"2026-02\",\"2026-03\",\"2026-04\",\"2026-05\",\"2026-06\",\"2026-07\"],\"series\":[{\"name\":\"2026\",\"values\":[120,190,170,260,230,340,390]},{\"name\":\"2025\",\"values\":[90,110,150,140,180,200,220]}]}\n```\n\n```chart\n{\"kind\":\"donut\",\"title\":\"Reparto\",\"unit\":\"€\",\"slices\":[{\"label\":\"Alquiler\",\"value\":1200},{\"label\":\"Comida\",\"value\":640},{\"label\":\"Transporte\",\"value\":210},{\"label\":\"Otros\",\"value\":150}]}\n```";
const MORE: &str = "```chart\n{\"kind\":\"bar\",\"title\":\"Goles\",\"labels\":[\"Ana\",\"Beto\",\"Carla\",\"Dani\"],\"series\":[{\"name\":\"Liga\",\"values\":[12,9,15,4]},{\"name\":\"Copa\",\"values\":[3,6,2,5]}]}\n```\n```chart\n{\"kind\":\"bar\",\"title\":\"Lo que más pesa\",\"unit\":\"KB\",\"horizontal\":true,\"labels\":[\"Fuentes del sistema\",\"Imágenes\",\"Código\"],\"series\":[{\"name\":\"Peso\",\"values\":[820,460,120]}]}\n```\n```chart\n{\"kind\":\"stat\",\"title\":\"Usuarios activos\",\"value\":12840,\"delta\":12.5,\"caption\":\"en los últimos 7 días\",\"series\":[{\"name\":\"t\",\"values\":[4,5,5,7,6,9,11]}]}\n```\n```chart\n{\"kind\":\"sparkline\",\"unit\":\"ms\",\"series\":[{\"name\":\"Respuesta\",\"values\":[120,90,95,70,88,60]},{\"name\":\"Cola\",\"values\":[20,30,25,45,40,52]}]}\n```";
/// Dots, several figures, a target, gaps and diagrams.
const FRESH: &str = r##"```chart
{"kind":"line","title":"Peso","subtitle":"Últimos seis meses","unit":"kg","labels":["jul","ago","sep","oct","nov","dic"],"curve":"straight","markers":true,"series":[{"name":"Peso","values":[78,77.2,null,75.8,75,74.1]}],"target":{"value":73,"label":"Meta"}}
```
```chart
{"kind":"stats","title":"Hoy","items":[{"label":"Ventas","value":12450,"unit":"S/","delta":8.2,"caption":"frente a ayer"},{"label":"Pedidos","value":184,"delta":-3.1},{"label":"Conversión","value":"3,4","unit":"%","delta":0.4}]}
```

```chart
{"kind":"scatter","title":"Peso y precio","unit":"€","xunit":"kg","series":[{"name":"Portátiles","points":[[1.2,1199,"Air 13"],[1.5,1599,"Pro 14"],[2.1,2499,"Pro 16"]]},{"name":"Tabletas","points":[[0.45,599,"Mini"],[0.6,899,"Aire"]]}]}
```
```chart
{"kind":"stat","title":"Tiempo de respuesta","value":182,"unit":"ms","delta":-12,"better":"down","caption":"esta semana","series":[{"values":[240,228,231,210,205,190,182]}]}
```

```mermaid
sequenceDiagram
  participant T as Teléfono
  participant M as Mac
  T->>M: ¿Qué hay cerca?
  M-->>T: ¿Dónde estás?
  T->>M: Aquí
  M-->>T: Cinco sitios
```

| Tarea | Avance | Coste | Subida |
|---|---|---|---|
| Diseño | 80 % | 1.200 € | 12 % |
| Código | 45 % | 3.400 € | 4 % |
| Pruebas | 10 % | 600 € | 30 % |"##;
const BROKEN: &str = "```chart\n{\"kind\":\"radar\"}\n```";
const FILES: &str = "Aquí tienes los archivos que me pediste.";
const PLACES: &str = r#"Estas me parecen las mejores para ir hoy:

```places
{"title":"Cevicherías en Barranco","places":[
{"name":"Canta Rana","lat":-12.1486,"lon":-77.0216,"address":"Jr. Génova 101, Barranco","category":"restaurant","rating":4.5,"reviews":2100,"price":"$$","hours":"Abierto hasta las 17:00","phone":"+51 1 247 7274","url":"https://example.com/cantarana","image":"https://picsum.photos/id/292/240/240","note":"Pide el ceviche mixto"},
{"name":"La Red","lat":-12.1432,"lon":-77.0198,"address":"Av. Grau 310","category":"restaurant","rating":4.3,"reviews":860,"price":"$$$","phone":"+51 999 111 222"},
{"name":"El Muelle","lat":-12.1519,"lon":-77.0228,"address":"Jr. Alfonso Ugarte 225","category":"bar","rating":4.6,"url":"https://example.com/muelle","utc":-5,"week":["12:00-17:00","","12:00-17:00","12:00-17:00","12:00-17:00,19:00-02:00","12:00-17:00,19:00-02:00","12:00-17:00"]},
{"name":"Café Tostado","lat":-12.1501,"lon":-77.0179,"category":"cafe","hours":"Abre a las 8:00"},
{"name":"Mercado de Barranco","lat":-12.1457,"lon":-77.0171,"category":"shop","note":"Puestos de jugos y ceviche barato"},
{"name":"Un sitio sin coordenadas","category":"other","note":"Me lo recomendaron, sin dirección confirmada"}
]}
```"#;
const ROUTE: &str = r#"En coche llegas antes de que cierre:

```places
{"title":"Panadería del Puerto","from":{"name":"Óvalo de Miraflores","lat":-12.1191,"lon":-77.0290},"places":[
{"name":"Panadería del Puerto","lat":-12.1077587,"lon":-77.0179504,"address":"Jr. San Lorenzo 1230, Surquillo, Lima","category":"shop","phone":"+51 999 111 222","url":"https://example.com/pan","image":"https://upload.wikimedia.org/wikipedia/commons/3/33/Fresh_made_bread_05.jpg","utc":-5,"week":["08:00-19:00","08:00-19:00","08:00-19:00","08:00-19:00","08:00-19:00","08:00-13:00",""]}
]}
```"#;
const CARDS: &str = r#"Para lo que dices (estudiar y viajar), estos tres:

```cards
{"title":"Portátiles","cards":[
{"title":"MacBook Air 13","subtitle":"Apple","image":"https://picsum.photos/id/0/400/240","price":"1.199 €","before":"1.299 €","rating":4.7,"badge":"Mejor batería","facts":[["Peso","1,24 kg"],["Batería","18 h"],["Memoria","16 GB"]],"url":"https://www.apple.com/es/macbook-air/"},
{"title":"ThinkPad X1 Carbon Gen 13","subtitle":"Lenovo","image":"https://picsum.photos/id/180/400/240","price":"1.649 €","rating":4.5,"facts":[["Peso","0,98 kg"],["Batería","14 h"],["Memoria","32 GB"]],"url":"https://www.lenovo.com/es/es/"},
{"title":"Zenbook S 14","subtitle":"Asus","price":"1.399 €","rating":4.4,"badge":"Pantalla OLED","facts":[["Peso","1,20 kg"],["Batería","15 h"]]},
{"title":"Swift Go 14","subtitle":"Acer","price":"899 €","facts":[["Peso","1,32 kg"]]}
]}
```"#;
const TIMELINE: &str = r#"Te lo armo sin prisas:

```timeline
{"title":"Sábado en Cusco","steps":[
{"time":"09:00","title":"Plaza de Armas","detail":"Media hora para la catedral por fuera","lat":-13.5167,"lon":-71.9788,"done":true},
{"time":"10:00","title":"Mercado de San Pedro","detail":"Desayuno y fruta","lat":-13.5212,"lon":-71.9826,"done":true},
{"time":"12:30","title":"San Blas","detail":"Talleres y el mirador; subida suave","lat":-13.5154,"lon":-71.9746},
{"time":"15:00","title":"Sacsayhuamán","detail":"Lleva agua y gorra","lat":-13.5098,"lon":-71.9817},
{"time":"19:30","title":"Cena en el centro"}
]}
```"#;
const ASK: &str = r#"Antes de buscar, dime un par de cosas:

```ask
{"title":"Para afinar","fields":[
{"id":"zona","label":"¿En qué zona?","kind":"one","options":["Barranco","Miraflores","San Isidro","Centro"],"details":["Bares y casonas, cerca del mar","Lo más fácil para llegar andando","Tranquilo, algo más caro","Cocina de siempre, cierra temprano"]},
{"id":"gusto","label":"¿Qué te gusta?","kind":"many","options":["Ceviche","Parrilla","Comida nikkei","Vegetariano","Postres"]},
{"id":"tope","label":"¿Hasta cuánto por persona?","kind":"range","min":20,"max":200,"step":10,"unit":"S/","value":80},
{"id":"nota","label":"¿Algo más?","kind":"text"}],
"send":"Buscar"}
```"#;
const UNREADABLE: &str = "Una que no se entiende:\n\n```places\n{\"places\":[]}\n```\n\nY otra a medias:\n\n```cards\n{\"cards\":[{\"title\":";
const PLAYS: &str = "Para escucharlo:\n\nhttps://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC\n\nhttps://youtu.be/dQw4w9WgXcQ";

/// Pictures, a sound, a video and some documents, made where the scripts keep their things.
fn files() -> Vec<String> {
    let folder: PathBuf = std::env::var_os("BRUH_NATIVE_HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("muestras");
    let _ = std::fs::create_dir_all(&folder);
    let write = |name: &str, data: &[u8]| { let p = folder.join(name); let _ = std::fs::write(&p, data); p.to_string_lossy().into_owned() };
    let mut all = vec![];
    for (i, (w, h, a, b)) in [(800u32, 560u32, [240u8, 120, 60], [120u8, 40, 120]), (600, 720, [40, 170, 140], [20, 60, 110]), (900, 500, [230, 190, 60], [180, 60, 60])].into_iter().enumerate() {
        let p = folder.join(format!("foto{}.png", i + 1));
        let _ = image::RgbaImage::from_fn(w, h, |x, y| { let t = (x + y) as f32 / (w + h) as f32; let m = |k: usize| (a[k] as f32 + (b[k] as f32 - a[k] as f32) * t) as u8; image::Rgba([m(0), m(1), m(2), 255]) }).save(&p);
        all.push(p.to_string_lossy().into_owned());
    }
    let samples: Vec<u8> = (0..44100 * 7).flat_map(|i| { let t = i as f32 / 44100.0; (((t * 440.0 * std::f32::consts::TAU).sin() * (0.2 + 0.8 * (t * 1.7).sin().abs()) * 20000.0) as i16).to_le_bytes() }).collect();
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + samples.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    for v in [16u32, 0x0001_0001, 44100, 88200, 0x0010_0002] { wav.extend(v.to_le_bytes()); }
    wav.extend(b"data");
    wav.extend((samples.len() as u32).to_le_bytes());
    wav.extend(samples);
    all.push(write("Canción de prueba.wav", &wav));
    all.push(write("Vídeo de prueba.mp4", b"no es un video"));
    all.push(write("informe.pdf", &[b'%'; 12_400]));
    all.push(write("cuentas.xlsx", &[0; 4_200]));
    all.push(write("guia.md", b"# Gu\xc3\xada de la casa\n\nUna l\xc3\xadnea con **negrita** y `codigo`.\n\n## Pasos\n\n1. [x] Abrir\n2. [ ] Cerrar\n\n> Una cita.\n\n| Cosa | Valor |\n|---|---|\n| Uno | 1 |\n\n```swift\nlet a = 1 // nota\n```\n"));
    all.push(write("un archivo con un nombre muy pero que muy largo.zip", &[0; 900]));
    all.push(folder.join("ya-no-esta.txt").to_string_lossy().into_owned());
    all
}

fn chat(room: &mut Room, title: &str, ask: &str, text: &str, files: Vec<String>, window: &mut Window, cx: &mut Context<Room>) {
    let id = room.desk.start(New { title: title.into(), ..New::default() });
    let answer = Item { client: Some(Client::Claude), model: "claude-opus-5-5".into(), files, ..Item::note(text, false) };
    let mine = Item::mine(ask);
    room.desk.edit(&id, |c| { c.items.push(mine); c.items.push(answer); });
    room.show(Some(id), window, cx);
}

/// A picture that moves: a bar that crosses it, so two photos taken apart differ.
fn gif() -> String {
    let folder: PathBuf = std::env::var_os("BRUH_NATIVE_HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("muestras");
    let _ = std::fs::create_dir_all(&folder);
    let path = folder.join("barra.gif");
    if let Ok(file) = std::fs::File::create(&path) {
        let mut out = image::codecs::gif::GifEncoder::new(file);
        let _ = out.set_repeat(image::codecs::gif::Repeat::Infinite);
        let _ = out.encode_frames((0..8u32).map(|n| image::Frame::from_parts(image::RgbaImage::from_fn(320, 200, |x, y| if x / 40 == n { image::Rgba([245, 180, 40, 255]) } else { image::Rgba([30 + (y / 2) as u8, 60, 110, 255]) }), 0, 0, image::Delay::from_numer_denom_ms(230, 1))));
    }
    path.to_string_lossy().into_owned()
}

/// What a question about attached documents looks like, with the answer made of what `doc_search` really finds: `cards study <what>|<path>|<path>`.
fn study(room: &mut Room, more: &str, window: &mut Window, cx: &mut Context<Room>) {
    let mut all = more.split('|');
    let what = all.next().unwrap_or_default().to_owned();
    let files: Vec<String> = all.filter_map(|p| room.desk.attach(Path::new(p)).map_err(|why| eprintln!("adjunto: {why}")).ok()).collect();
    let answer = files.iter().map(|f| match bruh_papers::tools::run("doc_search", Path::new(f), &serde_json::json!({"query": what})) {
        Ok(bruh_papers::tools::Said::Text(said)) => said.lines().filter(|l| l.starts_with("- [")).take(2).collect::<Vec<_>>().join("\n"),
        Ok(_) => String::new(),
        Err(why) => format!("- {why}"),
    }).collect::<Vec<_>>().join("\n");
    eprintln!("cards: {answer}");
    let id = room.desk.start(New { title: "Estudio".into(), ..New::default() });
    let mine = Item { files, ..Item::mine(&format!("¿Dónde se habla de «{what}»?")) };
    let note = Item { client: Some(Client::Claude), model: "claude-opus-5-5".into(), ..Item::note(&format!("Aparece aquí:\n\n{answer}"), false) };
    room.desk.edit(&id, |c| { c.items.push(mine); c.items.push(note); });
    room.show(Some(id), window, cx);
}

/// Events of the mouse and the keys, once the room is free to hear them.
fn hand(what: String, more: String, window: &mut Window, cx: &mut Context<Room>) {
    window.defer(cx, move |window, cx| {
        let n: Vec<f32> = more.split(' ').filter_map(|v| v.parse().ok()).collect();
        let at = |i: usize| point(px(n.get(i).copied().unwrap_or(0.0)), px(n.get(i + 1).copied().unwrap_or(0.0)));
        let none = Modifiers::default();
        let down = |position| PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position, modifiers: none, click_count: 1, first_mouse: false });
        let up = |position| PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers: none, click_count: 1 });
        let over = |position, pressed_button| PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button, modifiers: none });
        match what.as_str() {
            "click" => for e in [over(at(0), None), down(at(0)), up(at(0))] { window.dispatch_event(e, cx); },
            // Left held where it ends, to be looked at: `cards click` or another drag lets go.
            "drag" => { for e in [over(at(0), None), down(at(0))] { window.dispatch_event(e, cx); } for i in 1..=6 { let t = i as f32 / 6.0; let p = at(0) + point((at(2).x - at(0).x) * t, (at(2).y - at(0).y) * t); window.dispatch_event(over(p, Some(MouseButton::Left)), cx); } }
            "scroll" => { let touch_phase = if more.ends_with("started") { TouchPhase::Started } else if more.ends_with("ended") { TouchPhase::Ended } else { TouchPhase::Moved };
                window.dispatch_event(PlatformInput::Scroll(ScrollEvent { position: at(0), delta: ScrollDelta::Pixels(at(2)), touch_phase, modifiers: none, ..Default::default() }), cx); }
            _ => if let Ok(key) = Keystroke::parse_with_os(&more, OperatingSystem::Mac) { window.dispatch_keystroke(key, cx); }
        }
    });
}

pub fn order(room: &mut Room, rest: &str, window: &mut Window, cx: &mut Context<Room>) {
    let (what, more) = rest.split_once(' ').unwrap_or((rest, ""));
    match what {
        "study" => study(room, more, window, cx),
        // The words of a file as an answer, whole (`cards md <file>`) or still being written up to so many letters (`cards write <file> <letters>`).
        "md" => { let text = std::fs::read_to_string(more).unwrap_or_default(); chat(room, "Documento", "Enséñamelo", &text, vec![], window, cx) }
        // A figure worked out for real by the tool, with a recipe in JSON, and an answer that puts it where it says FIGURA: `cards made <json> <md>`.
        "made" => {
            let (recipe, words) = more.split_once(' ').unwrap_or((more, ""));
            let input = serde_json::from_str(&std::fs::read_to_string(recipe).unwrap_or_default()).unwrap_or_default();
            let said = crate::figures::run(&room.desk.home, &input);
            eprintln!("— make_figure —\n{}", said.clone().unwrap_or_else(|e| format!("ERROR {e}")));
            let block = said.ok().and_then(|s| Some(s[s.find("```chart")?..].split("\n\n").next()?.to_owned())).unwrap_or_default();
            let text = bruh_core::figures::filled(&room.desk.home, &std::fs::read_to_string(words).unwrap_or_default().replace("FIGURA", &block), true);
            chat(room, "Figura", "Compara los grupos", &text, vec![], window, cx)
        }
        "write" if more.contains('/') => {
            let (path, n) = more.split_once(' ').unwrap_or((more, "0"));
            let text: String = std::fs::read_to_string(path).unwrap_or_default().chars().take(n.parse().unwrap_or(usize::MAX)).collect();
            if room.chat.is_none() { let id = room.desk.start(New { title: "Escribiendo".into(), ..New::default() }); room.desk.edit(&id, |c| c.items.push(Item::mine("Explícalo"))); room.show(Some(id), window, cx); }
            let id = room.chat.clone().unwrap_or_default();
            room.desk.stand(move |s| { s.live.insert(id, bruh_core::desk::Live::pretend(&text, vec![])); });
        }
        "gif" => {
            let id = room.desk.start(New { title: "Gif".into(), ..New::default() });
            let file = gif();
            let mine = Item { files: vec![file.clone()], ..Item::mine("Mira este") };
            let note = Item { client: Some(Client::Claude), model: "claude-opus-5-5".into(), files: vec![file.clone()], ..Item::note("Aquí va otra vez.", false) };
            // Enough after it to scroll it out of sight.
            let long = if more == "long" { (0..60).map(|n| format!("Párrafo {n}: texto para alejar la imagen.")).collect::<Vec<_>>().join("\n\n") } else { String::new() };
            room.desk.edit(&id, |c| { c.items.push(mine); c.items.push(note); if !long.is_empty() { c.items.push(Item::mine("Sigue")); c.items.push(Item::note(&long, false)); } });
            room.show(Some(id), window, cx);
        }
        // A turn that reads the open document and cites it as it writes: `cards live <pdf>`; `cards live more`, another one after it.
        "papers" => papers(room, more, window, cx),
        "live" => live(room, more, window, cx),
        // A film of the disk beside other pictures: `cards film <path>`.
        "film" => { let mut all: Vec<String> = files().into_iter().take(3).collect(); all.push(more.into()); chat(room, "Vídeo", "¿Cómo quedó?", "Listo: aquí tienes las capturas y el vídeo, con la portada y las cuatro escenas que pediste.", all, window, cx) }
        "tray" => room.attach(&[gif().into()], cx),
        "enlarge" => super::enlarge(super::Slides { all: vec![super::Slide { path: gif().into(), ratio: 1.6, spot: "guion".into() }], at: 0, by: "De la conversación".into(), follow: None }, window, cx),
        // An answer that hands over these files: `cards show <path>|<path>|…`.
        "show" => chat(room, "Capturas", "¿Cómo quedó?", "Abrí y revisé las capturas: el degradado de arriba ya se ve bien en claro y en oscuro.", more.split('|').map(str::to_owned).collect(), window, cx),
        // A message of the user with these files: `cards mine <path>|<path>`.
        "mine" => {
            let id = room.desk.start(New { title: "Adjuntos".into(), ..New::default() });
            let mine = Item { files: more.split('|').map(str::to_owned).collect(), ..Item::mine("Mira estas capturas") };
            let note = Item { client: Some(Client::Claude), model: "claude-opus-5-6".into(), ..Item::note("Las veo: la segunda tiene el fondo más claro.", false) };
            room.desk.edit(&id, |c| { c.items.push(mine); c.items.push(note); });
            room.show(Some(id), window, cx);
        }
        // What a finger does, sent to the window as the system would: `cards click x y`, `cards key left`,
        // `cards drag x y x2 y2`, `cards scroll x y dx dy [started|ended]`.
        "click" | "drag" | "key" | "scroll" => hand(what.to_owned(), more.to_owned(), window, cx),
        // Stops the viewer half way, to look at it: `cards hold open|close|pos|pull <n>`, or `cards hold off`.
        "hold" => { let (which, value) = more.split_once(' ').unwrap_or((more, "0"));
            if let Some(super::Over::Zoom(v)) = shelf(cx).over.clone() { let (which, value) = (which.to_owned(), value.parse().unwrap_or(0.0)); window.defer(cx, move |window, cx| v.update(cx, |v, cx| v.hold(&which, value, window, cx))); } }
        // An answer that cites a document of the disk: `cards cite <pdf> <hoja>`.
        "cite" => {
            let (a, b) = more.split_once(' ').unwrap_or((more, more));
            let text = format!("La renta sube cada año y el software no cubre daños [p. 3](file://{a}#page=3&find=software), salvo lo que diga la ley [p. 7](file://{a}#page=7).\n\n- El mayor total fue **1029.6** [Ventas!F40](file://{b}#sheet=Ventas&cell=F40)\n- Hubo retrasos por la lluvia [Ventas!H2](file://{b}#sheet=Ventas&cell=H2)");
            chat(room, "Con fuentes", "¿Qué dicen estos documentos?", &text, vec![], window, cx)
        }
        // One example of each block of the generated interface; `cards ui places` for one alone.
        "ui" => {
            let all = [("Sitios", "¿Dónde como ceviche?", PLACES), ("Fichas", "¿Qué portátil?", CARDS), ("Itinerario", "Un sábado en Cusco", TIMELINE), ("Pregunta", "Búscame dónde cenar", ASK), ("Rotos", "Rompe algo", UNREADABLE)];
            let one = ["places", "results", "timeline", "ask", "unreadable"].iter().position(|n| *n == more);
            match one { Some(i) => chat(room, all[i].0, all[i].1, all[i].2, vec![], window, cx), None => for (title, ask, text) in all { chat(room, title, ask, text, vec![], window, cx) } }
        }
        // Presses a place, touches an option («field option») and presses the button of a question, as a finger would.
        "focus" | "touch" | "write" | "list" | "checks" | "origin" | "again" | "series" | "keep" | "sort" | "enlarge-map" => {
            let what = if what == "enlarge-map" { "enlarge" } else { what };
            let mut n = more.split(' ').filter_map(|v| v.parse::<usize>().ok());
            let (a, b) = (n.next(), n.next());
            for view in shelf(cx).answers.values().cloned().collect::<Vec<_>>() { view.update(cx, |v, cx| super::blocks::puppet(v, what, a, b, window, cx)); }
        }
        // Looks places up as the tool does, and prints them.
        #[cfg(target_os = "macos")]
        "search" => { let (query, near) = more.split_once('/').unwrap_or((more, "")); let input = serde_json::json!({"query": query, "near": near});
            cx.background_executor().spawn(async move { match super::search_places(&input) { Ok(said) => for part in said { if let bruh_core::door::Part::Text(t) = part { eprintln!("cards: {t}"); } }, Err(why) => eprintln!("cards: {why}") } }).detach(); }
        // The small previews of a turn at work.
        "previews" => {
            chat(room, "Vista previa", "Enséñame cómo va", "Voy con ello.", vec![], window, cx);
            if let Some(id) = room.chat.clone() {
                let shown = files();
                let shown: Vec<String> = [0, 1, 5].iter().filter_map(|&n| shown.get(n).cloned()).collect();
                room.desk.stand(move |s| { s.live.insert(id.clone(), bruh_core::desk::Live::pretend("", vec![])); s.handed.insert(id, shown); });
            }
        }
        "sample" => match more {
            "code" => chat(room, "Código y tablas", "¿Cómo va?", CODE, vec![], window, cx),
            "charts" => chat(room, "Gráficas", "Píntalo", CHARTS, vec![], window, cx),
            "more" => chat(room, "Más gráficas", "¿Y lo demás?", MORE, vec![], window, cx),
            "fresh" => chat(room, "Puntos, cifras y diagramas", "¿Y lo nuevo?", FRESH, vec![], window, cx),
            "broken" => chat(room, "Una que falla", "Otra", BROKEN, vec![], window, cx),
            "files" => chat(room, "Archivos", "Dámelos", FILES, files(), window, cx),
            "papers" => chat(room, "Documentos", "Los papeles", FILES, files().split_off(5), window, cx),
            "play" => chat(room, "Música", "Ponme algo", PLAYS, vec![], window, cx),
            "places" => chat(room, "Sitios", "¿Dónde como ceviche?", PLACES, vec![], window, cx),
            "results" => chat(room, "Fichas", "¿Qué portátil?", CARDS, vec![], window, cx),
            "route" => chat(room, "Cómo llego", "Salgo del óvalo de Miraflores", ROUTE, vec![], window, cx),
            // As a model said it that only gave a link.
            "link" => chat(room, "Cómo llego", "¿Cómo llego a la panadería?", "La **Panadería del Puerto** está en **Jr. San Lorenzo 1230**. Hoy abre de **8:00 a.m. a 7:00 p.m.**\n\nSolo tienes que poner tu punto de partida. [Cómo llegar](https://www.google.com/maps/dir/?api=1&destination=-12.1077587,-77.0179504)\n\n- **Si es tu primera vez:** está justo detrás de la terminal.", vec![], window, cx),
            "timeline" => chat(room, "Itinerario", "Un sábado en Cusco", TIMELINE, vec![], window, cx),
            "ask" => chat(room, "Pregunta", "Búscame dónde cenar", ASK, vec![], window, cx),
            "unreadable" => chat(room, "Rotos", "Rompe algo", UNREADABLE, vec![], window, cx),
            // Links of every kind, and a long question that folds.
            "links" => { let found = files(); let notes = found.iter().find(|f| f.ends_with("guia.md")).cloned().unwrap_or_default(); let folder = Path::new(&notes).parent().unwrap_or(Path::new("/")).display().to_string();
                let ask = "Necesito que revises la guía de la casa, que compares lo que dice con lo que hay en la carpeta y que me digas qué falta. Mira también la web del proyecto por si cambió algo desde la última vez que lo vimos. No hace falta que cambies nada todavía: solo quiero saber qué queda por hacer antes del viernes, en orden y con lo más urgente primero, y si algo depende de mí dímelo aparte para que no se me pase.".repeat(2);
                chat(room, "Enlaces", &ask, &format!("Está en [la guía](<{notes}>) y en `{notes}`. La carpeta es {folder} y la web, [bruh.app](https://bruh.app/docs) o https://example.com/notas."), vec![], window, cx) }
            _ => chat(room, "Todo", "Enséñamelo todo", &format!("{CODE}\n\n{CHARTS}\n\n{MORE}\n\n{PLAYS}"), files(), window, cx),
        },
        "at" => shelf(cx).freeze = more.parse().ok(),
        "pick" => shelf(cx).pick = more.parse().ok(),
        "read" => { let path = files().into_iter().find(|f| f.ends_with(more)).map(PathBuf::from).unwrap_or_else(|| Path::new(more).into()); super::read(path, window, cx) }
        // A film in the viewer, to follow how far it gets.
        "play" => super::enlarge(super::Slides { all: vec![super::Slide { path: more.into(), ratio: 1.6, spot: "guion".into() }], at: 0, by: "De la conversación".into(), follow: None }, window, cx),
        "zoom" => { let all = files().into_iter().take(3).zip([800.0 / 560.0, 600.0 / 720.0, 1.8]).enumerate().map(|(n, (p, ratio))| super::Slide { path: p.into(), ratio, spot: format!("guion·{n}").into() }).collect();
            super::enlarge(super::Slides { all, at: more.parse().unwrap_or(0), by: "De la conversación".into(), follow: None }, window, cx) }
        "close" => super::close(cx),
        // Puts the pointer somewhere, for what only shows under it.
        "point" => { let at = more.split_once(' ').map(|(x, y)| point(px(x.parse().unwrap_or(0.0)), px(y.parse().unwrap_or(0.0)))).unwrap_or_default();
            window.defer(cx, move |window, cx| { window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: at, pressed_button: None, modifiers: Modifiers::default() }), cx); }); }
        "pareto" => shelf(cx).over = Some(super::Over::Pareto),
        other => eprintln!("cards: no conozco «{other}»"),
    }
    // Every chart draws again with what the script set.
    for view in shelf(cx).answers.values().cloned().collect::<Vec<_>>() { view.update(cx, |_, cx| cx.notify()); }
    cx.refresh_windows();
}

pub fn pareto(_: &mut Window, cx: &mut App) -> AnyElement {
    let make = |release: &str, short: &str, list: &[(&str, f64, f64)]| list.iter().map(|&(effort, index, cost)| Score { slug: format!("{release}-{effort}"), short: short.into(), index, cost: Some(cost), color: "#cc785c".into(), maker: "Anthropic".into(), release: release.into(), effort: Some(effort.into()) }).collect::<Vec<_>>();
    let lines = vec![make("opus", "Claude Opus 5.5", &[("low", 41.0, 3.0), ("medium", 47.0, 5.5), ("high", 52.0, 8.0), ("max", 55.0, 12.2)]), make("sonnet", "Claude Sonnet 5.6", &[("low", 33.0, 0.8), ("medium", 39.0, 1.6), ("high", 44.0, 2.9)]), make("haiku", "Claude Haiku 5.5", &[("low", 22.0, 0.09), ("high", 29.0, 0.35)])];
    let focus = lines[0][2].clone();
    super::pareto("Claude Opus 5.5", Some(&focus), &lines, cx)
}

fn live(room: &mut Room, more: &str, window: &mut Window, cx: &mut Context<Room>) {
    use crate::outputs::reading::Asked;
    use bruh_core::desk::Live;
    let again = more == "more";
    let path = std::path::PathBuf::from(more);
    if !again {
        let id = room.desk.start(New { title: "Manual de R".into(), ..New::default() });
        let mine = Item { files: vec![more.to_owned()], ..Item::mine("¿De qué trata este manual?") };
        let note = Item { client: Some(Client::Claude), model: "claude-opus-5-6".into(), ..Item::note(&format!("Enseña estadística con R para ingeniería: el valor de p se compara con 0,05 [p. 3](file://{more}#page=3&find=menor+que+0,05)."), false) };
        room.desk.edit(&id, |c| { c.items.push(mine); c.items.push(note); });
        room.show(Some(id), window, cx);
        crate::outputs::open(room, path, cx);
        return;
    }
    let (Some(id), Some(path)) = (room.chat.clone(), room.parts.outputs.file.clone()) else { return };
    room.desk.edit(&id, |c| c.items.push(Item::mine("¿Qué hago si los residuos no son normales?")));
    let desk = room.desk.clone();
    let put = move |id: &str, draft: &str| { let mut l = Live::pretend(draft, vec![]); l.engine = bruh_core::model::Engine::new(Client::Codex, "gpt-5.6", "medium"); let id = id.to_owned(); desk.stand(move |s| { s.live.insert(id, l); }); };
    put(&id, "");
    cx.spawn(async move |room, cx| {
        let clock = cx.background_executor().clone();
        clock.timer(std::time::Duration::from_millis(500)).await;
        let _ = room.update(cx, |room, cx| crate::outputs::read(room, &id, &path, Asked::Words("residuos".into()), cx));
        clock.timer(std::time::Duration::from_millis(5500)).await;
        let text = format!("Si los residuos no son normales, usa una prueba que no lo exija, como **Kruskal-Wallis** [p. 5](file://{}#page=5&find=prueba+de+Kruskal). Compara medianas en vez de medias.", path.display());
        let mut at = 0;
        while at < text.len() { at = (at + 12).min(text.len()); while !text.is_char_boundary(at) { at += 1; } put(&id, &text[..at]); clock.timer(std::time::Duration::from_millis(60)).await; }
        clock.timer(std::time::Duration::from_millis(1500)).await;
        let _ = room.update(cx, |room, _| { room.desk.stand({ let id = id.clone(); move |s| { s.live.remove(&id); } }); room.desk.edit(&id, |c| c.items.push(Item { client: Some(Client::Codex), model: "gpt-5.6".into(), ..Item::note(&text, false) })); });
    }).detach();
}

/// Papers looked for, downloaded and cited for real through the tools a model has; only the words around are written here.
fn papers(room: &mut Room, topic: &str, window: &mut Window, cx: &mut Context<Room>) {
    let id = room.desk.start(New { title: topic.into(), ..New::default() });
    let note = |text: &str| Item { client: Some(Client::Claude), model: "claude-opus-5-6".into(), ..Item::note(text, false) };
    let ask = "```ask\n{\"title\":\"Antes de buscar\",\"fields\":[{\"id\":\"formato\",\"label\":\"Formato de las referencias\",\"kind\":\"one\",\"options\":[\"APA 7\",\"MLA 9\",\"Chicago 17\",\"Harvard\",\"IEEE\",\"Vancouver\",\"BibTeX\"]},{\"id\":\"acceso\",\"label\":\"Qué papers\",\"kind\":\"one\",\"options\":[\"Solo gratuitos\",\"También de pago\"]}],\"send\":\"Buscar\"}\n```";
    room.desk.edit(&id, |c| { c.items.push(Item::mine(&format!("Busca papers sobre {topic}"))); c.items.push(note(ask)); });
    room.show(Some(id.clone()), window, cx);
    let (desk, topic) = (room.desk.clone(), topic.to_owned());
    std::thread::spawn(move || {
        let run = |tool: &str, input: serde_json::Value| { let said = crate::scholar::run(&desk, &id, tool, &input, true, false, false); eprintln!("— {tool} —\n{}", said.clone().unwrap_or_else(|e| format!("ERROR {e}"))); said };
        let Ok(found) = run("find_papers", json!({"query": topic, "only_free": true, "style": "APA 7", "count": 4})) else { return };
        let ids: Vec<String> = found.lines().filter_map(|l| l.strip_prefix("- id: ")).map(str::to_owned).collect();
        let _ = run("get_papers", json!({"ids": ids, "topic": topic}));
        let Ok(cited) = run("cite_papers", json!({"ids": ids, "style": "APA 7", "language": "es"})) else { return };
        let files = desk.read(|s| s.handed.get(&id).cloned().unwrap_or_default());
        let place = files.iter().find_map(|f| { let said = bruh_papers::tools::run("doc_search", std::path::Path::new(f), &json!({"query": topic.split(' ').next()})).ok()?; if let bruh_papers::tools::Said::Text(t) = said { eprintln!("— doc_search —\n{}", t.chars().take(900).collect::<String>()); let from = t.find("(file://")?; Some(t[from + 1..].split(')').next()?.to_owned()) } else { None } });
        let cards: Vec<_> = found.split("- id: ").skip(1).map(|w| { let mut l = w.lines(); let id = l.next().unwrap_or(""); let parts: Vec<&str> = l.next().unwrap_or("").split(" · ").map(str::trim).collect(); json!({"title": parts.first(), "subtitle": format!("{} · {}", parts.get(1).unwrap_or(&""), parts.get(2).unwrap_or(&"")), "badge": "Gratis", "facts": [["Revista", parts.get(3)]], "url": format!("https://doi.org/{id}")}) }).collect();
        let list = cited.split("sin cambiar nada:\n\n").nth(1).unwrap_or("");
        let inside = place.map(|p| format!("El trabajo lo define así ([autor, año, p. 1]({p})).\n\n")).unwrap_or_default();
        let text = format!("Encontré {} trabajos gratuitos y los dejé en tus documentos.\n\n```cards\n{}\n```\n\n{inside}**Referencias**\n\n{list}", cards.len(), json!({"title": topic, "cards": cards}));
        desk.edit(&id, |c| { c.items.push(Item::mine("APA 7, solo gratuitos")); c.items.push(Item { client: Some(Client::Claude), model: "claude-opus-5-6".into(), files, ..Item::note(&text, false) }); });
        eprintln!("papers: listo");
    });
}
