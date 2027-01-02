// Not `gpui::*`: it brings a `test` of its own.
use super::{dust, geometry::*, list::*, logo, marks::Marks};
use bruh_core::desk::Status;

fn entry(id: &str, project: &str, updated: f64) -> Entry {
    Entry { id: id.into(), title: id.into(), project: (!project.is_empty()).then(|| project.into()), status: Status::Idle, client: None, model: String::new(), updated, apart: false, of: None, under: false, alone: false, pinned: false, done: None, awaits: None, band: false, pr: PrState::None, folder: None, branch: None }
}
#[test]
fn the_trip_leaves_slowly_and_never_passes_the_end() {
    assert_eq!((glide(0.0), glide(1.0)), (0.0, 1.0));
    let mut last = 0.0;
    for i in 0..=100 { let now = glide(i as f32 / 100.0); assert!(now >= last && now <= 1.0); last = now; }
    assert!(glide(0.05) < 0.1 && glide(0.5) > 0.9);
}
#[test]
fn the_chat_keeps_its_least() {
    assert_eq!(side_width(560.0, 1180.0, true), 548.0);
    assert_eq!(side_width(560.0, 1400.0, true), 560.0);
    // Narrow, the bar floats and the embedded card takes 8px on each side.
    assert_eq!(side_width(560.0, 700.0, true), 304.0);
    assert_eq!(side_width(560.0, 500.0, false), 240.0);
    assert_eq!(pull(100.0, 1180.0, true), 240.0);
    assert_eq!(pull(2000.0, 1180.0, true), 548.0);
    assert!(roomy(864.0, true) && !roomy(863.0, true) && roomy(624.0, false));
    assert_eq!((done_room(200.0), done_room(360.0), done_room(900.0)), (72.0, 122.0, 148.0));
}
#[test]
fn done_and_pinned_as_in_the_swift_app() {
    let (mut m, hour) = (Marks::default(), 3600.0);
    // One that was answered rests an hour before it goes; one that was not, stays.
    assert_eq!((m.done("a", 10.0, true, hour), m.done("a", 10.0, true, hour + 10.0)), (None, Some(hour + 10.0)));
    assert!(m.done("a", 10.0, false, 9.0 * hour).is_none());
    // Opening it or bringing it back starts the hour again.
    m.touch("a", 500.0);
    assert!(m.done("a", 10.0, true, hour + 499.0).is_none() && m.done("a", 10.0, true, hour + 500.0).is_some());
    m.reopen("a", 900.0);
    assert!(m.done("a", 10.0, true, hour + 899.0).is_none() && m.done("a", 10.0, true, hour + 900.0).is_some());
    assert!(m.pin("a") && m.done("a", 10.0, true, 9.0 * hour).is_none());
    // By hand it goes at once, until something is said in it.
    m.close("a", 1000.0);
    assert!(m.pins.is_empty() && m.done("a", 990.0, false, 1001.0) == Some(1000.0) && m.done("a", 1001.0, false, 1002.0).is_none());
}
#[test]
fn the_list_puts_each_one_in_its_place() {
    let mut all = vec![entry("a", "/x/uno", 1.0), entry("b", "/x/dos", 3.0), entry("c", "/x/uno", 2.0), entry("d", "", 4.0)];
    all[0].status = Status::Waiting;
    assert_eq!(newest(&all).iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["a", "d", "b", "c"]);
    let pins = vec!["a".to_owned()];
    all[0].pinned = true;
    assert_eq!(pinned(&all, &pins)[0].id, "a");
    let g = groups(&all, &pins, &Default::default(), Some("/x/uno"), false);
    assert_eq!(g[0].0.as_deref(), Some("/x/uno"));
    assert_eq!(g[0].1.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["a", "c"]);
    assert_eq!(g.len(), 3);
    assert_eq!(groups(&[], &[], &Default::default(), Some("/x/nuevo"), false).len(), 1);
    all[1].done = Some(5.0);
    assert_eq!(done(&all)[0].id, "b");
    assert!(finds("cancion", "La canción", None, std::iter::empty()) && finds("uno", "x", Some("/x/Uno"), std::iter::empty()) && !finds("z", "a", None, ["b"].into_iter()));
}
#[test]
fn how_long_ago() {
    let now = 1_800_000_000.0;
    assert_eq!([ago(now - 5.0, now), ago(now - 65.0, now), ago(now - 7300.0, now), ago(now - 90_000.0, now)], ["ahora", "1 min", "2 h", "1 d"]);
    assert_eq!(ago(0.0, now), "1 ene");
    assert_eq!((initials("bruh-native"), initials("cometa")), ("BN".into(), "CO".into()));
}
#[test]
fn a_project_keeps_its_colour_and_others_get_others() {
    let of = |name: &str| super::list::tone(name, 9);
    assert_eq!(of("tempo"), of("tempo"));
    assert!(["tempo", "web", "api", "rage-access", "notas"].map(of).iter().collect::<std::collections::HashSet<_>>().len() > 2);
    assert_eq!(super::list::tone("x", 0), 0);
}
#[test]
fn the_dust_leaves_from_the_right_and_then_the_row_closes() {
    // A card all of one ink: a grain for each cell, and the ones at the right leave first.
    let (w, h) = (80usize, 40usize);
    let (cells, grains) = dust::build(&vec![255; w * h * 4], w, h, 40.0, 20.0, dust::seed("3f2a9b10-6c1e-4d55-9a77-2b8c0d4e5f61"));
    assert_eq!((cells.len(), grains.len()), (15 * 8, 15 * 8));
    let side = |from: f32, to: f32| { let v: Vec<f32> = cells.iter().filter(|c| c.x >= from && c.x < to).map(|c| c.delay).collect(); v.iter().sum::<f32>() / v.len() as f32 };
    assert!(side(30.0, 40.0) < side(0.0, 10.0));
    assert!(grains.iter().all(|g| (0.36..=0.52).contains(&g.life) && g.delay <= 0.52 && g.a <= 1.0));
    assert_eq!((dust::collapse(0.5), dust::collapse(1.0)), (0.0, 1.0));
}
#[test]
fn the_logo_of_the_app_goes_before_that_of_the_website() {
    assert!(logo::score("logo.svg", 0) > logo::score("favicon.png", 0));
    assert!(logo::score("icon.png", 0) > logo::score("icon.png", 2));
    assert_eq!(logo::score("main.rs", 0), None);
}
#[test]
fn how_long_ago_in_words() {
    let said = |s: f64, d: i64| super::list::named(s, d);
    assert_eq!([said(0.0, 0), said(59.0, 0), said(60.0, 0), said(90.0, 0), said(3600.0, 0), said(84_000.0, 1)], ["ahora", "hace 59 segundos", "hace 1 minuto", "hace 2 minutos", "hace 1 hora", "hace 23 horas"]);
    assert_eq!([said(86_400.0, 1), said(2e5, 2), said(3e5, 4), said(6e5, 7), said(9e5, 10), said(3e6, 40), said(2e7, 200), said(6e7, 600)], ["ayer", "anteayer", "hace 4 días", "la semana pasada", "hace 2 semanas", "el mes pasado", "hace 6 meses", "el año pasado"]);
}
#[test]
fn the_piece_that_was_looked_for() {
    let found = |q: &str, said: &[&str]| super::list::snippet(q, "Título", said.iter().copied());
    assert_eq!(found("titulo", &["nada"]), Some(String::new()));
    assert_eq!(found("pago falla", &["Por qué falla\nel pago", "otra cosa"]), Some("Por qué falla el pago".into()));
    assert_eq!(found("zeta", &["a"]), None);
    let long = format!("{}camión rojo", "x".repeat(50));
    assert_eq!(found("camion", &[&long]), Some(format!("…{}camión rojo", "x".repeat(36))));
}
#[test]
fn dragged_into_place() {
    let mut m = Marks::default();
    let shown: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
    m.move_to("c", Some("a"), &shown, "/p");
    assert_eq!(m.order["/p"], ["c", "a", "b"]);
    assert!(m.rank("new", "/p") < m.rank("c", "/p"));
    m.move_to("a", None, &shown, "/p");
    assert_eq!(m.order["/p"], ["b", "c", "a"]);
    m.pin("b");
    m.move_to("c", Some("b"), &shown, "/p");
    assert_eq!(m.pins, ["c", "b"]);
    m.forget("c");
    assert!(m.pins == ["b"] && !m.order["/p"].contains(&"c".to_owned()));
}

