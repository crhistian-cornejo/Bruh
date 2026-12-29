//! AVFoundation: a composition with two tracks of each kind, taking turns, so that a clip can come in while the one before goes out.
use super::*;
use bruh_core::board::film as math;
use objc2::{AnyThread, MainThreadMarker, rc::Retained, runtime::{AnyObject, ProtocolObject}};
use objc2_av_foundation::*;
use objc2_core_foundation::{CFRetained, CGAffineTransform, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo};
use objc2_core_media::{CMTime, CMTimeRange, kCMTimeZero};
use objc2_core_video::*;
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString, NSURL};
use std::{path::Path, ptr, sync::atomic::{AtomicBool, Ordering}, time::Duration};

pub const FADES: bool = true;

fn time(s: f64) -> CMTime { unsafe { CMTime::with_seconds(s, 600) } }
fn seconds(t: CMTime) -> f64 { let s = unsafe { t.seconds() }; if s.is_finite() { s } else { 0.0 } }
fn span(from: f64, long: f64) -> CMTimeRange { CMTimeRange { start: time(from), duration: time(long) } }
fn url(path: &Path) -> Retained<NSURL> { NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy())) }
fn asset(path: &Path) -> Retained<AVURLAsset> { unsafe { AVURLAsset::URLAssetWithURL_options(&url(path), None) } }
#[allow(deprecated)]
fn track(asset: &AVAsset, kind: Option<&'static AVMediaType>) -> Option<Retained<AVAssetTrack>> { unsafe { asset.tracksWithMediaType(kind?).firstObject() } }
#[allow(deprecated)]
fn long(asset: &AVAsset) -> f64 { seconds(unsafe { asset.duration() }) }
pub fn length(path: &Path) -> Option<f64> { Some(long(&asset(path))).filter(|s| *s > 0.0) }

pub struct Cut {
    pub spans: Vec<Span>,
    pub length: f64,
    frame: (f64, f64),
    film: Retained<AVMutableComposition>,
    video: Retained<AVMutableVideoComposition>,
    sound: Retained<AVMutableAudioMix>,
}
// Nothing changes them once built: they are only read, by the player and by the export.
unsafe impl Send for Cut {}
unsafe impl Sync for Cut {}

struct Ready<'a> { take: &'a Take, asset: Retained<AVURLAsset>, track: Retained<AVAssetTrack>, audio: Option<Retained<AVAssetTrack>>, size: CGSize, turn: CGAffineTransform, range: (f64, f64) }

