//! What the models can do in the browser. It does not open the panel: the user looks when they want. Only with pages of this
//! computer, and with a site of outside whose login the user lent (`logins`): where the page is now is looked at before each
//! thing, and the page itself looks again when it does it.
use super::logins;
use crate::room::{BackIn as _, Room};
use bruh_core::door::{Part, local};
use futures::channel::oneshot;
use gpui::*;
use serde_json::{Value, json};
use std::{sync::Mutex, time::Duration};

/// The widest picture that is sent: more says nothing new and costs as much as many words.
const WIDEST: u32 = 1280;

/// The script of each tool.
fn script(tool: &str, input: &Value) -> Option<String> {
    let of = |k: &str| json!(input[k].as_str().unwrap_or("")).to_string();
    let does = match tool {
        "web_open" | "web_read" => "window.__bruh.read()".into(),
        "web_console" => "window.__bruh.console()".into(),
        "web_click" => format!("window.__bruh.click({})", of("ref")),
        "web_type" => format!("window.__bruh.type({}, {}, {})", of("ref"), of("text"), input["enter"] == true),
        "web_scroll" => format!("window.__bruh.scroll({}, {})", of("to"), of("ref")),
        _ => return None,
    };
    Some(does)
}
/// `lent`: the origin of outside that is for the models this time.
fn home(does: &str, lent: Option<&str>) -> String { format!("(window.__bruh.home({}), {does})", lent.map(|o| json!(o).to_string()).unwrap_or_default()) }
/// Whether the models may look at what is open, and with which origin of outside.
pub(super) fn theirs(room: &Room, chat: &str) -> Result<Option<String>, String> {
    let web = opened(room, chat)?;
    let here = web.here();
    // What the user blocked is blocked, also with a login lent for it.
    if !web.policy.allows(&here) { return Err(t!("El acceso a este sitio está bloqueado en Ajustes.").into()); }
    if logins::entry(room, chat, &here)?.is_some() { return Err("El usuario todavía no te ha dejado usar ese sitio. Vuelve a intentarlo.".into()); }
    let out = url::Url::parse(&here).ok().filter(|_| here != "about:blank" && !local(&here));
    web.lent.put(out.as_ref().and(bruh_system::logins::site_of(&here)));
    web.leash();
    Ok(out.map(|u| u.origin().ascii_serialization()))
}
/// The page of who asks, and never the one of another conversation.
pub(super) fn opened<'a>(room: &'a Room, chat: &str) -> Result<&'a super::Web, String> { room.page_of(chat).filter(|w| w.opened()).ok_or_else(|| "No hay ninguna página abierta. Usa web_open.".into()) }
pub(super) fn gone(_: impl std::fmt::Display) -> String { "La ventana de Bruh está cerrada.".into() }

