//! The rules of the notch: its geometry, what it shows and how it moves.
use super::{rules::*, work};

const MAC: Screen = Screen { width: 1470.0, safe_top: 32.0, left_area: 642.0, right_area: 642.0, menu_bar: 33.0 };
const PLAIN: Screen = Screen { width: 1920.0, safe_top: 0.0, left_area: 0.0, right_area: 0.0, menu_bar: 24.0 };
const PC: Screen = Screen { width: 1920.0, safe_top: 0.0, left_area: 0.0, right_area: 0.0, menu_bar: 0.0 };

#[test]
fn the_camera_is_what_the_menu_bar_leaves_between_its_two_sides() {
    let camera = camera(&MAC).unwrap();
    assert_eq!((camera.width, camera.center, camera.height), (186.0, 735.0, 32.0));
    assert!(super::rules::camera(&PLAIN).is_none() && super::rules::camera(&PC).is_none());
    assert!(super::rules::camera(&Screen { left_area: 100.0, right_area: 100.0, ..MAC }).is_none());
}
#[test]
fn every_shape_has_the_same_on_each_side_of_the_middle() {
    for screen in [MAC, PLAIN, PC, Screen { left_area: 640.5, ..MAC }] {
        let middle = camera(&screen).map_or(screen.width / 2.0, |c| c.center);
        for shape in [Shape::Gone, Shape::Quiet, Shape::Playing, Shape::Open] {
            let f = frame(&screen, shape);
            assert!(((middle - f.x) - (f.x + f.width - middle)).abs() < 0.01, "{shape:?} on {screen:?}");
        }
    }
}
#[test]
fn opening_keeps_the_pointer_over_both_wings() {
    for screen in [MAC, PLAIN, PC, Screen { left_area: 645.5, right_area: 645.5, ..MAC }] {
        let (wings, open) = (frame(&screen, Shape::Playing), frame(&screen, Shape::Open));
        let floating = camera(&screen).is_none();
        for (_, scale) in CORNERS {
            let from = Contour::new(wings, floating, scale, 1.0, 0.0);
            let to = Contour::new(open, floating, scale, 1.0, 1.0);
            for step in 0..=(wings.height * 2.0) as usize {
                let y = step as f32 / 2.0;
                let edge = from.inset(y, wings.height) + 0.01;
                for x in [wings.x + edge, wings.x + wings.width - edge] {
                    assert!(to.contains(open, x, wings.y + y), "{screen:?} {scale} at {x}, {y}");
                }
            }
        }
    }
}
#[test]
fn at_rest_it_is_the_camera_and_a_pill_folds_into_the_edge() {
    let notch = frame(&MAC, Shape::Gone);
    assert_eq!((notch.x, notch.y, notch.width, notch.height), (642.0, 0.0, 186.0, 32.0));
    assert_eq!(frame(&MAC, Shape::Playing).height, MAC.menu_bar);
    assert_eq!(frame(&Screen { menu_bar: 0.0, ..MAC }, Shape::Playing).height, MAC.safe_top);
    assert_eq!(frame(&Screen { menu_bar: 48.0, ..MAC }, Shape::Playing).height, MAC.safe_top + 1.0);
    assert_eq!(frame(&PLAIN, Shape::Gone).height, 0.0);
    let pill = frame(&PLAIN, Shape::Quiet);
    assert_eq!((pill.x, pill.y, pill.width, pill.height), (894.0, 30.0, 132.0, 30.0));
    assert_eq!(frame(&PC, Shape::Quiet).y, 6.0);
}
#[test]
fn it_shows_only_what_plays() {
    let still = State { camera: true, ..Default::default() };
    assert_eq!(shape(still), Shape::Gone);
    assert_eq!(shape(State { hides: true, ..still }), Shape::Quiet);
    // Asked to open with nothing to play, it stays as it was.
    assert_eq!(shape(State { open: true, ..still }), Shape::Gone);
    let song = State { song: true, ..still };
    assert_eq!(shape(song), Shape::Playing);
    assert_eq!(shape(State { open: true, ..song }), Shape::Open);
    assert_eq!(shape(State { paused: Some(3.0), ..song }), Shape::Playing);
    assert_eq!(shape(State { paused: Some(LINGER), ..song }), Shape::Gone);
    // Over the camera a paused song is still there for who comes back to it.
    assert_eq!(shape(State { paused: Some(900.0), open: true, ..song }), Shape::Open);
}
#[test]
fn a_call_takes_the_place_of_the_pill() {
    let up = State { song: true, open: true, up: true, ..Default::default() };
    assert_eq!(shape(up), Shape::Gone);
    assert_eq!(shape(State { camera: true, ..up }), Shape::Playing);
}
#[test]
fn what_the_wings_say_and_the_player_never_overlap() {
    for i in 0..=100 {
        let open = i as f32 / 100.0;
        assert!(wings_ink(1.0, open) == 0.0 || player_ink(open) == 0.0);
    }
    assert_eq!((wings_ink(1.0, 0.0), player_ink(1.0)), (1.0, 1.0));
    // Folding into the camera they go before they would be cut.
    assert_eq!(wings_ink(0.4, 0.0), 0.0);
}
#[test]
fn it_comes_out_with_life_and_folds_without_any() {
    let (closed, open) = (frame(&MAC, Shape::Playing), frame(&MAC, Shape::Open));
    assert!(spring(closed, open).1 > 0.0);
    assert_eq!(spring(open, closed).1, 0.0);
    assert_eq!(along(32.0, 32.0, 180.0), 0.0);
    assert_eq!(along(32.0, 180.0, 180.0), 1.0);
}
#[test]
fn what_waits_for_a_yes_goes_before_what_plays_and_comes_out_of_the_same_middle() {
    let song = State { song: true, open: true, camera: true, asks: Some(130.0), ..Default::default() };
    assert_eq!(shape(song), Shape::Asking(130.0));
    // On a call it is in the card under his chin.
    assert_eq!(shape(State { up: true, ..song }), Shape::Playing);
    for screen in [MAC, PLAIN, PC] {
        let (rest, asking) = (frame(&screen, Shape::Gone), frame(&screen, Shape::Asking(130.0)));
        assert_eq!((rest.x + rest.width / 2.0, rest.y), (asking.x + asking.width / 2.0, asking.y));
        assert!(asking.height > 130.0 && asking.height <= 130.0 + 40.0);
    }
}
#[test]
fn it_flows_out_of_the_top_edge_and_leaves_nothing_beside_the_camera() {
    assert_eq!((flare(1.0, 1.0, 0.0), flare(1.0, 1.0, 1.0), flare(1.0, 0.0, 0.0)), (9.0, 16.0, 0.0));
    for (_, scale) in CORNERS { assert!(flare(scale, 1.1, 1.1) <= SHOULDER); }
}
#[test]
fn only_the_visible_silhouette_catches_the_pointer() {
    for screen in [MAC, PLAIN] {
        let f = frame(&screen, Shape::Open);
        let floating = camera(&screen).is_none();
        let shape = Contour::new(f, floating, 1.0, 1.0, 1.0);
        let hit = |x, y| shape.contains(f, f.x + x, f.y + y);
        assert_eq!(hit(-3.0, 1.0), !floating);
        assert_eq!(hit(f.width + 3.0, 1.0), !floating);
        assert!(!hit(-3.0, 32.0) && !hit(f.width + 3.0, 32.0));
        assert!(!hit(1.0, f.height - 1.0) && !hit(f.width - 1.0, f.height - 1.0));
        assert!(hit(f.width * 0.5, f.height - 1.0));
        assert!(!hit(f.width * 0.5, f.height + 1.0));
    }
}
#[test]
fn files_have_their_place_between_what_asks_and_what_plays() {
    let kept = State { camera: true, files: true, ..State::default() };
    assert_eq!(shape(kept), Shape::Kept);
    assert_eq!(shape(State { song: true, ..kept }), Shape::Playing);
    assert_eq!(shape(State { song: true, open: true, tray: true, ..kept }), Shape::Tray);
    assert_eq!(shape(State { tray: true, asks: Some(90.0), ..kept }), Shape::Asking(90.0));
    assert_eq!(shape(State { up: true, ..kept }), Shape::Gone);
    // It opens over its own wings, so the pointer that opened it stays on it.
    for screen in [MAC, PLAIN, PC] { assert!(frame(&screen, Shape::Tray).width >= frame(&screen, Shape::Kept).width); }
}
#[test]
fn files_open_it_only_from_close_by() {
    for screen in [MAC, PLAIN] {
        let (middle, open) = (screen.width / 2.0, frame(&screen, Shape::Tray));
        assert!(lured(&screen, false, middle, 20.0));
        assert!(!lured(&screen, false, middle, 300.0) && !lured(&screen, false, 40.0, 5.0));
        // Down at the foot of the open tray it holds, where it would not have opened it.
        let foot = open.y + open.height - 4.0;
        assert!(lured(&screen, true, middle, foot) && !lured(&screen, false, middle, foot));
    }
}
#[test]
fn a_file_is_kept_once_and_the_new_ones_go_first() {
    use super::tray::{MOST, joined};
    let path = |n: usize| std::path::PathBuf::from(format!("/{n}"));
    assert_eq!(joined(&[path(1), path(2)], &[path(3), path(1)]), [path(3), path(1), path(2)]);
    assert_eq!(joined(&(0..40).map(path).collect::<Vec<_>>(), &[path(99)]).len(), MOST);
}
#[test]
fn a_long_name_keeps_its_ending() {
    use super::tray::short;
    assert_eq!((short("Datos.json"), short("Informe final del trimestre.txt")), ("Datos.json".into(), "Informe….txt".into()));
    for name in ["Una carpeta con nombre largo", "a.extensionlarguisima", "ñandú ñandú ñandú.tar.gz"] { assert!(short(name).chars().count() <= 12, "{name}"); }
}
#[test]
fn only_what_has_a_picture_shows_it() {
    use super::tray::sign;
    use std::path::Path;
    for (name, drawn) in [("a.png", None), ("a.MOV", None), ("a.PDF", None), ("a.txt", Some("file-text")), ("sin extension", Some("file-text")), ("a.mp3", Some("music"))] { assert_eq!(sign(Path::new(name)), drawn, "{name}"); }
}

