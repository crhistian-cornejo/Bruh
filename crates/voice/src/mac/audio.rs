//! Microphone and speaker of a live conversation. macOS takes the voice of Bruh out of the microphone.
use super::{allow_microphone, devices, guarded, tap};
use crate::line::Line;
use crate::microphone::Choice;
use crate::room::{Changed, Device};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, Message};
use objc2_avf_audio::*;
use objc2_core_audio_types::{AudioBufferList, AudioTimeStamp};
use objc2_foundation::{NSNotification, NSNotificationCenter};
use std::any::Any;
use std::ptr::NonNull;
use std::slice;
use std::sync::Arc;
use std::sync::mpsc::channel;

/// The voice as the services send it. The engine changes it to what the speaker wants.
const VOICE: u32 = 24_000;

pub struct Engine(Choice);

impl Engine {
    pub fn new(choice: Choice) -> Self {
        Self(choice)
    }
}

/// While it lives, the devices are open.
struct Open {
    engine: Retained<AVAudioEngine>,
    watch: Retained<ProtocolObject<dyn NSObjectProtocol>>,
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = guarded(|| unsafe {
            NSNotificationCenter::defaultCenter().removeObserver(self.watch.as_ref());
            self.engine.inputNode().removeTapOnBus(0);
            self.engine.stop();
            Ok(())
        });
    }
}

/// The first channel of a buffer. Voice processing may give several, and that one is the clean voice.
pub(super) fn samples(buffer: &AVAudioPCMBuffer) -> &[f32] {
    unsafe {
        let rows = buffer.floatChannelData();
        if rows.is_null() { &[] } else { slice::from_raw_parts((*rows).as_ptr(), buffer.frameLength() as usize) }
    }
}
pub(super) fn mono(rate: u32) -> Result<Retained<AVAudioFormat>, String> {
    unsafe { AVAudioFormat::initStandardFormatWithSampleRate_channels(AVAudioFormat::alloc(), rate as f64, 1) }
        .ok_or(t!("Formato de sonido no válido.").into())
}
/// A node that plays what the service says.
fn speaker(line: &Arc<Line>, format: &AVAudioFormat) -> Retained<AVAudioSourceNode> {
    let line = line.clone();
    let render = RcBlock::new(move |_: NonNull<Bool>, _: NonNull<AudioTimeStamp>, count: AVAudioFrameCount, list: NonNull<AudioBufferList>| -> i32 {
        let sound = unsafe { list.as_ref() }.mBuffers[0];
        if !sound.mData.is_null() {
            let count = (count as usize).min(sound.mDataByteSize as usize / size_of::<f32>());
            line.fill(unsafe { slice::from_raw_parts_mut(sound.mData.cast::<f32>(), count) }, VOICE);
        }
        0
    });
    unsafe { AVAudioSourceNode::initWithFormat_renderBlock(AVAudioSourceNode::alloc(), format, RcBlock::as_ptr(&render)) }
}

