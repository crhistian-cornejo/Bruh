use super::deciphered;
use super::{Level, Rage, detect, typed_insertion};
use std::time::{Duration, Instant};

#[test]
fn detects_spanish_and_english_warm_triggers() {
    for sample in [
        "esto otra vez",
        "ya no sirve",
        "esto no funciona",
        "sigue roto",
        "arréglalo ya",
        "ya te dije",
        "it is still broken",
        "this doesn't work",
        "this doesn’t work",
        "seriously",
    ] {
        let hit = detect(sample, sample.len()).unwrap_or_else(|| panic!("expected warm hit for {sample:?}"));
        assert_eq!(hit.level, Level::Warm, "for {sample:?}");
        assert_eq!(hit.range.end, sample.len());
    }
    // "again" triggers on delimiter, not mid-word in "against".
    assert!(detect("against", 7).is_none());
    assert!(detect("again", 5).is_none());
    let again = detect("not again ", 10).unwrap();
    assert_eq!(again.level, Level::Warm);
    assert_eq!(&"not again "[again.range], "again");
}

#[test]
fn detects_fury_triggers_with_accents_and_exact_utf8_ranges() {
    let s = "qué código de mierda";
    let hit = detect(s, s.len()).unwrap();
    assert_eq!(hit.level, Level::Fury);
    assert_eq!(&s[hit.range], "de mierda");

    let accented = "qué estúpido";
    let hit = detect(accented, accented.len()).unwrap();
    assert_eq!(hit.level, Level::Fury);
    assert_eq!(&accented[hit.range], "estúpido");

    let en = "what the fuck";
    let hit = detect(en, en.len()).unwrap();
    assert_eq!(hit.level, Level::Fury);
    assert_eq!(&en[hit.range], "fuck");

    // "coño" triggers Fury, while harmless "cono" (cone) does NOT!
    assert_eq!(detect("coño", "coño".len()).unwrap().level, Level::Fury);
    assert!(detect("un cono", "un cono".len()).is_none());
}

#[test]
fn detects_punctuation_bursts_once() {
    assert_eq!(detect("que?!", 5).unwrap().level, Level::Warm);
    assert_eq!(&"que?!"[detect("que?!", 5).unwrap().range], "?!");
    assert_eq!(detect("basta!!!", 8).unwrap().level, Level::Warm);
    assert_eq!(detect("que???", 6).unwrap().level, Level::Warm);
    // 4th question mark does not re-trigger.
    assert!(detect("que????", 7).is_none());
    assert!(detect("hola?", 5).is_none());
}

#[test]
fn detects_all_caps_shouting_and_ignores_technical_acronyms() {
    let shout = "NO TOQUES ESO!";
    let hit = detect(shout, shout.len()).unwrap();
    assert_eq!(hit.level, Level::Fury);
    assert_eq!(&shout[hit.range], "NO TOQUES ESO");

    let two_long = "PARA ESTO ";
    let hit = detect(two_long, two_long.len()).unwrap();
    assert_eq!(hit.level, Level::Fury);
    assert_eq!(&two_long[hit.range], "PARA ESTO");

    // Technical acronyms are no shout: those that decode do only that.
    for calm in ["HTML JSON ", "GPUI RUST "] {
        assert_eq!(detect(calm, calm.len()).unwrap().level, Level::Decode, "for {calm:?}");
    }
    // The others and normal tech terms never trigger.
    for safe in [
        "HTTP POST ",
        "SELECT FROM ",
        "kill process",
        "fatal error",
        "app crash",
        "test fail",
        "wrong path",
        "converga",
        "scrape",
    ] {
        assert!(detect(safe, safe.len()).is_none(), "false positive on {safe:?}");
    }
}

#[test]
fn fires_only_when_typing_and_never_on_paste_or_deletion() {
    let mut rage = Rage::default();
    let t0 = Instant::now();
    // Pasting a whole phrase at once does not trigger.
    assert!(!rage.observe("esto es una mierda", "esto es una mierda".len(), t0));
    assert!(rage.live(false).is_none());

    // Reset and simulate typing char by char.
    rage.reset("");
    let phrase = "qué mierda";
    let mut acc = String::new();
    let mut fired = 0;
    for (i, c) in phrase.chars().enumerate() {
        acc.push(c);
        let now = t0 + Duration::from_millis(60 * (i as u64 + 1));
        if rage.observe(&acc, acc.len(), now) {
            fired += 1;
        }
    }
    assert_eq!(fired, 1);
    let (hit, _) = rage.live(false).unwrap();
    assert_eq!(hit.level, Level::Fury);
    assert_eq!(hit.text, "mierda");

    // Deleting back does not trigger.
    assert!(!typed_insertion("mierda", "mierd", 5));
    // Even a 1-char paste right after `note_paste` is ignored.
    rage.reset("mierd");
    rage.note_paste();
    assert!(!rage.observe("mierda", 6, Instant::now()));
}

#[test]
fn avoids_double_fire_on_fuck_to_fucking() {
    let mut rage = Rage::default();
    let t0 = Instant::now();
    let mut acc = String::new();
    let mut fired = 0;
    for (i, c) in "fucking".chars().enumerate() {
        acc.push(c);
        let now = t0 + Duration::from_millis(90 * (i as u64 + 1));
        if rage.observe(&acc, acc.len(), now) {
            fired += 1;
        }
    }
    assert_eq!(fired, 1);
}

