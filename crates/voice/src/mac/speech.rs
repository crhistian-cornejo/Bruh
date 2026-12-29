//! Dictation and «Hey Bro» with the recogniser of macOS, on the Mac itself, and its voices for reading aloud.
use super::audio::samples;
use super::{allow_microphone, devices, explained, guarded, once, tap};
use crate::ear::{Ear, Hear, Mouth, Sense, Want};
use bruh_lang::Lang;
use block2::RcBlock;
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_avf_audio::*;
use objc2_foundation::{NSArray, NSCopying, NSError, NSLocale, NSOperationQueue, NSString, NSURL};
use objc2_speech::*;

struct Session {
    /// The task stops hearing without it.
    _recogniser: Retained<SFSpeechRecognizer>,
    engine: Retained<AVAudioEngine>,
    request: Retained<SFSpeechAudioBufferRecognitionRequest>,
    task: Retained<SFSpeechRecognitionTask>,
    tapped: bool,
}

#[derive(Default)]
pub struct Recogniser(Option<Session>);

/// The first of the language of the app that this Mac understands by itself.
fn recogniser_here() -> Option<Retained<SFSpeechRecognizer>> {
    let wanted: &[&str] = match bruh_lang::spoken() {
        Lang::Es => &["es-PE", "es-MX", "es-ES", "es-US"],
        Lang::En => &["en-US", "en-GB", "en-AU", "en-IN"],
        Lang::Zh => &["zh-CN"],
    };
    wanted.iter().find_map(|name| unsafe {
        let locale = NSLocale::initWithLocaleIdentifier(NSLocale::alloc(), &NSString::from_str(name));
        SFSpeechRecognizer::initWithLocale(SFSpeechRecognizer::alloc(), &locale).filter(|one| one.supportsOnDeviceRecognition() && one.isAvailable())
    })
}

impl Session {
    fn untap(&mut self) {
        if std::mem::take(&mut self.tapped) {
            let _ = guarded(|| unsafe {
                self.engine.stop();
                self.engine.inputNode().removeTapOnBus(0);
                Ok(())
            });
        }
    }
}

impl Ear for Recogniser {
    fn allow(&mut self, done: Box<dyn FnOnce(Result<(), String>) + Send>) {
        let why_not = t!("Autoriza el micrófono y el reconocimiento de voz en Privacidad y seguridad.");
        type Status = SFSpeechRecognizerAuthorizationStatus;
        allow_microphone(Box::new(move |how| {
            if how.is_err() {
                return done(how.map_err(|why| if why.contains("Info.plist") { why } else { why_not.into() }));
            }
            let answer = move |status: Status| if status == Status::Authorized { Ok(()) } else { Err(why_not.to_owned()) };
            let now = unsafe { SFSpeechRecognizer::authorizationStatus() };
            if now != Status::NotDetermined {
                return done(answer(now));
            }
            if let Err(why) = explained("NSSpeechRecognitionUsageDescription") {
                return done(Err(why));
            }
            let done = once(done);
            let block = RcBlock::new(move |status: Status| done(answer(status)));
            unsafe { SFSpeechRecognizer::requestAuthorization(&block) };
        }));
    }
    fn open(&mut self, want: Want, hear: Hear) -> Result<(), String> {
        self.close();
        let session = guarded(|| unsafe {
            let recogniser = recogniser_here().ok_or(t!("Activa el reconocimiento de voz en español en Ajustes de macOS."))?;
            let request = SFSpeechAudioBufferRecognitionRequest::new();
            request.setRequiresOnDeviceRecognition(true);
            request.setShouldReportPartialResults(true);
            let words: Vec<Retained<NSString>> = want.words.iter().map(|word| NSString::from_str(word)).collect();
            request.setContextualStrings(&NSArray::from_retained_slice(&words));
            let engine = AVAudioEngine::new();
            // Bluetooth headphones would go mono for as long as «Hey Bro» listens.
            devices::choose(&engine, want.microphone);
            let input = engine.inputNode();
            let format = input.outputFormatForBus(0);
            let rate = format.sampleRate();
            if rate <= 0.0 || format.channelCount() == 0 {
                return Err(t!("Micrófono no disponible").into());
            }
            let (sink, meter) = (request.clone(), want.meter.clone());
            tap(&input, 4096, &format, move |buffer| {
                // The recogniser reads it later, when macOS may be writing the next one there.
                sink.appendAudioPCMBuffer(&buffer.copy());
                if let Some(meter) = &meter {
                    meter.add(samples(buffer), rate);
                }
            })?;
            if let Err(error) = engine.startAndReturnError() {
                input.removeTapOnBus(0);
                return Err(error.localizedDescription().to_string());
            }
            // Its own queue, so that it does not need the main thread of the app.
            recogniser.setQueue(&NSOperationQueue::new());
            let news = RcBlock::new(move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
                if let Some(result) = result.as_ref() {
                    hear(Sense::Text { text: result.bestTranscription().formattedString().to_string(), last: result.isFinal() });
                }
                if let Some(error) = error.as_ref() {
                    hear(Sense::Failed(error.localizedDescription().to_string()));
                }
            });
            let task = recogniser.recognitionTaskWithRequest_resultHandler(&request, &news);
            Ok(Session { _recogniser: recogniser, engine, request, task, tapped: true })
        })?;
        self.0 = Some(session);
        Ok(())
    }
    fn finish(&mut self) {
        if let Some(session) = &mut self.0 {
            session.untap();
            unsafe { session.request.endAudio() };
        }
    }
    fn close(&mut self) {
        if let Some(mut session) = self.0.take() {
            session.untap();
            unsafe {
                session.request.endAudio();
                session.task.cancel();
            }
        }
    }
}

