//! The picture of a window, and the words written in it.
use crate::platform::{Picture, Point, Rect, Spot, Win};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AnyThread, ClassType};
use objc2_core_foundation::{CFData, CFRetained};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapInfo, CGColorRenderingIntent, CGColorSpace, CGContext, CGDataProvider, CGImage, CGImageAlphaInfo,
    CGImageByteOrderInfo, CGInterpolationQuality, CGWindowListCopyWindowInfo, CGWindowListOption,
};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSNumber, NSRange, NSString, ns_string};
use objc2_screen_capture_kit::{SCContentFilter, SCScreenshotManager, SCShareableContent, SCStreamConfiguration, SCWindow};
use objc2_vision::{VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel};
use std::sync::{Mutex, mpsc};
use std::time::Duration;

/// A window as the system lists it, from front to back.
pub struct Listed {
    pub number: u64,
    pub pid: u32,
    pub layer: i64,
    pub alpha: f64,
    pub title: String,
    pub rect: Rect,
}
pub fn windows(desktop: bool) -> Vec<Listed> {
    let option =
        CGWindowListOption::OptionOnScreenOnly | if desktop { CGWindowListOption::empty() } else { CGWindowListOption::ExcludeDesktopElements };
    let Some(list) = CGWindowListCopyWindowInfo(option, 0) else { return Vec::new() };
    // SAFETY: an array and a dictionary are the same thing in both frameworks, and this list always holds dictionaries with names.
    let list: Retained<NSArray<NSDictionary<NSString, AnyObject>>> =
        unsafe { Retained::from_raw(CFRetained::into_raw(list).as_ptr().cast()) }.expect("it is not null");
    let number = |row: &NSDictionary<NSString, AnyObject>, name: &NSString| {
        row.objectForKey(name).and_then(|v| v.downcast::<NSNumber>().ok()).map(|n| n.as_f64())
    };
    list.iter()
        .filter_map(|row| {
            let place = row.objectForKey(ns_string!("kCGWindowBounds"))?.downcast::<NSDictionary>().ok()?;
            // SAFETY: the keys of this one are texts too.
            let place: Retained<NSDictionary<NSString, AnyObject>> = unsafe { Retained::cast_unchecked(place) };
            let side = |name: &NSString| number(&place, name).unwrap_or(0.0);
            Some(Listed {
                number: number(&row, ns_string!("kCGWindowNumber"))? as u64,
                pid: number(&row, ns_string!("kCGWindowOwnerPID"))? as u32,
                layer: number(&row, ns_string!("kCGWindowLayer")).unwrap_or(0.0) as i64,
                alpha: number(&row, ns_string!("kCGWindowAlpha")).unwrap_or(1.0),
                title: row
                    .objectForKey(ns_string!("kCGWindowName"))
                    .and_then(|v| v.downcast::<NSString>().ok())
                    .map(|t| t.to_string())
                    .unwrap_or_default(),
                rect: Rect::new(side(ns_string!("X")), side(ns_string!("Y")), side(ns_string!("Width")), side(ns_string!("Height"))),
            })
        })
        .collect()
}
/// The one of that app that is in front, without its small panels.
pub fn shown(pid: u32) -> Option<Win> {
    windows(false).into_iter().find(|w| w.pid == pid && w.layer == 0 && w.rect.w > 240.0 && w.rect.h > 160.0).map(|w| Win {
        title: w.title,
        rect: w.rect,
        number: w.number,
        node: None,
    })
}
/// The app whose window would receive a click there. `ghosts` are windows of Bruh that let the mouse through.
pub fn owner(at: Point, ghosts: &[u64]) -> Option<u32> {
    windows(false).into_iter().find(|w| w.rect.has(at) && w.alpha > 0.05 && !ghosts.contains(&w.number)).map(|w| w.pid)
}

/// Something of the system that is only passed from one thread to another, never used in two.
struct Carried<T>(T);
unsafe impl<T> Send for Carried<T> {}