impl Device for Engine {
    fn open(&mut self, line: &Arc<Line>, changed: Changed) -> Result<Box<dyn Any>, String> {
        let (say, answer) = channel();
        allow_microphone(Box::new(move |how| drop(say.send(how))));
        answer.recv().map_err(|_| t!("Micrófono no disponible.").to_owned())??;
        guarded(|| unsafe {
            let engine = AVAudioEngine::new();
            let input = engine.inputNode();
            // With headphones there is no echo to take out, and the echo filter of macOS lowers and colours everything else.
            // Then the Mac's own microphone keeps Bluetooth headphones in music mode.
            if devices::headphones() {
                devices::choose(&engine, self.0);
            } else {
                input.setVoiceProcessingEnabled_error(true).map_err(|error| error.localizedDescription().to_string())?;
                // The music goes on at almost the same volume.
                input.setVoiceProcessingOtherAudioDuckingConfiguration(AVAudioVoiceProcessingOtherAudioDuckingConfiguration {
                    enableAdvancedDucking: Bool::NO,
                    duckingLevel: AVAudioVoiceProcessingOtherAudioDuckingLevel::Min,
                });
            }
            let voice = mono(VOICE)?;
            let speaker = speaker(line, &voice);
            engine.attachNode(&speaker);
            engine.connect_to_format(&speaker, &engine.mainMixerNode(), Some(&voice));
            let format = input.outputFormatForBus(0);
            let rate = format.sampleRate() as u32;
            if rate == 0 || format.channelCount() == 0 {
                return Err(t!("Micrófono no disponible.").into());
            }
            let ear = line.clone();
            tap(&input, 1024, &format, move |buffer| ear.hear(samples(buffer), rate))?;
            line.open(false);
            engine.prepare();
            engine.startAndReturnError().map_err(|error| error.localizedDescription().to_string())?;
            // Other headphones or another speaker.
            let notice = RcBlock::new(move |_: NonNull<NSNotification>| changed());
            let object: &AnyObject = engine.as_ref();
            let watch = NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(AVAudioEngineConfigurationChangeNotification),
                Some(object),
                None,
                &notice,
            );
            Ok(Box::new(Open { engine: engine.retain(), watch }) as Box<dyn Any>)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::msg_send;
    use objc2_foundation::NSCopying;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    /// The real engine draws the voice into memory: no microphone is opened and nothing sounds.
    #[test]
    fn the_engine_plays_what_the_service_says() {
        let line = Arc::new(Line::new(|_| ()));
        line.open(false);
        let voice: Vec<u8> = (0..24_000).flat_map(|i| (((i as f32 * 0.1).sin() * 16_000.0) as i16).to_le_bytes()).collect();
        line.play(&voice);
        let loudest = guarded(|| unsafe {
            let (engine, wide, own) = (AVAudioEngine::new(), mono(48_000)?, mono(VOICE)?);
            engine
                .enableManualRenderingMode_format_maximumFrameCount_error(AVAudioEngineManualRenderingMode::Offline, &wide, 1024)
                .map_err(|e| e.to_string())?;
            let speaker = speaker(&line, &own);
            engine.attachNode(&speaker);
            engine.connect_to_format(&speaker, &engine.mainMixerNode(), Some(&own));
            let (seen, count) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
            let (own, frames) = (seen.clone(), count.clone());
            let mixer = engine.mainMixerNode();
            tap(&mixer, 1024, &mixer.outputFormatForBus(0), move |buffer| {
                own.fetch_max((samples(buffer).iter().fold(0.0f32, |a, b| a.max(b.abs())) * 1000.0) as usize, Relaxed);
                frames.fetch_add(samples(buffer).len(), Relaxed);
            })?;
            engine.startAndReturnError().map_err(|e| e.to_string())?;
            let buffer = AVAudioPCMBuffer::initWithPCMFormat_frameCapacity(AVAudioPCMBuffer::alloc(), &wide, 1024).ok_or("sin memoria")?;
            let mut loudest = 0.0f32;
            for _ in 0..40 {
                let how: isize = msg_send![&engine, renderOffline: 1024u32, toBuffer: &*buffer, error: std::ptr::null_mut::<*mut AnyObject>()];
                assert_eq!(how, 0);
                loudest = samples(&buffer).iter().fold(loudest, |a, b| a.max(b.abs()));
            }
            mixer.removeTapOnBus(0);
            engine.stop();
            // A copy keeps its own sound, which is what the recogniser gets.
            let copy = buffer.copy();
            let kept = samples(&copy).to_vec();
            std::slice::from_raw_parts_mut((*buffer.floatChannelData()).as_ptr(), 1024).fill(9.0);
            assert!(kept.len() == 1024 && samples(&copy) == kept && kept[0] != 9.0);
            // What listens to a node gets the same sound.
            assert!(count.load(Relaxed) > 20_000 && (400..600).contains(&seen.load(Relaxed)), "{count:?} {seen:?}");
            Ok(loudest)
        })
        .unwrap();
        assert!((0.4..0.6).contains(&loudest), "{loudest}");
        assert!(!line.his.recent().is_empty());
    }
}
