use windows::{
    Win32::{
        System::{
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            RemoteDesktop::{WTS_CURRENT_SESSION, WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW, WTSSessionInfoEx},
            SystemInformation::GetTickCount,
        },
        UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
    },
    core::PWSTR,
};

use crate::companion::Senses;

pub struct Real;
impl Senses for Real {
    fn idle(&self) -> f64 {
        let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        // Both counters go round every 49 days.
        if unsafe { GetLastInputInfo(&mut last) }.as_bool() { unsafe { GetTickCount() }.wrapping_sub(last.dwTime) as f64 / 1000.0 } else { 0.0 }
    }
    /// Windows keeps one clock for the keyboard and the mouse, so moving the mouse counts as writing: he waits a little more.
    fn typed(&self) -> f64 { self.idle() }
    fn locked(&self) -> bool {
        unsafe {
            let (mut data, mut size) = (PWSTR::null(), 0);
            if WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut data, &mut size).is_err() { return false }
            // WTS_SESSIONSTATE_LOCK is zero, and one is open.
            let locked = size as usize >= size_of::<WTSINFOEXW>() && { let info = data.0.cast::<WTSINFOEXW>().read_unaligned(); info.Level == 1 && info.Data.WTSInfoExLevel1.SessionFlags == 0 };
            WTSFreeMemory(data.0.cast());
            locked
        }
    }
    fn saving(&self) -> bool { let mut state = SYSTEM_POWER_STATUS::default(); unsafe { GetSystemPowerStatus(&mut state) }.is_ok() && state.SystemStatusFlag == 1 }
}
