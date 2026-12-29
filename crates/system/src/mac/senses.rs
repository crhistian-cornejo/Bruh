use objc2_core_foundation::{CFBoolean, CFDictionary, CFRetained, CFString, CFType};
use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType, CGSessionCopyCurrentDictionary};
use objc2_foundation::NSProcessInfo;

use crate::companion::Senses;

pub struct Real;
/// How long ago the keyboard, the mouse or any of them were used.
fn quiet(kind: CGEventType) -> f64 { CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::CombinedSessionState, kind) }
impl Senses for Real {
    fn idle(&self) -> f64 { quiet(CGEventType(u32::MAX)) }
    fn typed(&self) -> f64 { quiet(CGEventType::KeyDown) }
    fn locked(&self) -> bool {
        let Some(session) = CGSessionCopyCurrentDictionary() else { return false };
        let session: CFRetained<CFDictionary<CFString, CFType>> = unsafe { CFRetained::cast_unchecked(session) };
        session.get(&CFString::from_static_str("CGSSessionScreenIsLocked")).and_then(|v| v.downcast::<CFBoolean>().ok()).is_some_and(|b| b.as_bool())
    }
    fn saving(&self) -> bool { NSProcessInfo::processInfo().isLowPowerModeEnabled() }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Numbers of this computer, whatever they are, and only read.
    #[test]
    fn they_answer() {
        assert!(Real.idle() >= 0.0 && Real.typed() >= Real.idle() - 1.0);
        let _ = (Real.locked(), Real.saving(), super::super::login::state(), super::super::awake::lid());
        assert!(super::super::region().is_none_or(|c| c.len() == 2));
    }
}
