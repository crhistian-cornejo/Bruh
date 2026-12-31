use super::*;
// GPUI has a `test` of its own, which comes with the rest of it.
use core::prelude::v1::test;

/// Writes it letter by letter, as a hand would.
fn write(scene: &Scene, words: &str) { let mut all = String::new(); for c in words.chars() { all.push(c); scene.observe(&all, all.len()); } }
fn set(scene: &Scene) -> Option<Kind> { scene.0.borrow().set.map(|k| k.0) }

#[test]
fn each_scene_has_its_words() {
    for (words, kind) in [
        ("¡Feliz año!", Some(Kind::Fire)), ("feliz 2027 a todos", Some(Kind::Fire)), ("Happy New Year", Some(Kind::Fire)), ("新年快乐", Some(Kind::Fire)),
        ("Investiga a fondo los paneles solares", Some(Kind::Water)), ("haz una investigación a fondo", Some(Kind::Water)), ("请深度研究一下", Some(Kind::Water)),
        ("arréglalo sin errores", Some(Kind::Glass)), ("make no mistakes", Some(Kind::Glass)), ("trae palomitas", Some(Kind::Corn)), ("make it pop", Some(Kind::Corn)),
        // Half a word, or something else.
        ("felicidades", None), ("make it popular", None), ("popcorns", None), ("feliz añoranza", None), ("investiga", None), ("", None),
        // The last one said.
        ("sin errores y con palomitas", Some(Kind::Corn)),
    ] { assert_eq!(said(words), kind, "{words}"); }
    assert_eq!(said(&format!("{} sin errores", "revisa el módulo de guardado ".repeat(8))), None);
}
#[test]
fn only_what_is_written_by_hand_sets_it() {
    let scene = Scene::default();
    scene.observe("trae palomitas", 14);
    assert_eq!(set(&scene), None);
    scene.reset("");
    write(&scene, "trae palomitas");
    assert_eq!(set(&scene), Some(Kind::Corn));
    // It stays while its words do, and goes with them.
    scene.observe("trae palomitas ya", 17);
    assert_eq!(set(&scene), Some(Kind::Corn));
    scene.observe("trae palo", 9);
    assert!(set(&scene).is_none() && scene.0.borrow().gone.is_some());
}
#[test]
fn a_scene_that_nobody_touches_asks_for_nothing() {
    let ago = |s: f32| Instant::now() - Duration::from_secs_f32(s);
    for kind in KINDS {
        let scene = Scene::default();
        scene.0.borrow_mut().put(Some(kind));
        assert!(scene.busy(), "{kind:?}");
        { let mut s = scene.0.borrow_mut(); s.set = Some((kind, ago(4.0))); s.touched = Some(ago(4.0)); }
        assert!(!scene.busy(), "{kind:?}");
        // Nor after its great moment.
        scene.sent(false, vec![], false);
        assert!(scene.busy() && set(&scene).is_none());
        { let mut s = scene.0.borrow_mut(); s.show.as_mut().unwrap().began = ago(kind.lasts() + 0.01); s.step(); }
        assert!(!scene.busy() && !scene.on(), "{kind:?}");
    }
}
#[test]
fn sending_starts_it_once_and_not_for_who_asked_for_less_motion() {
    let scene = Scene::default();
    scene.sent(false, vec![], false);
    assert!(!scene.on());
    scene.sent(true, vec![], false);
    assert_eq!(scene.0.borrow().show.as_ref().map(|s| s.kind), Some(Kind::Water));
    let scene = Scene::default();
    write(&scene, "feliz año");
    scene.sent(false, vec![], true);
    assert!(!scene.on());
}
#[test]
fn she_leaves_the_water_and_goes_back_in() {
    let up = |t: f32| water::told(t, 640.0).1.map(|l| l.1);
    assert!(up(0.0).is_none() && up(0.9).unwrap() > 110.0 && up(1.7).is_none());
    assert!(up(0.3).unwrap() < 0.0 && up(1.5).unwrap() < 0.0);
    // It ends empty, and the drops end.
    let ((full, ..), _) = water::told(water::LASTS, 640.0);
    assert!(full < 0.001 && water::drops(0.2) > 60 && water::drops(1.45) == 0);
}
#[test]
fn the_pane_breaks_whole_and_nothing_is_left() {
    for size in [(660.0f32, 96.0f32), (300.0, 80.0), (660.0, 190.0)] {
        let all = glass::pieces(size, 20.0, 5);
        let area: f32 = all.iter().map(|p| p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>().abs() / 2.0).sum();
        // The whole pane, but for its round corners.
        assert!((0.94..=1.001).contains(&(area / (size.0 * size.1))), "{size:?}: {area}");
        assert!(all.len() <= 220 && glass::left(0.0, size) == all.len() && glass::left(glass::LASTS, size) == 0, "{size:?}: {} {}", all.len(), glass::left(glass::LASTS, size));
    }
    let (rays, threads) = glass::crack((100.0, 40.0), 3, 1.0);
    assert!(rays.len() >= 9 && threads.len() > 8);
}
#[test]
fn the_corn_lands_on_the_edge_or_goes_and_it_ends() {
    for wide in [300.0f32, 660.0] {
        let all = corn::pieces(wide, 7);
        assert!(all.len() > 30 && all.len() <= 110);
        let resting = all.iter().filter_map(|p| p.at(2.5)).filter(|p| p.1 > 0.0 && p.1 < 45.0 && (0.0..wide).contains(&p.0)).count();
        assert!(resting * 2 > all.len(), "{wide}: {resting} of {}", all.len());
        assert!(all.iter().all(|p| p.at(0.0).is_none() && p.at(corn::LASTS).is_none()));
    }
}
#[test]
fn every_year_can_be_written() {
    for year in [2027, 2031, 2045, 2068, 2139] {
        let all = eve::written(year);
        assert_eq!(all.len(), 4);
        for line in &all { assert!(line.len() > 25 && line.iter().all(|p| p.0.abs() < 130.0 && (-1.0..76.0).contains(&p.1)), "{year}"); }
    }
}