pub async fn answer(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, chat: &str, tool: &str, input: &Value) -> Result<Vec<Part>, String> {
    let done = run(this, cx, chat, tool, input).await;
    // Whatever a page says of a password written in it does not get to the model.
    this.update(cx, |room, _| match done {
        Ok(all) => Ok(all.into_iter().map(|part| match part { Part::Text(said) => Part::Text(room.web_of(chat).lent.scrub(said)), other => other }).collect()),
        Err(why) => Err(room.web_of(chat).lent.scrub(why)),
    }).map_err(gone)?
}
async fn run(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, chat: &str, tool: &str, input: &Value) -> Result<Vec<Part>, String> {
    if !this.update(cx, |room, _| room.web.policy.enabled()).map_err(gone)? { return Err(t!("El uso del navegador está desactivado en Ajustes.").into()); }
    if tool == "web_logins" || tool == "web_login" { return logins::answer(this, cx, chat, tool, input).await; }
    if tool == "web_comments" { return this.update(cx, |room, cx| comments(room, chat, input, cx)).map_err(gone)?.map(|said| vec![Part::Text(said)]); }
    // It was let go to save memory while nobody used it: it is opened again first.
    if tool != "web_open" && this.back_in(cx, |room, window, _| room.web_of(chat).wake(window)).map_err(gone)? { whole(this, cx, chat).await?; }
    // A page of outside is asked for before anything is done with it.
    logins::leave(this, cx, chat, tool, input).await?;
    if tool == "web_look" { return look(this, cx, chat, input).await; }
    let script = script(tool, input).ok_or("No conozco esa herramienta.")?;
    if tool == "web_open" {
        let url = input["url"].as_str().unwrap_or("").to_owned();
        this.back_in(cx, |room, window, cx| { let done = logins::open(room, chat, &url, window); if done.is_ok() { room.show_web(chat); super::rest(room); } cx.notify(); done }).map_err(gone)??;
        whole(this, cx, chat).await?;
    }
    let said = ask(this, cx, chat, &script).await?;
    if said != "ok" { return Ok(vec![Part::Text(said)]); }
    // After touching it, how the page is left is the answer.
    cx.background_executor().timer(Duration::from_millis(500)).await;
    ask(this, cx, chat, "window.__bruh.read()").await.map(|said| vec![Part::Text(said)])
}
/// Until the page is there, or ten seconds.
async fn whole(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, chat: &str) -> Result<(), String> {
    cx.background_executor().timer(Duration::from_millis(350)).await;
    for _ in 0..40 {
        let ready = this.update(cx, |room, _| room.web_of(chat).ask("document.readyState + (window.__bruh && document.body && location.href !== 'about:blank' ? '' : '…')")).map_err(gone)?;
        if soon(cx, ready).await.is_ok_and(|s| s == "complete") { break; }
        cx.background_executor().timer(Duration::from_millis(250)).await;
    }
    Ok(())
}
async fn ask(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, chat: &str, does: &str) -> Result<String, String> {
    let said = this.update(cx, |room, _| {
        theirs(room, chat).map(|lent| {
            // Check the live document too: the navigation may complete after dispatch.
            let rules = json!(room.web.policy.blocked());
            room.web_of(chat).ask(&format!("(() => {{const host=location.hostname.toLowerCase().replace(/[.]+$/, ''); if ({rules}.some(site => host === site || host.endsWith('.' + site))) throw 'Sitio bloqueado'; return {}; }})()", home(does, lent.as_deref())))
        })
    }).map_err(gone)??;
    let answer = soon(cx, said).await?;
    this.update(cx, |room, _| theirs(room, chat)).map_err(gone)??;
    Ok(answer)
}
pub(super) async fn soon<T>(cx: &AsyncWindowContext, said: oneshot::Receiver<Result<T, String>>) -> Result<T, String> {
    use futures::FutureExt;
    let mut late = cx.background_executor().timer(Duration::from_secs(8)).fuse();
    let mut said = said.fuse();
    futures::select! { said = said => said.map_err(|_| "La página se cerró.".to_owned())?, _ = late => Err("La página no contesta.".into()) }
}