/// The conversation a window opens with is touched before the file is read: it is added to what was kept, and takes nothing away.
#[test]
fn opening_early_does_not_erase_what_was_kept() {
    let mut s = super::State::default();
    s.touch("abierta");
    let mut kept = super::marks::Marks { done_folded: true, ..Default::default() };
    kept.widths.insert("page".into(), 433.0);
    kept.used.insert("vieja".into(), 1.0);
    let (save, mut saved) = futures::channel::mpsc::unbounded();
    s.loaded(kept, save, false);
    let written = saved.try_recv().expect("lo abierto se guarda");
    assert!(written.done_folded && written.widths["page"] == 433.0);
    assert!(written.used.contains_key("vieja") && written.used.contains_key("abierta"));
}
/// Each conversation, agent and group has its own surroundings, on or off.
#[test]
fn the_surroundings_are_of_each_one() {
    let mut m = super::marks::Marks { place: true, ..Default::default() };
    // What an older Bruh left on is of the conversation it opens with.
    m.born("a");
    m.turned("agent ana");
    assert!(!m.place, "nothing opens by itself in another");
    m.surround("agent ana", true);
    m.turned("b");
    assert!(!m.place);
    m.turned("a");
    assert!(m.place);
    m.surround("a", false);
    m.turned("agent ana");
    assert!(m.place);
    m.turned("a");
    assert!(!m.place);
}
/// The surroundings come back with the conversation, but a new one starts without them.
#[test]
fn a_new_conversation_starts_without_its_surroundings() {
    let kept = super::marks::Marks { place: true, ..Default::default() };
    let (save, mut saved) = futures::channel::mpsc::unbounded();
    let mut old = super::State::default();
    old.loaded(kept.clone(), save.clone(), false);
    assert!(old.marks.place && old.place_in.value() == 1.0);
    old.lantern.open = true;
    old.shut_place();
    assert!(!old.marks.place && !old.lantern.open);
    assert!(!saved.try_recv().expect("se guarda").place);

    let mut new = super::State::default();
    new.loaded(kept, save, true);
    assert!(!new.marks.place && new.place_in.value() == 0.0);
}
#[test]
fn a_push_goes_where_it_was_going() {
    use super::lands;
    assert!(lands(0.2, 12.0) && !lands(0.8, -12.0) && lands(0.6, 1.0) && !lands(0.4, -1.0));
}
#[test]
fn projects_stay_where_they_are_until_moved() {
    use super::marks::Marks;
    let keys = |k: &[&str]| k.iter().map(|k| k.to_string()).collect::<Vec<_>>();
    let mut m = Marks::default();
    assert!(m.seat(&keys(&["uno", "dos", "tres"])));
    // Another one in front of what is drawn changes nothing, and a new one goes on top.
    assert!(!m.seat(&keys(&["tres", "uno", "dos"])));
    assert!(m.seat(&keys(&["nuevo", "uno"])));
    assert_eq!(m.projects, keys(&["nuevo", "uno", "dos", "tres"]));
    // Carried down it lands after the one it is dropped on; carried up, before it.
    m.put("nuevo", "dos");
    assert_eq!(m.projects, keys(&["uno", "dos", "nuevo", "tres"]));
    m.put("tres", "uno");
    assert_eq!(m.projects, keys(&["tres", "uno", "dos", "nuevo"]));
    m.put("tres", "no está");
    assert_eq!(m.projects[0], "tres");
}
#[test]
fn sidebar_preview_keeps_alerts_and_the_open_chat_out_of_more() {
    for limit in [5, 8, 12] {
        let mut rows: Vec<_> = (0..limit + 4).map(|i| entry(&i.to_string(), "/a", 1.0)).collect();
        rows[limit + 1].status = Status::Failed;
        rows[limit + 3].status = Status::Waiting;
        let current = rows[limit].id.as_str();
        let (first, rest) = preview(&rows, limit, 1, Some(current));
        assert_eq!(first.len() + rest.len(), rows.len());
        assert!(first.iter().any(|e| e.id == current));
        assert!(first.iter().take(2).all(|e| needs_attention(&e.status)));
        assert!(rest.iter().all(|e| !needs_attention(&e.status)));
        let mut ids: Vec<_> = first.iter().chain(&rest).map(|e| e.id.as_str()).collect();
        ids.sort(); ids.dedup();
        assert_eq!(ids.len(), rows.len());
    }
    assert!(stays_visible(&Status::Failed) && stays_visible(&Status::Waiting));
    assert!(!stays_visible(&Status::Ready));
}

