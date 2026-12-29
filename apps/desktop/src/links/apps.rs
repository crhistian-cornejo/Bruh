//! The icon of an app installed here (`ConnectorIcon.appImage`): by its name, as `Library.apps` lists them. All of it is
//! read away from the window, once. Windows has no list as simple, so there the symbol stands.
use gpui::{App, Image};
#[cfg(target_os = "macos")]
use gpui::AppContext;
use std::sync::Arc;

#[cfg(target_os = "macos")]
pub fn installed(key: &str, cx: &mut App) -> Option<Arc<Image>> {
    use std::{collections::HashMap, sync::{LazyLock, Mutex}};
    static ICONS: LazyLock<Mutex<HashMap<String, Option<Arc<Image>>>>> = LazyLock::new(Default::default);
    if let Some(known) = ICONS.lock().unwrap().get(key) { return known.clone(); }
    ICONS.lock().unwrap().insert(key.to_owned(), None);
    let wanted = key.to_owned();
    let read = cx.background_spawn(async move { mac::index().get(&wanted).and_then(|path| mac::icon(path, 64)) });
    let key = key.to_owned();
    cx.spawn(async move |cx| {
        let Some(png) = read.await else { return };
        ICONS.lock().unwrap().insert(key, Some(Arc::new(Image::from_bytes(gpui::ImageFormat::Png, png))));
        let _ = cx.update(|cx| cx.refresh_windows());
    }).detach();
    None
}
/// The same icon as a PNG, read here and now, for the phone: never from the thread that draws.
pub fn picture(key: &str) -> Option<Vec<u8>> {
    #[cfg(target_os = "macos")]
    return mac::index().get(key).and_then(|path| mac::icon(path, 128));
    #[cfg(not(target_os = "macos"))]
    { let _ = key; None }
}
#[cfg(not(target_os = "macos"))]
pub fn installed(_: &str, _: &mut App) -> Option<Arc<Image>> { None }

#[cfg(target_os = "macos")]
mod mac {
    use objc2::{class, msg_send, rc::autoreleasepool, runtime::AnyObject};
    use std::{collections::HashMap, ffi::{CStr, CString}, path::PathBuf, sync::OnceLock};

    /// Name in small letters to the app, and the few known by another name.
    pub fn index() -> &'static HashMap<String, PathBuf> {
        static APPS: OnceLock<HashMap<String, PathBuf>> = OnceLock::new();
        APPS.get_or_init(|| {
            let home = std::env::home_dir().unwrap_or_default().join("Applications");
            let folders = ["/Applications", "/Applications/Utilities", "/System/Applications", "/System/Applications/Utilities", "/System/Library/CoreServices"];
            let mut apps = HashMap::new();
            for folder in folders.iter().map(PathBuf::from).chain([home]) {
                let core = folder.ends_with("CoreServices");
                for path in std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|e| e.path()) {
                    let Some(name) = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".app")) else { continue };
                    if name.starts_with('.') || name == "Bruh" || (core && name != "Finder") { continue; }
                    apps.insert(name.to_lowercase(), path);
                }
            }
            for (key, bundle) in [("terminal", "com.apple.Terminal"), ("finder", "com.apple.finder"), ("archivos", "com.apple.finder"), ("vista previa", "com.apple.Preview"), ("chrome", "com.google.Chrome"), ("spotify", "com.spotify.client")] {
                if let Some(path) = bundled(bundle) { apps.insert(key.to_owned(), path); }
            }
            apps
        })
    }
    fn bundled(id: &str) -> Option<PathBuf> {
        let id = CString::new(id).ok()?;
        // SAFETY: AppKit answers these from any thread; the objects live only inside the pool.
        autoreleasepool(|_| unsafe {
            let text: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: id.as_ptr()];
            let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
            let url: *mut AnyObject = msg_send![workspace, URLForApplicationWithBundleIdentifier: text];
            if url.is_null() { return None; }
            let path: *mut AnyObject = msg_send![url, path];
            let raw: *const std::ffi::c_char = msg_send![path, UTF8String];
            (!raw.is_null()).then(|| PathBuf::from(CStr::from_ptr(raw).to_string_lossy().into_owned()))
        })
    }
    /// The smallest picture of its icon with at least `least` pixels a side, or the largest there is, as a PNG.
    pub fn icon(path: &std::path::Path, least: isize) -> Option<Vec<u8>> {
        let path = CString::new(path.to_str()?).ok()?;
        // SAFETY: AppKit makes these objects for any thread; all of them live only inside the pool.
        autoreleasepool(|_| unsafe {
            let text: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: path.as_ptr()];
            let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
            let image: *mut AnyObject = msg_send![workspace, iconForFile: text];
            let data: *mut AnyObject = msg_send![image, TIFFRepresentation];
            if data.is_null() { return None; }
            let all: *mut AnyObject = msg_send![class!(NSBitmapImageRep), imageRepsWithData: data];
            let count: usize = msg_send![all, count];
            let mut best: Option<(isize, *mut AnyObject)> = None;
            for i in 0..count {
                let rep: *mut AnyObject = msg_send![all, objectAtIndex: i];
                let wide: isize = msg_send![rep, pixelsWide];
                if best.is_none_or(|(w, _)| if w < least { wide > w } else { wide >= least && wide < w }) { best = Some((wide, rep)); }
            }
            let none: *mut AnyObject = msg_send![class!(NSDictionary), dictionary];
            let png: *mut AnyObject = msg_send![best?.1, representationUsingType: 4usize, properties: none];
            if png.is_null() { return None; }
            let bytes: *const std::ffi::c_void = msg_send![png, bytes];
            let length: usize = msg_send![png, length];
            Some(std::slice::from_raw_parts(bytes.cast::<u8>(), length).to_vec())
        })
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    #[test]
    fn the_apps_of_the_system_are_found() {
        for name in ["terminal", "finder", "archivos", "calculator"] { assert!(super::mac::index().contains_key(name), "{name}"); }
        assert!(super::mac::icon(&super::mac::index()["calculator"], 64).is_some_and(|png| png.starts_with(b"\x89PNG")));
    }
}