/// The words of a file. The recogniser does not know the notes of WhatsApp, so the Mac turns it first into one it does.
pub fn transcribe(path: &std::path::Path) -> Result<String, String> {
    use std::{sync::mpsc, time::Duration};
    type Status = SFSpeechRecognizerAuthorizationStatus;
    let refused = || t!("Autoriza el reconocimiento de voz en Privacidad y seguridad.").to_owned();
    let mut status = unsafe { SFSpeechRecognizer::authorizationStatus() };
    if status == Status::NotDetermined {
        explained("NSSpeechRecognitionUsageDescription")?;
        let (tell, told) = mpsc::channel();
        let block = RcBlock::new(move |status: Status| { let _ = tell.send(status); });
        unsafe { SFSpeechRecognizer::requestAuthorization(&block) };
        status = told.recv_timeout(Duration::from_secs(90)).map_err(|_| refused())?;
    }
    if status != Status::Authorized { return Err(refused()); }
    let wave = super::note::plain(path, 16_000)?;
    let said = words_of(&wave);
    let _ = std::fs::remove_file(&wave);
    said
}
fn words_of(wave: &std::path::Path) -> Result<String, String> {
    use std::{sync::mpsc, time::Duration};
    let (tell, told) = mpsc::channel::<Result<(String, bool, bool), String>>();
    let (_recogniser, task) = guarded(|| unsafe {
        let recogniser = recogniser_here().ok_or(t!("Activa el reconocimiento de voz en español en Ajustes de macOS."))?;
        let request = SFSpeechURLRecognitionRequest::initWithURL(SFSpeechURLRecognitionRequest::alloc(), &NSURL::fileURLWithPath(&NSString::from_str(&wave.to_string_lossy())));
        // Never to a server: they are the words of someone else.
        request.setRequiresOnDeviceRecognition(true);
        request.setShouldReportPartialResults(true);
        request.setAddsPunctuation(true);
        recogniser.setQueue(&NSOperationQueue::new());
        let news = RcBlock::new(move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
            if let Some(r) = result.as_ref() { let _ = tell.send(Ok((r.bestTranscription().formattedString().to_string(), r.speechRecognitionMetadata().is_some(), r.isFinal()))); }
            if let Some(e) = error.as_ref() { let _ = tell.send(Err(e.localizedDescription().to_string())); }
        });
        let task = recogniser.recognitionTaskWithRequest_resultHandler(&request, &news);
        Ok((recogniser, task))
    })?;
    // After each silence it starts again from nothing: what was said until there is kept.
    let mut all: Vec<String> = vec![];
    let mut now = String::new();
    loop {
        match told.recv_timeout(Duration::from_secs(40)) {
            Ok(Ok((text, closed, last))) => {
                if !text.is_empty() { now = text; }
                if (closed || last) && !now.is_empty() { let said = std::mem::take(&mut now); if all.last() != Some(&said) { all.push(said); } }
                if last { return Ok(all.join(" ")); }
            }
            // It says that there is nothing as if it were a failure.
            Ok(Err(why)) => { if !now.is_empty() { all.push(now); } return if all.is_empty() { Err(why) } else { Ok(all.join(" ")) }; }
            Err(_) => { unsafe { task.cancel() }; if !now.is_empty() { all.push(now); } return if all.is_empty() { Err(t!("El audio tardó demasiado.").into()) } else { Ok(all.join(" ")) }; }
        }
    }
}

pub struct Synthesizer(Retained<AVSpeechSynthesizer>);

impl Default for Synthesizer {
    fn default() -> Self {
        Self(unsafe { AVSpeechSynthesizer::new() })
    }
}

/// A voice of the language of what it says; when that is not clear, of the one the user speaks.
fn voice(text: &str) -> Option<Retained<AVSpeechSynthesisVoice>> {
    let wanted: &[&str] = match bruh_lang::tongue(text).unwrap_or_else(bruh_lang::spoken) {
        Lang::Es => &["es-MX", "es-ES"],
        Lang::En => &["en-US", "en-GB"],
        Lang::Zh => &["zh-CN"],
    };
    wanted.iter().find_map(|name| unsafe { AVSpeechSynthesisVoice::voiceWithLanguage(Some(&NSString::from_str(name))) })
}

impl Mouth for Synthesizer {
    fn say(&mut self, text: &str) -> Result<(), String> {
        guarded(|| unsafe {
            let line = AVSpeechUtterance::speechUtteranceWithString(&NSString::from_str(text));
            line.setVoice(voice(text).as_deref());
            self.0.speakUtterance(&line);
            Ok(())
        })
    }
    fn stop(&mut self) {
        unsafe { self.0.stopSpeakingAtBoundary(AVSpeechBoundary::Immediate) };
    }
    fn speaking(&mut self) -> bool {
        unsafe { self.0.isSpeaking() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// It only asks what there is: nothing listens and nothing sounds.
    #[test]
    fn there_is_a_spanish_voice() {
        assert!(unsafe { voice("").unwrap().language() }.to_string().starts_with("es"));
        assert!(!Synthesizer::default().speaking());
    }
}
