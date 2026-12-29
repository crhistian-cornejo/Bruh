//! Attached social posts (X, Instagram, Facebook): auto-paste extraction, async metadata & media cache,
//! compact preview in the composer, and independent rounded post cards above user prompt bubbles.
use crate::{feel::{tap, tint}, look::*, room::Room, speech::{Edge, tip}};
use bruh_core::social::{Network, Post, short_date};
use bruh_system::{net::Internet, social::Shelf};
use gpui::{prelude::*, *};
use std::{collections::{HashMap, VecDeque}, path::Path, sync::{Arc, LazyLock}};

const MAX_POSTS: usize = 4;
const AVATAR_PX: u32 = 96;
const MEDIA_PX: u32 = 720;
const AT_ONCE: usize = 4;

// Crisp monochrome brand marks (24x24 viewBox) and multicolor verified seal.
const X_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M18.244 2.25h3.308l-7.227 8.26 8.502 11.24H16.17l-5.214-6.817L4.99 21.75H1.68l7.73-8.835L1.254 2.25H8.08l4.713 6.231zm-1.161 17.52h1.833L7.084 4.126H5.117z"/></svg>"#;
const IG_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2.5" y="2.5" width="19" height="19" rx="5.5"/><circle cx="12" cy="12" r="4.2"/><circle cx="17.5" cy="6.5" r="1.1" fill="currentColor" stroke="none"/></svg>"#;
const FB_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M13.5 21v-7.6h2.55l.38-2.95H13.5V8.57c0-.85.24-1.44 1.46-1.44h1.56V4.49c-.27-.04-1.2-.12-2.28-.12-2.25 0-3.8 1.38-3.8 3.9v2.18H7.9v2.95h2.54V21h3.06z"/></svg>"#;
const VERIFIED_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="#1D9BF0" d="M22.25 12c0-1.43-.88-2.67-2.19-3.34.46-1.39.2-2.9-.81-3.91s-2.52-1.27-3.91-.81c-.66-1.31-1.91-2.19-3.34-2.19s-2.67.88-3.33 2.19c-1.4-.46-2.91-.2-3.92.81s-1.26 2.52-.8 3.91c-1.31.67-2.2 1.91-2.2 3.34s.89 2.67 2.2 3.34c-.46 1.39-.21 2.9.8 3.91s2.52 1.26 3.91.81c.67 1.31 1.91 2.19 3.34 2.19s2.68-.88 3.34-2.19c1.39.45 2.9.2 3.91-.81s1.27-2.52.81-3.91c1.31-.67 2.19-1.91 2.19-3.34z"/><path fill="#FFFFFF" d="M10.54 16.2L6.8 12.46l1.41-1.42 2.33 2.33 5.25-5.24 1.41 1.41-6.66 6.66z"/></svg>"##;

static VERIFIED_IMG: LazyLock<Arc<Image>> =
    LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Svg, VERIFIED_SVG.to_vec())));

/// Per-room composer state for social posts waiting to be sent.
#[derive(Default)]
pub struct State {
    /// Social posts currently attached in the composer.
    pub pending: Vec<Post>,
    /// Draft pending posts per conversation id ("" for new chat).
    drafts: HashMap<String, Vec<Post>>,
    /// Maps a post's canonical key to chats where it was already sent while still loading.
    in_flight_chats: HashMap<String, Vec<String>>,
}

impl State {
    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }
    pub fn switch(&mut self, from: Option<&str>, to: Option<&str>) {
        let old = std::mem::take(&mut self.pending);
        let from_key = from.unwrap_or("").to_owned();
        if old.is_empty() {
            self.drafts.remove(&from_key);
        } else {
            self.drafts.insert(from_key, old);
        }
        self.pending = self.drafts.remove(to.unwrap_or("")).unwrap_or_default();
    }
    pub fn track_sent(&mut self, chat: &str, posts: &[Post]) {
        for p in posts.iter().filter(|p| p.loading) {
            let list = self.in_flight_chats.entry(p.key()).or_default();
            if !list.iter().any(|c| c == chat) {
                list.push(chat.to_owned());
            }
        }
    }
}

