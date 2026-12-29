//! The numbers of `Tests/Smoke/Musica.swift`, and made up sounds with a tempo that is known.
use std::f32::consts::TAU;

use super::*;
use crate::music::Song;

const RATE: usize = 48_000;

/// A song of drums: a kick on every beat, a snare on two and four and a hat between them, over a bass.
fn drums(bpm: f32, seconds: f32) -> Vec<f32> {
    let mut noise = noise(7);
    let step = RATE as f32 * 60.0 / bpm;
    (0..(RATE as f32 * seconds) as usize).map(|i| {
        let (beat, t) = ((i as f32 / step) as u32, (i as f32 % step) / RATE as f32);
        let half = ((i as f32 + step / 2.0) % step) / RATE as f32;
        let hiss = noise();
        let kick = 0.7 * (-t * 22.0).exp() * (TAU * 58.0 * t).sin();
        let snare = if beat % 2 == 1 { 0.25 * (-t * 30.0).exp() * hiss } else { 0.0 };
        kick + snare + 0.08 * (-half * 70.0).exp() * hiss + 0.03 * (TAU * 110.0 * i as f32 / RATE as f32).sin()
    }).collect()
}
/// Short clicks and nothing else.
fn clicks(bpm: f32, seconds: f32) -> Vec<f32> {
    let step = RATE as f32 * 60.0 / bpm;
    (0..(RATE as f32 * seconds) as usize).map(|i| { let t = (i as f32 % step) / RATE as f32; 0.8 * (-t * 60.0).exp() * (TAU * 90.0 * t).sin() + 0.3 * (-t * 200.0).exp() * (TAU * 1800.0 * t).sin() }).collect()
}
/// Always the same noise, so a test always says the same.
fn noise(seed: u32) -> impl FnMut() -> f32 {
    let mut x = seed;
    move || { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x as f32 / u32::MAX as f32 * 2.0 - 1.0 }
}
fn hear(sound: impl IntoIterator<Item = f32>) -> Detector {
    let mut ear = Detector::new(RATE as f64);
    for x in sound { ear.sample(x, 0.0) }
    ear
}

#[test]
fn it_finds_the_tempo() {
    for bpm in [90.0, 128.0] {
        for (name, sound) in [("batería", drums(bpm, 20.0)), ("clics", clicks(bpm, 20.0))] {
            let ear = hear(sound);
            let rhythm = ear.rhythm();
            println!("{name} a {bpm}: {:.1} bpm, {} golpes, {:?}, nivel {:.2}", rhythm.tempo, rhythm.beat, rhythm.kind, rhythm.level);
            assert!((rhythm.tempo - bpm).abs() < 2.0, "{name} a {bpm}: {}", rhythm.tempo);
            let wanted = bpm / 3.0;
            assert!((rhythm.beat as f32) > wanted * 0.8 && (rhythm.beat as f32) < wanted * 1.2, "{name} a {bpm}: {} golpes", rhythm.beat);
        }
        assert_eq!(hear(drums(bpm, 20.0)).rhythm().kind, Kind::Music);
    }
}
#[test]
fn silence_and_noise_are_not_music() {
    let quiet = hear(std::iter::repeat_n(0.0, RATE * 8));
    assert_eq!((quiet.rhythm().kind, quiet.rhythm().beat, quiet.rhythm().tempo), (Kind::Quiet, 0, 0.0));
    assert!(quiet.rhythm().level < 0.01);
    let mut hiss = noise(3);
    let mut ear = Detector::new(RATE as f64);
    let mut danced = 0;
    for i in 0..RATE * 15 {
        ear.sample(hiss() * 0.2, 0.0);
        if i % 480 == 479 && ear.rhythm().kind == Kind::Music { danced += 1 }
    }
    assert_eq!(danced, 0);
    // And a song that stops is forgotten.
    let mut song = hear(drums(128.0, 15.0));
    assert_eq!(song.rhythm().kind, Kind::Music);
    for _ in 0..RATE * 4 { song.sample(0.0, 0.0) }
    assert_eq!(song.rhythm().kind, Kind::Quiet);
}
#[test]
fn the_buffers_of_the_system() {
    // Together, apart or alone, the same sound measures the same.
    let sound = drums(128.0, 12.0);
    let (joined, apart, single) = (Bands::new(RATE as f64), Bands::new(RATE as f64), Bands::new(RATE as f64));
    for part in sound.chunks(1024) {
        joined.process(&part.iter().flat_map(|x| [*x, *x]).collect::<Vec<_>>(), 2, None);
        apart.process(part, 1, Some(part));
        single.process(part, 1, None);
    }
    let (a, b, c) = (joined.snapshot(), apart.snapshot(), single.snapshot());
    assert!((a.tempo - 128.0).abs() < 2.0 && a.tempo == b.tempo && a.tempo == c.tempo);
    assert!((a.level - b.level).abs() < 1e-4 && (a.level - c.level).abs() < 1e-4 && a.beat == b.beat);
}

