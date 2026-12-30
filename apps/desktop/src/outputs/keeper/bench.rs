//! Only for the scripts that look at the window: results that are nobody's, and folders with them.
use super::*;
use bruh_core::{desk::New, model::Item, versions::Kept};

/// `outputs keep demo <folder>`: a conversation that made the files of that folder, the ones that end in `-v2` later than the rest.
/// `outputs keep folder <name>|<colour>|<result>,<result>`, `outputs keep pick <result>,<result>`, `outputs keep press <keys> <result>` with
/// `cmd`, `shift` or `none`, `outputs keep menu <folder>`, `outputs keep name <folder>`, `outputs keep ask`, `outputs keep yes`,
/// `outputs keep gather` and `outputs keep places` with the chosen ones, `outputs keep wide <points>`,
/// `outputs keep write <text>` in the name, `outputs keep escape` and `outputs keep say`.
pub fn order(room: &mut Room, rest: &str, window: &mut Window, cx: &mut Context<Room>) {
    let (what, more) = rest.split_once(' ').unwrap_or((rest, ""));
    let named = |room: &Room, names: &str| -> Vec<String> { names.split(',').filter_map(|n| room.parts.outputs.pieces.iter().find(|p| p.name() == n.trim())).map(|p| p.key().to_owned()).collect() };
    let folder = |room: &Room| room.parts.outputs.keep.folders.iter().find(|f| f.name == more).map(|f| f.id.clone());
    match what {
        "demo" => {
            let mut files: Vec<PathBuf> = std::fs::read_dir(more).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
            files.sort();
            let (new, old): (Vec<_>, Vec<_>) = files.into_iter().partition(|f| f.to_string_lossy().contains("-v2"));
            let answer = |files: Vec<PathBuf>, words: &str| {
                let files: Vec<String> = files.iter().map(|f| f.to_string_lossy().into_owned()).collect();
                let kept = files.iter().map(|f| Kept { file: f.clone(), size: 1, time: 1.0, ..Kept::default() }).collect();
                Item { files, kept, ..Item::note(words, false) }
            };
            let id = room.desk.start(New { title: "Lanzamiento".into(), ..New::default() });
            room.desk.edit(&id, |c| c.items.extend([Item::mine("Haz las piezas del lanzamiento"), answer(old, "Listo."), Item::mine("Más corto"), answer(new, "Hecho.")]));
            room.show(Some(id), window, cx);
        }
        "folder" => if let [name, color, names] = more.split('|').collect::<Vec<_>>()[..] {
            let keys = named(room, names);
            for id in change(room, &keys, |n, those| n.gather(those, name), cx) { change(room, &[], |n, _| n.paint(&id, color), cx); }
        },
        "pick" => for key in named(room, more) { pick(room, &key, false, cx) },
        "press" => if let Some((keys, name)) = more.split_once(' ') && let Some(key) = named(room, name).first() {
            let last = room.parts.outputs.of(key).map(|(p, _)| p.last().key.clone()).unwrap_or_default();
            pressed(room, &last, key, Modifiers { shift: keys == "shift", platform: keys == "cmd" && cfg!(target_os = "macos"), control: keys == "cmd" && !cfg!(target_os = "macos"), ..Modifiers::default() }, cx)
        },
        "menu" => if let Some(id) = folder(room) { let at = window.mouse_position(); folder_menu(room, &id, at, window, cx) },
        "name" => if let Some(id) = folder(room) { name(room, vec![id], false, window, cx) },
        "ask" => { let keys = chosen(room); ask(room, keys, cx) }
        "write" => if let Some(f) = room.parts.outputs.keep.field.clone() { f.update(cx, |f, cx| f.insert(more.to_owned(), window, cx)) },
        "yes" => erase(room, cx),
        "wide" => { room.parts.sides.marks.widths.insert(crate::sides::kind(Side::File).into(), more.parse().unwrap_or(320.0)); }
        "gather" => { let keys = chosen(room); gather(room, &keys, window, cx) }
        "places" => { let at = window.mouse_position(); let all = places(room, &chosen(room), cx); menu::open(all, Bounds::new(at, size(px(1.0), px(1.0))), true, window, cx) }
        "escape" => { eprintln!("escape: {}", escape(room, cx)) }
        _ => {
            let s = &room.parts.outputs;
            eprintln!("resultados: {:?}", s.pieces.iter().map(|p| p.name()).collect::<Vec<_>>());
            eprintln!("elegidos: {:?}", s.pieces.iter().filter(|p| s.keep.has(p)).map(|p| p.name()).collect::<Vec<_>>());
            for f in s.keep.folders.iter() { eprintln!("carpeta {} [{}] plegada {}: {:?}", f.name, f.color, f.shut, s.pieces.iter().filter(|p| f.has(p)).map(|p| p.name()).collect::<Vec<_>>()); }
        }
    }
}