// MARK: Async remote/local image cache (avatars & media thumbnails)

#[derive(Clone)]
enum Art {
    Coming,
    Here(Arc<RenderImage>),
    Gone,
}

#[derive(Default)]
struct ArtCache {
    items: HashMap<(String, bool), Art>,
    jobs: VecDeque<(String, bool)>,
    busy: usize,
    tidied: bool,
}
impl Global for ArtCache {}

fn cache(cx: &mut App) -> &mut ArtCache {
    cx.default_global::<ArtCache>()
}

fn decode_render(bytes: &[u8], max_side: u32) -> Option<Arc<RenderImage>> {
    let (w, h) = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()?;
    if w == 0 || h == 0 || w > 8_192 || h > 8_192 {
        return None;
    }
    let img = image::load_from_memory(bytes).ok()?;
    let mut rgba = if w.max(h) > max_side {
        img.resize(max_side, max_side, image::imageops::FilterType::CatmullRom)
    } else {
        img
    }
    .into_rgba8();
    for p in rgba.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])))
}

fn pump_art(cx: &mut App) {
    let home = bruh_core::store::home();
    while cache(cx).busy < AT_ONCE {
        let Some((url, is_avatar)) = cache(cx).jobs.pop_front() else {
            return;
        };
        let c = cache(cx);
        c.busy += 1;
        let tidy = !std::mem::replace(&mut c.tidied, true);
        let shelf = Shelf::new(&home);
        let max_side = if is_avatar { AVATAR_PX } else { MEDIA_PX };
        cx.spawn(async move |cx| {
            let loaded = cx
                .background_executor()
                .spawn(async move {
                    if tidy {
                        shelf.tidy();
                    }
                    let bytes = if url.starts_with("https://") {
                        shelf.image(&url, &Internet)
                    } else if Path::new(&url).is_file() {
                        std::fs::read(&url).ok()
                    } else {
                        None
                    };
                    let art = bytes.and_then(|b| decode_render(&b, max_side));
                    (url, is_avatar, art)
                })
                .await;
            cx.update(|cx| {
                let c = cache(cx);
                c.busy = c.busy.saturating_sub(1);
                c.items.insert(
                    (loaded.0, loaded.1),
                    loaded.2.map_or(Art::Gone, Art::Here),
                );
                pump_art(cx);
                cx.refresh_windows();
            });
        })
        .detach();
    }
}

/// A picture from the web, once it is here: the first time it is asked for it starts to come.
pub(crate) fn picture(url: &str, is_avatar: bool, cx: &mut App) -> Option<Arc<RenderImage>> {
    if url.is_empty() {
        return None;
    }
    let key = (url.to_owned(), is_avatar);
    if let Some(found) = cache(cx).items.get(&key) {
        return match found {
            Art::Here(img) => Some(img.clone()),
            _ => None,
        };
    }
    let c = cache(cx);
    c.items.insert(key.clone(), Art::Coming);
    c.jobs.push_back(key);
    cx.defer(pump_art);
    None
}

// MARK: Auto-paste & async post metadata fetch

/// Intercepts pasted text containing X, Instagram, or Facebook post URLs:
/// strips the URL from the text, attaches it as a live preview card above the field,
/// keeps any leftover prompt text in the textarea, and returns `true`.
pub fn paste(item: &ClipboardItem, room: &WeakEntity<Room>, window: &mut Window, cx: &mut App) -> bool {
    let Some(text) = item.text() else {
        return false;
    };
    let (posts, rest) = bruh_core::social::extract(&text);
    if posts.is_empty() {
        return false;
    }
    let _ = room.update(cx, |room, cx| {
        attach_posts(room, posts, cx);
        if !rest.is_empty() {
            let old = room.fields.text.read(cx).value().to_string();
            let next = if old.trim().is_empty() {
                rest
            } else if old.ends_with([' ', '\n']) {
                format!("{old}{rest}")
            } else {
                format!("{old} {rest}")
            };
            room.fields.text.update(cx, |f, cx| {
                f.set_value(next, window, cx);
                f.focus(window, cx);
            });
        } else {
            room.fields.text.update(cx, |f, cx| f.focus(window, cx));
        }
        cx.notify();
    });
    true
}