fn job(name: &str, stage: work::Stage, ended: f64) -> work::Job { work::Job { place: work::Place::Chat(name.into()), title: name.into(), who: "Claude".into(), client: bruh_core::model::Client::Claude, stage, share: None, doing: "Pensando".into(), stops: stage.busy(), act: Default::default(), began: 100.0, ended, gist: String::new() } }
#[test]
fn what_ends_stays_in_its_row_until_the_last_one_does() {
    use work::{Place, Round, Stage};
    let busy = |name: &str| job(name, Stage::Working, 0.0);
    let done = |_: &Place| Some(Stage::Done);
    let mut round = Round::default();
    round.take(vec![busy("a"), busy("b")], 100.0, done);
    assert_eq!((round.jobs.len(), round.done(), round.over), (2, 0, 0.0));
    assert!(round.last().is_none());
    // One ends and another comes: the order of the rows is the one they came in.
    round.take(vec![busy("b"), busy("c")], 130.0, done);
    assert_eq!(round.jobs.iter().map(|j| (j.title.as_str(), j.stage)).collect::<Vec<_>>(), [("a", Stage::Done), ("b", Stage::Working), ("c", Stage::Working)]);
    round.take(vec![], 160.0, |p| Some(if *p == Place::Chat("c".into()) { Stage::Failed } else { Stage::Done }));
    assert_eq!((round.done(), round.over, round.seconds(500.0)), (3, 160.0, 60.0));
    assert_eq!(round.jobs[2].stage, Stage::Failed);
    assert!(round.last().is_some() && !round.spent(165.0) && round.spent(170.0));
    // What comes after is another round, without the rows of the one before.
    round.take(vec![busy("d")], 162.0, done);
    assert_eq!((round.jobs.len(), round.over), (1, 0.0));
}
#[test]
fn who_is_stopped_leaves_no_tick_and_who_goes_on_loses_his() {
    use work::{Round, Stage};
    let busy = |name: &str| job(name, Stage::Working, 0.0);
    let mut round = Round::default();
    round.take(vec![busy("a"), busy("b")], 100.0, |_| None);
    round.take(vec![busy("b")], 110.0, |_| None);
    assert_eq!(round.jobs.len(), 1);
    round.take(vec![busy("a"), busy("b")], 120.0, |_| Some(Stage::Done));
    round.take(vec![busy("a")], 130.0, |_| Some(Stage::Done));
    assert_eq!(round.done(), 1);
    round.take(vec![busy("a"), busy("b")], 140.0, |_| Some(Stage::Done));
    assert_eq!(round.done(), 0);
    round.take(vec![], 150.0, |_| None);
    assert!(round.is_empty());
}
#[test]
fn a_helper_is_never_what_is_left_to_look_at() {
    use work::{Place, Round, Stage};
    let helper = work::Job { place: Place::Helper("a".into(), "h".into()), ended: 200.0, ..job("h", Stage::Done, 200.0) };
    let round = Round { jobs: vec![job("a", Stage::Done, 190.0), helper], over: 200.0 };
    assert_eq!(round.last().unwrap().title, "a");
}
#[test]
fn a_helper_that_failed_does_not_make_a_round_an_error() {
    use work::{Place, Round, Stage::*};
    let helper = work::Job { place: Place::Helper("a".into(), "h".into()), ..job("h", Failed, 190.0) };
    let of = |stage, place| Round { jobs: vec![work::Job { place, ..job("a", stage, 200.0) }, helper.clone()], over: 200.0 };
    let chat = || Place::Chat("a".into());
    // The closed island says the same as the card, which is of the conversation. The list still counts the row of the helper.
    let round = of(Done, chat());
    assert!(!round.failed() && round.last().unwrap().stage == Done);
    assert_eq!(super::crew::heading(&round), "1 de 2 listos · 1 con error");
    assert!(of(Failed, chat()).failed() && of(Failed, Place::Agent("a".into())).failed());
}
#[test]
fn only_the_letters_that_change_move() {
    let of = |a: &str, b: &str| work::alike(&a.chars().collect::<Vec<_>>(), &b.chars().collect::<Vec<_>>());
    assert_eq!(of("1 de 3 listos", "2 de 3 listos"), (0, 12));
    assert_eq!(of("3 trabajando", "1 de 3 listos"), (0, 0));
    assert_eq!(of("igual", "igual"), (5, 0));
}
#[test]
fn the_time_of_a_round_reads_as_a_clock() {
    assert_eq!([0.0, 67.0, 3753.0].map(work::clock), ["0:00", "1:07", "1:02:33"]);
}
#[test]
fn who_works_goes_after_what_asks_and_before_what_plays() {
    let busy = State { camera: true, busy: true, song: true, files: true, ..State::default() };
    assert_eq!(shape(busy), Shape::Busy);
    assert_eq!(shape(State { working: Some(140.0), ..busy }), Shape::Working(140.0));
    assert_eq!(shape(State { asks: Some(90.0), working: Some(140.0), ..busy }), Shape::Asking(90.0));
    assert_eq!(shape(State { open: true, ..busy }), Shape::Open);
    assert_eq!(shape(State { up: true, camera: false, ..busy }), Shape::Gone);
    for screen in [MAC, PLAIN, PC] {
        let (closed, open) = (frame(&screen, Shape::Busy), frame(&screen, Shape::Working(work_list(1))));
        // The pointer that opened it stays on it, and the tallest list has room in its window.
        assert!(open.width >= closed.width && open.height > closed.height);
        let bar = closed.height;
        assert!(open.height - bar >= WORK_DROP && frame(&screen, Shape::Working(WORK_CARD)).height - bar >= WORK_DROP);
        assert!(work_list(40) <= ASK_TALLEST && WORK_CARD < ASK_TALLEST);
    }
}

