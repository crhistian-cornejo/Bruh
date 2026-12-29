//! The sound of a call between the devices and the service, the same on every system: what the microphone hears leaves in even
//! pieces, without the voice of Bruh, and what the service says waits a moment and comes out at the rate of the speaker.
use crate::clock::now;
use crate::meter::Meter;
use crate::resample::Resampler;
use sonora::config::{EchoCanceller, NoiseSuppression};
use sonora::{AudioProcessing, Config, StreamConfig};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// What the services hear and what they say.
const IN: u32 = 16_000;
const OUT: u32 = 24_000;
/// Twenty milliseconds of 16 bits at 16 kHz.
const PIECE: usize = 640;
/// The canceller works by hundredths of a second.
const STEP: usize = 160;
/// The network brings the voice unevenly, so it waits this much before it begins.
const AHEAD: f64 = 0.06;

/// Takes the voice of Bruh, and the noise of the room, out of the microphone where the system does not.
struct Canceller {
    engine: AudioProcessing,
    near: Vec<f32>,
}

impl Canceller {
    fn new() -> Self {
        let config =
            Config { echo_canceller: Some(EchoCanceller::default()), noise_suppression: Some(NoiseSuppression::default()), ..Default::default() };
        let sound = StreamConfig::new(IN, 1);
        Self { engine: AudioProcessing::builder().config(config).capture_config(sound).render_config(sound).build(), near: Vec::new() }
    }
    fn clean(&mut self, far: &[f32], near: &[f32], out: &mut Vec<f32>) {
        let mut piece = [0.0; STEP];
        for row in far.as_chunks::<STEP>().0 {
            let _ = self.engine.process_render_f32(&[row], &mut [&mut piece]);
        }
        self.near.extend_from_slice(near);
        let whole = self.near.len() / STEP * STEP;
        for row in self.near[..whole].as_chunks::<STEP>().0 {
            match self.engine.process_capture_f32(&[row], &mut [&mut piece]) {
                Ok(()) => out.extend_from_slice(&piece),
                Err(_) => out.extend_from_slice(row),
            }
        }
        self.near.drain(..whole);
    }
}

type Send16 = Box<dyn FnMut(Vec<u8>) + Send>;

struct Ears {
    change: Resampler,
    canceller: Option<Canceller>,
    piece: Vec<u8>,
    heard: Send16,
}

struct Lips {
    change: Resampler,
    /// As the service sent it.
    raw: VecDeque<f32>,
    /// As the speaker wants it.
    ready: VecDeque<f32>,
    /// The last thousandths of a voice that was cut, so that it does not click.
    fade: VecDeque<f32>,
    going: bool,
    since: f64,
    /// When the last sample leaves the speaker.
    until: f64,
}

/// What the speaker plays, for the canceller.
struct Far {
    change: Resampler,
    sound: Vec<f32>,
}

/// One end is the devices, which call `hear` and `fill` from their own threads. The other is the call.
pub struct Line {
    ears: Mutex<Ears>,
    lips: Mutex<Lips>,
    far: Mutex<Option<Far>>,
    open: AtomicBool,
    muted: AtomicBool,
    /// The voice of the user.
    pub mine: Meter,
    /// The voice of Bruh, measured as it is heard.
    pub his: Meter,
}

impl Line {
    /// `heard` gets twenty milliseconds at a time, from the audio thread.
    pub fn new(heard: impl FnMut(Vec<u8>) + Send + 'static) -> Self {
        let ears = Ears { change: Resampler::new(48_000, IN), canceller: None, piece: Vec::with_capacity(PIECE), heard: Box::new(heard) };
        let change = Resampler::new(OUT, 48_000);
        let lips = Lips { change, raw: VecDeque::new(), ready: VecDeque::new(), fade: VecDeque::new(), going: false, since: 0.0, until: 0.0 };
        let off = || AtomicBool::new(false);
        Self {
            ears: Mutex::new(ears),
            lips: Mutex::new(lips),
            far: Mutex::new(None),
            open: off(),
            muted: off(),
            mine: Meter::default(),
            his: Meter::default(),
        }
    }