/// Attaches social posts to the composer and starts resolving their metadata off the UI thread.
pub fn attach_posts(room: &mut Room, posts: Vec<Post>, cx: &mut Context<Room>) {
    for mut post in posts {
        if room.parts.social.pending.len() >= MAX_POSTS {
            room.notice = Some(t!("Puedes adjuntar hasta 4 publicaciones por mensaje.").into());
            break;
        }
        let key = post.key();
        if room.parts.social.pending.iter().any(|p| p.key() == key) {
            continue;
        }
        post.loading = !post.ready;
        let needs_fetch = post.loading;
        let seed = post.clone();
        room.parts.social.pending.push(post);
        if needs_fetch {
            resolve_async(room, seed, None, cx);
        }
    }
    cx.notify();
}

/// Resolves metadata for a post in the background, updating either the composer preview
/// or any sent conversation item carrying that post.
pub fn resolve_async(room: &mut Room, seed: Post, sent_chat: Option<String>, cx: &mut Context<Room>) {
    let key = seed.key();
    if let Some(chat) = sent_chat {
        let list = room.parts.social.in_flight_chats.entry(key.clone()).or_default();
        if !list.iter().any(|c| c == &chat) {
            list.push(chat);
        }
    }
    let home = room.desk.home.clone();
    let desk = room.desk.clone();
    cx.spawn(async move |this, cx| {
        let resolved = cx
            .background_executor()
            .spawn(async move {
                let shelf = Shelf::new(&home);
                shelf.fetch(&seed, &Internet)
            })
            .await;
        let _ = this.update(cx, |room, cx| {
            for p in &mut room.parts.social.pending {
                if p.key() == key {
                    *p = resolved.clone();
                }
            }
            if let Some(chats) = room.parts.social.in_flight_chats.remove(&key) {
                for chat in chats {
                    desk.update_post(&chat, &resolved);
                }
            }
            // Warm avatar and preview media right away.
            if !resolved.avatar.is_empty() {
                let _ = picture(&resolved.avatar, true, cx);
            }
            if !resolved.media.is_empty() {
                let _ = picture(&resolved.media, false, cx);
            }
            room.remeasure();
            cx.notify();
        });
    })
    .detach();
}

// MARK: Shared visual primitives

fn network_svg(network: Network) -> &'static [u8] {
    match network {
        Network::X => X_SVG,
        Network::Instagram => IG_SVG,
        Network::Facebook => FB_SVG,
    }
}

fn verified_badge(size: f32) -> impl IntoElement {
    img(ImageSource::Image(VERIFIED_IMG.clone()))
        .flex_none()
        .size(px(size))
}

fn avatar_view(post: &Post, side: f32, l: &Look, cx: &mut App) -> AnyElement {
    let tile = div()
        .flex_none()
        .size(px(side))
        .rounded_full()
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .bg(l.ink.opacity(0.08))
        .border_1()
        .border_color(l.line);
    if let Some(art) = picture(&post.avatar, true, cx) {
        return tile
            .child(img(art).size_full().rounded_full().object_fit(ObjectFit::Cover))
            .into_any_element();
    }
    tile.child(
        svg()
            .data(network_svg(post.network))
            .size(px(side * 0.48))
            .text_color(l.ink.opacity(0.75)),
    )
    .into_any_element()
}

fn subtitle_meta(post: &Post) -> String {
    // Avoid repeating `@handle` when `display_author()` already fell back to `@handle`.
    let handle = if post.author.is_empty() || post.handle.is_empty() {
        String::new()
    } else {
        format!("@{}", post.handle)
    };
    let date = short_date(&post.date);
    match (handle.is_empty(), date.is_empty()) {
        (false, false) => format!("{handle} · {date}"),
        (false, true) => handle,
        (true, false) => date,
        (true, true) => String::new(),
    }
}

