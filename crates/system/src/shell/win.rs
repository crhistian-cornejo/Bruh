//! ConPTY: the console of Windows without its window. The shell is PowerShell, or the command prompt where there is none.
use super::{Heard, Listener};
use std::{
    ffi::OsStr,
    io::{Read, Write},
    os::windows::{ffi::OsStrExt, io::{FromRawHandle, OwnedHandle}},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}, mpsc},
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::{
            Console::{COORD, ClosePseudoConsole, CreatePseudoConsole, HPCON, ResizePseudoConsole},
            Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS},
            Pipes::CreatePipe,
            Threading::{CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, INFINITE, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOEXW, UpdateProcThreadAttribute, WaitForSingleObject},
        },
    },
    core::{PCWSTR, PWSTR},
};

/// Told at each prompt, as the zsh of the Mac does: how the last command ended, in words that are not shown.
const TELLING: &str = "$global:__bruh = $function:prompt; function global:prompt { $ok = $?; $code = if ($ok) { 0 } elseif ($global:LASTEXITCODE) { $global:LASTEXITCODE } else { 1 }; [Console]::Write([string][char]27 + ']133;D;' + $code + [char]7); & $global:__bruh }";

pub fn program() -> PathBuf {
    let places = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    let found = ["pwsh.exe", "powershell.exe"].iter().find_map(|name| places.iter().map(|p| p.join(name)).find(|p| p.is_file()));
    found.unwrap_or_else(|| std::env::var_os("COMSPEC").map(PathBuf::from).unwrap_or_else(|| "cmd.exe".into()))
}

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> { text.as_ref().encode_wide().chain([0]).collect() }
/// One word of a command line, as the C runtime reads it back.
fn quoted(word: &str) -> String {
    if !word.is_empty() && !word.contains([' ', '\t', '"']) { return word.to_owned(); }
    let mut out = String::from('"');
    let mut slashes = 0;
    for c in word.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => { out.extend(std::iter::repeat_n('\\', slashes * 2 + 1)); slashes = 0; out.push('"'); }
            c => { out.extend(std::iter::repeat_n('\\', slashes)); slashes = 0; out.push(c); }
        }
    }
    out.extend(std::iter::repeat_n('\\', slashes * 2));
    out.push('"');
    out
}
/// The environment of the app and what a terminal says of itself, in the block Windows asks for.
fn block(more: &[(&str, &str)]) -> Vec<u16> {
    let mut all: std::collections::BTreeMap<String, (String, String)> = std::env::vars().map(|(n, v)| (n.to_uppercase(), (n, v))).collect();
    for (name, value) in [("TERM", "xterm-256color"), ("COLORTERM", "truecolor"), ("TERM_PROGRAM", "Bruh")].iter().chain(more) {
        all.insert(name.to_uppercase(), (name.to_string(), value.to_string()));
    }
    let mut out: Vec<u16> = all.values().flat_map(|(n, v)| format!("{n}={v}").encode_utf16().chain([0]).collect::<Vec<_>>()).collect();
    out.push(0);
    out
}

/// The console, closed once: by whoever gets there first.
type Console = Arc<Mutex<Option<isize>>>;
/// Off the thread of the window and of the reader: closing waits for what is left to say to be read.
fn close(console: &Console) {
    if let Some(console) = console.lock().unwrap().take() { std::thread::spawn(move || unsafe { ClosePseudoConsole(HPCON(console)) }); }
}

pub struct Shell { pid: u32, console: Console, over: Arc<AtomicBool>, write: Option<mpsc::Sender<Vec<u8>>> }

