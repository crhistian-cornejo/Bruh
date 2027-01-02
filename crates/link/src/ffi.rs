//! The door for Swift on the phone: a request goes in as JSON text and its answer comes out the same way, as in the core. What
//! changes on the computer arrives through a callback, on a thread of its own.
//!
//! - `{"op":"pair","code":…,"name":…}` → `{"identity":…,"computer":…}`, both to be kept
//! - `{"op":"ask","identity":…,"computer":…,"id":…,"ask":{…}}` → what the computer answers
//! - `{"op":"watch","watch":n,"identity":…,"computer":…,"talk":…}`: news with that number, which the phone chooses. The one of
//!   the list also tells how the line is, `{"link":{"via":address,"ms":round trip}}`
//! - `{"op":"close","watch":n}` and `{"op":"sleep"}`, which lets every connection go
//! - `{"op":"ink","language":…,"text":…}` → `[[start, end, light, dark]]`, the colours of code in bytes of the text; with
//!   `"path":…, "lines":[…], "kinds":[…]` instead, the rows of a diff, one such list for each, read by whole blocks. It
//!   touches no network. A colour of -1 is the soft ink: a comment.
//! - `{"op":"diagram","text":…}` → a diagram of Mermaid with every box and line in its place (`bruh_diagram::Drawing`), or nothing
//!   when it cannot be drawn. It touches no network either.
use crate::{Done, identity::Identity, phone::{self, Computer, Fault, Kind, Line}, words::{Ask, Update}};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    ffi::{CStr, CString, c_char},
    sync::{Arc, LazyLock, Mutex, RwLock},
};

type Hear = extern "C" fn(*const c_char);
static HEAR: RwLock<Option<Hear>> = RwLock::new(None);
static RUNTIME: LazyLock<Option<tokio::runtime::Runtime>> =
    LazyLock::new(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().ok());
static LINES: LazyLock<Mutex<HashMap<String, Arc<Line>>>> = LazyLock::new(Mutex::default);
static WATCHES: LazyLock<Mutex<HashMap<u64, tokio::task::AbortHandle>>> = LazyLock::new(Mutex::default);

/// # Safety
/// `ask` is a text ended in zero. What it returns goes back to `bruh_link_free`. It waits for the network: never call it from the
/// thread that draws.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bruh_link(ask: *const c_char) -> *mut c_char {
    let ask = unsafe { CStr::from_ptr(ask) }.to_string_lossy().into_owned();
    // A panic must not cross into Swift.
    let done = std::panic::catch_unwind(move || answer(&ask)).unwrap_or_else(|_| Err(String::from(t!("El enlace falló.")).into()));
    let reply = match done {
        Ok(value) => json!({"ok": true, "value": value}),
        Err(fault) => {
            let mut out = json!({"ok": false, "error": fault.error, "kind": fault.kind});
            if let Some(code) = fault.code { out["code"] = json!(code); }
            if let Some(needed) = fault.needed { out["needed"] = json!(needed); }
            out
        }
    };
    CString::new(reply.to_string()).unwrap_or_default().into_raw()
}

/// # Safety
/// `text` came from `bruh_link` and is given back once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bruh_link_free(text: *mut c_char) {
    if !text.is_null() {
        drop(unsafe { CString::from_raw(text) });
    }
}

/// Who hears the news. The text is only good during the call.
#[unsafe(no_mangle)]
pub extern "C" fn bruh_link_hear(hear: Option<Hear>) {
    *HEAR.write().unwrap() = hear;
}

fn tell(news: Value) {
    if let (Some(hear), Ok(text)) = (*HEAR.read().unwrap(), CString::new(news.to_string())) {
        hear(text.as_ptr());
    }
}

fn part<T: DeserializeOwned>(ask: &Value, key: &str) -> Done<T> {
    serde_json::from_value(ask[key].clone()).map_err(|_| tf!("Falta «{key}» en la petición.", key = key))
}

fn line(ask: &Value) -> Done<Arc<Line>> {
    let (identity, computer): (Identity, Computer) = (part(ask, "identity")?, part(ask, "computer")?);
    let key = format!("{}/{}", identity.fingerprint()?, computer.pin);
    let mut lines = LINES.lock().unwrap();
    // With other addresses it is another line: the old one goes when whoever holds it is done. The same ones in another order
    // are not: the phone puts first the one that answered.
    let set = |addresses: &[String]| addresses.iter().cloned().collect::<std::collections::BTreeSet<_>>();
    if let Some(line) = lines.get(&key).filter(|line| set(&line.computer.addresses) == set(&computer.addresses)) {
        return Ok(line.clone());
    }
    let line = Arc::new(Line::new(identity, computer));
    lines.insert(key, line.clone());
    Ok(line)
}