fn open_tip(network: Network) -> &'static str {
    match network {
        Network::X => t!("Abrir en X"),
        Network::Instagram => t!("Abrir en Instagram"),
        Network::Facebook => t!("Abrir en Facebook"),
    }
}

// MARK: Composer preview cards (above the textarea)

pub fn composer_tray(room: &Room, cx: &mut Context<Room>) -> Option<Div> {
    if room.parts.social.pending.is_empty() {
        return None;
    }
    let l = Look::of(cx);
    let surface = tint(l.paper, l.card, 0.55);
    let cards: Vec<AnyElement> = room
        .parts
        .social
        .pending
        .iter()
        .enumerate()
        .map(|(n, post)| {
            let url = post.url.clone();
            let author = post.display_author();
            let meta = subtitle_meta(post);
            let has_avatar = !post.avatar.is_empty();
            // Only show the trailing network mark when the avatar holds a photo (otherwise the avatar circle already shows the network mark).
            let show_network = has_avatar && post.network != Network::X;
            let body: String = if post.loading {
                t!("Cargando publicación…").into()
            } else if !post.text.is_empty() {
                let flat = post.text.split_whitespace().collect::<Vec<_>>().join(" ");
                if flat.chars().count() > 140 {
                    format!("{}…", flat.chars().take(139).collect::<String>())
                } else {
                    flat
                }
            } else {
                post.short_url()
            };
            let close = tap(SharedString::from(format!("unsocial-{n}")), move |p, _, _| {
                div()
                    .size(px(20.0 * p.scale))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(l.ink.opacity(0.09 * p.light))
                    .child(glyph("x", 13.0 * p.scale, l.soft))
            })
            .size(px(20.0))
            .on_click(cx.listener(move |room, _, _, cx| {
                cx.stop_propagation();
                if n < room.parts.social.pending.len() {
                    room.parts.social.pending.remove(n);
                    cx.notify();
                }
            }));

            let avatar = avatar_view(post, 28.0, &l, cx);
            let thumb = picture(&post.media, false, cx).map(|art| {
                div()
                    .flex_none()
                    .size(px(36.0))
                    .rounded(px(8.0))
                    .overflow_hidden()
                    .border_1()
                    .border_color(l.line)
                    .child(img(art).size_full().rounded(px(8.0)).object_fit(ObjectFit::Cover))
            });

            div()
                .id(SharedString::from(format!("composer-social-{n}")))
                .w_full()
                .flex()
                .items_center()
                .gap(px(9.0))
                .px(px(10.0))
                .py(px(8.0))
                .rounded(px(15.0))
                .bg(surface)
                .border_1()
                .border_color(l.line)
                .hover(|s| s.border_color(l.ink.opacity(0.22)))
                .cursor_pointer()
                .on_click(move |_, _, cx| cx.open_url(&url))
                .child(avatar)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .min_w_0()
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(12.5))
                                        .line_height(px(16.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(l.ink)
                                        .child(author),
                                )
                                .when(post.verified, |d| d.child(verified_badge(13.0)))
                                .when(!meta.is_empty(), |d| {
                                    d.child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(12.0))
                                            .line_height(px(16.0))
                                            .text_color(l.soft)
                                            .child(meta),
                                    )
                                })
                                .when(show_network, |d| {
                                    d.child(
                                        svg()
                                            .data(network_svg(post.network))
                                            .flex_none()
                                            .size(px(11.5))
                                            .text_color(l.faint),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(12.5))
                                .line_height(px(16.0))
                                .text_color(if post.loading { l.faint } else { l.soft })
                                .child(body),
                        ),
                )
                .children(thumb)
                .child(
                    div()
                        .flex_none()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(tip(format!("tip-unsocial-{n}"), t!("Quitar publicación")).edge(Edge::Trailing).child(close)),
                )
                .into_any_element()
        })
        .collect();

    Some(div().w_full().flex().flex_col().gap(px(6.0)).children(cards))
}