/// What the page shows, as a picture. With a width it is laid out as wide as that, and left as it was.
async fn look(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, chat: &str, input: &Value) -> Result<Vec<Part>, String> {
    let wide = input["width"].as_f64().map(|w| w.clamp(240.0, 1920.0) as f32);
    ask(this, cx, chat, "1").await?;
    // With a password written, no field shows its letters in the picture.
    let cover = |room: &mut Room, on: bool| if room.web_of(chat).lent.wrote() { drop(room.web_of(chat).ask(&format!("window.__bruh.mask({on})"))) };
    this.update(cx, |room, _| { cover(room, true); let web = room.web_of(chat); web.veil(true); if wide.is_some() { web.try_wide(wide); } }).map_err(gone)?;
    let taken = picture(this, cx, chat, wide.is_some()).await;
    this.update(cx, |room, cx| { let web = room.web_of(chat); if wide.is_some() { web.try_wide(None); } web.veil(false); cover(room, false); cx.notify(); }).map_err(gone)?;
    let (size, png) = taken?;
    // It may have gone elsewhere while its picture was taken.
    this.update(cx, |room, _| theirs(room, chat)).map_err(gone)??;
    let kept = this.update(cx, |room, _| room.desk.home.clone()).map_err(gone)?;
    let (jpeg, at) = cx.background_executor().spawn(async move {
        let jpeg = jpeg(&png)?;
        // Left as a file too, so that the model can hand it over with its answer.
        let at = bruh_core::pictures::keep(&kept, &json!([{"type": "image", "data": jpeg}])).pop().map(|p| p.path);
        Some((jpeg, at))
    }).await.ok_or("No pude hacer la foto de la página.")?;
    let at = at.map(|at| format!(" Está guardada en {at}: entrégala con show_files.")).unwrap_or_default();
    Ok(vec![Part::Text(format!("Lo que se ve de la página, a {size} px.{at}")), Part::Jpeg(jpeg)])
}
async fn picture(this: &WeakEntity<Room>, cx: &mut AsyncWindowContext, chat: &str, moved: bool) -> Result<(String, Vec<u8>), String> {
    // Time to lay itself out again: what moves with the width moves for a while.
    cx.background_executor().timer(Duration::from_millis(if moved { 650 } else { 120 })).await;
    ask(this, cx, chat, "window.__bruh.settle()").await?;
    let size = ask(this, cx, chat, "window.__bruh.size()").await?;
    let taken = this.update(cx, |room, _| {
        let (send, hear) = oneshot::channel();
        let send = Mutex::new(Some(send));
        let Some(view) = &room.web_of(chat).view else { return Err("La página se cerró.".to_owned()) };
        let across = view.bounds().ok().map_or(1024.0, |b| b.size.to_logical::<f64>(1.0).width).min(WIDEST as f64);
        crate::canvas::picture(view, across, move |png| if let Some(send) = send.lock().unwrap().take() { let _ = send.send(png.ok_or("En este equipo no pude hacer la foto de la página.".to_owned())); });
        Ok(hear)
    }).map_err(gone)??;
    Ok((size, soon(cx, taken).await?))
}
fn jpeg(png: &[u8]) -> Option<String> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let mut picture = image::load_from_memory(png).ok()?;
    if picture.width() > WIDEST { picture = picture.resize(WIDEST, u32::MAX, image::imageops::FilterType::Triangle); }
    let rgb = picture.into_rgb8();
    let mut out = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82).encode(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8).ok()?;
    Some(STANDARD.encode(out))
}

/// What the user said of the pages of this computer. With `resolve`, one of them is done.
fn comments(room: &mut Room, chat: &str, input: &Value, cx: &mut Context<Room>) -> Result<String, String> {
    if opened(room, chat).is_ok() { theirs(room, chat)?; }
    let asked = &input["resolve"];
    let web = room.web_of(chat);
    if asked.is_null() { return Ok(web.notes.report(&web.policy)); }
    let n = asked.as_u64().or_else(|| asked.as_str()?.trim().parse().ok()).unwrap_or(0) as u32;
    if !web.notes.get(n).is_some_and(|m| local(&m.page) && web.policy.allows(&m.page)) { return Err(format!("No hay ningún comentario {n}. Llama a web_comments sin resolve para verlos.")); }
    web.notes.resolve(n, true);
    web.show(None);
    let left = web.notes.report(&web.policy);
    cx.notify();
    Ok(format!("Marcado el {n} como resuelto.\n\n{left}"))
}

#[cfg(test)]
mod tests {
    use super::{WIDEST, home, jpeg, script};
    use serde_json::json;
    #[test]
    fn each_tool_asks_first_whether_the_page_is_of_here_and_what_is_written_cannot_run() {
        for (tool, input) in [("web_read", json!({})), ("web_scroll", json!({"to": "down"})), ("web_type", json!({"ref": "e1", "text": "\"); alert(1); (\""})), ("web_console", json!({}))] {
            let said = home(&script(tool, &input).unwrap(), None);
            assert!(said.starts_with("(window.__bruh.home(), window.__bruh."), "{said}");
        }
        assert_eq!(home(&script("web_type", &json!({"ref": "e1", "text": "a\"b"})).unwrap(), None), r#"(window.__bruh.home(), window.__bruh.type("e1", "a\"b", false))"#);
        assert_eq!(home("1", Some("https://a.test")), r#"(window.__bruh.home("https://a.test"), 1)"#);
        assert!(script("otra", &json!({})).is_none());
    }
    #[test]
    fn a_picture_is_sent_no_wider_than_it_is_worth() {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        let mut png = std::io::Cursor::new(vec![]);
        image::RgbaImage::from_pixel(2600, 100, image::Rgba([9, 9, 9, 255])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let made = image::load_from_memory(&STANDARD.decode(jpeg(png.get_ref()).unwrap()).unwrap()).unwrap();
        assert_eq!((made.width(), made.height()), (WIDEST, 49));
        assert!(jpeg(b"no").is_none());
    }
}
