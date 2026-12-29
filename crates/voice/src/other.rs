//! Microphone and speaker where there is no filter of the system to lean on, which is Windows. The voice of Bruh is taken out
//! of the microphone by the canceller of `line`.
use crate::line::Line;
use crate::microphone::{Choice, Microphone, better};
use crate::room::{Changed, Device};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device as Card, DeviceType, Error, ErrorKind, FromSample, InterfaceType, Sample, SampleFormat, SizedSample, Stream, StreamConfig};
use std::any::Any;
use std::sync::Arc;

pub struct Speakers(Choice);

impl Speakers {
    pub fn new(choice: Choice) -> Self {
        Self(choice)
    }
}

/// Windows names the headset's microphone after the hands-free profile, whatever the maker calls it.
fn hands_free(name: &str) -> bool {
    let name = name.to_lowercase();
    ["hands-free", "manos libres", "bluetooth", "airpods"].iter().any(|word| name.contains(word))
}
fn describe(card: &Card, chosen: bool) -> Microphone {
    let id = card.id().map(|id| id.to_string()).unwrap_or_default();
    match card.description() {
        Ok(about) => {
            let extra: Vec<&str> = about.extended().collect();
            let name = extra.iter().find(|line| line.contains(about.name())).map_or(about.name(), |line| line).to_owned();
            let wireless = about.interface_type() == InterfaceType::Bluetooth || hands_free(&name) || extra.iter().any(|line| hands_free(line));
            // Laptops with a digital microphone array do not say that it is built in.
            let built_in = about.interface_type() == InterfaceType::BuiltIn
                || !wireless && about.device_type() == DeviceType::Microphone && about.interface_type() != InterfaceType::Usb;
            Microphone { id, name, chosen, wireless, built_in }
        }
        Err(_) => Microphone { name: id.clone(), id, chosen, wireless: false, built_in: false },
    }
}
fn all() -> Vec<(Card, Microphone)> {
    let host = cpal::default_host();
    let chosen = host.default_input_device().and_then(|card| card.id().ok());
    let cards = host.input_devices().into_iter().flatten();
    cards
        .map(|card| {
            let mine = chosen.is_some() && card.id().ok() == chosen;
            let about = describe(&card, mine);
            (card, about)
        })
        .collect()
}
/// The microphones that there are.
pub fn microphones() -> Vec<Microphone> {
    all().into_iter().map(|one| one.1).collect()
}
/// The sound goes to headphones, so Bruh's voice cannot come back through the microphone.
pub fn headphones() -> bool {
    let Some(about) = cpal::default_host().default_output_device().and_then(|card| card.description().ok()) else { return false };
    about.interface_type() == InterfaceType::Bluetooth || [DeviceType::Headphones, DeviceType::Headset].contains(&about.device_type())
}

/// The computer's own microphone when the one chosen would spoil the headphones, or the one chosen.
fn ear(choice: Choice) -> Option<Card> {
    let all = all();
    let rows: Vec<Microphone> = all.iter().map(|one| one.1.clone()).collect();
    let own = better(choice, &rows).and_then(|own| all.into_iter().find(|one| one.1 == *own));
    own.map(|one| one.0).or_else(|| cpal::default_host().default_input_device())
}
fn why(error: Error) -> String {
    match error.kind() {
        ErrorKind::PermissionDenied => t!("Autoriza el micrófono en Configuración → Privacidad → Micrófono.").into(),
        ErrorKind::DeviceBusy => t!("Otra app está usando el micrófono.").into(),
        ErrorKind::DeviceNotAvailable => t!("Micrófono no disponible.").into(),
        _ => error.to_string(),
    }
}
/// Only what leaves the stream dead is worth opening it again. Default devices that follow the system take care of themselves.
fn watch(changed: Changed) -> impl FnMut(Error) + Send + 'static {
    move |error| {
        if [ErrorKind::DeviceNotAvailable, ErrorKind::StreamInvalidated].contains(&error.kind()) {
            changed();
        }
    }
}