#[test]
fn what_ended_says_nothing_and_cannot_be_stopped() {
    use work::{Round, Stage};
    let mut round = Round::default();
    round.take(vec![job("a", Stage::Working, 0.0)], 100.0, |_| None);
    assert!(round.jobs[0].stops && !round.jobs[0].doing.is_empty());
    round.take(vec![], 130.0, |_| Some(Stage::Done));
    assert!(!round.jobs[0].stops && round.jobs[0].doing.is_empty());
}

#[test]
fn the_closed_island_says_what_the_first_one_does_unless_someone_waits() {
    use crate::speech::matrix::Shape as Form;
    use work::{Act, Place, Round, Stage};
    let at = |name: &str, stage, form| work::Job { act: Act::new(form, false), ..job(name, stage, 0.0) };
    let helper = work::Job { place: Place::Helper("a".into(), "h".into()), ..at("h", Stage::Working, Form::Searching) };
    let word = |jobs: Vec<work::Job>| Round { jobs, over: 0.0 }.act().map(|a| a.word);
    assert_eq!(word(vec![helper.clone(), at("a", Stage::Working, Form::Making), at("b", Stage::Working, Form::Reading)]), Some("Editando"));
    assert_eq!(word(vec![at("a", Stage::Working, Form::Making), at("b", Stage::Waiting, Form::Waiting)]), Some("Te toca"));
    assert_eq!(word(vec![at("a", Stage::Done, Form::Making), helper]), Some("Buscando"));
    assert_eq!(word(vec![at("a", Stage::Done, Form::Making)]), None);
    assert_eq!((Act::new(Form::Making, true).word, Act::new(Form::Searching, true).word), ("Escribiendo", "Buscando"));
}