fn answer(ask: &str) -> Result<Value, Fault> {
    let ask: Value = serde_json::from_str(ask).map_err(|_| String::from(t!("La petición no es JSON.")))?;
    let runtime = RUNTIME.as_ref().ok_or_else(|| String::from(t!("No se pudo abrir el enlace.")))?;
    match ask["op"].as_str().unwrap_or("") {
        "pair" => {
            let (code, name): (String, String) = (part(&ask, "code")?, part(&ask, "name")?);
            let (identity, computer) = runtime.block_on(phone::pair(&code, &name))?;
            Ok(json!({"identity": identity, "computer": computer}))
        }
        "ask" => {
            let (id, what): (String, Ask) = (part(&ask, "id")?, part(&ask, "ask")?);
            let line = line(&ask)?;
            runtime.block_on(line.ask(&id, what))
        }
        "watch" => {
            let line = line(&ask)?;
            let talk = ask["talk"].as_str().map(String::from);
            let notices = ask["notices"].as_bool();
            let number: u64 = part(&ask, "watch")?;
            // Held until the number is kept, so the end of the watch cannot come before it.
            let mut watches = WATCHES.lock().unwrap();
            let task = runtime.spawn(async move {
                let list = talk.is_none();
                let watching = line.watch_with_notices(talk, notices, |update| {
                    tell(match update {
                        Update::State(state) => json!({"watch": number, "state": state}),
                        Update::Page(page) => json!({"watch": number, "page": page}),
                    });
                });
                // Beside the list, how the line is: by which way it goes and how long the trip takes, for the phone to draw.
                let health = async {
                    if !list {
                        std::future::pending::<()>().await;
                    }
                    let mut told = None;
                    loop {
                        if let Some(now) = line.health().await && told.as_ref() != Some(&now) {
                            tell(json!({"watch": number, "link": {"via": now.0, "ms": now.1}}));
                            told = Some(now);
                        }
                        // Soon until the line is open, and now and then after.
                        tokio::time::sleep(std::time::Duration::from_millis(if told.is_none() { 200 } else { 4000 })).await;
                    }
                };
                let over = tokio::select! {
                    over = watching => over,
                    _ = health => return,
                };
                if WATCHES.lock().unwrap().remove(&number).is_some() {
                    let mut out = json!({"watch": number, "over": over.error, "kind": over.kind});
                    if let Some(code) = over.code { out["code"] = json!(code); }
                    if let Some(needed) = over.needed { out["needed"] = json!(needed); }
                    tell(out);
                }
            });
            watches.insert(number, task.abort_handle());
            Ok(Value::Null)
        }
        "close" => {
            if let Some(task) = WATCHES.lock().unwrap().remove(&part(&ask, "watch")?) {
                task.abort();
            }
            Ok(Value::Null)
        }
        "sleep" => {
            for (_, task) in WATCHES.lock().unwrap().drain() {
                task.abort();
            }
            let lines: Vec<_> = LINES.lock().unwrap().drain().map(|(_, line)| line).collect();
            runtime.block_on(async {
                for line in lines {
                    line.hang_up().await;
                }
            });
            Ok(Value::Null)
        }
        "ink" => Ok(match ask["lines"].as_array() {
            Some(lines) => {
                let language = bruh_code::of_path(std::path::Path::new(ask["path"].as_str().unwrap_or("")));
                diffed(lines, &ask["kinds"], &language)
            }
            // The limit of the computer for a block of an answer: past it it stays plain.
            None => spans(&bruh_code::ink(ask["text"].as_str().unwrap_or(""), ask["language"].as_str().unwrap_or(""), 12_000)),
        }),
        "diagram" => Ok(bruh_diagram::read(ask["text"].as_str().unwrap_or("")).and_then(|d| serde_json::to_value(d).ok()).unwrap_or(Value::Null)),
        _ => Err(Fault { kind: Kind::Refused, error: t!("No conozco esa operación.").into(), code: None, needed: None }),
    }
}
fn spans(all: &[(std::ops::Range<usize>, bruh_code::Tone)]) -> Value {
    let colour = |tone, dark| bruh_code::hex(tone, dark).map_or(-1, i64::from);
    all.iter().map(|(at, tone)| json!([at.start, at.end, colour(*tone, false), colour(*tone, true)])).collect()
}
/// The rows of a diff as the computer colours them: what was removed is read among the old lines and the rest among the
/// new ones, each run between two gaps whole, so that a comment of several lines keeps its colour.
fn diffed(lines: &[Value], kinds: &Value, language: &str) -> Value {
    let rows: Vec<(u64, &str)> = lines.iter().enumerate().map(|(i, line)| (kinds[i].as_u64().unwrap_or(0), line.as_str().unwrap_or(""))).collect();
    // Kinds as in `words::Row`: 0 untouched, 1 added, 2 removed, 3 a gap.
    let side = |without: u64| bruh_code::column(rows.iter().map(|&(kind, text)| (kind != 3).then(|| (kind != without).then_some(text))), language);
    let (old, new) = (side(1), side(2));
    rows.iter().enumerate().map(|(i, row)| spans(if row.0 == 2 { &old[i] } else { &new[i] })).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_diff_is_coloured_by_whole_blocks() {
        let lines = json!(["/* uno", "dos // tres", "cuatro */ let a", "let viejo", "", "let b"]);
        let got = diffed(lines.as_array().unwrap(), &json!([0, 1, 0, 2, 3, 0]), "rs");
        // The added line is inside the comment, and the removed one reads it from the old side.
        assert_eq!(got[1], json!([[0, 11, -1, -1]]));
        assert_eq!(got[3][0][0], 0);
        assert_eq!(got[4], json!([]));
        assert_eq!(got[5].as_array().unwrap().len(), 1);
    }
}
