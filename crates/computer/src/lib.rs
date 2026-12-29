//! A computer of its own for an agent, on a Mac with Apple's `container`. The window shows it and lends it; what it may do is decided here.
#[macro_use]
extern crate bruh_lang;
pub mod brake;
pub mod keeper;
pub mod machine;
pub mod rfb;
pub mod tools;
pub type Done<T> = Result<T, String>;