/// `take` gets one channel and its rate, from the audio thread.
pub(crate) fn listen(choice: Choice, take: impl FnMut(&[f32], u32) + Send + 'static, changed: Changed) -> Result<Stream, String> {
    fn build<T: SizedSample>(
        card: &Card,
        config: StreamConfig,
        mut take: impl FnMut(&[f32], u32) + Send + 'static,
        changed: Changed,
    ) -> Result<Stream, Error>
    where
        f32: FromSample<T>,
    {
        let (channels, rate, mut row) = (config.channels.max(1) as usize, config.sample_rate, Vec::new());
        let hear = move |sound: &[T], _: &cpal::InputCallbackInfo| {
            row.clear();
            // The mean of all, because some microphones only fill one side.
            row.extend(sound.chunks_exact(channels).map(|frame| frame.iter().map(|x| f32::from_sample(*x)).sum::<f32>() / channels as f32));
            take(&row, rate);
        };
        card.build_input_stream(config, hear, watch(changed), None)
    }
    let card = ear(choice).ok_or(t!("Micrófono no disponible."))?;
    let kind = card.default_input_config().map_err(why)?;
    let config = kind.config();
    let stream = match kind.sample_format() {
        SampleFormat::F32 => build::<f32>(&card, config, take, changed),
        SampleFormat::I16 => build::<i16>(&card, config, take, changed),
        SampleFormat::I32 => build::<i32>(&card, config, take, changed),
        SampleFormat::U16 => build::<u16>(&card, config, take, changed),
        SampleFormat::U8 => build::<u8>(&card, config, take, changed),
        other => return Err(tf!("El micrófono usa un formato que no conozco: {other}.", other = other)),
    }
    .map_err(why)?;
    stream.play().map_err(why)?;
    Ok(stream)
}
fn speak(line: Arc<Line>, changed: Changed) -> Result<Stream, String> {
    fn build<T: SizedSample + FromSample<f32>>(card: &Card, config: StreamConfig, line: Arc<Line>, changed: Changed) -> Result<Stream, Error> {
        let (channels, rate, mut row) = (config.channels.max(1) as usize, config.sample_rate, Vec::new());
        let fill = move |sound: &mut [T], _: &cpal::OutputCallbackInfo| {
            row.resize(sound.len() / channels, 0.0);
            line.fill(&mut row, rate);
            for (frame, x) in sound.chunks_exact_mut(channels).zip(&row) {
                frame.fill(T::from_sample(*x));
            }
        };
        card.build_output_stream(config, fill, watch(changed), None)
    }
    let card = cpal::default_host().default_output_device().ok_or(t!("No hay altavoz."))?;
    let kind = card.default_output_config().map_err(why)?;
    let config = kind.config();
    let stream = match kind.sample_format() {
        SampleFormat::F32 => build::<f32>(&card, config, line, changed),
        SampleFormat::I16 => build::<i16>(&card, config, line, changed),
        SampleFormat::I32 => build::<i32>(&card, config, line, changed),
        SampleFormat::U16 => build::<u16>(&card, config, line, changed),
        SampleFormat::U8 => build::<u8>(&card, config, line, changed),
        other => return Err(tf!("El altavoz usa un formato que no conozco: {other}.", other = other)),
    }
    .map_err(why)?;
    stream.play().map_err(why)?;
    Ok(stream)
}

impl Device for Speakers {
    fn open(&mut self, line: &Arc<Line>, changed: Changed) -> Result<Box<dyn Any>, String> {
        // With headphones there is no echo to take out.
        line.open(!headphones());
        let ear = line.clone();
        let speaker = speak(line.clone(), changed.clone())?;
        let microphone = listen(self.0, move |sound, rate| ear.hear(sound, rate), changed)?;
        Ok(Box::new((microphone, speaker)))
    }
}
