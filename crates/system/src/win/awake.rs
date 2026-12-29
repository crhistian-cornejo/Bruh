use std::{sync::Mutex, time::Duration};

use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::{Power::*, Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0}},
    },
    core::{HSTRING, PWSTR},
};

use crate::{Done, awake::Power, words::rule};

struct Held(HANDLE);
// SAFETY: a request of power belongs to the process, not to a thread.
unsafe impl Send for Held {}

#[derive(Default)]
pub struct Real(Mutex<Option<Held>>);
impl Power for Real {
    fn plugged(&self) -> bool { plugged() }
    fn hold(&self, on: bool) {
        let mut held = self.0.lock().unwrap();
        unsafe {
            if on && held.is_none() {
                let why = HSTRING::from("Automatizaciones de Bruh");
                let context = REASON_CONTEXT { Version: 0, Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING, Reason: REASON_CONTEXT_0 { SimpleReasonString: PWSTR(why.as_ptr().cast_mut()) } };
                let Ok(request) = PowerCreateRequest(&context) else { return };
                if PowerSetRequest(request, PowerRequestSystemRequired).is_ok() { *held = Some(Held(request)) } else { let _ = CloseHandle(request); }
            } else if !on && let Some(Held(request)) = held.take() { let _ = PowerClearRequest(request, PowerRequestSystemRequired); let _ = CloseHandle(request); }
        }
    }
    /// It looks every 30 seconds: the notice of Windows needs a window.
    fn follow(&self, changed: Box<dyn Fn() + Send + Sync>) {
        std::thread::spawn(move || {
            let mut last = plugged();
            loop {
                std::thread::sleep(Duration::from_secs(30));
                let now = plugged();
                if now != last { last = now; changed() }
            }
        });
    }
}
impl Drop for Real { fn drop(&mut self) { self.hold(false) } }

/// Zero is «on battery». A computer without one says it is connected.
fn plugged() -> bool { let mut state = SYSTEM_POWER_STATUS::default(); unsafe { GetSystemPowerStatus(&mut state) }.is_err() || state.ACLineStatus != 0 }

const PLACE: [&str; 3] = ["SCHEME_CURRENT", "SUB_BUTTONS", "LIDACTION"];
/// What the lid does with the cable connected, which is when he stays awake. Zero is nothing.
pub fn lid() -> bool { reads(&crate::process::run("powercfg", &["/q", PLACE[0], PLACE[1], PLACE[2]], 10.0).1) }
/// The words change with the language, the order does not: the last two numbers are with cable and with battery.
fn reads(text: &str) -> bool {
    let numbers: Vec<u32> = rule!(r"0x([0-9a-fA-F]{8})").captures_iter(text).filter_map(|c| u32::from_str_radix(&c[1], 16).ok()).collect();
    numbers.len() >= 2 && numbers[numbers.len() - 2] == 0
}
pub fn set_lid(on: bool) -> Done<()> {
    let written = crate::process::run("powercfg", &["/setacvalueindex", PLACE[0], PLACE[1], PLACE[2], if on { "0" } else { "1" }], 20.0).0;
    if written && crate::process::run("powercfg", &["/setactive", PLACE[0]], 20.0).0 { Ok(()) } else { Err(t!("Windows no lo cambió. Hazlo en Opciones de energía → Elegir el comportamiento del cierre de la tapa.").into()) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_windows_says() {
        let said = |ac: u32| format!("  Índice de configuración posible: 003\n  Índice de configuración de corriente alterna actual: 0x{ac:08x}\n  Índice de configuración de corriente continua actual: 0x00000001\n");
        assert!(super::reads(&said(0)) && !super::reads(&said(1)) && !super::reads(""));
    }
}