#[test]
fn sidebar_preview_moves_a_whole_thread_and_allows_more_alerts_than_the_limit() {
    let mut rows: Vec<_> = (0..8).map(|i| entry(&i.to_string(), "", 0.0)).collect();
    rows[7].under = true;
    rows[7].of = Some("6".into());
    rows[7].status = Status::Failed;
    let (first, _) = preview(&rows, 5, 1, None);
    assert_eq!((&first[0].id, &first[1].id), (&rows[6].id, &rows[7].id));
    for e in &mut rows { e.status = Status::Waiting; }
    assert!(preview(&rows, 5, 1, None).1.is_empty());
}

#[test]
fn folded_keeps_in_sight_what_is_at_work() {
    assert!(under_way(&Status::Working) && under_way(&Status::Waiting));
    assert!(!under_way(&Status::Idle) && !under_way(&Status::Ready) && !under_way(&Status::Failed));
    let mut s = super::State::default();
    // With nothing at work it folds whole, as always.
    assert!(!s.tuck("/p", true, false));
    // Something starts, and then ends: the rest does not come back until it is unfolded.
    assert!(s.tuck("/p", true, true) && s.tuck("/p", true, false));
    assert!(!s.tuck("/otro", true, false));
    assert!(!s.tuck("/p", false, true) && !s.tuck("/p", true, false));
    // Pinned threads follow the same rule independently of any project key.
    assert!(!s.tuck(PINS_TUCK, true, false));
    assert!(s.tuck(PINS_TUCK, true, true) && s.tuck(PINS_TUCK, true, false));
    assert!(!s.tuck("/p", true, false));
    assert!(!s.tuck(PINS_TUCK, false, true) && !s.tuck(PINS_TUCK, true, false));
}