impl Cut {
    pub fn new(job: &Job) -> Result<Cut, String> {
        let mut ready = vec![];
        for take in &job.takes {
            let asset = asset(&if take.still { still(&take.path)? } else { take.path.clone() });
            let track_ = track(&asset, unsafe { AVMediaTypeVideo }).ok_or_else(|| unread(&take.path))?;
            #[allow(deprecated)]
            let (size, turn) = unsafe { (track_.naturalSize(), track_.preferredTransform()) };
            let whole = long(&asset);
            let from = if take.still { 0.0 } else { take.from.max(0.0).min((whole - 0.2).max(0.0)) };
            let to = if take.still { take.to.unwrap_or(bruh_core::board::STILL).max(0.4) } else { take.to.unwrap_or(whole).min(whole) };
            let audio = if take.still { None } else { track(&asset, unsafe { AVMediaTypeAudio }) };
            ready.push(Ready { take, asset, track: track_, audio, size, turn, range: (from, to.max(from + 0.2)) });
        }
        if ready.is_empty() { return Err(bruh_lang::tr(NOTHING).into()); }
        let spans = math::spans(&ready.iter().map(|r| (r.take.id.clone(), r.range.1 - r.range.0, r.take.fade)).collect::<Vec<_>>());
        let length = math::length(&spans);
        let tallest = ready.iter().map(|r| (r.turn.b * r.size.width + r.turn.d * r.size.height).abs()).fold(0.0, f64::max);
        let frame = math::size(&job.ratio, tallest);

        let film = unsafe { AVMutableComposition::init(AVMutableComposition::alloc()) };
        let add = |kind: Option<&'static AVMediaType>| kind.and_then(|k| unsafe { film.addMutableTrackWithMediaType_preferredTrackID(k, 0) });
        let pictures: Vec<_> = (0..2).filter_map(|_| add(unsafe { AVMediaTypeVideo })).collect();
        let sounds: Vec<_> = (0..2).filter_map(|_| add(unsafe { AVMediaTypeAudio })).collect();
        if pictures.len() != 2 || sounds.len() != 2 { return Err(bruh_lang::tr(NOTHING).into()); }
        let mixes: Vec<_> = sounds.iter().map(|t| unsafe { AVMutableAudioMixInputParameters::audioMixInputParametersWithTrack(Some(t)) }).collect();
        for (i, (clip, s)) in ready.iter().zip(&spans).enumerate() {
            if clip.take.still {
                // The clip of a picture lasts one second, and is stretched to what it stays.
                let one = span(0.0, long(&clip.asset));
                unsafe { pictures[i % 2].insertTimeRange_ofTrack_atTime_error(one, &clip.track, time(s.start)) }.map_err(|_| unread(&clip.take.path))?;
                unsafe { pictures[i % 2].scaleTimeRange_toDuration(CMTimeRange { start: time(s.start), duration: one.duration }, time(s.length)) };
            } else {
                let range = span(clip.range.0, s.length);
                unsafe { pictures[i % 2].insertTimeRange_ofTrack_atTime_error(range, &clip.track, time(s.start)) }.map_err(|_| unread(&clip.take.path))?;
                if let Some(audio) = clip.audio.as_ref().filter(|_| !clip.take.mute) { let _ = unsafe { sounds[i % 2].insertTimeRange_ofTrack_atTime_error(range, audio, time(s.start)) }; }
            }
            let next = spans.get(i + 1).map_or(0.0, |n| n.fade);
            unsafe {
                if s.fade > 0.0 { mixes[i % 2].setVolumeRampFromStartVolume_toEndVolume_timeRange(0.0, 1.0, span(s.start, s.fade)) } else { mixes[i % 2].setVolume_atTime(1.0, time(s.start)) }
                if next > 0.0 { mixes[i % 2].setVolumeRampFromStartVolume_toEndVolume_timeRange(1.0, 0.0, span(s.end() - next, next)) }
            }
        }
        let mut parameters: Vec<Retained<AVAudioMixInputParameters>> = mixes.iter().map(|m| Retained::into_super(m.clone())).collect();
        if let Some(music) = &job.music {
            let song = asset(music);
            if let (Some(source), Some(track_)) = (track(&song, unsafe { AVMediaTypeAudio }), add(unsafe { AVMediaTypeAudio })) {
                let whole = long(&song);
                let mut at = 0.0;
                while whole > 0.5 && at < length - 0.05 {
                    let part = whole.min(length - at);
                    unsafe { track_.insertTimeRange_ofTrack_atTime_error(span(0.0, part), &source, time(at)) }.map_err(|_| unread(music))?;
                    at += part;
                }
                let (mix, end, loud) = (unsafe { AVMutableAudioMixInputParameters::audioMixInputParametersWithTrack(Some(&track_)) }, (length / 3.0).min(1.4), job.loud as f32);
                unsafe { mix.setVolume_atTime(loud, kCMTimeZero); mix.setVolumeRampFromStartVolume_toEndVolume_timeRange(loud, 0.0, span(length - end, end)); }
                parameters.push(Retained::into_super(mix));
            }
        }
        // One instruction for each stretch: a clip alone, or two of them while one fades into the other.
        let layer = |i: usize| -> Retained<AVMutableVideoCompositionLayerInstruction> {
            let clip = &ready[i];
            let t = clip.turn;
            let [a, b, c, d, tx, ty] = math::cover((clip.size.width, clip.size.height), [t.a, t.b, t.c, t.d, t.tx, t.ty], frame);
            unsafe {
                let layer = AVMutableVideoCompositionLayerInstruction::videoCompositionLayerInstructionWithAssetTrack(&pictures[i % 2]);
                layer.setTransform_atTime(CGAffineTransform { a, b, c, d, tx, ty }, kCMTimeZero);
                layer
            }
        };
        let mut steps = vec![];
        let mut step = |from: CMTime, to: CMTime, layers: &[Retained<AVMutableVideoCompositionLayerInstruction>]| unsafe {
            if to.compare(from) <= 0 { return; }
            let one = AVMutableVideoCompositionInstruction::videoCompositionInstruction();
            one.setTimeRange(CMTimeRange { start: from, duration: to.subtract(from) });
            let all: Vec<Retained<AVVideoCompositionLayerInstruction>> = layers.iter().map(|l| Retained::into_super(l.clone())).collect();
            one.setLayerInstructions(&NSArray::from_retained_slice(&all));
            steps.push(ProtocolObject::from_retained(Retained::into_super(one)));
        };
        #[allow(deprecated)]
        let held = unsafe { film.duration() };
        for (i, s) in spans.iter().enumerate() {
            let (start, alone, mut end) = (time(s.start), time(s.start + s.fade), time(s.end() - spans.get(i + 1).map_or(0.0, |n| n.fade)));
            if s.fade > 0.0 {
                let over = layer(i);
                unsafe { over.setOpacityRampFromStartOpacity_toEndOpacity_timeRange(0.0, 1.0, CMTimeRange { start, duration: alone.subtract(start) }) };
                step(start, alone, &[over, layer(i - 1)]);
            }
            // Rounding may leave the film a hair longer than its last clip, and no moment can be without an instruction.
            if i + 1 == spans.len() && unsafe { held.compare(end) } > 0 { end = held; }
            step(alone, end, &[layer(i)]);
        }
        let video = unsafe { AVMutableVideoComposition::videoComposition() };
        unsafe {
            video.setRenderSize(CGSize { width: frame.0, height: frame.1 });
            video.setFrameDuration(CMTime::new(1, 30));
            video.setInstructions(&NSArray::from_retained_slice(&steps));
        }
        let sound = unsafe { AVMutableAudioMix::audioMix() };
        unsafe { sound.setInputParameters(&NSArray::from_retained_slice(&parameters)) };
        // A track left without anything makes some players wait for it.
        #[allow(deprecated)]
        for t in unsafe { film.tracks() }.iter() { if unsafe { t.segments() }.count() == 0 { unsafe { film.removeTrack(&t) } } }
        Ok(Cut { spans, length, frame, film, video, sound })
    }

