//! Windows. It has no permissions to ask for: any app may look at the others and press in them, except in those of the administrator.
mod eye;
mod hand;
mod tree;

use crate::keys::{Chord, Key};
use crate::platform::{App, Copied, Facts, Grant, Input, Installed, Node, Page, Picture, Place, Platform, Point, Rect, Spot, Stuck, Win as Window};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::ffi::{OsStr, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, PROPERTYKEY, WPARAM};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenIntegrityLevel,
};
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetFileVersionInfoSizeW, GetFileVersionInfoW, GetVolumeInformationW, VS_FIXEDFILEINFO, VerQueryValueW,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, OpenProcess, OpenProcessToken, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Shell::{
    ASSOCF_IS_PROTOCOL, ASSOCSTR_EXECUTABLE, AssocQueryStringW, BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItem2,
    KF_FLAG_DEFAULT, SHGetKnownFolderItem, SHOpenFolderAndSelectItems, SHParseDisplayName, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_MESSAGE, IsIconic, IsWindow, PostMessageW, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindowAsync,
    WM_CLOSE,
};
use windows::core::{GUID, HSTRING, Interface, PCWSTR, PWSTR, w};

/// The same names as on the Mac. The ones with no page of their own go to the nearest.
pub const PANES: [(&str, &str); 22] = [
    ("general", "about"),
    ("wifi", "network-wifi"),
    ("bluetooth", "bluetooth"),
    ("red", "network-status"),
    ("sonido", "sound"),
    ("pantallas", "display"),
    ("bateria", "powersleep"),
    ("privacidad", "privacy"),
    ("notificaciones", "notifications"),
    ("apariencia", "personalization"),
    ("teclado", "typing"),
    ("trackpad", "devices-touchpad"),
    ("raton", "mousetouchpad"),
    ("actualizaciones", "windowsupdate"),
    ("escritorio", "taskbar"),
    ("accesibilidad", "easeofaccess"),
    ("inicio", "startupapps"),
    ("concentracion", "quiethours"),
    ("almacenamiento", "storagesense"),
    ("impresoras", "printers"),
    ("compartir", "crossdevice"),
    ("fecha", "dateandtime"),
];
const BROWSERS: [&str; 17] = [
    "chrome.exe",
    "msedge.exe",
    "firefox.exe",
    "brave.exe",
    "vivaldi.exe",
    "opera.exe",
    "opera_gx.exe",
    "arc.exe",
    "dia.exe",
    "comet.exe",
    "chromium.exe",
    "zen.exe",
    "librewolf.exe",
    "waterfox.exe",
    "duckduckgo.exe",
    "tor.exe",
    "floorp.exe",
];
const APPS: &str = "shell:AppsFolder\\";

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}
/// A text of the system that is let go after it is copied.
fn taken(text: PWSTR) -> String {
    // SAFETY: it is ours, and ends in zero.
    unsafe {
        let copy = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0.cast()));
        copy
    }
}
/// The things of the desktop want a thread that is made for them.
fn shell<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let run = move || {
        let begun = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
        let done = work();
        if begun {
            unsafe { CoUninitialize() };
        }
        done
    };
    std::thread::spawn(run).join().ok()
}
/// Opens a file, an address or a program, as if it had been opened from the desktop.
fn open(what: impl AsRef<OsStr>, arguments: Option<&str>) -> bool {
    let (what, arguments) = (wide(what), arguments.map(wide));
    let work = move || {
        let more = arguments.as_ref().map_or(PCWSTR::null(), |a| PCWSTR(a.as_ptr()));
        // SAFETY: the texts live until it answers. Anything above 32 means that it was opened.
        unsafe { ShellExecuteW(None, w!("open"), PCWSTR(what.as_ptr()), more, PCWSTR::null(), SW_SHOWNORMAL).0 as isize > 32 }
    };
    shell(work).unwrap_or(false)
}