#[test]
fn a_round_with_something_failed_is_not_told_as_ready() {
    use work::{Round, Stage::*};
    let of = |stages: &[work::Stage]| Round { jobs: stages.iter().enumerate().map(|(i, s)| job(&i.to_string(), *s, if s.busy() { 0.0 } else { 200.0 + i as f64 })).collect(), over: if stages.iter().any(|s| s.busy()) { 0.0 } else { 300.0 } };
    let said = |stages: &[work::Stage]| super::crew::heading(&of(stages));
    assert_eq!([said(&[Working]), said(&[Waiting]), said(&[Done]), said(&[Failed])], ["Trabajando", "Te espera", "Listo", "No pudo terminar"]);
    assert_eq!(said(&[Working, Working]), "2 trabajando");
    assert_eq!(said(&[Done, Done, Working]), "2 de 3 listos");
    assert_eq!(said(&[Done, Failed, Done]), "2 de 3 listos · 1 con error");
    assert_eq!(said(&[Failed, Failed]), "2 con error");
    assert_eq!(said(&[Working, Waiting]), "1 trabajando · 1 te espera");
    assert_eq!(said(&[Waiting, Waiting]), "2 te esperan");
    assert_eq!(said(&[Done, Working, Waiting, Failed]), "1 te espera · 1 con error");
    // The card is of the one that failed though another ended later, and of the next one when that was seen.
    let round = of(&[Done, Failed, Failed, Done]);
    assert_eq!(round.last().unwrap().title, "2");
    assert_eq!(round.last_of(|j| j.stage != Failed).unwrap().title, "3");
    assert!(round.last_of(|_| false).is_none());
}
#[test]
fn who_waits_and_who_failed_always_have_a_row() {
    use super::crew::{left_out, rows};
    use work::{Round, Stage::*};
    let of = |stages: &[work::Stage]| Round { jobs: stages.iter().enumerate().map(|(i, s)| job(&i.to_string(), *s, 0.0)).collect(), over: 0.0 };
    let shown = |round: &Round| rows(round).iter().map(|j| j.title.clone()).collect::<Vec<_>>().join("");
    let round = of(&[Failed, Done, Working, Working, Working, Working, Done, Waiting]);
    assert_eq!((shown(&round).as_str(), left_out(&round).as_deref()), ("02347", Some("y 3 más")));
    // With room, the last ones that ended stay.
    assert_eq!(shown(&of(&[Done, Done, Working, Working, Working, Done])), "12345");
    let round = of(&[Failed, Waiting, Waiting, Waiting, Failed, Waiting, Waiting, Waiting]);
    assert_eq!((shown(&round).as_str(), left_out(&round).as_deref()), ("12356", Some("y 3 más · 1 te espera · 2 con error")));
    assert_eq!(left_out(&of(&[Waiting; 5])), None);
}
#[test]
fn the_card_says_what_it_came_to_and_nothing_private() {
    use work::discreet;
    assert_eq!(discreet("\n## **Listo**: mira [la nota](/Users/ana/privado/a.md)\nmás"), "Listo: mira la nota");
    assert_eq!(discreet("Guardado en `/Users/ana/clientes/acme/informe.pdf` y en C:\\Users\\ana\\b.txt"), "Guardado en informe.pdf y en b.txt");
    assert_eq!(discreet("Abre https://ana:clave@tienda.example/pedido/9?sesion=abc123 ya"), "Abre tienda.example ya");
    assert_eq!(discreet("Listo y/o pendiente, 3/4 hechos"), "Listo y/o pendiente, 3/4 hechos");
    for (said, secret) in [("La clave es sk-abcdefghijklmnop__qrstuv", "abcdef"), ("API_KEY=abcdef123456 puesta", "abcdef"), ("Escribí a ana.perez@correo.example", "ana.perez"), ("Tarjeta 4111 1111 1111 1111 guardada", "4111")] {
        let out = discreet(said);
        assert!(out.contains("•••") && !out.contains(secret), "{out}");
    }
    // A key cut in half by the end of the line is still covered.
    let long = format!("{}sk-abcdefghijklmnopqrstuvwxyz0123456789", "palabra ".repeat(12));
    assert!(!discreet(&long).contains("sk-"));
    // Code is not a sentence, nor is what was all covered.
    assert_eq!(discreet("```sh\nrm -rf casa\n```\nBorrada la carpeta."), "Borrada la carpeta.");
    assert_eq!([discreet("```\nsolo código\n```"), discreet("sk-abcdefghijklmnopqrstuv"), discreet("")], ["", "", ""]);
}
#[test]
fn the_card_grows_with_its_sentence_and_fits_its_window() {
    use super::crew::lines;
    assert_eq!([lines(""), lines("Hecho."), lines(&"a".repeat(47)), lines(&"好".repeat(24))], [0, 1, 2, 2]);
    assert_eq!(work_gist(0), 0.0);
    assert!(work_gist(2) > work_gist(1) && WORK_CARD + work_gist(2) <= ASK_TALLEST);
}
