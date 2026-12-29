//! What the company looks with: the window in front, its text and a small model. The rules of what is never looked at are the ones
//! of the hands, so there is only one list.
use super::model;
use base64::Engine as _;
use bruh_hands::{Grant, Platform, Rect, discretion, platform::{App, Picture}};
use bruh_system::{Done, companion::{self, Eye, Eyes, Rules, Scene, ScreenTip, Trouble}};
use serde_json::{Value, json};
use std::sync::{Arc, OnceLock};

pub struct Discreet;
impl Rules for Discreet {
    fn allows(&self, id: &str, title: &str, leaving: bool) -> bool { discretion::allows(id, title, leaving) }
    fn clean(&self, text: &str) -> String { discretion::clean(text).to_string() }
}

pub struct Sight { policy: bruh_hands::Hands, os: OnceLock<Arc<dyn Platform>> }
struct Shot { app: App, picture: Picture }
impl Sight {
    pub fn new(policy: bruh_hands::Hands) -> Self { Self { policy, os: OnceLock::new() } }
    fn os(&self) -> &Arc<dyn Platform> { self.os.get_or_init(bruh_hands::platform) }
}
impl Eyes for Sight {
    fn front(&self, allowed: &dyn Fn(&str, &str) -> bool) -> Result<Scene, Trouble> {
        let os = self.os();
        if !os.has(Grant::Screen) { return Err(Trouble::Permission); }
        let app = os.front().filter(|a| a.pid != std::process::id()).ok_or(Trouble::Window)?;
        if !allows(&self.policy, &app) || !allowed(&app.id, "") { return Err(Trouble::Discreet); }
        let window = os.shown(&app).ok_or(Trouble::Window)?;
        if !allowed(&app.id, &window.title) { return Err(Trouble::Discreet); }
        let picture = os.shoot(&window, 1280).ok_or(Trouble::Window)?;
        if !allows(&self.policy, &app) { return Err(Trouble::Discreet); }
        let mark = companion::print(&picture.bytes, picture.width, picture.height);
        Ok(Scene { app: app.name.clone(), bundle: app.id.clone(), title: window.title, window: window.number, mark, picture: Arc::new(Shot { app, picture }) })
    }
    fn still_in_front(&self, scene: &Scene) -> bool {
        let Some(shot) = scene.picture.downcast_ref::<Shot>() else { return false };
        let os = self.os();
        allows(&self.policy, &shot.app) && os.front().is_some_and(|a| a.pid == shot.app.pid) && os.shown(&shot.app).is_some_and(|w| w.number == scene.window && w.title == scene.title)
    }
    fn read(&self, scene: &Scene) -> String {
        let Some(shot) = scene.picture.downcast_ref::<Shot>() else { return String::new() };
        if !allows(&self.policy, &shot.app) { return String::new(); }
        let whole = Rect::new(0.0, 0.0, shot.picture.width as f64, shot.picture.height as f64);
        self.os().words(&shot.picture, whole).into_iter().map(|s| s.label).filter(|l| l.chars().count() > 2).collect::<Vec<_>>().join("\n")
    }
    fn think(&self, eye: Eye, system: &str, brief: &str, scene: &Scene) -> Done<ScreenTip> {
        if !scene.picture.downcast_ref::<Shot>().is_some_and(|shot| allows(&self.policy, &shot.app)) { return Err(t!("Esta aplicación está bloqueada.").into()); }
        let jpeg = scene.picture.downcast_ref::<Shot>().and_then(|s| jpeg(&s.picture)).ok_or("")?;
        match eye {
            Eye::Local => local(system, brief, &jpeg),
            Eye::Haiku => haiku(system, brief, &jpeg),
        }
    }
}
fn jpeg(picture: &Picture) -> Option<Vec<u8>> {
    let rgb: Vec<u8> = picture.bytes.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    let mut out = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 55).encode(&rgb, picture.width as u32, picture.height as u32, image::ExtendedColorType::Rgb8).ok()?;
    Some(out)
}

