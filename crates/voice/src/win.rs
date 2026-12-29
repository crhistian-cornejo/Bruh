//! Dictation, «Hey Bro» and reading aloud with what Windows brings.
//!
//! Its free dictation runs on Microsoft's servers, so the microphone is never left open to it: «Hey Bro» is a short list of
//! phrases that Windows recognises on the computer itself, and only after it, or while dictating, the voice goes out.
use crate::ear::{Ear, Hear, Mouth, Sense, Want, What};
use bruh_lang::Lang;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Globalization::Language;
use windows::Media::Core::MediaSource;
use windows::Media::Playback::{MediaPlayer, MediaPlayerAudioCategory};
use windows::Media::SpeechRecognition::*;
use windows::Media::SpeechSynthesis::SpeechSynthesizer;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows::core::{HSTRING, Interface, Result as Win};
use windows_collections::IIterable;

/// Every way of calling him that the Mac understands too.
fn calls() -> Vec<HSTRING> {
    let (hello, names) = (["hey", "ey", "ei", "oye", "hola"], ["bro", "bruh", "dude", "bru", "brother"]);
    hello.iter().flat_map(|hello| names.map(|name| HSTRING::from(format!("{hello} {name}")))).collect()
}
fn words(error: windows::core::Error) -> String {
    match error.code().0 as u32 {
        // The user has not accepted that the dictation of Windows goes to its servers.
        0x8004_5509 => t!("Activa «Reconocimiento de voz en línea» en Configuración → Privacidad y seguridad → Voz.").into(),
        0x8007_0005 => t!("Autoriza el micrófono en Configuración → Privacidad y seguridad → Micrófono.").into(),
        _ => error.message(),
    }
}

struct Session {
    recogniser: SpeechRecognizer,
    /// What has been said since it opened. Windows gives phrase by phrase.
    said: Arc<Mutex<String>>,
    _wave: Option<cpal::Stream>,
}

#[derive(Default)]
pub struct Recogniser(Option<Session>);

/// The first one installed in the language of the app; in Spanish, as close to that of the user as there is.
fn installed(what: What) -> Win<Option<Language>> {
    let all = if what == What::Wake { SpeechRecognizer::SupportedGrammarLanguages()? } else { SpeechRecognizer::SupportedTopicLanguages()? };
    let tags: Vec<(String, Language)> = all.into_iter().filter_map(|one| Some((one.LanguageTag().ok()?.to_string(), one))).collect();
    let wanted: &[&str] = match bruh_lang::spoken() {
        Lang::Es => &["es-PE", "es-MX", "es-ES", "es-US", "es"],
        Lang::En => &["en-US", "en-GB", "en"],
        Lang::Zh => &["zh-CN", "zh-Hans", "zh"],
    };
    let near = wanted.iter().find_map(|want| tags.iter().find(|one| one.0.starts_with(want)));
    Ok(near.map(|one| one.1.clone()))
}

impl Recogniser {
    fn begin(want: Want, hear: Hear) -> Win<Result<Session, String>> {
        // It is right to call it again on the same thread.
        let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        let Some(language) = installed(want.what)? else {
            return Ok(Err(t!("Instala la voz en español en Configuración → Hora e idioma → Voz.").into()));
        };
        let recogniser = SpeechRecognizer::Create(&language)?;
        let rules = recogniser.Constraints()?;
        if want.what == What::Wake {
            rules.Append(&SpeechRecognitionListConstraint::Create(&row(calls()))?)?;
        } else {
            rules.Append(&SpeechRecognitionTopicConstraint::Create(SpeechRecognitionScenario::Dictation, &HSTRING::from("dictation"))?)?;
            // Beside the free dictation, a list says which names may come.
            let names = want.words.iter().map(HSTRING::from).collect();
            rules.Append(&SpeechRecognitionListConstraint::Create(&row(names))?)?;
        }
        if recogniser.CompileConstraintsAsync()?.join()?.Status()? != SpeechRecognitionResultStatus::Success {
            return Ok(Err(t!("Windows no pudo preparar el reconocimiento de voz en español.").into()));
        }
        let session = recogniser.ContinuousRecognitionSession()?;
        // In hundreds of nanoseconds. It closes by itself after a silence, and then it is opened again.
        let minutes = if want.what == What::Wake { 30 } else { 2 };
        session.SetAutoStopSilenceTimeout(TimeSpan { Duration: minutes * 60 * 10_000_000 })?;
        let (said, long) = (Arc::new(Mutex::new(String::new())), want.what == What::Dictation);

        let (all, tell) = (said.clone(), hear.clone());
        let waking = want.what == What::Wake;
        session.ResultGenerated(
            &TypedEventHandler::<SpeechContinuousRecognitionSession, SpeechContinuousRecognitionResultGeneratedEventArgs>::new(move |_, news| {
                let result = news.ok()?.Result()?;
                // From a list something always comes out, so what it doubts is noise.
                let sure = [SpeechRecognitionConfidence::High, SpeechRecognitionConfidence::Medium].contains(&result.Confidence()?);
                let phrase = result.Text()?.to_string();
                if phrase.is_empty() || waking && !sure {
                    return Ok(());
                }
                let mut said = all.lock().unwrap();
                *said = format!("{said} {phrase}").trim().to_owned();
                tell(Sense::Text { text: said.clone(), last: !long });
                Ok(())
            }),
        )?;
        if !waking {
            let (all, tell) = (said.clone(), hear.clone());
            recogniser.HypothesisGenerated(&TypedEventHandler::<SpeechRecognizer, SpeechRecognitionHypothesisGeneratedEventArgs>::new(
                move |_, news| {
                    let phrase = news.ok()?.Hypothesis()?.Text()?.to_string();
                    let text = format!("{} {phrase}", all.lock().unwrap());
                    tell(Sense::Text { text: text.trim().to_owned(), last: false });
                    Ok(())
                },
            ))?;
        }
        let all = said.clone();
        session.Completed(&TypedEventHandler::<SpeechContinuousRecognitionSession, SpeechContinuousRecognitionCompletedEventArgs>::new(
            move |_, news| {
                let status = news.ok()?.Status()?;
                let text = all.lock().unwrap().clone();
                if status == SpeechRecognitionResultStatus::Success && !text.is_empty() {
                    hear(Sense::Text { text, last: true });
                } else {
                    hear(Sense::Failed(tf!("El reconocimiento terminó ({}).", status.0)));
                }
                Ok(())
            },
        ))?;
        session.StartAsync()?.join()?;
        // The recogniser keeps the sound to itself, so the wave has its own look at the microphone.
        let wave = want
            .meter
            .and_then(|meter| crate::other::listen(want.microphone, move |sound, rate| meter.add(sound, rate as f64), Arc::new(|| ())).ok());
        Ok(Ok(Session { recogniser, said, _wave: wave }))
    }
}