#[test]
fn detects_cook_swarm_and_zerg_in_english_and_spanish() {
    for (sample, expected_slice, expected_level) in [
        ("megacook", "megacook", Level::Cook),
        ("dale megacook", "megacook", Level::Cook),
        ("cocínalo", "cocínalo", Level::Cook),
        ("vamos a cocinar", "a cocinar", Level::Cook),
        ("déjalo cocinar", "déjalo cocinar", Level::Cook),
        ("let him cook", "let him cook", Level::Cook),
        ("swarm it", "swarm it", Level::Swarm),
        ("hazlo en enjambre", "en enjambre", Level::Swarm),
        ("enjambre", "enjambre", Level::Swarm),
        ("enjambréalo", "enjambréalo", Level::Swarm),
        ("zerg it", "zerg it", Level::Zerg),
        ("zerg rush", "zerg rush", Level::Zerg),
        ("plaga zerg", "plaga zerg", Level::Zerg),
        ("zerguéalo", "zerguéalo", Level::Zerg),
    ] {
        let hit = detect(sample, sample.len()).unwrap_or_else(|| panic!("expected hit for {sample:?}"));
        assert_eq!(hit.level, expected_level, "for {sample:?}");
        assert_eq!(&sample[hit.range], expected_slice, "for {sample:?}");
    }

    // No premature triggers or false positives on related words.
    for safe in ["cookie", "cookbook", "swarm", "swarm ", "zerg", "zerg ", "converge", "overcooked"] {
        assert!(detect(safe, safe.len()).is_none(), "false positive on {safe:?}");
    }
}

#[test]
fn replays_after_deleting_and_retyping_last_letter() {
    let mut rage = Rage::default();
    let t0 = Instant::now();
    let mut acc = String::new();
    let mut fired = 0;
    for (i, c) in "megacook".chars().enumerate() {
        acc.push(c);
        let now = t0 + Duration::from_millis(60 * (i as u64 + 1));
        if rage.observe(&acc, acc.len(), now) {
            fired += 1;
        }
    }
    assert_eq!(fired, 1);

    // Delete 'k', wait past cooldown, retype 'k' -> replays cleanly like in the reference video.
    acc.pop();
    let t_del = t0 + Duration::from_millis(900);
    rage.observe(&acc, acc.len(), t_del);
    acc.push('k');
    let t_retype = t0 + Duration::from_millis(1050);
    assert!(rage.observe(&acc, acc.len(), t_retype));
    assert_eq!(rage.live(false).unwrap().0.level, Level::Cook);
}

#[test]
fn swarm_and_zerg_keep_native_text_visible_while_cook_hides_it() {
    let mut rage = Rage::default();
    let t0 = Instant::now();
    let mut acc = String::new();
    for (i, c) in "swarm it".chars().enumerate() {
        acc.push(c);
        rage.observe(&acc, acc.len(), t0 + Duration::from_millis(40 * (i as u64 + 1)));
    }
    assert!(rage.live(false).is_some());
    assert!(rage.decoration(&acc, true, false).is_none());
    assert!(rage.decoration(&acc, true, true).is_some());

    rage.reset("");
    acc.clear();
    for (i, c) in "megacook".chars().enumerate() {
        acc.push(c);
        rage.observe(&acc, acc.len(), t0 + Duration::from_millis(800 + 40 * (i as u64 + 1)));
    }
    let hidden = rage.decoration(&acc, true, false).unwrap();
    // What the field does with it: nothing is left of the ink.
    assert_eq!(gpui::TextStyle::default().highlight(hidden.style).color.a, 0.0);
}

/// Types it a letter each `ms` and says which words decoded.
fn typed(rage: &mut Rage, words: &str, from: Instant, ms: u64) -> Vec<String> {
    let (mut acc, mut all) = (String::new(), vec![]);
    for (i, c) in words.chars().enumerate() {
        acc.push(c);
        if rage.observe(&acc, acc.len(), from + Duration::from_millis(ms * (i as u64 + 1))) && let Some(hit) = &rage.active { all.push(hit.text.clone()); }
    }
    all
}

#[test]
fn technical_words_decode_once_finished() {
    let t0 = Instant::now();
    // However fast it is typed, each of them has its turn.
    assert_eq!(typed(&mut Rage::default(), "haz git push y quita el Unwrap, Bruh.", t0, 40), ["git", "push", "Unwrap", "Bruh"]);
    assert_eq!(typed(&mut Rage::default(), "github ", t0, 40), ["github"]);
    for safe in ["git", "digit ", "pushing ", "src/git ", "@bruh ", "/commit ", "legit ", "mi-api ", "main ", "test "] {
        assert!(detect(safe, safe.len()).is_none(), "{safe:?}");
    }
}

#[test]
fn a_technical_word_gives_way_to_the_louder_ones() {
    let t0 = Instant::now();
    // It does not make the next one wait, and does not cut it short.
    assert_eq!(typed(&mut Rage::default(), "git mierda", t0, 40), ["git", "mierda"]);
    assert_eq!(typed(&mut Rage::default(), "mierda git ", t0, 40), ["mierda"]);
}

#[test]
fn a_word_is_deciphered_from_left_to_right_and_ends_as_it_is() {
    for seed in 0..50 { for n in 0..10usize {
        let place = n as f32 / 9.0;
        assert!(deciphered(place, n, 0.0, seed).is_err());
        assert_eq!(deciphered(place, n, 1.0, seed), Ok(0.0));
        // Once it is itself it never goes back.
        let first = (0..=100).find(|t| deciphered(place, n, *t as f32 / 100.0, seed).is_ok()).unwrap();
        assert!((first..=100).all(|t| deciphered(place, n, t as f32 / 100.0, seed).is_ok()));
    } }
    assert!(deciphered(0.0, 0, 0.4, 7).is_ok() && deciphered(1.0, 9, 0.4, 7).is_err());
}
