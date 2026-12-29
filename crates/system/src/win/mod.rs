//! Windows.
pub mod audio;
pub mod awake;
pub mod daily;
pub mod login;
pub mod notify;
pub mod players;
pub mod secrets;
pub mod senses;

use windows::{
    Win32::{
        Foundation::CloseHandle,
        Globalization::GetUserDefaultGeoName,
        System::{
            Com::{COINIT_MULTITHREADED, CoInitializeEx},
            Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS},
            Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW},
        },
    },
    core::HSTRING,
};

pub fn region() -> Option<String> {
    let mut name = [0u16; 16];
    let length = unsafe { GetUserDefaultGeoName(&mut name) };
    // Without a country there is the number of a region.
    (length == 3).then(|| String::from_utf16_lossy(&name[..2])).filter(|n| n.chars().all(|c| c.is_ascii_uppercase()))
}

/// The Mac has things to let go of after each job; here there are none.
pub fn tidy(work: impl FnOnce()) { work() }

/// What Windows needs before a thread talks to its audio. Asking twice does nothing.
fn enter() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } }

/// A program that runs: its number, the one that opened it and its name in lower case.
struct Process { id: u32, parent: u32, name: String }
fn processes() -> Vec<Process> {
    let mut found = vec![];
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return found };
        let mut row = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(list, &mut row).is_ok();
        while more {
            found.push(Process { id: row.th32ProcessID, parent: row.th32ParentProcessID, name: until_zero(&row.szExeFile).to_lowercase() });
            more = Process32NextW(list, &mut row).is_ok();
        }
        let _ = CloseHandle(list);
    }
    found
}
fn until_zero(text: &[u16]) -> String { String::from_utf16_lossy(&text[..text.iter().position(|c| *c == 0).unwrap_or(text.len())]) }

/// Writes a text in the registry of this user.
fn register(key: &str, name: &str, value: &str) -> bool {
    let data = HSTRING::from(value);
    let bytes = (data.len() as u32 + 1) * 2;
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, Some(data.as_ptr().cast()), bytes).is_ok() }
}
