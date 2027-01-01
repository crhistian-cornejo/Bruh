//! The part of Bruh that is the same on every system. It draws nothing and knows nothing of Swift: it takes a request in
//! JSON and answers in JSON, so the Mac, Windows and the phone ask for the same things in the same way.
#[macro_use]
extern crate bruh_lang;
pub mod archive;
pub mod auto;
pub mod board;
mod builds;
pub mod catalog;
pub mod coming;
pub mod change;
pub mod charter;
pub mod clients;
pub mod compact;
pub mod connectors;
pub mod create;
pub mod crew;
pub mod delicate;
pub mod instabox;
pub mod desk;
pub mod door;
pub mod events;
pub mod extra;
pub mod ffi;
pub mod flow;
pub mod figures;
pub mod files;
pub mod folders;
pub mod git;
pub mod goal;
pub mod hand;
pub mod inbox;
pub mod intent;
pub mod languages;
mod leash;
pub mod makeup;
pub mod model;
pub mod outputs;
pub mod pace;
pub mod people;
pub mod phone;
pub mod pictures;
pub mod process;
pub mod prompts;
pub mod pull;
pub mod pulls;
pub mod quick;
pub mod cloud;
pub mod recall;
mod relay;
pub use relay::handed;
pub mod reply;
pub mod review;
pub mod science;
pub mod routine;
pub mod android;
pub mod simulator;
pub mod stray;
pub mod sites;
pub mod sketch;
pub mod skills;
pub mod snapshot;
pub mod social;
pub mod spaces;
pub mod store;
pub mod term;
pub mod titles;
pub mod proposal;
pub mod ui;
pub mod todo;
pub mod tree;
pub mod versions;
pub mod webs;
pub mod worktree;

use serde_json::{Value, json};

/// Whether a saved text is this one, in whatever language was on when it was written.
pub(crate) fn said_as(text: &str, es: &'static str) -> bool {
    [bruh_lang::Lang::Es, bruh_lang::Lang::En, bruh_lang::Lang::Zh].into_iter().any(|lang| bruh_lang::in_lang(lang, es) == text)
}

pub type Done<T> = Result<T, String>;

/// A field of a request, as text. Missing is empty.
pub(crate) fn text<'a>(ask: &'a Value, key: &str) -> &'a str {
    ask[key].as_str().unwrap_or("")
}

/// Answers one request: `{"op":"worktree.create", …}`.
pub fn answer(ask: &Value) -> Value {
    let done = match text(ask, "op").split_once('.') {
        Some(("worktree", op)) => worktree::answer(op, ask),
        Some(("git", op)) => git::answer(op, ask),
        Some(("pull", op)) => pull::answer(op, ask),
        Some(("goal", op)) => goal::answer(op, ask),
        Some(("events", op)) => events::answer(op, ask),
        _ => Err(t!("No conozco esa operación.").into()),
    };
    match done {
        Ok(value) => json!({"ok": true, "value": value}),
        Err(why) => json!({"ok": false, "error": why}),
    }
}
