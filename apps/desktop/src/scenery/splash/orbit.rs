//! Keep the original bed and the three gesture stems on one audio clock. A receiver ties its lifetime to the splash, including early dismissal.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::{sync::mpsc, time::{Duration, Instant}};

const AUDIO: &[u8] = include_bytes!("../../../assets/sounds/orbita.wav");
const CLOSE: &[u8] = include_bytes!("../../../assets/sounds/cerrar.wav");
const OPEN: &[u8] = include_bytes!("../../../assets/sounds/abrir.wav");
const FOLD: &[u8] = include_bytes!("../../../assets/sounds/seda.wav");
const RATE: f64 = 44100.0;

fn stem(wav: &[u8], at: f64, start: f32) -> f32 {
    let at = at - (start as f64 * RATE).round();
    if at < 0. { return 0.; }
    let offset = 44 + 2 * at as usize;
    let Some(bytes) = wav.get(offset..offset + 4) else { return 0.0 };
    let a = i16::from_le_bytes([bytes[0], bytes[1]]) as f32;
    let b = i16::from_le_bytes([bytes[2], bytes[3]]) as f32;
    (a + (b - a) * at.fract() as f32) / 32768.0
}

fn sample(at: f64, motion: bool, welcome: bool) -> f32 {
    let bed = stem(AUDIO, at, 0.);
    if !motion { return bed; }
    let eyes = stem(CLOSE, at, super::BLINK_CLOSE) + stem(OPEN, at, super::BLINK_OPEN);
    let silk = if welcome { stem(FOLD, at, super::AUTO_CLOSE_SECS) } else { 0. };
    bed + eyes + silk
}

pub fn play(volume: f32, start: Instant, motion: bool, welcome: bool) -> Option<mpsc::Sender<()>> {
    if volume <= 0.0 { return None; }
    let (stop, stopped) = mpsc::channel();
    // Never wait for an audio device on the UI thread. Start at the visual clock if opening it took time.
    std::thread::Builder::new().name("bruh.orbit".into()).spawn(move || {
        let Some(device) = cpal::default_host().default_output_device() else { return };
        let Ok(format) = device.default_output_config() else { return };
        if format.sample_format() != cpal::SampleFormat::F32 { return; }
        let channels = format.channels() as usize;
        let step = RATE / format.sample_rate() as f64;
        let mut position = None;
        let Ok(stream) = device.build_output_stream(format.config(), move |frames: &mut [f32], _| {
            let at = position.get_or_insert_with(|| start.elapsed().as_secs_f64() * RATE);
            for frame in frames.chunks_mut(channels) {
                frame.fill(sample(*at, motion, welcome) * volume);
                *at += step;
            }
        }, |_| {}, None) else { return };
        if stopped.try_recv() == Err(mpsc::TryRecvError::Empty) && stream.play().is_ok() {
            let _ = stopped.recv_timeout(Duration::from_millis(5250).saturating_sub(start.elapsed()));
        }
    }).ok()?;
    Some(stop)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gestures_are_synchronized_and_optional() {
        let mut peaks = [0.0_f32; 3];
        for i in 0..(5.23 * RATE) as usize {
            let t = i as f64 / RATE;
            let base = sample(i as f64, false, true);
            let replay = sample(i as f64, true, false);
            let intro = sample(i as f64, true, true);
            assert!(intro.abs() < 0.25);
            if !(1.80..2.27).contains(&t) { assert_eq!(base, replay); }
            if !(4.15..5.02).contains(&t) { assert_eq!(intro, replay); }
            for (j, range) in [(1.80..1.90), (1.93..2.06), (4.15..4.80)].iter().enumerate() {
                if range.contains(&t) { peaks[j] = peaks[j].max((intro - base).abs()); }
            }
        }
        assert!(peaks.iter().all(|p| (0.02..0.06).contains(p)));
    }

    #[test]
    fn matches_the_splash_clock() {
        assert_eq!(&AUDIO[22..28], &[1, 0, 0x44, 0xac, 0, 0]);
        assert_eq!(&AUDIO[34..40], b"\x10\x00data");
        let duration = (AUDIO.len() - 44) as f64 / (2.0 * RATE);
        assert!((4.8..5.23).contains(&duration));
        assert_eq!(sample(0.0, true, true), 0.);
        assert_eq!(sample(5.23 * RATE, true, true), 0.);
        assert!(play(0., Instant::now(), true, true).is_none());
    }
}
