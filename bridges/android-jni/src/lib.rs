//! The door for Kotlin, a thin JNI skin over the C one Swift uses (`bruh_link::ffi`): the same JSON goes in and comes out.
use bruh_link::ffi::{bruh_link, bruh_link_free, bruh_link_hear};
use jni::{
    JNIEnv, JavaVM,
    objects::{GlobalRef, JClass, JString, JValue},
    sys::jstring,
};
use std::{
    ffi::{CStr, CString, c_char},
    sync::OnceLock,
};

/// The machine and the class that hears. Kept once: a class cannot be looked up from a thread Rust made.
static HEAR: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();

extern "C" fn heard(news: *const c_char) {
    let Some((vm, class)) = HEAR.get() else { return };
    // The text is only good during the call, so it is copied into Java before returning.
    let news = unsafe { CStr::from_ptr(news) }.to_string_lossy();
    // Tokio's threads stay for the life of the app: attached once, they are not attached again.
    let Ok(mut env) = vm.attach_current_thread_as_daemon() else { return };
    let done = env.with_local_frame(4, |env| -> jni::errors::Result<()> {
        let text = env.new_string(news.as_ref())?;
        let class = <&JClass>::from(class.as_obj());
        env.call_static_method(class, "heard", "(Ljava/lang/String;)V", &[JValue::Object(&text)])?;
        Ok(())
    });
    if done.is_err() {
        let _ = env.exception_clear();
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_corx_bruh_link_Native_listen(env: JNIEnv, class: JClass) {
    if let (Ok(vm), Ok(global)) = (env.get_java_vm(), env.new_global_ref(&class)) {
        let _ = HEAR.set((vm, global));
        bruh_link_hear(Some(heard));
    }
}

/// The words of the link itself (`bruh_lang`) follow the app: it sends the code its own strings resolved to.
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_corx_bruh_link_Native_language(mut env: JNIEnv, _class: JClass, code: JString) {
    let code: String = env.get_string(&code).map(Into::into).unwrap_or_default();
    bruh_lang::set(bruh_lang::Lang::of(&code).unwrap_or(bruh_lang::Lang::En));
}

/// Waits for the network: Kotlin calls it only off the main thread.
#[unsafe(no_mangle)]
pub extern "system" fn Java_pe_corx_bruh_link_Native_call(mut env: JNIEnv, _class: JClass, ask: JString) -> jstring {
    let ask: String = env.get_string(&ask).map(Into::into).unwrap_or_default();
    let Ok(ask) = CString::new(ask) else { return std::ptr::null_mut() };
    let raw = unsafe { bruh_link(ask.as_ptr()) };
    let reply = unsafe { CStr::from_ptr(raw) }.to_string_lossy().into_owned();
    unsafe { bruh_link_free(raw) };
    env.new_string(reply).map(|text| text.into_raw()).unwrap_or(std::ptr::null_mut())
}