fn listed(number: u64) -> Option<Retained<SCWindow>> {
    let (tell, heard) = mpsc::channel();
    let block = RcBlock::new(move |content: *mut SCShareableContent, _: *mut NSError| {
        // SAFETY: the system gives a list that lives while this runs, or nothing.
        let window = unsafe { content.as_ref() }.and_then(|c| unsafe { c.windows() }.iter().find(|w| u64::from(unsafe { w.windowID() }) == number));
        let _ = tell.send(window.map(Carried));
    });
    unsafe { SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(true, true, &block) };
    heard.recv_timeout(Duration::from_secs(6)).ok().flatten().map(|w| w.0)
}
/// The list of the system takes as long as the picture, so the window of the last look is kept. If it is of no use any more, it is asked for again.
pub fn shoot(window: &Win, limit: usize) -> Option<Picture> {
    static LAST: Mutex<Option<(u64, Carried<Retained<SCWindow>>)>> = Mutex::new(None);
    let kept = LAST.lock().unwrap().as_ref().filter(|l| l.0 == window.number).map(|l| l.1.0.clone());
    if let Some(picture) = kept.and_then(|target| take(&target, window, limit)) {
        return Some(picture);
    }
    let target = listed(window.number)?;
    let picture = take(&target, window, limit);
    *LAST.lock().unwrap() = picture.is_some().then(|| (window.number, Carried(target)));
    picture
}
fn take(target: &SCWindow, window: &Win, limit: usize) -> Option<Picture> {
    let scale = (limit as f64 / window.rect.w.max(window.rect.h)).min(2.0);
    let (tell, heard) = mpsc::channel();
    // SAFETY: plain messages to objects made here, and the block owns what it uses.
    unsafe {
        let filter = SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), target);
        let setup = SCStreamConfiguration::new();
        setup.setWidth((window.rect.w * scale) as usize);
        setup.setHeight((window.rect.h * scale) as usize);
        setup.setShowsCursor(false);
        let block = RcBlock::new(move |image: *mut CGImage, _: *mut NSError| {
            let _ = tell.send(image.as_ref().and_then(pixels));
        });
        SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(&filter, &setup, Some(&block));
    }
    heard.recv_timeout(Duration::from_secs(6)).ok().flatten()
}
/// Drawn on a page of our own, so that the order of the colours is always the same.
fn pixels(image: &CGImage) -> Option<Picture> {
    let (width, height) = (CGImage::width(Some(image)), CGImage::height(Some(image)));
    let mut bytes = vec![0u8; width * height * 4];
    let space = CGColorSpace::new_device_rgb()?;
    let order = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
    // SAFETY: the page has exactly the size that is said here and lives longer than the pencil.
    let page = unsafe { CGBitmapContextCreate(bytes.as_mut_ptr().cast(), width, height, 8, width * 4, Some(&space), order) }?;
    CGContext::set_interpolation_quality(Some(&page), CGInterpolationQuality::None);
    CGContext::draw_image(Some(&page), CGRect { origin: CGPoint::ZERO, size: CGSize { width: width as f64, height: height as f64 } }, Some(image));
    drop(page);
    Some(Picture { width, height, bytes })
}
fn image(picture: &Picture) -> Option<CFRetained<CGImage>> {
    let data = CFData::from_bytes(&picture.bytes);
    let (space, from) = (CGColorSpace::new_device_rgb()?, CGDataProvider::with_cf_data(Some(&data))?);
    let info = CGBitmapInfo(CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0);
    // SAFETY: the sizes are the ones of the bytes, which the picture keeps.
    unsafe {
        CGImage::new(
            picture.width,
            picture.height,
            8,
            32,
            picture.width * 4,
            Some(&space),
            info,
            Some(&from),
            std::ptr::null(),
            false,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    }
}
/// The lines written in a picture and where they are on the screen, with the place of each word. `None` if Vision could not look: the first
/// time it prepares what it reads with, and that may fail.
pub fn words(picture: &Picture, place: Rect) -> Option<Vec<Spot>> {
    if picture.bytes.len() < picture.width * picture.height * 4 {
        return None;
    }
    let image = image(picture)?;
    let on = |b: CGRect| {
        Rect::new(
            place.x + b.origin.x * place.w,
            place.y + (1.0 - b.origin.y - b.size.height) * place.h,
            b.size.width * place.w,
            b.size.height * place.h,
        )
    };
    let request = VNRecognizeTextRequest::new();
    // Chinese goes first: Vision reads Latin letters with it too, and not the other way round.
    let (spanish, english) = (ns_string!("es-ES"), ns_string!("en-US"));
    let languages = if bruh_lang::now() == bruh_lang::Lang::Zh { vec![ns_string!("zh-Hans"), spanish, english] } else { vec![spanish, english] };
    request.setRecognitionLanguages(&NSArray::from_slice(&languages));
    request.setUsesLanguageCorrection(false);
    request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
    // SAFETY: no options are given, so none can be of a wrong kind.
    let reader = unsafe { VNImageRequestHandler::initWithCGImage_options(VNImageRequestHandler::alloc(), &image, &NSDictionary::new()) };
    let asked: &VNRequest = request.as_super().as_super();
    if reader.performRequests_error(&NSArray::from_slice(&[asked])).is_err() {
        return None;
    }
    let lines = request.results()?;
    let read = lines
        .iter()
        .filter_map(|line| {
            let text = line.topCandidates(1).firstObject()?;
            let label = text.string().to_string();
            if label.is_empty() {
                return None;
            }
            let (mut at, mut words) = (0, Vec::new());
            for word in label.split(' ') {
                let long = word.encode_utf16().count();
                // SAFETY: the range is counted over the same text.
                if long > 0
                    && let Ok(found) = unsafe { text.boundingBoxForRange_error(NSRange::new(at, long)) }
                {
                    words.push((word.to_owned(), on(unsafe { found.boundingBox() })));
                }
                at += long + 1;
            }
            Some(Spot { label, rect: on(unsafe { line.boundingBox() }), words, ..Spot::default() })
        })
        .collect();
    Some(read)
}
