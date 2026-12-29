//! The page where Bruh plays what he is asked for when no other player is in use: YouTube Music as it is, out of sight, opened with the
//! first song and let go when it has been stopped for long. It lives in the thread that draws and is asked from the one of the players.
use crate::room::Room;
use bruh_system::music::{OwnPage, keep_page};
use futures::{StreamExt, channel::mpsc};
use gpui::{prelude::*, *};
use std::{sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}, mpsc as line}, time::{Duration, Instant}};
use wry::{BackgroundThrottlingPolicy, Rect, WebView, WebViewBuilder, dpi::{LogicalPosition, LogicalSize}};

/// Stopped for this long, the page goes away with the memory it takes.
const IDLE: Duration = Duration::from_secs(20 * 60);
/// The page asks for a browser it knows; the engine is the one of Safari.
#[cfg(target_os = "macos")]
const AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Safari/605.1.15";

enum Msg { Ask(String, line::Sender<(String, String)>), Go(String, line::Sender<bool>) }
struct Far { tell: mpsc::UnboundedSender<Msg>, on: Arc<AtomicBool> }
impl OwnPage for Far {
    fn on(&self) -> bool { self.on.load(Relaxed) }
    fn ask(&self, script: &str) -> Option<(String, String)> {
        let (tell, told) = line::channel();
        self.tell.unbounded_send(Msg::Ask(script.into(), tell)).ok()?;
        told.recv_timeout(Duration::from_secs(4)).ok()
    }
    fn go(&self, url: &str) -> bool {
        let (tell, told) = line::channel();
        self.tell.unbounded_send(Msg::Go(url.into(), tell)).is_ok() && told.recv_timeout(Duration::from_secs(8)).unwrap_or(false)
    }
}

/// Gives the music its page. Nothing is opened until there is something to play.
pub fn start(window: &mut Window, cx: &mut Context<Room>) {
    let (tell, mut told) = mpsc::unbounded::<Msg>();
    let on = Arc::new(AtomicBool::new(false));
    keep_page(Arc::new(Far { tell, on: on.clone() }));
    cx.spawn_in(window, async move |this, cx| {
        let mut view: Option<WebView> = None;
        let heard = Arc::new(std::sync::Mutex::new(Instant::now()));
        while let Some(msg) = told.next().await {
            match msg {
                Msg::Go(url, tell) => {
                    if view.is_none() { view = this.update_in(cx, |_, window, _| open(&url, window)).ok().flatten(); }
                    else if view.as_ref().is_some_and(|v| v.load_url(&url).is_err()) { view = None; }
                    *heard.lock().unwrap() = Instant::now();
                    on.store(view.is_some(), Relaxed);
                    let _ = tell.send(view.is_some());
                }
                Msg::Ask(script, tell) => {
                    let Some(page) = &view else { continue };
                    let heard_at = heard.clone();
                    // As it is, with no `eval`: the page does not allow it.
                    let at = page.url().unwrap_or_default();
                    let _ = page.evaluate_script_with_callback(&script, move |raw| {
                        let said: String = serde_json::from_str(&raw).unwrap_or_default();
                        if said.contains("\"playing\":true") { *heard_at.lock().unwrap() = Instant::now(); }
                        let _ = tell.send((at.clone(), said));
                    });
                    if heard.lock().unwrap().elapsed() > IDLE { view = None; on.store(false, Relaxed); }
                }
            }
        }
    }).detach();
}

fn open(url: &str, window: &Window) -> Option<WebView> {
    let far = Rect { position: LogicalPosition::new(-30000.0, 0.0).into(), size: LogicalSize::new(1100.0, 760.0).into() };
    let builder = WebViewBuilder::new().with_url(url).with_incognito(true).with_focused(false).with_autoplay(true).with_bounds(far)
        // It goes on while the window of Bruh is covered.
        .with_background_throttling(BackgroundThrottlingPolicy::Disabled)
        .with_navigation_handler(|url| url.starts_with("https://") || url.starts_with("about:"))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny).with_download_started_handler(|_, _| false);
    #[cfg(target_os = "macos")]
    let builder = builder.with_user_agent(AGENT);
    // A script is never heard: nobody expects music from a test.
    #[cfg(feature = "puppet")]
    let builder = builder.with_initialization_script("setInterval(() => document.querySelectorAll('video').forEach(v => v.muted = true), 20)");
    builder.build_as_child(window).ok()
}
