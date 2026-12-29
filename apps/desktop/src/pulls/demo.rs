//! Made up pull requests for the pictures, with nothing read from GitHub: `pulls demo [vacio|sin-gh|sin-sesion|sin-repo|sin-proyecto|cargando]`,
//! `pulls open N` (the Nth of the list), `pulls tab resumen|cambios`, `pulls ask comentar|aprobar|cambios|fusionar|cerrar`,
//! `pulls agent revisar|corregir` and `pulls back`.
use super::*;
use bruh_core::review::LARGE;

fn fill(room: &mut Room, what: &str, cx: &mut App) {
    let (listed, full, diff) = core::samples();
    let repo = Repo { host: "github.com".into(), owner: "acme".into(), name: "tienda".into() };
    let folder = std::env::temp_dir().join("tienda").to_string_lossy().into_owned();
    let (Ok(mut found), Ok(one)) = (core::parse_list(&listed, &repo, false), core::parse_detail(&full)) else { return };
    let s = &mut room.parts.pulls;
    (s.demo, s.sift, s.only, s.lone, s.searching, s.chosen, s.ask, s.done, s.diff) = (true, Sift::default(), None, false, false, None, None, None, diff::Diff::default());
    (s.folder, s.lists, s.details, s.patches) = ((what != "sin-proyecto").then(|| folder.clone()), HashMap::new(), HashMap::new(), HashMap::new());
    known::hush(cx);
    known::tell(&repo, found.pulls.iter().chain([&one.pull]), cx);
    let mut kept = Kept::default();
    match what {
        "cargando" => kept.loading = true,
        "sin-gh" => kept.land(Err(Trouble::NoGh)),
        "sin-sesion" => kept.land(Err(Trouble::NoSession)),
        "sin-repo" => kept.land(Err(Trouble::NoRepo)),
        _ => {
            if what == "vacio" { found.pulls.clear(); found.total = 0; }
            for pull in &found.pulls {
                let at = (repo.clone(), pull.number);
                let mut kept = Kept::default();
                kept.land(Ok(if pull.number == one.pull.number { one.clone() } else { Detail { pull: pull.clone(), ..one.clone() } }));
                s.details.insert(at.clone(), kept);
                let mut lines = Kept::default();
                lines.land(Ok(Arc::new(core::parse_patch(diff, LARGE))));
                s.patches.insert(at, lines);
            }
            kept.land(Ok(found));
        }
    }
    // Two projects more, so that there is something in every group.
    if what.is_empty() && let Some(tint) = kept.value.as_ref().and_then(|l| l.pulls.first().cloned()) {
        let life = |state| move |p: Pull| Pull { state, ..p };
        let one = |number: u64, title: &str, author: &str, added: u64, removed: u64, minutes: f64, checks: Checks, review: Decision, label: &str, color: u32| Pull {
            number, title: title.into(), author: author.into(), added, removed, updated: bruh_core::model::now() - minutes * 60.0, checks, review, conflict: false, draft: false, asked: false,
            labels: if label.is_empty() { vec![] } else { vec![core::Label { name: label.into(), color: Some(color) }] }, url: format!("https://github.com/acme/otro/pull/{number}"), ..tint.clone()
        };
        use {bruh_core::pulls::{Pull, Checks, Decision, State as Life}, Checks::{Ok as Good, Running, None as Still}, Decision::{Approved, Required, None as Free}};
        let api = vec![
            one(4149, "Exportar el catálogo en bloques de 500 filas", "marta", 78, 31, 9.0, Good, Approved, "rendimiento", 0x2da44e), one(4144, "Dos claves de firma mientras se cambia la vieja", "pablo", 62, 18, 61.0, Good, Free, "seguridad", 0xbf8700),
            one(4131, "Medir la cola de avisos por tienda", "lucia", 53, 4, 14.0, Good, Approved, "", 0), one(4128, "Reintentar el aviso de envío sin duplicarlo", "marta", 22, 14, 5.0, Running, Free, "envíos", 0x8250df), one(4120, "Límite de peticiones por cliente", "pablo", 141, 12, 310.0, Good, Required, "seguridad", 0xbf8700),
        ];
        let datos = vec![one(2094, "Quitar las cuentas de servicio del informe diario", "tu-usuario", 26, 5, 11.0, Good, Approved, "informes", 0x1d76db), one(2091, "Calcular la oferta de la semana con el precio final", "lucia", 58, 14, 4.0, Running, Free, "", 0), Pull { draft: true, ..one(2099, "Índice único para el nombre de cada tienda", "tu-usuario", 54, 4, 122.0, Still, Free, "", 0) }];
        for (name, pulls) in [("api", api), ("datos", datos)] {
            let repo = Repo { name: name.into(), ..repo.clone() };
            known::tell(&repo, &pulls, cx);
            for pull in &pulls { let mut kept = Kept::default(); kept.land(Ok(Detail { pull: pull.clone(), checks: vec![], ..one_full(&s.details) })); s.details.insert((repo.clone(), pull.number), kept); }
            let mut open = Kept::default();
            open.land(Ok(List { repo: repo.clone(), viewer: "tu-usuario".into(), closed: false, total: pulls.len() as u64, pulls }));
            let folder = std::env::temp_dir().join(name).to_string_lossy().into_owned();
            s.lists.insert((folder.clone(), false), open);
            let mut gone = Kept::default();
            gone.land(Ok(List { repo, viewer: "tu-usuario".into(), closed: true, total: 2, pulls: vec![life(Life::Merged)(one(2080, "Guardar el carrito al cerrar la pestaña", "marta", 31, 9, 2900.0, Good, Approved, "", 0)), life(Life::Closed)(one(2071, "Probar otra base de datos", "pablo", 900, 0, 9000.0, Still, Free, "", 0))] }));
            known::tell(&Repo { name: name.into(), owner: "acme".into(), host: "github.com".into() }, gone.value.iter().flat_map(|l| &l.pulls), cx);
            s.lists.insert((folder, true), gone);
        }
    }
    s.lists.insert((folder, false), kept);
}