    pub fn export(&self, to: &Path, cancel: &AtomicBool, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
        // Made beside it and moved at the end: a cancel or a failure leaves what there was.
        let part = to.with_extension("parte.mp4");
        let _ = std::fs::remove_file(&part);
        let session = unsafe { AVAssetExportSession::exportSessionWithAsset_presetName(&self.film, AVAssetExportPresetHighestQuality) }.ok_or(t!("No se pudo preparar la exportación."))?;
        #[allow(deprecated)]
        unsafe {
            session.setVideoComposition(Some(&self.video));
            session.setAudioMix(Some(&self.sound));
            session.setShouldOptimizeForNetworkUse(true);
            session.setOutputFileType(AVFileTypeMPEG4);
            session.setOutputURL(Some(&url(&part)));
            session.exportAsynchronouslyWithCompletionHandler(&block2::RcBlock::new(|| {}));
        }
        loop {
            std::thread::sleep(Duration::from_millis(100));
            #[allow(deprecated)]
            let (status, done) = unsafe { (session.status(), session.progress()) };
            if cancel.load(Ordering::Relaxed) && status == AVAssetExportSessionStatus::Exporting {
                #[allow(deprecated)]
                unsafe { session.cancelExport() };
            }
            match status {
                AVAssetExportSessionStatus::Completed => break,
                AVAssetExportSessionStatus::Failed | AVAssetExportSessionStatus::Cancelled => {
                    let _ = std::fs::remove_file(&part);
                    // The system's own words come in its language: they go to the log.
                    #[allow(deprecated)]
                    if let Some(why) = unsafe { session.error() } { eprintln!("film: {}", why.localizedDescription()); }
                    return Err(t!("No se pudo exportar. Revisa la carpeta y el espacio libre.").into());
                }
                _ => progress(f64::from(done)),
            }
        }
        std::fs::rename(&part, to).map_err(|e| tf!("No se pudo guardar: {e}", e = e))
    }
}

pub struct Player { player: Retained<AVPlayer>, output: Retained<AVPlayerItemVideoOutput>, length: f64 }

