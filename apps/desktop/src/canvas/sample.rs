//! The orders of the script of the photos, with made up designs: nothing is sent to any model.
use super::{studio::{Aim, Pick}, menus, open};
use crate::room::Room;
use bruh_core::{board::{Board, Kind, Piece, Wire, design::Format}, model::Client};
use gpui::{Bounds, Context, Window, point, px, size};

const PAGE: &str = r##"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>Café Luna</title><style>
:root{--marca:#c2571f;--suave:#6b5a48;--radio:12px}body{margin:0;font-family:-apple-system,system-ui,sans-serif;background:#f7f2ea;color:#2a2118}header{display:flex;justify-content:space-between;align-items:center;padding:24px 56px}
header b{font-size:20px}nav a{margin-left:28px;color:var(--suave);text-decoration:none}section{padding:64px 56px}h1{font-size:64px;line-height:1.05;margin:0 0 18px;max-width:620px;letter-spacing:-1.5px}
p{font-size:19px;color:var(--suave);max-width:520px}button{margin-top:22px;border:0;border-radius:999px;background:var(--marca);color:#fff;font-size:17px;font-weight:600;padding:14px 26px}button:hover{background:#a8461a}
.cards{display:grid;grid-template-columns:repeat(3,1fr);gap:20px;padding:0 56px 56px}.cards article{background:#fff;border-radius:18px;padding:22px;box-shadow:0 8px 30px rgba(0,0,0,.06)}
.cards h3{margin:0 0 6px}.cards i{display:block;height:110px;border-radius:var(--radio);margin-bottom:14px;background:linear-gradient(135deg,#f0b27a,#c2571f)}</style></head>
<body><header><b>Café Luna</b><nav><a href="#">Carta</a><a href="#">Tostado</a><a href="#">Visítanos</a></nav></header>
<section><h1>Café de especialidad, tostado cada semana</h1><p>Granos de origen único, preparados sin prisa en el centro de la ciudad.</p><button id="pedir">Pedir ahora</button></section>
<div class="cards"><article><i></i><h3>Etiopía</h3><p>Floral y cítrico.</p></article><article><i></i><h3>Colombia</h3><p>Dulce, con cuerpo.</p></article><article><i></i><h3>Perú</h3><p>Suave, a cacao.</p></article></div></body></html>"##;
const PHONE: &str = r##"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>Tu pedido</title><style>
body{margin:0;font-family:-apple-system,system-ui,sans-serif;background:#14110f;color:#f4efe8;padding:56px 22px 30px}h1{font-size:30px;margin:0 0 22px}ul{list-style:none;padding:0;margin:0}
li{display:flex;justify-content:space-between;padding:18px;border-radius:16px;background:#221d19;margin-bottom:12px;font-size:17px}footer{margin-top:220px}button{width:100%;border:0;border-radius:16px;padding:18px;background:#e8833a;color:#14110f;font-size:18px;font-weight:700}</style></head>
<body><h1>Tu pedido</h1><ul><li><span>Flat white</span><b>3,20 €</b></li><li><span>Cold brew</span><b>3,80 €</b></li><li><span>Medialuna</span><b>2,10 €</b></li></ul><footer><button>Pagar 9,10 €</button></footer></body></html>"##;

fn board(project: Option<String>) -> Board {
    let mut note = Piece::new(Kind::Text, "Nota", 0.0, 120.0, 320.0, 180.0);
    note.prompt = "Tono cálido y cercano. Que se note que es un café de barrio, con tostado propio.".into();
    let mut page = Piece::new(Kind::Page, "Café Luna", 420.0, 0.0, 1280.0, 800.0);
    (page.html, page.client, page.model) = (PAGE.into(), Some(Client::Claude), Some("claude-opus-5-6".into()));
    let mut phone = Piece::new(Kind::Page, "Tu pedido", 1840.0, 0.0, 390.0, 844.0);
    (phone.html, phone.client, phone.model) = (PHONE.into(), Some(Client::Codex), Some("gpt-6.3-astra".into()));
    let mut image = Piece::new(Kind::Image, "Imagen", 0.0, 420.0, 360.0, 360.0);
    image.prompt = "Una taza de café sobre madera".into();
    let links = vec![Wire::of(&note.id, &page.id)];
    let mut board = Board { pieces: vec![note, page, phone, image], links, project, ..Board::default() };
    board.name = "Café Luna".into();
    board.updated = bruh_core::model::now();
    board
}

fn nth(room: &Room, n: &str) -> Option<String> { room.parts.canvas.studio.as_ref()?.board.pieces.get(n.parse::<usize>().ok()?).map(|p| p.id.clone()) }

pub fn order(room: &mut Room, verb: &str, more: &str, window: &mut Window, cx: &mut Context<Room>) {
    let (first, rest) = more.split_once(' ').unwrap_or((more, ""));
    match verb {
        "show" => room.open_canvas(cx),
        // The film editor has its own orders: `canvas film <what> …`.
        "film" => super::editor::order(room, more, cx),
        "toggle" => super::toggle(room, window, cx),
        "sample" => {
            room.open_canvas(cx);
            let project = super::project(room);
            let s = super::studio(room, cx);
            s.ready = true;
            let next = board(project);
            s.pose(next);
            s.dirty = true;
            s.aim = Some(Aim::Fit(true));
        }
        // The panels at its sides: `canvas panels off`.
        "panels" => { let on = Some(first != "off"); (room.parts.canvas.ui.layers, room.parts.canvas.ui.inspect) = (on, on); }
        // Pointers on the pieces: `canvas mate design 1 4`, the craft, the piece and the element.
        "mate" => {
            let mut parts = rest.split_whitespace();
            let (Some(craft), Some(id)) = (super::team::Craft::of(first), parts.next().and_then(|n| nth(room, n))) else { return };
            super::studio(room, cx).point(craft, &id, parts.next().and_then(|n| n.parse().ok()));
        }
        // A conversation that draws: `canvas talk`, then `canvas write 60`, how much of the page is written, and `canvas rest` when it ends.
        "talk" => {
            let id = room.desk.start(bruh_core::desk::New { title: "Web de Café Luna".into(), ..Default::default() });
            room.desk.edit(&id, |c| {
                c.items.push(bruh_core::model::Item::mine("Hazme la web de una cafetería de barrio que tuesta su propio café"));
                c.items.push(bruh_core::model::Item { client: Some(Client::Claude), model: "claude-opus-5-6".into(), ..bruh_core::model::Item::note("Miré cómo se presentan otras cafeterías con tostado propio. Voy con una portada cálida, los tres orígenes y un botón para pedir.", false) });
            });
            room.show(Some(id), window, cx);
        }
        "write" => if let Some(id) = room.chat.clone() {
            let html: String = PAGE.chars().take(PAGE.chars().count() * first.parse().unwrap_or(50) / 100).collect();
            let raw = serde_json::json!({ "name": "Café Luna", "format": "page", "by": "design", "html": html }).to_string();
            room.desk.stand(|s| {
                let live = s.live.entry(id).or_insert_with(|| bruh_core::desk::Live::pretend("Dibujo la portada.", vec![]));
                live.sketches = vec![bruh_core::sketch::Sketch { id: "t1".into(), tool: "add_design".into(), raw: raw[..raw.len() - 2].to_owned() }];
            });
        }
        // What lasts half a second, slow enough to take pictures of it.
        "slow" => super::glow::SLOW.store(first.parse().unwrap_or(1), std::sync::atomic::Ordering::Relaxed),
        "rest" => if let Some(id) = room.chat.clone() { room.desk.stand(|s| { s.live.remove(&id); }) }
        "cut" => super::marks::cut(room, more.into(), cx),
        "pick" => { let id = nth(room, first); let s = super::studio(room, cx); s.select(id.map(|id| Pick::of(&id))); }
        // Two made up characters and a place, to join them. Their pictures come after it.
        "cast" => {
            room.open_canvas(cx);
            let s = super::studio(room, cx);
            s.ready = true;
            s.pose(Board::default());
            let folder = bruh_core::board::store::folder(&s.home, &s.board.id);
            let _ = std::fs::create_dir_all(&folder);
            for (i, path) in more.split_whitespace().enumerate() {
                let kind = if i < 2 { Kind::Character } else { Kind::Image };
                let file = format!("elenco{i}.jpg");
                let _ = std::fs::copy(path, folder.join(&file));
                s.add(kind, Format::Page, None, None);
                let id = s.board.pieces[i].id.clone();
                s.update(&id, None, |p| { (p.name, p.file, p.client) = (["Zorro", "Robot", "Bosque"][i.min(2)].into(), Some(file), Some(Client::Codex)); });
            }
            s.select(None);
            s.aim = Some(Aim::Fit(true));
        }
        // A clip that is made, chosen, as if Flow had just brought it: `clip <file> [picture]`.
        "clip" => {
            room.open_canvas(cx);
            let s = super::studio(room, cx);
            s.ready = true;
            s.pose(Board::default());
            let folder = bruh_core::board::store::folder(&s.home, &s.board.id);
            let _ = std::fs::create_dir_all(&folder);
            let _ = std::fs::copy(first, folder.join("clip.mp4"));
            let poster = (!rest.is_empty()).then(|| { let _ = std::fs::copy(rest, folder.join("clip.jpg")); "clip.jpg".to_owned() });
            s.add(Kind::Video, Format::Page, None, None);
            let id = s.board.pieces[0].id.clone();
            s.update(&id, None, |p| { (p.prompt, p.file, p.poster) = ("Una pelea entre ellos, con voz".into(), Some("clip.mp4".into()), poster); });
        }
        // «Continuarlo en otro», from its menu.
        "follow" => { let id = nth(room, first); super::studio(room, cx).add(Kind::Video, Format::Page, None, id.as_deref()); }
        // What the field of the box has, and who has the keyboard.
        "asked" => {
            let (ask, ui) = (room.parts.canvas.ui.fields.as_ref().map(|f| f.ask.clone()), &room.parts.canvas.ui);
            use gpui::Focusable;
            if let Some(ask) = ask { eprintln!("canvas: campo {:?}, foco del campo {}, del lienzo {}", ask.read(cx).value(), ask.read(cx).focus_handle(cx).is_focused(window), ui.focus.as_ref().is_some_and(|f| f.is_focused(window))); }
        }
        "many" => { let ids = more.split_whitespace().filter_map(|n| nth(room, n)).collect(); super::studio(room, cx).choose(ids); }
        "join" => { let s = super::studio(room, cx); let ids = s.many.clone(); s.join(if first == "image" { Kind::Image } else { Kind::Video }, &ids); }
        // The whole prompt of the chosen one, as if a model had written it.
        "detail" => { let s = super::studio(room, cx); if let Some(id) = s.pick.as_ref().map(|p| p.piece.clone()) { s.update(&id, None, |p| p.detail = more.into()); } }
        "detailed" => room.parts.canvas.ui.detailed = first != "off",
        // As if the user wrote it and pressed the button.
        "make" => { if let Some(ask) = room.parts.canvas.ui.fields.as_ref().map(|f| f.ask.clone()) { ask.update(cx, |f, cx| f.set_value(more.to_owned(), window, cx)); } super::composer::send(room, window, cx); }
        "writes" => room.body.prefs.set("canvas.writes", first != "off"),
        "element" => {
            let (id, n) = (nth(room, first), rest.parse::<usize>().unwrap_or(0));
            let Some(id) = id else { return };
            let named = room.parts.canvas.ui.shots.element(&id, n).map(|e| (e.tag.clone(), e.name.clone())).unwrap_or_default();
            let s = super::studio(room, cx);
            s.select(Some(Pick { piece: id, n: Some(n), tag: named.0, name: named.1 }));
        }
        "plan" => super::studio(room, cx).frame(420.0, 960.0, 1280.0, 800.0),
        "menu" => {
            let entries = menus::named(room, first, cx);
            crate::typing::menu::open(entries, Bounds::new(point(px(rest.parse().unwrap_or(700.0)), px(140.0)), size(px(1.0), px(1.0))), true, window, cx);
        }
        "enter" => { let id = nth(room, first); let s = super::studio(room, cx); if let Some(id) = id { s.enter(&id); } }
        "touch" => open::touch(room),
        "snap" => open::snap(room, more.into()),
        "close" => { let s = super::studio(room, cx); s.leave(); }
        "code" => {
            let Some(id) = room.parts.canvas.studio.as_ref().and_then(|s| s.open.as_ref().map(|o| o.piece.clone())) else { return };
            open::show_code(room, &id, if first == "tsx" { open::Code::Tsx } else { open::Code::Html }, cx);
        }
        // «screens all|0|1|2|off», what is typed in a field of the inspector, and taking it away to a path without asking.
        "screens" => super::machines::see(room, |m| m.seen = match first { "all" => super::machines::Seen::All, "off" => super::machines::Seen::Own, n => super::machines::Seen::One(n.parse().unwrap_or(0)) }, cx),
        "hand" => super::hand::type_in(room, first.parse().unwrap_or(0), rest, window, cx),
        "fill" => match first { "colour" => super::fills::turn(room, super::fills::Way::Colour, cx), "gradient" => super::fills::turn(room, super::fills::Way::Gradient, cx), kind => super::fills::material(room, kind, cx) },
        "inspect" => super::view::toggle(room, super::view::Panel::Inspector, cx),
        "shadow" => super::hand::style(room, "box-shadow", super::fills::SHADOWS[first.parse::<usize>().unwrap_or(0).min(4)], cx),
        "fold" => for key in ["layout", "type", "fill", "edge", "effects"] { if key != first { room.parts.canvas.ui.folded.insert(key); } else { room.parts.canvas.ui.folded.remove(key); } },
        "component" => super::shot::component(room, cx),
        "variant" => if let Some(id) = nth(room, first) { super::parts::variant(room, &id, cx); }
        "export" => {
            let (n, to) = rest.split_once(' ').unwrap_or(("0", rest));
            let Some(id) = nth(room, n) else { return };
            match first { "react" => super::carry::react_to(room, &id, to.into(), cx), what => super::carry::still_to(room, &id, if what == "pdf" { super::shot::Take::Pdf } else { super::shot::Take::Png }, to.into(), cx) }
        }
        "swift" => { if let Some(id) = nth(room, first) { super::making::turn_swift(room, &id, cx); } }
        "find" => open::find(room, window, cx),
        "live" => { if let Some(id) = nth(room, first) { open::try_here(room, &id, cx); } }
        "lone" => super::turn_lone(room, first != "off", cx),
        "hush" => room.parts.canvas.hushed = first != "off",
        "work" => { if let Some(id) = nth(room, first) { super::making::pretend(room, &id, rest, false); } }
        "bad" => { if let Some(id) = nth(room, first) { super::making::pretend(room, &id, rest, true); } }
        "notice" => { let s = super::studio(room, cx); s.notice = more.into(); }
        "zoom" => super::bar::zoom_by(room, first.parse().unwrap_or(1.0), cx),
        "fit" => super::bar::fit_all(room, cx),
        "hover" => room.parts.canvas.ui.hover = nth(room, first),
        "aimed" => room.parts.canvas.ui.aimed = first.parse().ok(),
        "linking" => room.parts.canvas.ui.linking = true,
        // The card of models over the box, what is written in it, and what is dictated from now on for it.
        "picker" => crate::typing::picker::toggle_for(room, true, window, cx),
        "ask" => if let Some(ask) = room.parts.canvas.ui.fields.as_ref().map(|f| f.ask.clone()) { ask.update(cx, |f, cx| f.set_value(more.to_owned(), window, cx)); }
        "dictates" => room.parts.canvas.ui.dictates = true,
        // A connection being pulled from one piece and held over the middle of another.
        "pulling" => {
            let (Some(from), Some(to)) = (nth(room, first), nth(room, rest)) else { return };
            let ui = &room.parts.canvas.ui;
            let Some(p) = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(&to)) else { return };
            let at = ui.camera.view().screen(p.x + p.w / 2.0, p.y + p.h / 2.0);
            room.parts.canvas.ui.drag = Some(super::gesture::Drag::Link { from, at, moved: true });
        }
        "bring" => super::refs::bring(room, vec![more.into()], cx),
        "refer" => super::refs::refer(room, vec![more.into()], cx),
        "state" => {
            let shots = &room.parts.canvas.ui.shots;
            let s = room.parts.canvas.studio.as_ref();
            eprintln!("canvas: {:?} pieces, busy {}, camera {:?}, bounds {:?}", s.map(|s| s.board.pieces.iter().map(|p| (p.name.clone(), p.w, p.h, shots.picture(&p.id).is_some())).collect::<Vec<_>>()), shots.busy(), room.parts.canvas.ui.camera.view(), room.parts.canvas.ui.bounds);
        }
        _ => eprintln!("canvas: no such order: {verb}"),
    }
}