/// Any of the ones already made, to fill what a row does not say.
fn one_full(all: &HashMap<At, Kept<Detail>>) -> Detail { all.values().find_map(|k| k.value.clone()).expect("the sample") }

pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "pulls" { return false; }
    let (word, more) = rest.split_once(' ').unwrap_or((rest, ""));
    match word {
        "demo" => { fill(room, more, cx); stage::open(room, Page::Pulls, window, cx) }
        "" => stage::open(room, Page::Pulls, window, cx),
        "open" => {
            let found = list::order(room, cx).into_iter().nth(more.parse::<usize>().unwrap_or(1).saturating_sub(1));
            choose(room, found, cx);
        }
        "tab" => turn(room, match more { "cambios" => Tab::Changes, _ => Tab::Summary }, cx),
        "ask" => ask(room, match more { "aprobar" => Kind::Approve, "cambios" => Kind::Changes, "lista" => Kind::Ready, "fusionar" => Kind::Merge, "cerrar" => Kind::Close, _ => Kind::Comment }, window, cx),
        "agent" => hand_over(room, more == "corregir", window, cx),
        "view" => room.parts.pulls.sift.view = match more { "listas" => core::View::Ready, "fusionadas" => core::View::Merged, "todas" => core::View::All, _ => core::View::Open },
        "sift" => { let s = &mut room.parts.pulls; match more { "mias" => s.sift.mine = true, "revision" => s.sift.asked = true, "proyecto" => s.sift.by_project = true, "grandes" => s.sift.largest = true, "" => s.sift = Sift::default(), name => s.sift.label = Some(name.into()) } }
        "lone" => room.parts.pulls.lone ^= true,
        "step" => step(room, if more == "arriba" { -1 } else { 1 }, cx),
        "search" => { search(room, true, window, cx); if let Some(f) = room.parts.pulls.search.clone() { let words = more.to_owned(); f.update(cx, |f, cx| f.set_value(words, window, cx)); } }
        "back" => { back(room, window, cx); }
        _ => return false,
    }
    cx.notify();
    true
}