// MARK: Independent chat post card (above user's prompt bubble)

pub fn chat_card(key: &str, post: &Post, cx: &mut App) -> AnyElement {
    let l = Look::of(cx);
    // Clean, theme-integrated rounded card matching the reference proportions.
    let surface = tint(l.paper, l.card, 0.35);
    let url = post.url.clone();
    let author = post.display_author();
    let meta = subtitle_meta(post);
    // Keep X cards ultra-clean like the reference when resolved; show subtle mark on IG/FB when avatar holds a photo.
    let show_network = post.network != Network::X && !post.avatar.is_empty();
    let avatar = avatar_view(post, 34.0, &l, cx);
    let media = picture(&post.media, false, cx).map(|art| {
        div()
            .mt(px(4.0))
            .w_full()
            .h(px(176.0))
            .rounded(px(13.0))
            .overflow_hidden()
            .border_1()
            .border_color(l.line)
            .child(img(art).size_full().rounded(px(13.0)).object_fit(ObjectFit::Cover))
    });

    let body: Option<AnyElement> = if post.loading {
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .pt(px(2.0))
                .child(div().h(px(10.0)).w(relative(0.88)).rounded_full().bg(l.ink.opacity(0.08)))
                .child(div().h(px(10.0)).w(relative(0.62)).rounded_full().bg(l.ink.opacity(0.06)))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(l.faint)
                        .child(t!("Cargando publicación…")),
                )
                .into_any_element(),
        )
    } else if !post.text.is_empty() {
        let shown = if post.text.chars().count() > 420 {
            format!("{}…", post.text.chars().take(419).collect::<String>())
        } else {
            post.text.clone()
        };
        Some(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .text_size(px(14.5))
                .line_height(px(20.5))
                .text_color(l.ink)
                .children(shown.split('\n').map(|line| {
                    div().w_full().child(if line.is_empty() { " ".to_owned() } else { line.to_owned() })
                }))
                .into_any_element(),
        )
    } else if media.is_none() {
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .text_size(px(12.5))
                .line_height(px(17.0))
                .text_color(l.soft)
                .child(div().min_w_0().truncate().child(post.short_url()))
                .child(glyph("external-link", 12.0, l.faint))
                .into_any_element(),
        )
    } else {
        None
    };

    let card = div()
        .id(SharedString::from(format!("social-card {key}")))
        .min_w(px(240.0))
        .max_w(px(360.0))
        .flex()
        .flex_col()
        .gap(px(9.0))
        .px(px(15.0))
        .py(px(13.0))
        .rounded(px(22.0))
        .bg(surface)
        .border_1()
        .border_color(l.line)
        .hover(|s| s.border_color(l.ink.opacity(0.24)))
        .active(|s| s.opacity(0.86))
        .cursor_pointer()
        .on_click(move |_, _, cx| cx.open_url(&url))
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(9.0))
                .child(avatar)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            div()
                                .flex_shrink_0()
                                .max_w(px(145.0))
                                .truncate()
                                .text_size(px(14.5))
                                .line_height(px(19.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(l.ink)
                                .child(author),
                        )
                        .when(post.verified, |d| d.child(verified_badge(15.5)))
                        .when(!meta.is_empty(), |d| {
                            d.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(13.5))
                                    .line_height(px(19.0))
                                    .text_color(l.soft)
                                    .child(meta),
                            )
                        }),
                )
                .when(show_network, |d| {
                    d.child(
                        svg()
                            .data(network_svg(post.network))
                            .flex_none()
                            .size(px(13.0))
                            .text_color(l.faint),
                    )
                }),
        )
        .children(body)
        .children(media);

    tip(format!("tip-social {key}"), open_tip(post.network))
        .child(card)
        .into_any_element()
}

// MARK: Puppet commands for deterministic visual verification across themes & states