fn dictionary(all: &[(&NSString, Retained<AnyObject>)]) -> Retained<NSDictionary<NSString, AnyObject>> {
    let (keys, values): (Vec<&NSString>, Vec<Retained<AnyObject>>) = all.iter().map(|(k, v)| (*k, v.clone())).unzip();
    NSDictionary::from_retained_objects(&keys, &values)
}
fn number(n: u32) -> Retained<AnyObject> { Retained::into_super(Retained::into_super(Retained::into_super(NSNumber::new_u32(n)))) }
/// A Core Video key is a `CFString`, which is an `NSString` too.
fn key(of: &'static objc2_core_foundation::CFString) -> &'static NSString { unsafe { &*(of as *const _ as *const NSString) } }

impl Player {
    /// Plays the cut from its moment `at`. Only from the main thread.
    pub fn new(cut: &Cut, at: f64) -> Option<Player> { Player::sized(cut, at, SHOWN) }
    /// With pictures up to `most` at their longest side, for what is seen larger than the canvas.
    pub fn sized(cut: &Cut, at: f64, most: f64) -> Option<Player> {
        let mtm = MainThreadMarker::new()?;
        let (w, h) = preview(cut.frame, most);
        let attributes = dictionary(&unsafe { [(key(kCVPixelBufferPixelFormatTypeKey), number(kCVPixelFormatType_32BGRA)), (key(kCVPixelBufferWidthKey), number(w)), (key(kCVPixelBufferHeightKey), number(h))] });
        let player = unsafe {
            let item = AVPlayerItem::playerItemWithAsset(&cut.film, mtm);
            item.setVideoComposition(Some(&cut.video));
            item.setAudioMix(Some(&cut.sound));
            let output = AVPlayerItemVideoOutput::initWithPixelBufferAttributes(AVPlayerItemVideoOutput::alloc(), Some(&attributes));
            item.addOutput(&output);
            let player = AVPlayer::playerWithPlayerItem(Some(&item), mtm);
            Player { player, output, length: cut.length }
        };
        player.seek(at);
        Some(player)
    }
    pub fn play(&self) { unsafe { self.player.play() } }
    pub fn mute(&self, on: bool) { unsafe { self.player.setMuted(on) } }
    pub fn pause(&self) { unsafe { self.player.pause() } }
    pub fn playing(&self) -> bool { unsafe { self.player.timeControlStatus() != AVPlayerTimeControlStatus::Paused } }
    pub fn seek(&self, to: f64) { unsafe { self.player.seekToTime_toleranceBefore_toleranceAfter(time(to), kCMTimeZero, kCMTimeZero) } }
    pub fn time(&self) -> f64 { seconds(unsafe { self.player.currentTime() }).min(self.length) }
    /// The picture of now, when there is one that was not given yet.
    pub fn frame(&self) -> Option<Frame> {
        let at = unsafe { self.player.currentTime() };
        if !unsafe { self.output.hasNewPixelBufferForItemTime(at) } { return None; }
        let buffer: CFRetained<CVPixelBuffer> = unsafe { self.output.copyPixelBufferForItemTime_itemTimeForDisplay(at, ptr::null_mut()) }?.into();
        unsafe {
            CVPixelBufferLockBaseAddress(&buffer, CVPixelBufferLockFlags::ReadOnly);
            let (w, h, row) = (CVPixelBufferGetWidth(&buffer), CVPixelBufferGetHeight(&buffer), CVPixelBufferGetBytesPerRow(&buffer));
            let base = CVPixelBufferGetBaseAddress(&buffer) as *const u8;
            let bgra = (!base.is_null()).then(|| {
                let mut all = Vec::with_capacity(w * h * 4);
                for y in 0..h { all.extend_from_slice(std::slice::from_raw_parts(base.add(y * row), w * 4)); }
                all
            });
            CVPixelBufferUnlockBaseAddress(&buffer, CVPixelBufferLockFlags::ReadOnly);
            bgra.map(|bgra| Frame { width: w as u32, height: h as u32, bgra })
        }
    }
}
impl Drop for Player { fn drop(&mut self) { self.pause(); unsafe { self.player.replaceCurrentItemWithPlayerItem(None) } } }

/// A CGImage as pixels of ours.
fn pixels(image: &CGImage) -> Option<Frame> {
    let (w, h) = (CGImage::width(Some(image)), CGImage::height(Some(image)));
    let mut bgra = vec![0u8; w * h * 4];
    let space = CGColorSpace::new_device_rgb()?;
    let info = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
    let context = unsafe { CGBitmapContextCreate(bgra.as_mut_ptr().cast(), w, h, 8, w * 4, Some(&space), info) }?;
    CGContext::draw_image(Some(&context), CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: w as f64, height: h as f64 } }, Some(image));
    Some(Frame { width: w as u32, height: h as u32, bgra })
}
/// The pictures of a clip at those moments, for its strip in the timeline.
pub fn frames(path: &Path, still: bool, times: &[f64]) -> Vec<Frame> {
    if still { return picture(path, 320).into_iter().collect(); }
    at(path, times, 220.0, 160.0)
}
/// The pictures of a film at those moments, no bigger than that.
pub(super) fn at(path: &Path, times: &[f64], width: f64, height: f64) -> Vec<Frame> {
    unsafe {
        let maker = AVAssetImageGenerator::assetImageGeneratorWithAsset(&asset(path));
        maker.setAppliesPreferredTrackTransform(true);
        maker.setMaximumSize(CGSize { width, height });
        maker.setRequestedTimeToleranceBefore(CMTime::new(1, 4));
        maker.setRequestedTimeToleranceAfter(CMTime::new(1, 4));
        #[allow(deprecated)]
        times.iter().filter_map(|at| maker.copyCGImageAtTime_actualTime_error(time(*at), ptr::null_mut()).ok().and_then(|image| pixels(&image))).collect()
    }
}