fn row(words: Vec<HSTRING>) -> IIterable<HSTRING> {
    words.into()
}

impl Ear for Recogniser {
    /// Windows does not ask an app outside its store: it opens or it says why not.
    fn allow(&mut self, done: Box<dyn FnOnce(Result<(), String>) + Send>) {
        done(Ok(()));
    }
    fn open(&mut self, want: Want, hear: Hear) -> Result<(), String> {
        self.close();
        self.0 = Some(Self::begin(want, hear).map_err(words)??);
        Ok(())
    }
    fn finish(&mut self) {
        // It ends the phrase that it was hearing, and `Completed` brings everything.
        if let Some(session) = &self.0 {
            let _ = session.recogniser.ContinuousRecognitionSession().and_then(|one| one.StopAsync());
        }
    }
    fn close(&mut self) {
        if let Some(session) = self.0.take() {
            session.said.lock().unwrap().clear();
            let _ = session.recogniser.ContinuousRecognitionSession().and_then(|one| one.CancelAsync()).and_then(|one| one.join());
            let _ = session.recogniser.Close();
        }
    }
    fn only_wakes(&self) -> bool {
        true
    }
}

#[derive(Default)]
pub struct Synthesizer {
    player: Option<MediaPlayer>,
    sounding: Arc<AtomicBool>,
}

impl Synthesizer {
    fn read(&mut self, text: &str) -> Win<()> {
        let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        let maker = SpeechSynthesizer::new()?;
        let voices: Vec<_> = SpeechSynthesizer::AllVoices()?.into_iter().collect();
        let of = |want: &str| voices.iter().find(|one| one.Language().is_ok_and(|tag| tag.to_string().starts_with(want)));
        let wanted: &[&str] = match bruh_lang::spoken() {
            Lang::Es => &["es-MX", "es-ES", "es"],
            Lang::En => &["en-US", "en-GB", "en"],
            Lang::Zh => &["zh-CN", "zh-Hans", "zh"],
        };
        if let Some(voice) = wanted.iter().find_map(|want| of(want)) {
            maker.SetVoice(voice)?;
        }
        let sound = maker.SynthesizeTextToStreamAsync(&HSTRING::from(text))?.join()?;
        let source = MediaSource::CreateFromStream(&sound, &sound.ContentType()?)?;
        let player = MediaPlayer::new()?;
        player.SetAudioCategory(MediaPlayerAudioCategory::Speech)?;
        // Each reading has its own flag, so that the end of the previous one does not cut this.
        self.sounding = Arc::new(AtomicBool::new(true));
        let (ended, failed) = (self.sounding.clone(), self.sounding.clone());
        player.MediaEnded(&TypedEventHandler::new(move |_, _| {
            ended.store(false, Relaxed);
            Ok(())
        }))?;
        player.MediaFailed(&TypedEventHandler::new(move |_, _| {
            failed.store(false, Relaxed);
            Ok(())
        }))?;
        player.SetSource(&source)?;
        player.Play()?;
        self.player = Some(player);
        Ok(())
    }
}

impl Mouth for Synthesizer {
    fn say(&mut self, text: &str) -> Result<(), String> {
        self.stop();
        self.read(text).map_err(|error| {
            self.sounding.store(false, Relaxed);
            words(error)
        })
    }
    fn stop(&mut self) {
        self.sounding.store(false, Relaxed);
        if let Some(player) = self.player.take() {
            let _ = player.Pause();
            let _ = player.cast::<windows::Foundation::IClosable>().and_then(|one| one.Close());
        }
    }
    fn speaking(&mut self) -> bool {
        self.sounding.load(Relaxed)
    }
}
