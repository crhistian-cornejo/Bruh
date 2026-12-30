//! The windows that there are, whose they are, and what can be seen in them.
use crate::platform::{App, Picture, Place, Point, Rect, Spot, Stuck, Win};
use std::ffi::c_void;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits,
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ReleaseDC, SelectObject,
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, GA_ROOT, GW_OWNER, GWL_EXSTYLE, GetAncestor, GetClassNameW, GetForegroundWindow, GetWindow, GetWindowLongW,
    GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow, IsIconic, IsWindow, IsWindowVisible, IsZoomed, SW_MAXIMIZE,
    SW_MINIMIZE, SW_RESTORE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, ShowWindow, WS_EX_TOOLWINDOW, WindowFromPoint,
};
use windows::core::{BOOL, PCWSTR, w};

pub fn hwnd(number: u64) -> HWND {
    HWND(number as usize as *mut c_void)
}
pub fn number(window: HWND) -> u64 {
    window.0 as usize as u64
}
pub fn plain(rect: RECT) -> Rect {
    Rect::new(f64::from(rect.left), f64::from(rect.top), f64::from(rect.right - rect.left), f64::from(rect.bottom - rect.top))
}
/// Asked to the system and not to the app, so one that is stuck does not hold this.
pub fn title(window: HWND) -> String {
    let mut text = [0u16; 512];
    let size = unsafe { GetWindowTextW(window, &mut text) };
    String::from_utf16_lossy(&text[..size.max(0) as usize])
}
fn class(window: HWND) -> String {
    let mut text = [0u16; 128];
    let size = unsafe { GetClassNameW(window, &mut text) };
    String::from_utf16_lossy(&text[..size.max(0) as usize])
}
/// The app of a window. Those of the store live inside a frame of the system, and theirs is the one inside.
pub fn pid(window: HWND) -> u32 {
    let of = |window| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
        pid
    };
    if class(window) == "ApplicationFrameWindow"
        && let Ok(inside) = unsafe { FindWindowExW(Some(window), None, w!("Windows.UI.Core.CoreWindow"), PCWSTR::null()) }
    {
        return of(inside);
    }
    of(window)
}
/// Without the shadow around it, which the system counts as part of the window.
pub fn rect(window: HWND) -> Option<Rect> {
    let mut rect = RECT::default();
    // SAFETY: the place has the size that is said.
    unsafe {
        if IsIconic(window).as_bool() {
            return None;
        }
        DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut rect).cast(), size_of::<RECT>() as u32)
            .or_else(|_| GetWindowRect(window, &mut rect))
            .ok()?;
    }
    Some(plain(rect)).filter(|r| r.w > 1.0 && r.h > 1.0)
}
/// The ones that are really on the screen: an app of the store that sleeps keeps a window that nobody sees.
fn seen(window: HWND) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: the place has the size that is said.
    unsafe {
        IsWindowVisible(window).as_bool() && (DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4).is_err() || cloaked == 0)
    }
}
/// From the front to the back.
fn all() -> Vec<HWND> {
    unsafe extern "system" fn add(window: HWND, list: LPARAM) -> BOOL {
        // SAFETY: it is the list below, which waits for this to end.
        unsafe { (*(list.0 as *mut Vec<HWND>)).push(window) };
        true.into()
    }
    let mut list: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(add), LPARAM((&raw mut list) as isize)) };
    list.retain(|w| seen(*w));
    list
}
/// The window of an app, and not a menu, a dialog or a piece of the desktop.
fn proper(window: HWND) -> bool {
    let (owned, tool) =
        unsafe { (GetWindow(window, GW_OWNER).is_ok_and(|o| !o.is_invalid()), GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0) };
    !owned
        && !tool
        && !title(window).is_empty()
        && !["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&class(window).as_str())
}
pub fn proper_ones() -> Vec<HWND> {
    all().into_iter().filter(|w| proper(*w)).collect()
}
pub fn front() -> Option<HWND> {
    let window = unsafe { GetForegroundWindow() };
    Some(unsafe { GetAncestor(window, GA_ROOT) }).filter(|w| !w.is_invalid())
}
/// Its window in front, a dialog too, or the last one that was.
pub fn window(app: &App) -> Option<HWND> {
    let kept = hwnd(app.handle);
    front()
        .filter(|w| pid(*w) == app.pid)
        .or_else(|| (app.handle != 0 && unsafe { IsWindow(Some(kept)).as_bool() } && seen(kept) && pid(kept) == app.pid).then_some(kept))
        .or_else(|| proper_ones().into_iter().find(|w| pid(*w) == app.pid))
}
/// Menus and lists that are open. Here they are windows of their own, over the one they belong to.
pub fn popups(app: &App, main: HWND) -> Vec<HWND> {
    all()
        .into_iter()
        .take_while(|w| *w != main)
        .filter(|w| pid(*w) == app.pid && (class(*w) == "#32768" || unsafe { GetWindow(*w, GW_OWNER) }.is_ok_and(|o| o == main)))
        .take(6)
        .collect()
}
pub fn shown(app: &App) -> Option<Win> {
    let window = window(app)?;
    Some(Win { title: title(window), rect: rect(window)?, number: number(window), node: None })
}
/// The app that would get a click there. The windows of Bruh that let the mouse through do not count.
pub fn owner(at: Point, ghosts: &[u64]) -> Option<u32> {
    let point = POINT { x: at.x.round() as i32, y: at.y.round() as i32 };
    let top = unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) };
    if top.is_invalid() {
        return None;
    }
    if !ghosts.contains(&number(top)) {
        return Some(pid(top));
    }
    all().into_iter().filter(|w| !ghosts.contains(&number(*w))).find(|w| rect(*w).is_some_and(|r| r.has(at))).map(pid)
}