#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    if what != "social" {
        return false;
    }
    let (cmd, arg) = rest.split_once(' ').unwrap_or((rest, ""));
    let sample_avatar = if arg.is_empty() { String::new() } else { arg.trim().to_owned() };
    let tibo = Post {
        network: Network::X,
        url: "https://x.com/thsottiaux/status/2004261909033562246".into(),
        author: "Tibo".into(),
        handle: "thsottiaux".into(),
        verified: true,
        date: "2026-12-25".into(),
        text: "Reset lands before 1pm PST today. Hope you have a fabulous day.".into(),
        avatar: sample_avatar.clone(),
        media: String::new(),
        loading: false,
        ready: true,
    };
    let ig = Post {
        network: Network::Instagram,
        url: "https://www.instagram.com/p/C8v1J2xS1aB/".into(),
        author: "OpenAI".into(),
        handle: "openai".into(),
        verified: true,
        date: "2026-12-25".into(),
        text: "A closer look at how our team tests new workflows before shipping.".into(),
        avatar: sample_avatar.clone(),
        media: String::new(),
        loading: false,
        ready: true,
    };
    let fb_fallback = Post {
        network: Network::Facebook,
        url: "https://www.facebook.com/meta/posts/10115794132245541".into(),
        author: String::new(),
        handle: "meta".into(),
        verified: false,
        date: String::new(),
        text: String::new(),
        avatar: String::new(),
        media: String::new(),
        loading: false,
        ready: false,
    };

    match cmd {
        "demo" => {
            // Creates a clean demo conversation showing:
            // 1. Standalone X post card (like the reference) + assistant reply
            // 2. X post card above + user's separate prompt bubble below
            // 3. Instagram post + Facebook fallback preview in composer
            let chat_id = bruh_core::model::id();
            let mut m1 = bruh_core::model::Item::mine("");
            m1.posts = vec![tibo.clone()];
            let mut a1 = bruh_core::model::Item::note(
                "- El post de **@thsottiaux**, empleado de OpenAI enfocado en ChatGPT y Codex, anuncia que el reinicio de límites de uso se activa antes de la 1 pm PST este 25 de diciembre de 2026.\n- Forma parte de un mensaje navideño donde desea un día fabuloso a los usuarios.",
                false,
            );
            a1.client = Some(bruh_core::model::Client::Codex);
            a1.model = "gpt-5.4".into();
            let mut m2 = bruh_core::model::Item::mine("¿A qué hora de Perú sería la 1pm PST y qué implica esto para Codex?");
            m2.posts = vec![ig.clone()];
            let mut a2 = bruh_core::model::Item::note(
                "La 1:00 p. m. PST equivale a las **4:00 p. m. (hora de Perú, UTC-5)**.",
                false,
            );
            a2.client = Some(bruh_core::model::Client::Codex);
            a2.model = "gpt-5.4".into();

            let now = bruh_core::model::now();
            let chat = bruh_core::model::Chat {
                id: chat_id.clone(),
                title: "Post de @thsottiaux".into(),
                created: now,
                updated: now,
                items: vec![m1, a1, m2, a2],
                ..bruh_core::model::Chat::default()
            };
            room.desk.stand(|s| {
                s.chats.insert(0, chat);
            });
            room.show(Some(chat_id), window, cx);
            room.parts.social.pending = vec![tibo, fb_fallback];
            room.fields.text.update(cx, |f, cx| f.set_value("Resume este hilo en 3 puntos clave", window, cx));
        }
        "composer" => {
            room.parts.social.pending = vec![tibo];
        }
        "loading" => {
            let mut loading = tibo;
            loading.ready = false;
            loading.loading = true;
            loading.verified = false;
            loading.date.clear();
            loading.text.clear();
            loading.author.clear();
            loading.avatar.clear();
            room.parts.social.pending = vec![loading];
        }
        "clear" => {
            room.parts.social.pending.clear();
        }
        _ => return false,
    }
    room.remeasure();
    cx.notify();
    true
}
