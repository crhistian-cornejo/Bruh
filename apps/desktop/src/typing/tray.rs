//! The files waiting next to the field (`AttachmentView.swift`): a small picture of each image, and a capsule with the name of
//! anything else. Clicking an image opens it large in the chat viewer; clicking another file shows it in its folder; the cross takes it out. And what is pasted that is not text.
use crate::speech::tip::Named as _;
use super::controls;
use crate::feel::tap;
use crate::look::Look;
use crate::room::Room;
use gpui::{prelude::*, *};
use std::path::{Path, PathBuf};

pub fn is_image(path: &str) -> bool { Path::new(path).extension().and_then(|e| e.to_str()).is_some_and(|e| ["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff"].contains(&e.to_ascii_lowercase().as_str())) }
/// The pictures and the recordings only: the documents stand behind the field (`sheets`).
/// `apart` is one that has its own place there.
pub fn view(files: &[String], apart: Option<&str>, cx: &mut Context<Room>) -> Stateful<Div> { laid(files, true, apart, |room, n| if n < room.files.len() { room.files.remove(n); }, cx) }
/// The same, for files that are kept elsewhere: `drop` takes one out.
pub fn shelf(files: &[String], drop: impl Fn(&mut Room, usize) + Clone + 'static, cx: &mut Context<Room>) -> Stateful<Div> { laid(files, false, None, drop, cx) }
fn laid(files: &[String], pictures: bool, apart: Option<&str>, drop: impl Fn(&mut Room, usize) + Clone + 'static, cx: &mut Context<Room>) -> Stateful<Div> {
    let l = Look::of(cx);
    let images: Vec<(usize, PathBuf, SharedString)> = files.iter().enumerate()
        .filter(|(_, f)| is_image(f) && Some(f.as_str()) != apart)
        .map(|(i, f)| (i, PathBuf::from(f), SharedString::from(format!("tray·{i}·{f}"))))
        .collect();
    // Those of the field have a number, which is how they are named in the words.
    let named = pictures;
    let side = if named { 48.0 } else { 42.0 };
    let all = files.iter().enumerate().filter(|(_, f)| Some(f.as_str()) != apart).filter(|(_, f)| !pictures || is_image(f) || crate::sound::is_audio(f)).map(|(n, file)| {
        let name = Path::new(file).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let (path, drop) = (PathBuf::from(file), drop.clone());
        let item: AnyElement = if is_image(file) {
            let here = SharedString::from(format!("tray·{n}·{file}"));
            let away = crate::cards::out(&here, cx);
            let images = images.clone();
            let label = SharedString::from(tf!("Imagen: {name}", name = name));
            let inside = div().relative().size(px(side)).rounded(px(12.0)).bg(l.ink.opacity(0.09))
                // Without a name a GIF stays on its first frame.
                .when(!away, |d| d.child(img(crate::shown::at(path.clone(), side, side)).size_full().rounded(px(12.0)).object_fit(ObjectFit::Cover).id(("waiting", n))))
                .child(crate::cards::placed(here, 12.0));
            crate::cards::files::menu(
                div().id(("file", n)).cursor_pointer().active(|s| s.opacity(0.82)).child(inside)
                    .says(label.clone(), "").aria_label(label)
                    .on_click(move |_, window, cx| {
                        let slides = images.iter().map(|(_, p, spot)| crate::cards::Slide {
                            path: p.clone(),
                            ratio: image::image_dimensions(p).map_or(1.0, |(w, h)| w.max(1) as f32 / h.max(1) as f32),
                            spot: spot.clone(),
                        }).collect();
                        let at = images.iter().position(|a| a.0 == n).unwrap_or(0);
                        crate::cards::enlarge(crate::cards::Slides { all: slides, at, by: t!("Tus adjuntos").into(), follow: None }, window, cx);
                    }),
                path,
            ).into_any_element()
        } else if crate::sound::is_audio(file) {
            crate::cards::files::menu(div().id(("file", n)).child(crate::sound::player(SharedString::from(format!("suena·{n}·{file}")), file, l.ink, cx)), path).into_any_element()
        } else {
            let inside = crate::cards::files::offered(&path, l.ink, cx);
            let said = SharedString::from(if cfg!(windows) { tf!("Mostrar «{name}» en el Explorador", name = name) } else { tf!("Mostrar «{name}» en Finder", name = name) });
            div().id(("file", n)).cursor_pointer().active(|s| s.opacity(0.82)).child(inside).says(said, "").aria_label(SharedString::from(tf!("Adjunto: {name}", name = name)))
                .on_click(move |_, _, cx| cx.reveal_path(&path))
                .into_any_element()
        };
        let number = named.then(|| super::images::number(files, n)).flatten().map(|number| mark(n, number, &l, cx));
        let over = SharedString::from(format!("tray-item {n}"));
        div().relative().flex_none().group(over.clone())
            .child(item).children(number)
            // With a number, the cross waits for the pointer: it would be the second thing over a small picture.
            .child(div().absolute().when(named, |d| d.opacity(0.0).group_hover(over, |s| s.opacity(1.0))).top(px(-6.0)).right(px(-6.0)).occlude().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(tap(("unfile", n), move |_, _, _| div().size(px(18.0)).rounded(crate::look::corner::SMALL).bg(black().opacity(0.75)).flex().items_center().justify_center().child(controls::sym("x", 11.0, white()))).size(px(18.0))
                .says(t!("Quitar"), "").aria_label(SharedString::from(tf!("Quitar {name}", name = name)))
                .on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); drop(room, n); cx.notify(); }))))
    }).collect::<Vec<_>>();
    div().id("tray").flex().gap(px(8.0)).when(named, |d| d.pl(px(4.0))).pt(px(6.0)).pr(px(6.0)).overflow_x_scroll().children(all)
}