/// The window draws itself for this, so what covers it does not appear.
pub fn shoot(window: &Win, limit: usize) -> Option<Picture> {
    let (target, frame) = (hwnd(window.number), rect(hwnd(window.number))?);
    let mut whole = RECT::default();
    // SAFETY: everything that is made here is let go here, and the room has the size of the picture.
    let (width, height, bytes) = unsafe {
        // One that is stuck would never draw.
        if IsHungAppWindow(target).as_bool() {
            return None;
        }
        GetWindowRect(target, &mut whole).ok()?;
        let (width, height) = (whole.right - whole.left, whole.bottom - whole.top);
        if width <= 0 || height <= 0 {
            return None;
        }
        let screen = GetDC(None);
        let (paper, sheet) = (CreateCompatibleDC(Some(screen)), CreateCompatibleBitmap(screen, width, height));
        let before = SelectObject(paper, sheet.into());
        // 2: also what the graphics card draws, as in browsers.
        let drawn = PrintWindow(target, paper, PRINT_WINDOW_FLAGS(2)).as_bool();
        SelectObject(paper, before);
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut facts = BITMAPINFO { bmiHeader: header, ..Default::default() };
        let mut bytes = vec![0u8; width as usize * height as usize * 4];
        let lines = GetDIBits(paper, sheet, 0, height as u32, Some(bytes.as_mut_ptr().cast()), &mut facts, DIB_RGB_COLORS);
        let _ = DeleteObject(sheet.into());
        let _ = DeleteDC(paper);
        ReleaseDC(None, screen);
        if !drawn || lines != height {
            return None;
        }
        (width as usize, height as usize, bytes)
    };
    // Without the shadow.
    let (left, top) = ((frame.x as i32 - whole.left).max(0) as usize, (frame.y as i32 - whole.top).max(0) as usize);
    let (wide, high) = ((frame.w as usize).min(width.saturating_sub(left)), (frame.h as usize).min(height.saturating_sub(top)));
    let mut cut = Vec::with_capacity(wide * high * 4);
    for row in top..top + high {
        cut.extend_from_slice(&bytes[(row * width + left) * 4..(row * width + left + wide) * 4]);
    }
    // An app that does not want to be seen gives black, and that is not a picture of it.
    if cut.chunks_exact(4).all(|p| p[..3] == [0, 0, 0]) {
        return None;
    }
    cut.chunks_exact_mut(4).for_each(|p| p[3] = 255);
    Some(Picture { width: wide, height: high, bytes: cut }.fitted(limit))
}
/// Every line that can be read, with the place of each word. It is read in the languages that the user has in Windows.
/// `None` if it could not look, as when none of them can be read.
pub fn words(picture: &Picture, place: Rect) -> Option<Vec<Spot>> {
    let read = || -> windows::core::Result<Vec<Spot>> {
        let small = picture.fitted(OcrEngine::MaxImageDimension()? as usize);
        let (across, down) = (place.w / small.width as f64, place.h / small.height as f64);
        let buffer = CryptographicBuffer::CreateFromByteArray(&small.bytes)?;
        let image = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
            &buffer,
            BitmapPixelFormat::Bgra8,
            small.width as i32,
            small.height as i32,
            BitmapAlphaMode::Premultiplied,
        )?;
        let said = OcrEngine::TryCreateFromUserProfileLanguages()?.RecognizeAsync(&image)?.join()?;
        let mut found = Vec::new();
        for line in said.Lines()? {
            let mut words = Vec::new();
            for word in line.Words()? {
                let r = word.BoundingRect()?;
                let at = Rect::new(
                    place.x + f64::from(r.X) * across,
                    place.y + f64::from(r.Y) * down,
                    f64::from(r.Width) * across,
                    f64::from(r.Height) * down,
                );
                words.push((word.Text()?.to_string(), at));
            }
            let Some(rect) = words.iter().map(|w| w.1).reduce(|a, b| a.with(&b)) else { continue };
            found.push(Spot { label: line.Text()?.to_string(), rect, words, ..Spot::default() });
        }
        Ok(found)
    };
    read().ok()
}