#[test]
fn a_thread_goes_under_its_conversation() {
    let mut child = entry("hijo", "", 9.0);
    child.of = Some("padre".into());
    let all = vec![entry("otra", "", 8.0), entry("padre", "", 5.0), child];
    let seen: Vec<(String, bool)> = super::list::newest(&all).into_iter().map(|e| (e.id, e.under)).collect();
    assert_eq!(seen, [("otra".into(), false), ("padre".into(), false), ("hijo".into(), true)]);
    // Without its conversation in the list it is one more.
    assert!(!super::list::newest(&all[2..])[0].under);
}
#[test]
fn a_list_is_cut_by_state() {
    use chrono::TimeZone;
    let at = |day: u32, hour: u32| chrono::Local.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap().timestamp() as f64;
    let ids = |all: Vec<(&'static str, Vec<Entry>)>| all.into_iter().map(|(k, g)| (k, g.into_iter().map(|e| e.id).collect::<Vec<_>>().join(" "))).collect::<Vec<_>>();
    let mut thread = entry("hilo", "", at(10, 9));
    thread.of = Some("ayer".into());
    let mut pinned = entry("fija", "", at(26, 9));
    pinned.pinned = true;
    let mut all = vec![entry("hoy", "", at(26, 1)), entry("ayer", "", at(25, 23)), thread, entry("lunes", "", at(21, 9)), entry("vieja", "", at(19, 9)), pinned];
    (all[0].status, all[2].status, all[3].status, all[4].status) = (Status::Working, Status::Waiting, Status::Ready, Status::Failed);
    // A thread that waits is seen where it waits, and not under its conversation.
    assert_eq!(ids(by_state(&all)), [("part:waiting", "hilo".into()), ("part:working", "hoy".into()), ("part:failed", "vieja".into()), ("part:ready", "lunes".into()), ("part:rest", "ayer".into())]);
}
/// «Desde» leaves one list, with nothing cut by days: a thread stays with its conversation, and what needs the user is never hidden.
#[test]
fn the_chats_of_a_time_go_in_one_list() {
    use super::marks::Since;
    let (now, hour) = (1_000_000.0, 3600.0);
    let mut thread = entry("hilo", "", now - 2.0 * hour);
    thread.of = Some("padre".into());
    let all = vec![entry("ahora", "", now), entry("justa", "", now - 3.0 * hour), entry("tarde", "", now - 5.0 * hour), entry("padre", "", now - 30.0 * hour), thread, entry("lejana", "", now - 200.0 * hour)];
    let ids = |all: &[Entry], since, open: Option<&str>| within(newest(all), since, now, open).into_iter().map(|e| e.id).collect::<Vec<_>>().join(" ");
    assert_eq!(ids(&all, Since::Hours, None), "ahora justa padre hilo");
    assert_eq!(ids(&all, Since::Day, None), "ahora justa tarde padre hilo");
    assert_eq!(ids(&all, Since::Week, None), "ahora justa tarde padre hilo");
    assert_eq!(ids(&all, Since::All, None), "ahora justa tarde padre hilo lejana");
    assert_eq!(ids(&all, Since::Hours, Some("lejana")), "ahora justa padre hilo lejana", "la que está abierta no se va");
    for status in [Status::Waiting, Status::Working, Status::Failed] {
        let mut all = all.clone();
        all[5].status = status.clone();
        assert!(ids(&all, Since::Hours, None).contains("lejana"), "{status:?}");
    }
}
#[test]
fn the_order_is_kept_and_an_old_file_is_still_read() {
    use super::marks::{By, Since};
    // Whoever had one list or their projects finds the two halves, with everything else as it was.
    let old: Marks = serde_json::from_str(r#"{"pins":["a"],"recent":false}"#).unwrap();
    assert_eq!((old.flat, old.by, old.pins.len()), (false, By::Recent, 1));
    let old: Marks = serde_json::from_str(r#"{"pins":["a"],"recent":true,"by":"date"}"#).unwrap();
    assert_eq!((old.flat, old.by, old.since), (false, By::Date, Since::All));
    let mut m = Marks::default();
    m.gather(true);
    m.by = By::State;
    m.since = Since::Day;
    let back: Marks = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
    assert_eq!((back.flat, back.by, back.since), (true, By::State, Since::Day));
    // An order this Bruh does not know costs nothing of the rest.
    let later: Marks = serde_json::from_str(r#"{"pins":["a","b"],"by":"color","since":"siglo"}"#).unwrap();
    assert_eq!((later.by, later.since, later.pins.len()), (By::Recent, Since::All, 2));
}
/// The half of the workspaces: only folders, also the ones chosen with nothing in them, without the pinned ones and in the order asked.
#[test]
fn the_workspaces_are_the_folders_alone() {
    use super::marks::By;
    use std::collections::HashMap;
    let of = |id: &str, project: &str, updated: f64, status: Status| Entry { status, ..entry(id, project, updated) };
    let mut held = of("d", "/b", 9.0, Status::Idle); held.pinned = true;
    let all = [of("a", "/a", 1.0, Status::Waiting), of("b", "/a", 5.0, Status::Idle), of("c", "", 7.0, Status::Idle), held];
    let ids = |by| super::list::spaces(&all, &["d".into()], &HashMap::from([("/a".to_owned(), vec!["b".to_owned(), "a".to_owned()])]), None, &["/z".into(), "/a".into()], by).into_iter().map(|g| (g.0.unwrap(), g.1.into_iter().map(|e| e.id).collect::<String>())).collect::<Vec<_>>();
    let said = |rows: &str| vec![("/b".to_owned(), String::new()), ("/a".into(), rows.into()), ("/z".into(), String::new())];
    assert_eq!(ids(By::Recent), said("ba"), "en el orden que dejó a mano");
    assert_eq!(ids(By::Date), said("ba"));
    assert_eq!(ids(By::State), said("ab"), "lo que espera respuesta va primero");
}

#[test]
fn large_sidebar_projection_is_fast_and_preserves_order() {
    use std::{collections::HashMap, time::Instant};
    const N: usize = 2_000;
    let mut entries = Vec::with_capacity(N);
    let mut pins = Vec::new();
    let mut order: HashMap<String, Vec<String>> = HashMap::new();
    for i in 0..N {
        let project = format!("/work/proj-{}", i % 20);
        let id = format!("c-{i}");
        let pinned = i % 10 == 0;
        if pinned { pins.push(id.clone()); }
        let mut e = entry(&id, &project, i as f64);
        e.pinned = pinned;
        // Every 5th unpinned conversation is a child thread of an earlier parent in the same project.
        if !pinned && i >= 20 && i % 5 == 1 {
            e.of = Some(format!("c-{}", i - 20));
        }
        if i % 3 == 0 {
            order.entry(project).or_default().push(id);
        }
        entries.push(e);
    }
    pins.reverse();

    let t0 = Instant::now();
    let held = super::list::pinned(&entries, &pins);
    let newest = super::list::newest(&entries);
    let groups = super::list::groups(&entries, &pins, &order, Some("/work/proj-0"), false);
    let elapsed = t0.elapsed();

    // Pinned order matches `pins` exactly.
    assert_eq!(held.len(), pins.len());
    assert_eq!(held.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), pins.iter().map(String::as_str).collect::<Vec<_>>());
    // Child threads whose parent is in `newest` sit right under their parent with `under = true`.
    let child_pos = newest.iter().position(|e| e.id == "c-26").expect("child present");
    assert!(newest[child_pos].under);
    assert_eq!(newest[child_pos - 1].id, "c-6");
    // Open project comes first in groups and all 20 projects are grouped.
    assert_eq!(groups.len(), 20);
    assert_eq!(groups[0].0.as_deref(), Some("/work/proj-0"));
    // O(N log N) over 2,000 conversations must stay well within interactive budget even in debug builds.
    assert!(elapsed.as_millis() < 400, "2000-chat sidebar projection took {elapsed:?}");
}