    // MARK: The devices

    /// The devices are about to begin. `cancel` when nobody else takes the voice of Bruh out of the microphone.
    pub fn open(&self, cancel: bool) {
        let mut ears = self.ears.lock().unwrap();
        ears.canceller = cancel.then(Canceller::new);
        ears.piece.clear();
        *self.far.lock().unwrap() = cancel.then(|| Far { change: Resampler::new(48_000, IN), sound: Vec::new() });
        self.open.store(true, Relaxed);
    }
    pub fn close(&self) {
        self.open.store(false, Relaxed);
        self.hush();
        self.lips.lock().unwrap().fade.clear();
        self.mine.clear();
        self.his.clear();
    }
    /// What the microphone gives, one channel.
    pub fn hear(&self, samples: &[f32], rate: u32) {
        let quiet = self.muted.load(Relaxed);
        let mut ears = self.ears.lock().unwrap();
        if ears.change.from != rate {
            ears.change = Resampler::new(rate, IN);
        }
        let mut sound = Vec::with_capacity(samples.len());
        ears.change.push(samples, &mut sound);
        if let Some(canceller) = &mut ears.canceller {
            let far = self.far.lock().unwrap().as_mut().map(|far| take_whole(&mut far.sound)).unwrap_or_default();
            let mut clean = Vec::with_capacity(sound.len() + STEP);
            canceller.clean(&far, &sound, &mut clean);
            sound = clean;
        }
        // Silence keeps the connection open while the microphone is off.
        if quiet {
            sound.fill(0.0);
        } else {
            self.mine.add(&sound, IN as f64);
        }
        for x in sound {
            ears.piece.extend_from_slice(&((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
            if ears.piece.len() == PIECE {
                let piece = std::mem::replace(&mut ears.piece, Vec::with_capacity(PIECE));
                (ears.heard)(piece);
            }
        }
    }
    /// What the speaker is going to play, one channel.
    pub fn fill(&self, out: &mut [f32], rate: u32) {
        self.lips.lock().unwrap().fill(out, rate, now());
        self.his.add(out, rate as f64);
        if let Some(far) = self.far.lock().unwrap().as_mut() {
            if far.change.from != rate {
                far.change = Resampler::new(rate, IN);
            }
            far.change.push(out, &mut far.sound);
            // Without a microphone nobody takes it. A second is more than enough.
            let extra = far.sound.len().saturating_sub(IN as usize) / STEP * STEP;
            far.sound.drain(..extra);
        }
    }

    // MARK: The call

    /// Sixteen bits, one channel, 24 kHz.
    pub fn play(&self, sound: &[u8]) {
        if !self.open.load(Relaxed) {
            return;
        }
        let mut lips = self.lips.lock().unwrap();
        if lips.raw.is_empty() && !lips.going {
            lips.since = now();
        }
        lips.raw.extend(sound.as_chunks().0.iter().map(|b| i16::from_le_bytes(*b) as f32 / 32768.0));
    }
    /// Forgets what was still to be heard, when the user speaks over it.
    pub fn hush(&self) {
        let mut lips = self.lips.lock().unwrap();
        let rest = lips.ready.len().min(192);
        lips.fade = lips.ready.iter().take(rest).enumerate().map(|(i, x)| x * (1.0 - i as f32 / rest as f32)).collect();
        lips.raw.clear();
        lips.ready.clear();
        lips.change = Resampler::new(OUT, lips.change.to);
        (lips.going, lips.until) = (false, 0.0);
    }
    /// Something of the answer is still to be heard.
    pub fn playing(&self) -> bool {
        let lips = self.lips.lock().unwrap();
        !lips.raw.is_empty() || !lips.ready.is_empty() || now() < lips.until
    }
    pub fn mute(&self, on: bool) {
        self.muted.store(on, Relaxed);
    }
    pub fn muted(&self) -> bool {
        self.muted.load(Relaxed)
    }
}

/// What makes whole steps of the canceller. The rest waits.
fn take_whole(sound: &mut Vec<f32>) -> Vec<f32> {
    let whole = sound.len() / STEP * STEP;
    sound.drain(..whole).collect()
}

impl Lips {
    fn fill(&mut self, out: &mut [f32], rate: u32, now: f64) {
        if self.change.to != rate {
            self.change = Resampler::new(OUT, rate);
            self.ready.clear();
        }
        let mut fresh = Vec::new();
        while self.ready.len() < out.len() {
            if !self.going {
                let short = self.raw.len() < (AHEAD * OUT as f64) as usize && now - self.since < AHEAD;
                if self.raw.is_empty() || short {
                    break;
                }
                self.going = true;
            }
            let count = self.raw.len().min(240);
            let mut piece: Vec<f32> = self.raw.drain(..count).collect();
            if piece.is_empty() {
                // The end of the voice is still inside the filter.
                piece = vec![0.0; self.change.delay()];
                self.going = false;
            }
            self.change.push(&piece, &mut fresh);
            self.ready.extend(fresh.drain(..));
        }
        let count = self.ready.len().min(out.len());
        for (to, from) in out.iter_mut().zip(self.ready.drain(..count)) {
            *to = from;
        }
        out[count..].fill(0.0);
        for (to, from) in out.iter_mut().zip(self.fade.drain(..self.fade.len().min(rate as usize / 100))) {
            *to = (*to + from).clamp(-1.0, 1.0);
        }
        if count > 0 {
            // It leaves the speaker a moment after it is asked for.
            self.until = now + out.len() as f64 / rate as f64 + 0.02;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;
    use std::sync::Arc;

    fn line() -> (Line, Arc<Mutex<Vec<Vec<u8>>>>) {
        let got = Arc::new(Mutex::new(Vec::new()));
        let keep = got.clone();
        (Line::new(move |piece| keep.lock().unwrap().push(piece)), got)
    }
    fn coded(samples: &[f32]) -> Vec<u8> {
        samples.iter().flat_map(|x| ((x * 32767.0) as i16).to_le_bytes()).collect()
    }
    fn wave(pitch: f32, rate: f32, count: usize) -> Vec<f32> {
        (0..count).map(|i| (i as f32 * 2.0 * PI * pitch / rate).sin()).collect()
    }

    /// 48 kHz to 16 kHz, in pieces of 20 ms. A large one from the system comes out whole.
    #[test]
    fn the_microphone_leaves_in_even_pieces() {
        let (line, got) = line();
        line.hear(&wave(440.0, 48_000.0, 4896), 48_000);
        let pieces = got.lock().unwrap().clone();
        assert!(pieces.len() == 5 && pieces.iter().all(|p| p.len() == 640));
        let loudest = pieces[1].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs()).max().unwrap();
        assert!(loudest > 31_000 && !line.mine.recent().is_empty());
    }
    #[test]
    fn muted_it_sends_silence_and_moves_nothing() {
        let (line, got) = line();
        line.mute(true);
        line.hear(&wave(440.0, 44_100.0, 4896), 44_100);
        let pieces = got.lock().unwrap().clone();
        assert!(!pieces.is_empty() && pieces.iter().flatten().all(|b| *b == 0) && line.mine.recent().is_empty());
    }
    #[test]
    fn the_voice_waits_a_little_and_comes_out_whole() {
        let (line, _) = line();
        line.play(&[1; 640]);
        assert!(!line.playing(), "without devices nothing is kept");
        line.open(false);
        let voice: Vec<f32> = wave(300.0, 24_000.0, 24_000).iter().map(|x| x * 0.5).collect();
        let mut out = vec![0.0; 480];
        line.play(&coded(&voice[..480]));
        line.fill(&mut out, 48_000);
        assert!(line.playing() && out.iter().all(|x| *x == 0.0), "too little to begin");
        line.play(&coded(&voice[480..]));
        let mut heard = Vec::new();
        for _ in 0..210 {
            line.fill(&mut out, 48_000);
            heard.extend_from_slice(&out);
        }
        let sum: f32 = heard.iter().map(|x| x * x).sum();
        // One second at half volume: 48,000 samples whose square is worth an eighth.
        assert!((sum / 6000.0 - 1.0).abs() < 0.01, "{sum}");
        std::thread::sleep(std::time::Duration::from_millis(60));
        assert!(!line.playing());
        // A short word does not wait for more forever.
        line.play(&coded(&voice[..240]));
        std::thread::sleep(std::time::Duration::from_millis(70));
        line.fill(&mut out, 48_000);
        assert!(out.iter().any(|x| x.abs() > 0.1));
    }
    #[test]
    fn hush_is_at_once() {
        let (line, _) = line();
        line.open(false);
        line.play(&coded(&vec![0.5; 24_000]));
        let mut out = vec![0.0; 480];
        line.fill(&mut out, 48_000);
        line.hush();
        assert!(!line.playing());
        line.fill(&mut out, 48_000);
        assert!(out[192..].iter().all(|x| *x == 0.0), "only the fade is left");
        line.fill(&mut out, 48_000);
        assert!(out.iter().all(|x| *x == 0.0));
    }

    /// Something like speech: noise that comes and goes by syllables.
    fn speech(seed: u32, count: usize) -> Vec<f32> {
        let (mut state, mut low, mut out) = (seed, 0.0f32, Vec::with_capacity(count));
        for i in 0..count {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            low = low * 0.7 + (state >> 16) as f32 / 65_536.0 - 0.5 - low * 0.05;
            let syllable = (i as f32 / 16_000.0 * 2.0 * PI * 3.1 + seed as f32).sin().max(0.0);
            out.push(low * syllable * 0.35);
        }
        out
    }
    fn power(sound: &[f32]) -> f32 {
        10.0 * (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32 + 1e-10).log10()
    }
    /// The speaker comes back through the room, late and with its walls. The voice of Bruh goes and that of the user stays.
    #[test]
    fn the_canceller_leaves_only_the_user() {
        let run = |his: &[f32], mine: &[f32]| {
            let (mut canceller, mut out, late) = (Canceller::new(), Vec::new(), 1300);
            let echo = |i: usize| -> f32 {
                [(late, 0.5), (late + 90, -0.22), (late + 410, 0.12), (late + 900, 0.05)]
                    .iter()
                    .map(|(d, g)| if i >= *d { his[i - d] * g } else { 0.0 })
                    .sum()
            };
            let near: Vec<f32> = (0..his.len()).map(|i| echo(i) + mine[i]).collect();
            for (far, near) in his.as_chunks::<STEP>().0.iter().zip(near.as_chunks::<STEP>().0) {
                canceller.clean(far, near, &mut out);
            }
            (near, out)
        };
        let (count, half) = (16_000 * 12, 16_000 * 6);
        let (his, silence) = (speech(7, count), vec![0.0; count]);
        let (near, out) = run(&his, &silence);
        assert!(power(&near[half..]) - power(&out[half..]) > 25.0, "echo {} dB, left {} dB", power(&near[half..]), power(&out[half..]));
        // The user speaks alone in the second half: it goes through almost as it was.
        let mut mine = speech(99, count);
        mine[..half].fill(0.0);
        let mut pause = his.clone();
        pause[half..].fill(0.0);
        let (near, out) = run(&pause, &mine);
        let rest = half + 8000;
        assert!((power(&near[rest..]) - power(&out[rest..])).abs() < 6.0, "voice {} dB, left {} dB", power(&near[rest..]), power(&out[rest..]));
    }
}