pub fn start(program: &Path, arguments: Option<&[&str]>, folder: &Path, columns: u16, rows: u16, more: &[(&str, &str)], mut heard: Listener) -> Option<Shell> {
    let name = program.file_stem()?.to_string_lossy().to_lowercase();
    let words: Vec<&str> = match arguments {
        Some(a) => a.iter().skip(1).copied().collect(),
        None if name == "pwsh" || name == "powershell" => vec!["-NoLogo", "-NoExit", "-Command", TELLING],
        None => vec![],
    };
    let line = std::iter::once(quoted(&program.to_string_lossy())).chain(words.iter().map(|w| quoted(w))).collect::<Vec<_>>().join(" ");
    let mut line = wide(line);
    let env = block(more);
    let folder = wide(if folder.is_dir() { folder.as_os_str() } else { OsStr::new("C:\\") });
    unsafe {
        let (mut in_read, mut in_write, mut out_read, mut out_write) = (HANDLE::default(), HANDLE::default(), HANDLE::default(), HANDLE::default());
        CreatePipe(&mut in_read, &mut in_write, None, 0).ok()?;
        let keys = std::fs::File::from(OwnedHandle::from_raw_handle(in_write.0));
        if CreatePipe(&mut out_read, &mut out_write, None, 0).is_err() { let _ = CloseHandle(in_read); return None; }
        let mut said = std::fs::File::from(OwnedHandle::from_raw_handle(out_read.0));
        let size = COORD { X: columns as i16, Y: rows as i16 };
        let console = CreatePseudoConsole(size, in_read, out_write, 0);
        // The console keeps its own copies.
        let _ = CloseHandle(in_read);
        let _ = CloseHandle(out_write);
        let console = console.ok()?;
        let drop_console = || ClosePseudoConsole(console);
        let mut need = 0;
        let _ = InitializeProcThreadAttributeList(None, 1, None, &mut need);
        let mut room = vec![0usize; need.div_ceil(size_of::<usize>())];
        let list = LPPROC_THREAD_ATTRIBUTE_LIST(room.as_mut_ptr().cast());
        if InitializeProcThreadAttributeList(Some(list), 1, None, &mut need).is_err() { drop_console(); return None; }
        let mut info = STARTUPINFOEXW::default();
        info.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        // Without this, a parent whose output goes elsewhere lends it to the child, and the console hears nothing.
        info.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        info.lpAttributeList = list;
        let mut child = PROCESS_INFORMATION::default();
        let made = UpdateProcThreadAttribute(list, 0, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize, Some(console.0 as *const _), size_of::<HPCON>(), None, None)
            .and_then(|()| CreateProcessW(PCWSTR::null(), Some(PWSTR(line.as_mut_ptr())), None, None, false, EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT, Some(env.as_ptr().cast()), PCWSTR(folder.as_ptr()), &info.StartupInfo, &mut child));
        DeleteProcThreadAttributeList(list);
        if made.is_err() { drop_console(); return None; }
        let _ = CloseHandle(child.hThread);
        let console: Console = Arc::new(Mutex::new(Some(console.0)));
        let over = Arc::new(AtomicBool::new(false));
        let (write, typed) = mpsc::channel::<Vec<u8>>();
        let mut keys = keys;
        std::thread::Builder::new().name("shell-write".into()).spawn(move || for bytes in typed { if keys.write_all(&bytes).is_err() { break; } }).ok()?;
        let gone = over.clone();
        std::thread::Builder::new().name("shell-read".into()).spawn(move || {
            let mut room = vec![0u8; 65_536];
            loop {
                match said.read(&mut room) {
                    Ok(0) | Err(_) => break,
                    // Nobody listens: it keeps reading so that closing the console does not wait for ever.
                    Ok(count) => { heard(Heard::Bytes(room[..count].to_vec())); }
                }
            }
            if gone.load(Ordering::SeqCst) { heard(Heard::Ended); }
        }).ok()?;
        let (process, gone, shut) = (child.hProcess.0 as isize, over.clone(), console.clone());
        std::thread::Builder::new().name("shell-wait".into()).spawn(move || {
            let process = HANDLE(process as *mut _);
            WaitForSingleObject(process, INFINITE);
            let _ = CloseHandle(process);
            gone.store(true, Ordering::SeqCst);
            close(&shut);
        }).ok()?;
        Some(Shell { pid: child.dwProcessId, console, over, write: Some(write) })
    }
}

impl Shell {
    pub fn alive(&self) -> bool { self.write.is_some() && !self.over.load(Ordering::SeqCst) }
    pub fn send(&self, bytes: &[u8]) { if let Some(write) = self.write.as_ref().filter(|_| self.alive()) { let _ = write.send(bytes.to_vec()); } }
    pub fn resize(&self, columns: u16, rows: u16) {
        if let Some(console) = *self.console.lock().unwrap() { let _ = unsafe { ResizePseudoConsole(HPCON(console), COORD { X: columns as i16, Y: rows as i16 }) }; }
    }
    /// Windows has no job in front: a shell with a program under it is at work.
    pub fn working(&self) -> bool {
        if !self.alive() { return false; }
        unsafe {
            let Ok(all) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
            let mut one = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(all, &mut one).is_ok();
            let mut found = false;
            while more && !found {
                let name = String::from_utf16_lossy(&one.szExeFile);
                found = one.th32ParentProcessID == self.pid && !name.trim_end_matches('\0').eq_ignore_ascii_case("conhost.exe");
                more = Process32NextW(all, &mut one).is_ok();
            }
            let _ = CloseHandle(all);
            found
        }
    }
    pub fn stop(&mut self) {
        if self.write.take().is_none() { return; }
        close(&self.console);
    }
}