struct Process(HANDLE);
impl Process {
    /// With the least that can be asked, which is also given for the ones of the administrator.
    fn open(pid: u32) -> Option<Self> {
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok().map(Self)
    }
    fn path(&self) -> Option<PathBuf> {
        let (mut text, mut size) = (vec![0u16; 2048], 2048);
        unsafe { QueryFullProcessImageNameW(self.0, PROCESS_NAME_FORMAT(0), PWSTR(text.as_mut_ptr()), &mut size) }.ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&text[..size as usize])))
    }
    fn alive(&self) -> bool {
        let mut code = 0;
        // 259 is the one of a program that has not ended.
        unsafe { GetExitCodeProcess(self.0, &mut code) }.is_ok() && code == 259
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
/// How much Windows trusts a program: 0x2000 is a common one, 0x3000 one of the administrator.
fn trust(process: HANDLE) -> Option<u32> {
    let (mut token, mut size) = (HANDLE::default(), 0u32);
    // Eight bytes at a time, because what is read has pointers.
    let mut room = [0u64; 16];
    // SAFETY: the answer fits in the room, and is read only when it was given.
    unsafe {
        OpenProcessToken(process, TOKEN_QUERY, &mut token).ok()?;
        let told = GetTokenInformation(token, TokenIntegrityLevel, Some(room.as_mut_ptr().cast()), size_of_val(&room) as u32, &mut size);
        let _ = CloseHandle(token);
        told.ok()?;
        let sid = (*room.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
        let last = u32::from(*GetSidSubAuthorityCount(sid)).checked_sub(1)?;
        Some(*GetSidSubAuthority(sid, last))
    }
}

/// What a program says about itself: its name for people, and its version.
fn about(path: &Path) -> Option<(String, String)> {
    let file = wide(path);
    let file = PCWSTR(file.as_ptr());
    // SAFETY: the block lives here until everything is copied, and each piece is read with the size that is given.
    unsafe {
        let size = GetFileVersionInfoSizeW(file, None);
        if size == 0 {
            return None;
        }
        let mut block = vec![0u64; size as usize / 8 + 1];
        GetFileVersionInfoW(file, None, size, block.as_mut_ptr().cast()).ok()?;
        let ask = |what: &str| {
            let (mut found, mut size) = (std::ptr::null_mut::<c_void>(), 0u32);
            let what = HSTRING::from(what);
            (VerQueryValueW(block.as_ptr().cast(), &what, &mut found, &mut size).as_bool() && !found.is_null() && size > 0)
                .then_some((found, size as usize))
        };
        let version = ask("\\").filter(|f| f.1 >= size_of::<VS_FIXEDFILEINFO>()).map(|f| {
            let facts = &*f.0.cast::<VS_FIXEDFILEINFO>();
            format!("{}.{}.{}", facts.dwFileVersionMS >> 16, facts.dwFileVersionMS & 0xffff, facts.dwFileVersionLS >> 16)
        });
        let name = ask("\\VarFileInfo\\Translation").filter(|f| f.1 >= 4).and_then(|f| {
            let tongue = std::slice::from_raw_parts(f.0.cast::<u16>(), 2);
            let (text, size) = ask(&format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", tongue[0], tongue[1]))?;
            Some(String::from_utf16_lossy(std::slice::from_raw_parts(text.cast::<u16>(), size)).trim_end_matches('\0').trim().to_owned())
        });
        Some((name.unwrap_or_default(), version.unwrap_or_default()))
    }
}
/// The name for people of a program. It is asked at every look, so it is kept.
fn named(path: &Path) -> String {
    static KEPT: Mutex<Option<HashMap<PathBuf, String>>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    let stem = || path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    kept.get_or_insert_default()
        .entry(path.to_owned())
        .or_insert_with(|| about(path).map(|a| a.0).filter(|n| !n.is_empty() && !n.to_lowercase().ends_with(".exe")).unwrap_or_else(stem))
        .clone()
}
fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}
fn app(window: HWND) -> App {
    let pid = eye::pid(window);
    let path = Process::open(pid).and_then(|p| p.path());
    let name = path.as_deref().map(named).unwrap_or_else(|| eye::title(window));
    App { pid, id: path.as_deref().map(file_name).unwrap_or_default(), name, path, handle: eye::number(window) }
}
/// A number of the registry, or a text.
fn register(root: HKEY, place: &str, name: &str) -> Option<Result<u32, String>> {
    let (place, name) = (HSTRING::from(place), HSTRING::from(name));
    let (mut number, mut text) = (0u32, [0u16; 256]);
    let (mut small, mut large) = (4u32, size_of_val(&text) as u32);
    // SAFETY: each room has the size that is said.
    unsafe {
        if RegGetValueW(root, &place, &name, RRF_RT_REG_DWORD, None, Some((&raw mut number).cast()), Some(&mut small)).is_ok() {
            return Some(Ok(number));
        }
        RegGetValueW(root, &place, &name, RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut large)).is_ok().then(|| {
            let end = text.iter().position(|u| *u == 0).unwrap_or(text.len());
            Err(String::from_utf16_lossy(&text[..end]))
        })
    }
}
fn system() -> String {
    let text = |name: &str| match register(HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", name) {
        Some(Err(text)) => text,
        Some(Ok(number)) => number.to_string(),
        None => String::new(),
    };
    let build = text("CurrentBuild");
    // The registry still says 10 in the 11.
    let number = if build.parse::<u32>().unwrap_or(0) >= 22_000 { 11 } else { 10 };
    format!("Windows {number} {} (compilación {build})", text("DisplayVersion"))
}
/// The sound that goes out, whatever it goes out through.
fn sound<T: Send + 'static>(work: impl FnOnce(&IAudioEndpointVolume) -> windows::core::Result<T> + Send + 'static) -> Option<T> {
    // SAFETY: everything is used in the thread where it was made.
    let run = || unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let volume: IAudioEndpointVolume = all.GetDefaultAudioEndpoint(eRender, eConsole).ok()?.Activate(CLSCTX_ALL, None).ok()?;
        work(&volume).ok()
    };
    shell(run).flatten()
}