pub fn place(app: &App, place: Place) -> Result<(), Stuck> {
    let window = window(app).ok_or(Stuck::Lost)?;
    // SAFETY: the system answers false or an error for a window that went away.
    unsafe {
        // An app that is stuck would hold whoever moves its window.
        if IsHungAppWindow(window).as_bool() {
            return Err(Stuck::Move);
        }
        match place {
            Place::Minimized => {
                let _ = ShowWindow(window, SW_MINIMIZE);
                return if IsIconic(window).as_bool() { Ok(()) } else { Err(Stuck::Minimize) };
            }
            Place::Full => {
                let _ = ShowWindow(window, SW_MAXIMIZE);
                return if IsZoomed(window).as_bool() { Ok(()) } else { Err(Stuck::Size) };
            }
            _ => {}
        }
        if IsZoomed(window).as_bool() || IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }
        let mut screen = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let mut whole = RECT::default();
        if !GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut screen).as_bool() {
            return Err(Stuck::Lost);
        }
        GetWindowRect(window, &mut whole).map_err(|_| Stuck::Lost)?;
        let (free, now, whole) = (plain(screen.rcWork), rect(window).ok_or(Stuck::Lost)?, plain(whole));
        let half = free.w / 2.0;
        let to = match place {
            Place::Left => Rect::new(free.x, free.y, half, free.h),
            Place::Right => Rect::new(free.x + half, free.y, half, free.h),
            _ => Rect::new(free.middle().x - now.w / 2.0, free.middle().y - now.h / 2.0, now.w, now.h),
        };
        // The system counts the shadow, so it is given back what is around.
        let (x, y) = (to.x - (now.x - whole.x), to.y - (now.y - whole.y));
        let (w, h) = (to.w + whole.w - now.w, to.h + whole.h - now.h);
        let still = if place == Place::Center { SWP_NOSIZE } else { Default::default() };
        SetWindowPos(window, None, x as i32, y as i32, w as i32, h as i32, SWP_NOZORDER | SWP_NOACTIVATE | still).map_err(|_| Stuck::Move)
    }
}