#[test]
fn the_wall_between_music_and_speech() {
    let mut wall = MusicWall::default();
    let mut regular = Rhythm { confidence: 6, interval: 0.5, tempo: 120.0, kind: Kind::Music, ..Rhythm::default() };
    for i in 0..400 {
        regular.age = (i % 50) as f32 / 100.0;
        let impact = if i % 50 < 5 { 0.36 } else { 0.015 };
        wall.update([impact, impact, 0.03], &regular);
    }
    assert!(wall.kind == Kind::Music && wall.pulse > 0.8);
    regular.vocal = 0.93;
    for _ in 0..65 { wall.update([0.25, 0.018, 0.05], &regular) }
    assert_eq!(wall.kind, Kind::Voice);
    regular.vocal = 0.0;
    for _ in 0..100 { wall.update([0.0; 3], &regular) }
    assert_eq!(wall.kind, Kind::Quiet);
    for _ in 0..500 { wall.update([0.35, 0.22, 0.01], &regular) }
    assert_ne!(wall.kind, Kind::Music);
}
#[test]
fn only_an_isolated_song_passes() {
    // A sung verse can score as speech. Only the isolated player gets a bypass.
    let mut verse = Rhythm { kind: Kind::Voice, section: Section::Verse, vocal: 0.97, level: 0.42, bass: 0.6, beat: 2, age: 0.01, ..Rhythm::default() };
    verse.waveform[0] = 0.75;
    let song = verse.classified(true, false);
    assert!(song.kind == Kind::Music && song.motion().level == verse.level && song.motion().trace(0) == 0.75 && song.section == Section::Verse);
    assert_eq!(verse.classified(true, true).motion().bass, 0.6);
    assert_eq!(verse.classified(false, false).motion().level, 0.0);
    assert_eq!(verse.classified(false, false).trace(0), 0.75);
    assert_eq!(song.classified(false, true).motion().level, 0.0);
    assert_eq!(Rhythm::default().classified(true, false).kind, Kind::Quiet);
}
#[test]
fn ableton_leads_while_it_sounds() {
    let mut studio = Studio::default();
    assert!(!studio.leads(0.0, false, 1.0) && studio.leads(0.3, false, 2.0) && studio.leads(0.0, false, 3.5));
    assert!(!studio.leads(0.3, true, 4.0) && !studio.leads(0.0, false, 7.0));
}
#[test]
fn what_counts_as_a_song() {
    let mut song = Song { app: "Spotify".into(), title: "Test".into(), artist: "Band".into(), duration: 120.0, playing: true, media_id: "spotify:track:123".into(), ..Song::default() };
    assert!(song.is_music_track());
    song.playing = false;
    assert!(!song.is_music_track());
    (song.playing, song.media_id) = (true, "spotify:episode:456".into());
    assert!(!song.is_music_track());
    (song.app, song.media_id) = ("Music".into(), "song".into());
    assert!(song.is_music_track());
    song.media_id = "other".into();
    assert!(!song.is_music_track());
}
#[test]
fn the_offer_to_dance() {
    let info = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<std::collections::HashMap<_, _>>();
    let glue = |state, id| DanceOffer::song(&info(&[("Player State", state), ("Name", "Glue"), ("Artist", "Bicep"), ("Track ID", id)]));
    assert_eq!(glue("Playing", "spotify:track:1").as_deref(), Some("Glue"));
    assert_eq!(DanceOffer::song(&info(&[("Player State", "Playing"), ("Name", "Glue"), ("Artist", "Bicep")])).as_deref(), Some("Glue"));
    assert!(glue("Paused", "spotify:track:1").is_none() && glue("Playing", "spotify:episode:1").is_none() && glue("Playing", "spotify:ad:1").is_none());
    assert!(DanceOffer::song(&info(&[])).is_none() && DanceOffer::song(&info(&[("Player State", "Playing"), ("Name", "Radio"), ("Artist", "")])).is_none());
    // Once a day, and a week of peace for whoever closes it.
    let (offer, now) = (DanceOffer { store: Default::default() }, 1_000_000.0);
    assert!(offer.due(now));
    offer.rest(false, now);
    assert!(!offer.due(now + 80_000.0) && offer.due(now + 90_000.0));
    offer.rest(true, now);
    assert!(!offer.due(now + 500_000.0) && offer.due(now + 610_000.0));
    offer.clear();
    assert!(offer.due(now));
    offer.want(false);
    assert!(!offer.due(now));
    assert!(DanceOffer::text(&"a".repeat(90)).chars().count() < 90);
}
#[test]
fn he_shouts_and_recommends_little() {
    let mut director = MomentDirector::default();
    let mut beat = Rhythm { confidence: 6, interval: 0.5, tempo: 120.0, kind: Kind::Music, level: 0.7, drop: 0.83, drop_age: 0.02, ..Rhythm::default() };
    assert!(director.update(&beat, 0.0, "", true, false).is_some());
    assert!(director.update(&beat, 15.0, "", true, false).is_none());
    assert!(director.update(&beat, 78.0, "", true, false).is_some());
    beat.drop_age = 10.0;
    let tips = (0..2400).filter(|i| director.update(&beat, 80.0 + *i as f64 * 0.1, "", true, true).is_some_and(|m| m.recommendation)).count();
    assert_eq!(tips, 1);
}
#[test]
fn all_the_dances_before_repeating() {
    let mut styles = DanceSet::default();
    let ids: std::collections::BTreeSet<usize> = (0..STYLES).map(|_| { styles.advance(); styles.style }).collect();
    assert_eq!(ids.len(), 24);
    let last = styles.style;
    styles.advance();
    assert_ne!(last, styles.style);
}
#[test]
fn sides_sections_and_one_drop() {
    let mut pan = Detector::new(RATE as f64);
    for _ in 0..24_000 { pan.sample(0.1, -0.1) }
    assert!(pan.rhythm().pan > 0.9);

    let (mut analysis, mut feature) = (Arrangement::default(), Rhythm::default());
    for _ in 0..100 { analysis.update(&feature, 0.10) }
    assert_eq!(analysis.section, Section::Intro);
    feature.vocal = 0.8;
    for _ in 0..330 { analysis.update(&feature, 0.10) }
    assert_eq!(analysis.section, Section::Verse);
    (feature.drop, feature.drop_age) = (1.0, 0.0);
    analysis.update(&feature, 0.5);
    assert_eq!(analysis.section, Section::Drop);

    let (mut pulse, mut drops) = (Detector::new(RATE as f64), 0);
    for i in 0..192_000 {
        let last = pulse.rhythm().drop_age;
        pulse.sample(if i < 96_000 { 0.025 } else { 0.63 } * (i as f32 * TAU * 65.0 / RATE as f32).sin(), 0.0);
        if pulse.rhythm().drop_age < last { drops += 1 }
    }
    assert!(drops == 1 && pulse.rhythm().drop > 0.5, "{drops}");
    assert!((0..64).any(|i| pulse.rhythm().trace(i).abs() > 0.6));
}
/// Someone who speaks, with and without a song behind. It needs a recording, as in the Swift: `BRUH_TEST_VOICE`, mono float 32 at 48 kHz.
#[test]
fn a_voice_is_not_danced() {
    let Some(path) = std::env::var_os("BRUH_TEST_VOICE") else { return println!("sin grabación de voz: no se comprueba") };
    let voice: Vec<f32> = std::fs::read(path).unwrap().chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
    for music in [false, true] {
        let (mut ear, mut speech, mut danced) = (Detector::new(RATE as f64), 0, 0);
        for (i, x) in voice.iter().enumerate() {
            let phase = (i % 22_500) as f32 / RATE as f32;
            ear.sample(x + if music { 0.027 * (-phase * 15.0).exp() * (TAU * 60.0 * phase).sin() } else { 0.0 }, 0.0);
            if i % 480 == 479 { speech += usize::from(ear.rhythm().kind == Kind::Voice); danced += usize::from(ear.rhythm().kind == Kind::Music) }
        }
        assert!(speech > 100 && danced == 0, "con fondo {music}: voz {speech}, baile {danced}");
    }
}