/// The clipboard, closed again whatever happens.
struct Board;
impl Board {
    /// Another app may have it for a moment.
    fn open(owner: Option<HWND>) -> Option<Self> {
        (0..10).find_map(|_| unsafe { OpenClipboard(owner) }.map_err(|_| std::thread::sleep(Duration::from_millis(15))).ok()).map(|_| Self)
    }
    fn bytes(&self, format: u32) -> Option<Vec<u8>> {
        // SAFETY: it belongs to the clipboard, which stays open while it is copied.
        unsafe {
            let held = HGLOBAL(GetClipboardData(format).ok()?.0);
            let from = GlobalLock(held);
            if from.is_null() {
                return None;
            }
            let copy = std::slice::from_raw_parts(from.cast::<u8>(), GlobalSize(held)).to_vec();
            let _ = GlobalUnlock(held);
            Some(copy)
        }
    }
}
impl Drop for Board {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}
const TEXT: u32 = 13;

#[derive(Default)]
pub struct Win {
    /// Windows of Bruh that let the mouse through: a click there goes to what is under them.
    ghosts: Mutex<Vec<u64>>,
    installed: Mutex<Option<(Instant, Vec<Installed>)>>,
}
impl Win {
    pub fn new() -> Self {
        // Places are real pixels only for a program that says it understands them. The window has said it already, and then this does nothing.
        let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        Self::default()
    }
}
/// Everything that the start menu shows, those of the store too.
fn installed() -> Vec<Installed> {
    // The program that an entry opens.
    const TARGET: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25), pid: 2 };
    let list = || -> windows::core::Result<Vec<Installed>> {
        let mut found = Vec::new();
        // SAFETY: each thing is asked to what the one before gave, in the same thread.
        unsafe {
            let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
            let all: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            loop {
                let (mut one, mut count) = ([None], 0);
                if all.Next(&mut one, Some(&mut count)).is_err() || count == 0 {
                    break;
                }
                let Some(item) = &one[0] else { break };
                let (Ok(name), Ok(code)) =
                    (item.GetDisplayName(SIGDN_NORMALDISPLAY).map(taken), item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).map(taken))
                else {
                    continue;
                };
                let target = item.cast::<IShellItem2>().and_then(|i| i.GetString(&TARGET)).map(taken).unwrap_or_default();
                let program = Path::new(&target);
                let runs = program.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
                let stem = program.file_stem().map(|s| s.to_string_lossy().into_owned());
                found.push(Installed {
                    id: if runs { file_name(program) } else { code.clone() },
                    name,
                    others: stem.filter(|_| runs).into_iter().collect(),
                    path: format!("{APPS}{code}").into(),
                });
            }
        }
        Ok(found)
    };
    list().unwrap_or_default()
}

impl Platform for Win {
    /// Nothing has to be given: what cannot be touched is said by `barred`.
    fn has(&self, _: Grant) -> bool {
        true
    }

