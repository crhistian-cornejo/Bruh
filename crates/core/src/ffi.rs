//! The door for the other languages: a request goes in as JSON text and its answer comes out the same way.
use std::ffi::{CStr, CString, c_char};

/// # Safety
/// `ask` is a text ended in zero. What it returns goes back to `bruh_core_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bruh_core(ask: *const c_char) -> *mut c_char {
    let ask = unsafe { CStr::from_ptr(ask) }.to_string_lossy();
    let reply = match serde_json::from_str(&ask) {
        Ok(ask) => crate::answer(&ask),
        Err(_) => serde_json::json!({"ok": false, "error": t!("La petición no es JSON.")}),
    };
    CString::new(reply.to_string()).unwrap_or_default().into_raw()
}

/// # Safety
/// `text` came from `bruh_core` and is given back once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bruh_core_free(text: *mut c_char) {
    if !text.is_null() {
        drop(unsafe { CString::from_raw(text) });
    }
}
