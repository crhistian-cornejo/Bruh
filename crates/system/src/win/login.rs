use windows::{Win32::System::Registry::*, core::{HSTRING, w}};

use crate::{Done, login::Login};

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
/// Where the Task Manager writes what the user turned off.
const ALLOWED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
const NAME: windows::core::PCWSTR = w!("BruhNative");

fn read(key: &str, kind: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let (mut data, mut size) = (vec![0u8; 2048], 2048u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), NAME, kind, None, Some(data.as_mut_ptr().cast()), Some(&mut size)) }.is_ok().then(|| { data.truncate(size as usize); data })
}
/// An odd first byte is «turned off».
fn refused() -> bool { read(ALLOWED, RRF_RT_REG_BINARY).and_then(|d| d.first().copied()).is_some_and(|b| b & 1 == 1) }

pub fn state() -> Login { if read(RUN, RRF_RT_REG_SZ).is_none() { Login::Off } else if refused() { Login::Waiting } else { Login::On } }
pub fn set(on: bool) -> Done<()> {
    let failed = || t!("Windows no lo cambió. Hazlo en Configuración → Aplicaciones → Inicio.").to_string();
    if !on {
        let code = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN), NAME) };
        // What was not there is already off.
        return if code.is_ok() || code.0 == 2 { Ok(()) } else { Err(failed()) };
    }
    let place = std::env::current_exe().map_err(|_| failed())?;
    if !super::register(RUN, "BruhNative", &format!("\"{}\"", place.display())) { return Err(failed()) }
    // The user turned it off there, so only the user turns it on again.
    if refused() { crate::music::players().visit("ms-settings:startupapps"); }
    Ok(())
}