/// One second of video with a picture, kept while the app runs.
fn still(path: &Path) -> Result<std::path::PathBuf, String> {
    let stamp = std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    let folder = std::env::temp_dir().join("bruh-fijas");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let out = folder.join(format!("{}-{stamp}.mp4", path.file_stem().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()));
    if out.exists() { return Ok(out); }
    let fail = || unread(path);
    let image = picture(path, 1920).ok_or_else(fail)?;
    let (w, h) = (image.width as usize / 2 * 2, image.height as usize / 2 * 2);
    let part = folder.join(format!("{}.mp4", bruh_core::model::id()));
    unsafe {
        let writer = AVAssetWriter::assetWriterWithURL_fileType_error(&url(&part), AVFileTypeMPEG4.ok_or_else(fail)?).map_err(|_| fail())?;
        let settings = dictionary(&[
            (AVVideoCodecKey.ok_or_else(fail)?, Retained::into_super(Retained::into_super(NSString::from_str(&AVVideoCodecTypeH264.ok_or_else(fail)?.to_string())))),
            (AVVideoWidthKey.ok_or_else(fail)?, number(w as u32)), (AVVideoHeightKey.ok_or_else(fail)?, number(h as u32))]);
        let input = AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings(AVMediaTypeVideo.ok_or_else(fail)?, Some(&settings));
        let adaptor = AVAssetWriterInputPixelBufferAdaptor::assetWriterInputPixelBufferAdaptorWithAssetWriterInput_sourcePixelBufferAttributes(&input, None);
        writer.addInput(&input);
        if !writer.startWriting() { return Err(fail()); }
        writer.startSessionAtSourceTime(kCMTimeZero);
        let mut made: *mut CVPixelBuffer = ptr::null_mut();
        CVPixelBufferCreate(None, w, h, kCVPixelFormatType_32BGRA, None, ptr::NonNull::from(&mut made));
        let buffer = CFRetained::from_raw(ptr::NonNull::new(made).ok_or_else(fail)?);
        CVPixelBufferLockBaseAddress(&buffer, CVPixelBufferLockFlags(0));
        let (row, base) = (CVPixelBufferGetBytesPerRow(&buffer), CVPixelBufferGetBaseAddress(&buffer) as *mut u8);
        for y in 0..h { ptr::copy_nonoverlapping(image.bgra.as_ptr().add(y * image.width as usize * 4), base.add(y * row), w * 4); }
        CVPixelBufferUnlockBaseAddress(&buffer, CVPixelBufferLockFlags(0));
        for n in 0..30 {
            while !input.isReadyForMoreMediaData() { std::thread::sleep(Duration::from_millis(4)); }
            adaptor.appendPixelBuffer_withPresentationTime(&buffer, CMTime::new(n, 30));
        }
        input.markAsFinished();
        writer.endSessionAtSourceTime(CMTime::new(30, 30));
        #[allow(deprecated)]
        if !writer.finishWriting() { return Err(fail()); }
    }
    std::fs::rename(&part, &out).map_err(|_| fail())?;
    Ok(out)
}