/// The number of an image, in its corner. A click names it in the message.
fn mark(n: usize, number: usize, l: &Look, cx: &mut Context<Room>) -> AnyElement {
    let (ground, ink) = (crate::look::ground(l), l.ink);
    div().absolute().left(px(3.0)).bottom(px(3.0)).occlude().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(tap(("image-number", n), move |p, _, _| div().h(px(16.0)).min_w(px(16.0)).px(px(4.0)).rounded(px(5.0)).bg(ground.opacity(0.92)).border_1().border_color(ink.opacity(0.14 + 0.2 * p.light))
            .flex().items_center().justify_center().text_size(px(10.0)).line_height(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(ink).child(number.to_string()))
            .says(tf!("Mencionar la imagen {number}", number = number), "").aria_label(SharedString::from(tf!("Mencionar la imagen {number}", number = number)))
            .on_click(cx.listener(move |room, _, window, cx| { cx.stop_propagation(); super::images::name(room, number, window, cx); }))).into_any_element()
}

/// A file or a picture on the clipboard goes to the tray. Text is left to the field.
pub fn paste(item: &ClipboardItem, room: &WeakEntity<Room>, cx: &mut App) -> bool {
    pasted(item, room, |room, paths, cx| {
        // What is pasted goes where the caret is: the images are named there.
        room.parts.typing.images.pasted += paths.iter().filter(|p| is_image(&p.to_string_lossy())).count();
        room.attach(paths, cx);
    }, cx)
}
/// The same, for whoever keeps its files elsewhere.
pub fn pasted(item: &ClipboardItem, room: &WeakEntity<Room>, take: impl FnOnce(&mut Room, &[PathBuf], &mut Context<Room>) + 'static, cx: &mut App) -> bool {
    let paths: Vec<PathBuf> = item.entries().iter().filter_map(|e| match e { ClipboardEntry::ExternalPaths(p) => Some(p.paths().to_vec()), _ => None }).flatten().collect();
    if !paths.is_empty() { let _ = room.update(cx, |room, cx| take(room, &paths, cx)); return true; }
    if item.entries().iter().any(|e| matches!(e, ClipboardEntry::String(_))) { return false; }
    let Some(image) = item.entries().iter().find_map(|e| match e { ClipboardEntry::Image(i) => Some(i.clone()), _ => None }) else { return false };
    let end = match image.format { ImageFormat::Jpeg => "jpg", ImageFormat::Webp => "webp", ImageFormat::Gif => "gif", ImageFormat::Tiff => "tiff", ImageFormat::Bmp => "bmp", _ => "png" };
    let folder = bruh_core::store::home().join("pegado");
    // Each its own name: two pasted before sending are two.
    let name = tf!("Imagen pegada.{end}", end = end);
    let file = std::iter::once(folder.join(&name)).chain((2..).map(|n| folder.join(name.replace(&format!(".{end}"), &format!(" {n}.{end}"))))).find(|f| !f.exists() || f.metadata().and_then(|m| m.modified()).is_ok_and(|at| at.elapsed().is_ok_and(|past| past.as_secs() > 86400))).unwrap_or_default();
    let room = room.clone();
    cx.spawn(async move |cx| {
        let written = file.clone();
        let done = cx.background_executor().spawn(async move { std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(&written, &image.bytes)) }).await;
        if done.is_ok() { let _ = room.update(cx, |room, cx| take(room, &[file], cx)); }
    }).detach();
    true
}