    fn front(&self) -> Option<App> {
        eye::front().map(app)
    }
    fn apps(&self) -> Vec<App> {
        let mut all: Vec<App> = Vec::new();
        for window in eye::proper_ones() {
            let pid = eye::pid(window);
            if pid != std::process::id() && !all.iter().any(|a| a.pid == pid) {
                all.push(app(window));
            }
        }
        all.retain(|a| !a.name.is_empty());
        all
    }
    /// Many stay running without a window. The one that counts is the one that was looked at.
    fn alive(&self, app: &App) -> bool {
        Process::open(app.pid).is_some_and(|p| p.alive())
            && (app.handle == 0 || unsafe { IsWindow(Some(eye::hwnd(app.handle))) }.as_bool() || eye::window(app).is_some())
    }
    fn version(&self, app: &App) -> String {
        app.path.as_deref().and_then(about).map(|a| a.1).unwrap_or_default()
    }
    fn installed(&self) -> Vec<Installed> {
        let mut kept = self.installed.lock().unwrap();
        if let Some((when, all)) = &*kept
            && when.elapsed() < Duration::from_secs(60)
        {
            return all.clone();
        }
        let all = shell(installed).unwrap_or_default();
        *kept = Some((Instant::now(), all.clone()));
        all
    }
    fn launch(&self, app: &Installed) -> bool {
        open(&app.path, None)
    }
    /// Windows only allows it to the app that the user touched last, which is Bruh when they have just said yes.
    fn raise(&self, app: &App) {
        if let Some(window) = eye::window(app) {
            unsafe {
                if IsIconic(window).as_bool() {
                    let _ = ShowWindowAsync(window, SW_RESTORE);
                }
                let _ = SetForegroundWindow(window);
            }
        }
    }
    fn quit(&self, app: &App) -> bool {
        let asked: Vec<bool> = eye::proper_ones()
            .into_iter()
            .filter(|w| eye::pid(*w) == app.pid)
            .map(|w| unsafe { PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok())
            .collect();
        asked.contains(&true)
    }
    /// Windows throws away the clicks and the keys for an app of the administrator, and says nothing.
    fn barred(&self, app: &App) -> Option<String> {
        let theirs = Process::open(app.pid).and_then(|p| trust(p.0));
        let mine = trust(unsafe { GetCurrentProcess() });
        let free = matches!((mine, theirs), (Some(mine), Some(theirs)) if theirs <= mine);
        let name = if app.name.is_empty() { "Esa app" } else { &app.name };
        (!free).then(|| format!("{name} se ejecuta como administrador, y Windows no deja que otra app pulse ni escriba ahí. Eso lo hace el usuario."))
    }

    fn window(&self, app: &App) -> Option<Window> {
        tree::window(app)
    }
    fn controls(&self, app: &App, unnamed: bool) -> Vec<Spot> {
        tree::controls(app, unnamed)
    }
    fn menus(&self, app: &App) -> Vec<Spot> {
        tree::menus(app)
    }
    fn under(&self, app: &App, at: Point) -> Option<Spot> {
        tree::under(app, at)
    }
    fn facts(&self, node: &Node) -> Option<Facts> {
        tree::facts(node)
    }
    fn rect(&self, node: &Node) -> Option<Rect> {
        tree::rect(node)
    }
    fn focused(&self, app: &App) -> Option<Node> {
        tree::focused(app)
    }
    fn focus(&self, node: &Node) {
        tree::focus(node);
    }
    fn press(&self, node: &Node) -> bool {
        tree::press(node)
    }
    fn wake(&self, app: &App) {
        if self.browser(&app.id) {
            tree::wake(app);
        }
    }

    fn shown(&self, app: &App) -> Option<Window> {
        eye::shown(app)
    }
    fn shoot(&self, window: &Window, limit: usize) -> Option<Picture> {
        eye::shoot(window, limit)
    }
    fn words(&self, picture: &Picture, place: Rect) -> Vec<Spot> {
        eye::words(picture, place).unwrap_or_default()
    }
    fn lines(&self, picture: &Picture) -> Option<Vec<String>> {
        Some(eye::words(picture, Rect::new(0.0, 0.0, 1.0, 1.0))?.into_iter().map(|s| s.label).collect())
    }

    fn ghosts(&self, windows: &[u64]) {
        *self.ghosts.lock().unwrap() = windows.to_vec();
    }
    fn covers(&self, app: &App, at: Point) -> bool {
        eye::owner(at, &self.ghosts.lock().unwrap()) == Some(app.pid)
    }
    fn click(&self, _app: &App, at: Point, right: bool, twice: bool) -> bool {
        hand::click(at, right, twice)
    }
    fn write(&self, app: &App, text: &str) -> bool {
        hand::write(app, text)
    }
    fn writes(&self, letter: char) -> bool {
        hand::code(Key::Letter(letter)).is_some()
    }
    fn keys(&self, app: &App, chord: &Chord) -> bool {
        hand::keys(app, chord)
    }
    fn scroll(&self, _app: &App, at: Point, up: bool, distance: f64) -> bool {
        hand::scroll(at, up, distance)
    }
    fn input(&self) -> Input {
        hand::input()
    }
    fn place(&self, app: &App, place: Place) -> Result<(), Stuck> {
        eye::place(app, place)
    }
    fn copied(&self) -> Copied {
        let Some(board) = Board::open(None) else { return Copied::Nothing };
        // How the password managers ask that what they copy is not kept nor read.
        let marked = |name: PCWSTR| {
            let format = unsafe { RegisterClipboardFormatW(name) };
            (format != 0 && unsafe { IsClipboardFormatAvailable(format) }.is_ok()).then_some(format)
        };
        let kept_out = [w!("CanIncludeInClipboardHistory"), w!("CanUploadToCloudClipboard")]
            .into_iter()
            .filter_map(marked)
            .any(|f| board.bytes(f).is_none_or(|b| b.iter().take(4).all(|b| *b == 0)));
        if kept_out || [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("Clipboard Viewer Ignore")].into_iter().any(|n| marked(n).is_some()) {
            return Copied::Secret;
        }
        let Some(bytes) = board.bytes(TEXT) else { return Copied::Nothing };
        let units: Vec<u16> = bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take_while(|u| *u != 0).collect();
        Copied::Text(String::from_utf16_lossy(&units).replace("\r\n", "\n"))
    }
    fn copy(&self, text: &str) -> bool {
        let units = wide(text.replace("\r\n", "\n").replace('\n', "\r\n"));
        // SAFETY: what is given to the clipboard is its own from then on, and is let go here only when it did not take it.
        unsafe {
            // Whoever empties it has to have a window.
            let Ok(owner) = CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                PCWSTR::null(),
                Default::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            ) else {
                return false;
            };
            let put = || {
                let _board = Board::open(Some(owner))?;
                EmptyClipboard().ok()?;
                let room = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2).ok()?;
                let to = GlobalLock(room);
                if !to.is_null() {
                    std::ptr::copy_nonoverlapping(units.as_ptr(), to.cast::<u16>(), units.len());
                    let _ = GlobalUnlock(room);
                }
                if to.is_null() || SetClipboardData(TEXT, Some(HANDLE(room.0))).is_err() {
                    let _ = GlobalFree(Some(room));
                    return None;
                }
                Some(())
            };
            let done = put().is_some();
            let _ = DestroyWindow(owner);
            done
        }
    }

    fn browser(&self, id: &str) -> bool {
        BROWSERS.contains(&id.to_lowercase().as_str())
    }
    fn standard(&self) -> Option<Installed> {
        let (mut text, mut size) = (vec![0u16; 1024], 1024u32);
        // SAFETY: the room has the size that is said.
        unsafe { AssocQueryStringW(ASSOCF_IS_PROTOCOL, ASSOCSTR_EXECUTABLE, w!("https"), w!("open"), Some(PWSTR(text.as_mut_ptr())), &mut size) }
            .ok()
            .ok()?;
        let end = text.iter().position(|u| *u == 0)?;
        let path = PathBuf::from(String::from_utf16_lossy(&text[..end]));
        let id = file_name(&path);
        let known = self.installed().into_iter().find(|a| a.id.eq_ignore_ascii_case(&id));
        Some(known.unwrap_or_else(|| Installed { name: named(&path), id, others: Vec::new(), path }))
    }
    fn page(&self, app: &App) -> Option<Page> {
        tree::page(app)
    }
    fn read(&self, app: &App, limit: usize) -> String {
        self.wake(app);
        tree::read(app, limit)
    }
    fn visit(&self, url: &str, app: Option<&Installed>) -> bool {
        // What goes to a program as an order cannot have anything that ends it and begins another.
        if url.contains(['"', '\'', ' ', '\\', '\n', '\r', '\t']) || !crate::web::proper(url) {
            return false;
        }
        match app.filter(|a| !self.standard().is_some_and(|s| s.id.eq_ignore_ascii_case(&a.id))) {
            // Every browser tells Windows where its program is, so its name is enough.
            Some(app) if self.browser(&app.id) => open(&app.id, Some(url)),
            Some(_) => false,
            None => open(url, None),
        }
    }

    fn open(&self, path: &Path) -> bool {
        open(path, None)
    }
    fn reveal(&self, path: &Path) -> bool {
        let path = wide(path);
        let work = move || {
            let mut item = std::ptr::null_mut();
            // SAFETY: the item is ours, and is let go after it was shown.
            unsafe {
                SHParseDisplayName(PCWSTR(path.as_ptr()), None, &mut item, 0, None).ok()?;
                let done = SHOpenFolderAndSelectItems(item, None, 0);
                CoTaskMemFree(Some(item.cast_const().cast()));
                done.ok()
            }
        };
        shell(work).flatten().is_some()
    }
    fn panes(&self) -> &'static [(&'static str, &'static str)] {
        &PANES
    }
    fn settings(&self, pane: &str) -> bool {
        open(format!("ms-settings:{pane}"), None)
    }
    fn disk(&self) -> Option<(String, u64, u64)> {
        let root = HSTRING::from(format!("{}\\", std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())));
        let (mut name, mut free, mut size) = ([0u16; 64], 0u64, 0u64);
        // SAFETY: each room has the size that is said.
        unsafe {
            GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut size), None).ok()?;
            let _ = GetVolumeInformationW(&root, Some(&mut name), None, None, None, None);
        }
        let name = String::from_utf16_lossy(&name[..name.iter().position(|u| *u == 0).unwrap_or(0)]);
        Some((if name.is_empty() { root.to_string() } else { name }, size, free))
    }
    fn status(&self) -> Value {
        let names: Vec<String> = self.apps().into_iter().map(|a| a.name).collect();
        let light = register(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "AppsUseLightTheme");
        let mut memory = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let mut power = SYSTEM_POWER_STATUS::default();
        let (known, told) = unsafe { (GlobalMemoryStatusEx(&mut memory).is_ok(), GetSystemPowerStatus(&mut power).is_ok()) };
        // 128 says that there is no battery, and 255 that nobody knows.
        let battery = if told && power.BatteryFlag & 128 == 0 && power.BatteryLifePercent <= 100 {
            format!("{} %, {}", power.BatteryLifePercent, if power.ACLineStatus == 1 { "enchufado" } else { "con batería" })
        } else {
            String::new()
        };
        let mut facts = json!({"windows": system(), "apps": names, "dark": light == Some(Ok(0)), "battery": battery});
        if known {
            facts["memoryGB"] = json!((memory.ullTotalPhys as f64 / f64::from(1u32 << 30)).round() as u64);
        }
        if let Some((level, muted)) = sound(|v| unsafe { Ok((v.GetMasterVolumeLevelScalar()?, v.GetMute()?.as_bool())) }) {
            facts["volume"] = json!((level * 100.0).round() as i64);
            facts["muted"] = json!(muted);
        }
        if let Some(front) = self.front() {
            facts["front"] = json!(front.name);
        }
        facts
    }
    fn volume(&self, level: Option<u8>, change: i32) -> bool {
        // SAFETY: it is used in the thread where it was made.
        let work = move |v: &IAudioEndpointVolume| unsafe {
            let to = match level {
                Some(level) => f32::from(level.min(100)) / 100.0,
                None => (v.GetMasterVolumeLevelScalar()? + change as f32 / 100.0).clamp(0.0, 1.0),
            };
            v.SetMasterVolumeLevelScalar(to, std::ptr::null())?;
            v.SetMute(level == Some(0), std::ptr::null())
        };
        sound(work).is_some()
    }
    fn lock(&self) -> bool {
        unsafe { LockWorkStation() }.is_ok()
    }
}
