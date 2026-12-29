use std::{ffi::c_void, sync::Mutex};

use objc2_core_foundation::{CFDictionary, CFRetained, CFRunLoop, CFRunLoopSource, CFString, kCFRunLoopDefaultMode};

use crate::{Done, awake::Power, words::rule};

type Callback = extern "C" fn(*mut c_void);
#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPSCreateLimitedPowerNotification(callback: Callback, context: *mut c_void) -> *mut CFRunLoopSource;
    fn IOPSCopyExternalPowerAdapterDetails() -> *mut CFDictionary;
    fn IOPMAssertionCreateWithName(kind: &CFString, level: u32, name: &CFString, id: *mut u32) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
}
type Told = Box<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub struct Real(Mutex<Option<u32>>);
impl Power for Real {
    fn plugged(&self) -> bool { std::ptr::NonNull::new(unsafe { IOPSCopyExternalPowerAdapterDetails() }).map(|d| unsafe { CFRetained::from_raw(d) }).is_some() }
    fn hold(&self, on: bool) {
        let mut held = self.0.lock().unwrap();
        if on && held.is_none() {
            let mut id = 0;
            // 255 is «on».
            if unsafe { IOPMAssertionCreateWithName(&CFString::from_static_str("PreventUserIdleSystemSleep"), 255, &CFString::from_static_str("Automatizaciones de Bruh"), &mut id) } == 0 { *held = Some(id) }
        } else if !on && let Some(id) = held.take() { unsafe { IOPMAssertionRelease(id) }; }
    }
    fn follow(&self, changed: Told) {
        extern "C" fn tell(context: *mut c_void) { unsafe { (*context.cast::<Told>())() } }
        // It lives as long as the app.
        let context = Box::into_raw(Box::new(changed)).cast();
        if let Some(source) = std::ptr::NonNull::new(unsafe { IOPSCreateLimitedPowerNotification(tell, context) }).map(|s| unsafe { CFRetained::from_raw(s) })
            && let Some(main) = CFRunLoop::main() { main.add_source(Some(&source), unsafe { kCFRunLoopDefaultMode }) }
    }
}
impl Drop for Real { fn drop(&mut self) { self.hold(false) } }

pub fn lid() -> bool { reads(&crate::process::run("/usr/bin/pmset", &["-g"], 10.0).1) }
fn reads(text: &str) -> bool { rule!(r"SleepDisabled\s+1").is_match(text) }
/// macOS asks for the password in its own window.
pub fn set_lid(on: bool) -> Done<()> {
    let what = if on { t!("mantener la Mac despierta con la tapa cerrada") } else { t!("que la Mac vuelva a dormir al cerrar la tapa") };
    super::told(&format!("do shell script \"/usr/bin/pmset -a disablesleep {}\" with prompt \"{}\" with administrator privileges", u8::from(on), tf!("Bruh quiere {what}.", what = what)), &[], 180.0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_the_mac_says() { assert!(reads("System-wide power settings:\n SleepDisabled\t\t1\n") && !reads(" SleepDisabled\t\t0\n") && !reads("")) }
    /// It is held for a moment and let go, which nobody notices.
    #[test]
    fn held_and_let_go() {
        let real = Real::default();
        real.plugged();
        real.hold(true);
        let id = std::process::id().to_string();
        let mine = || crate::process::run("/usr/bin/pmset", &["-g", "assertions"], 10.0).1.lines().any(|l| l.contains(&format!("pid {id}(")) && l.contains("Automatizaciones de Bruh"));
        assert!(mine());
        real.hold(false);
        assert!(!mine());
    }
}