/// The app whose window is wanted when the user asks for it. On Windows the list comes from front to back; on the Mac,
/// with Bruh in front, whoever calls has to step aside first.
pub fn other(os: &Arc<dyn Platform>) -> Option<App> {
    let mine = std::process::id();
    os.front().filter(|a| a.pid != mine).or_else(|| if cfg!(windows) { os.apps().into_iter().next() } else { None })
}
pub fn allows(hands: &bruh_hands::Hands, app: &App) -> bool {
    hands.computer().allows(&app.id) && hands.browser_app(app)
}
pub fn snapshot(os: &Arc<dyn Platform>, policy: &bruh_hands::Hands) -> Option<Vec<u8>> {
    let app = other(os).filter(|a| allows(policy, a))?;
    let window = os.shown(&app)?;
    let picture = os.shoot(&window, 2200)?;
    if !allows(policy, &app) { return None; }
    png(&picture)
}
fn png(picture: &Picture) -> Option<Vec<u8>> {
    let rgba: Vec<u8> = picture.bytes.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    let mut out = std::io::Cursor::new(vec![]);
    image::RgbaImage::from_raw(picture.width as u32, picture.height as u32, rgba)?.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

const NO_LOCAL: &str = mark!("El modelo de tu Mac no está disponible. Activa Apple Intelligence o elige Claude Haiku.");
#[cfg(apple_eye)]
fn local(system: &str, brief: &str, jpeg: &[u8]) -> Done<ScreenTip> {
    use std::ffi::{CStr, CString, c_char};
    unsafe extern "C" {
        fn bruh_eye_ready() -> bool;
        fn bruh_eye_look(instructions: *const c_char, brief: *const c_char, jpeg: *const u8, length: isize) -> *mut c_char;
        fn bruh_eye_done(reply: *mut c_char);
    }
    let words = |t: &str| CString::new(t.replace('\0', " ")).unwrap_or_default();
    if !unsafe { bruh_eye_ready() } { return Err(bruh_lang::tr(NO_LOCAL).into()); }
    let reply = unsafe { bruh_eye_look(words(system).as_ptr(), words(brief).as_ptr(), jpeg.as_ptr(), jpeg.len() as isize) };
    if reply.is_null() { return Err("".into()); }
    let tip = unsafe { CStr::from_ptr(reply) }.to_str().ok().and_then(ScreenTip::parse);
    unsafe { bruh_eye_done(reply) };
    Ok(tip.ok_or("")?)
}
#[cfg(not(apple_eye))]
fn local(_: &str, _: &str, _: &[u8]) -> Done<ScreenTip> { Err(bruh_lang::tr(NO_LOCAL).into()) }

/// What goes to Claude: one line with the picture and the words.
fn question(brief: &str, jpeg: &[u8]) -> String {
    let picture = base64::engine::general_purpose::STANDARD.encode(jpeg);
    let content = json!([{"type": "image", "source": {"type": "base64", "media_type": "image/jpeg", "data": picture}}, {"type": "text", "text": brief}]);
    format!("{}\n", json!({"type": "user", "message": {"role": "user", "content": content}}))
}
/// The last word of the stream: what it answered, or that it could not.
fn answered(stream: &str) -> Done<ScreenTip> {
    let result = stream.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|v| v["type"] == "result");
    let Some(result) = result else { return Err(t!("Claude no respondió.").into()) };
    if result["is_error"].as_bool() == Some(true) { return Err(t!("Claude no pudo responder.").into()); }
    ScreenTip::parse(result["result"].as_str().unwrap_or("")).ok_or_else(|| tf!("No pude interpretar la respuesta de Claude. Prueba con «{}».", bruh_lang::tr(Eye::Local.title())).into())
}
fn haiku(system: &str, brief: &str, jpeg: &[u8]) -> Done<ScreenTip> {
    let arguments = ["-p", "--model", "haiku", "--no-session-persistence", "--tools", "", "--strict-mcp-config", "--setting-sources", "", "--disable-slash-commands", "--system-prompt", system, "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"];
    let said = model::claude(&arguments, question(brief, jpeg).as_bytes(), 45).ok_or(t!("Claude no respondió."))?;
    answered(&said)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_private_is_never_looked_at() {
        let rules = Discreet;
        for (app, title) in [("com.1password.1password", ""), ("com.apple.Safari", "Banco de la Nación"), ("com.google.Chrome", "Ventana de incógnito"), ("com.apple.Safari", "Pago con tarjeta"), ("pe.corx.bruh.native", "")] {
            assert!(!rules.allows(app, title, false), "{app} {title}");
        }
        assert!(rules.allows("com.apple.dt.Xcode", "Cometa — main.swift", true));
        assert!(rules.allows("com.apple.mail", "Entrada", false) && !rules.allows("com.apple.mail", "Entrada", true));
    }
    #[test]
    fn the_question_and_the_answer_of_claude() {
        let line = question("App: Cometa", &[1, 2, 3]);
        assert!(line.ends_with('\n') && line.contains("\"media_type\":\"image/jpeg\"") && line.contains("AQID"));
        let tip = answered("{\"type\":\"system\"}\n{\"type\":\"result\",\"result\":\"{\\\"evidencia\\\":\\\"a\\\",\\\"problema\\\":\\\"b\\\",\\\"paso\\\":\\\"c\\\"}\"}").unwrap();
        assert_eq!((tip.evidence.as_str(), tip.step.as_str()), ("a", "c"));
        assert!(answered("").is_err() && answered("{\"type\":\"result\",\"is_error\":true}").is_err());
    }
}
