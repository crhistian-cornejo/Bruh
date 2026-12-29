//! The page «Música» of the settings: what he is connected to, how he thinks, the widgets, the lyrics, the dance and what he keeps.
use super::{dance, deck::{self, Tile}, glyphs, now::Now};
use crate::{look::{Look, glyph}, room::{Room, settings::kit}};
use bruh_system::music::Choice;
use gpui::{prelude::*, *};

fn choose(room: &mut Room, choice: Choice) { if let Some(m) = &mut room.music { m.choose(choice) } }

pub fn page(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let on = room.body.prefs.on("music", true);
    if room.music.is_none() && on { room.tune(true, cx); }
    let follow = kit::switch("music-follow", on, window, cx, |room, on, _, cx| room.tune(on, cx));
    let lit = |room: &Room, name: &str| room.parts.sides.nav.lit == Some(name);
    let first = kit::row(t!("Seguir lo que suena"), t!("Sin esto Bruh no mira tus reproductores."), None, Some(follow), lit(room, "Seguir lo que suena"), cx);
    let Some(now) = super::now(room) else { return vec![kit::group("", None, vec![first], "", cx).into_any_element()] };
    let mut all = vec![kit::group("", None, vec![first], "", cx).into_any_element(), services(room, &now, window, cx)];
    let c = now.choices.clone();
    let row = |room: &Room, name: &'static str, title: &'static str, note: SharedString, control: AnyElement, cx: &App| kit::row(title, note, None, Some(control), lit(room, name), cx);

    let how = kit::menu("music-comments", "", vec![("1".into(), t!("Burbuja").into()), ("2".into(), t!("Con voz").into()), ("3".into(), t!("No").into())], c.comments.clamp(1, 3).to_string().into(), cx, |room, _, choice, _| choose(room, Choice::Comments(choice.parse().unwrap_or(1))));
    let agent = kit::switch("music-agent", room.body.prefs.on("musicAgent", true), window, cx, |room, on, _, _| room.body.prefs.set("musicAgent", on));
    let tips = kit::switch("music-tips", c.tips, window, cx, |room, on, _, _| choose(room, Choice::Tips(on)));
    all.push(kit::group(t!("Inteligencia"), None, vec![
        row(room, "Elegir con tu agente", t!("Elegir con tu agente"), t!("Recibe lo que pides, lo que suena y lo que Bruh recuerda de ti, nunca tu historial.").into(), agent, cx),
        row(room, "Comentarios de Bruh", t!("Comentarios de Bruh"), "".into(), how, cx),
        row(room, "Sugerencias ocasionales", t!("Sugerencias ocasionales"), t!("Con un tempo parecido.").into(), tips, cx)], "", cx).into_any_element());

    let (floating, locked) = (room.parts.tunes.deck.floating, room.parts.tunes.deck.locked);
    let over = kit::switch("music-floating", floating, window, cx, |room, on, _, cx| deck::float(room, on, cx));
    let lock = kit::switch("music-lock", locked, window, cx, |room, on, _, _| { room.parts.tunes.deck.locked = on; room.body.prefs.set("musicLockTile", on); });
    let act = cx.weak_entity();
    let lock = div().flex().items_center().gap(px(10.0)).child(kit::button("music-rehearse", t!("Vista previa"), false, cx).on_click(move |_, _, cx| deck::rehearse(&act, cx))).child(lock).into_any_element();
    let notch = kit::switch("notch-music", crate::notch::wanted(room, cx), window, cx, |room, on, _, _| room.body.prefs.set("notchMusic", on));
    let files = kit::switch("notch-files", crate::notch::takes_files(room, cx), window, cx, |room, on, _, _| room.body.prefs.set("notchTray", on));
    let work = kit::switch("notch-work", crate::notch::tells_work(room), window, cx, |room, on, _, _| room.body.prefs.set("notchWork", on));
    let tiles = tiles(room, &now, window, cx);
    all.push(kit::group(t!("Widgets"), None, vec![tiles,
        row(room, "Encima de las ventanas", t!("Encima de las ventanas"), "".into(), over, cx),
        row(room, "En la pantalla de bloqueo", t!("En la pantalla de bloqueo"), t!("Quien esté delante verá qué suena y podrá pausarlo.").into(), lock, cx),
        row(room, "Hilos y agentes en el notch", t!("Hilos y agentes en el notch"), t!("Quién trabaja y qué acaba de terminar.").into(), work, cx),
        row(room, "Música en el notch", t!("Música en el notch"), "".into(), notch, cx),
        row(room, "Archivos en el notch", t!("Archivos en el notch"), t!("Arrástralos arriba para tenerlos a mano. No se copian ni se mueven.").into(), files, cx)], "", cx).into_any_element());

    let shown = kit::switch("music-lyrics", c.show_lyrics, window, cx, |room, on, _, _| choose(room, Choice::ShowLyrics(on)));
    let online = kit::switch("music-lrclib", c.online_lyrics, window, cx, |room, on, _, _| choose(room, Choice::OnlineLyrics(on)));
    let other = kit::switch("music-translate", c.translate, window, cx, |room, on, _, _| choose(room, Choice::Translate(on)));
    all.push(kit::group(t!("Letra"), None, vec![
        row(room, "Letra en el busto", t!("Letra en el busto"), "".into(), shown, cx),
        row(room, "Buscar en LRCLIB", t!("Buscar en LRCLIB"), t!("Recibe el título y el artista cuando el reproductor no trae la letra.").into(), online, cx),
        row(room, "Traducir a tu idioma", t!("Traducir a tu idioma"), if c.translate && !now.translation_status.is_empty() { now.translation_status.clone().into() } else { t!("Con los idiomas instalados en tu equipo.").into() }, other, cx)], "", cx).into_any_element());

    let dances = kit::switch("music-dance", now.active, window, cx, |room, on, _, cx| super::dancing(room, on, cx));
    let only = kit::switch("music-only", c.players_only, window, cx, |room, on, _, _| choose(room, Choice::PlayersOnly(on)));
    let detail = kit::switch("music-detail", c.detail, window, cx, |room, on, _, _| choose(room, Choice::Detail(on)));
    let offers = kit::switch("music-offers", now.offers, window, cx, |room, on, _, _| choose(room, Choice::Offers(on)));
    let held = room.parts.tunes.level.get_or_insert_with(|| cx.new(|_| false)).clone();
    let me = cx.weak_entity();
    let level = crate::scenery::slider(c.intensity as f32, 0.0, 1.15, 170.0, held, move |v, _, _, cx| { let _ = me.update(cx, |room, cx| { choose(room, Choice::Intensity(v as f64)); cx.notify(); }); }, cx);
    let previewing = now.previewing;
    let probe = kit::button("music-try", if previewing { t!("Bailando…") } else { t!("Probar") }, false, cx).on_click(cx.listener(move |room, _, _, cx| if !previewing { super::preview(room, cx) })).into_any_element();
    let mut steps = vec![];
    // What he hears is seen while he hears it.
    if now.active || previewing { super::stage::again("music-wave", 33, window, cx); steps.push(div().w_full().p(px(8.0)).child(dance::wave(&now)).into_any_element()); }
    steps.extend([
        row(room, "Bailar con la música", if cfg!(windows) { t!("Bailar con el audio del PC") } else { t!("Bailar con el audio del Mac") }, t!("Sin usar el micrófono.").into(), dances, cx),
        row(room, "Solo reproductores", t!("Solo reproductores"), if c.players_only { t!("Solo baila con Apple Music, Spotify, YouTube Music y Ableton Live.") } else { t!("En otras apps filtra la voz hablada.") }.into(), only, cx),
        row(room, "Ondas, puntas y glitch", t!("Ondas, puntas y glitch"), "".into(), detail, cx),
        row(room, "Avisar si suena música y no bailo", t!("Avisar si suena música y no bailo"), t!("Una vez al día como mucho.").into(), offers, cx),
        row(room, "Intensidad", t!("Intensidad"), "".into(), level, cx),
        row(room, "Probar el baile", t!("Probar el baile"), "".into(), probe, cx)]);
    all.push(kit::group(t!("Baile"), None, steps, "", cx).into_any_element());
    all.push(history(room, window, cx));
    all
}

fn services(room: &mut Room, now: &Now, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let logo = |app: &str| Some(glyphs::mark(glyphs::service(app), 28.0, l.ink));
    let mut rows = vec![];
    // It needs nothing: it plays through its app and the rest is in its public pages. Whoever once joined their account can still leave it.
    let account = room.music.as_ref().map(|m| m.account()).filter(|a| a.connected());
    let control = account.is_some().then(|| kit::button("spotify-out", t!("Desconectar"), false, cx).on_click(cx.listener(move |room, _, _, cx| { if let Some(a) = &account { a.leave(); } if let Some(m) = &mut room.music { m.load_shelf(true) } cx.notify(); })).into_any_element());
    rows.push(kit::row("Spotify", if control.is_some() { t!("Conectado con tu cuenta.") } else { t!("Se conecta sola con la app. Tus playlists públicas y las que abriste hace poco.") }, logo("Spotify"), control, room.parts.sides.nav.lit == Some("Spotify"), cx));
    if cfg!(target_os = "macos") {
        let (open, refused) = room.music.as_ref().map(|m| (m.view.open.iter().any(|a| a == "Music"), m.view.refused.iter().any(|a| a == "Music"))).unwrap_or_default();
        let (note, control) = if refused && open {
            (t!("Falta el permiso de Automatización."), Some(kit::button("apple-allow", t!("Abrir…"), false, cx).on_click(|_, _, cx| cx.open_url("x-apple.systempreferences:com.apple.preference.security?Privacy_Automation")).into_any_element()))
        } else if open { (t!("Conectado. Tu biblioteca y tus playlists."), None) }
        else { (t!("Se conecta sola al abrir la app Música."), Some(kit::button("apple-open", t!("Abrir"), false, cx).on_click(|_, _, cx| cx.open_url("music://")).into_any_element())) };
        rows.push(kit::row("Apple Music", note, logo("Music"), control, false, cx));
    } else { rows.push(kit::row("Apple Music", t!("Tu biblioteca, desde la app Música."), logo("Music"), None, false, cx)); }
    let tabs = kit::switch("music-tabs", now.choices.read_tabs, window, cx, |room, on, _, _| choose(room, Choice::ReadTabs(on)));
    rows.push(kit::row("YouTube Music", t!("Lee la pestaña de tu navegador."), logo("YouTube Music"), Some(tabs), room.parts.sides.nav.lit == Some("Leer la pestaña del navegador"), cx));
    let player = kit::menu("music-player", "", vec![("Auto".into(), t!("Automático").into()), ("Spotify".into(), "Spotify".into()), ("Music".into(), "Apple Music".into()), ("YouTube Music".into(), "YouTube Music".into())], now.choices.player.clone().into(), cx, |room, _, choice, _| choose(room, Choice::Player(choice.into())));
    rows.push(kit::row(t!("Reproducir en"), t!("Automático sigue al que esté sonando."), None, Some(player), room.parts.sides.nav.lit == Some("Reproducir en"), cx));
    kit::group(t!("Servicios"), None, rows, "", cx).into_any_element()
}
/// The widgets as they look, one beside the other. A press puts one on the desktop or takes it away.
fn tiles(room: &mut Room, now: &Now, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let act = cx.weak_entity();
    let look = room.parts.tunes.view.look;
    let mut still = now.clone();
    still.seen = false;
    let mut line = div().w_full().flex().flex_wrap().gap(px(8.0)).p(px(8.0));
    for tile in Tile::ALL {
        let on = room.parts.tunes.deck.tiles.contains(&tile);
        let picture = deck::art(tile, &still, look, if tile == Tile::Disc { 0.56 } else { 0.5 }, false, &act, window, cx);
        line = line.child(crate::feel::stir(("music-tile", tile as usize), div().id(("music-tile", tile as usize)).flex_1().min_w(px(186.0)).h(px(150.0)).rounded(px(8.0)).cursor_pointer().bg(l.ink.opacity(if on { 0.09 } else { 0.04 })).hover(move |s| s.bg(l.ink.opacity(0.11))).active(|s| s.opacity(0.85))
            .flex().flex_col().items_center().aria_label(bruh_lang::tr(tile.name()))
            .child(div().flex_1().min_h_0().flex().items_center().justify_center().child(picture))
            .child(div().w_full().h(px(32.0)).flex_none().px(px(10.0)).flex().items_center().justify_between().text_size(px(13.0)).child(bruh_lang::tr(tile.name()))
                .child(div().flex().items_center().gap(px(4.0)).text_size(px(12.0)).text_color(if on { l.ink } else { l.soft }).children(on.then(|| glyph("check", 14.0, l.ink))).child(if on { t!("Puesto") } else { t!("Poner") })))
            .on_click(cx.listener(move |room, _, _, cx| deck::toggle(room, tile, cx)))));
    }
    line.into_any_element()
}

fn history(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let Some((total, keeping)) = room.music.as_ref().map(|m| (m.listening.plays().len(), m.listening.keeping())) else { return div().into_any_element() };
    let keep = kit::switch("music-keep", keeping, window, cx, |room, on, _, _| if let Some(m) = &mut room.music { m.listening.set_keeping(on) });
    let mut rows = vec![kit::row(t!("Guardar lo que escucho"), if cfg!(windows) { t!("Solo en este PC.") } else { t!("Solo en este Mac.") }, None, Some(keep), room.parts.sides.nav.lit == Some("Guardar lo que escucho"), cx)];
    if total > 0 {
        let wipe = |room: &mut Room, on: bool, cx: &mut Context<Room>| { room.parts.tunes.forgetting = on; cx.notify(); };
        // It asks in place before anything goes.
        let asks = room.parts.tunes.forgetting;
        let control = if asks {
            div().flex().gap(px(8.0)).child(kit::button("music-forget-no", t!("Cancelar"), false, cx).on_click(cx.listener(move |room, _, _, cx| wipe(room, false, cx))))
                .child(kit::button("music-forget-yes", if total == 1 { tf!("Borrar {total} escucha", total = total) } else { tf!("Borrar {total} escuchas", total = total) }, true, cx).on_click(cx.listener(move |room, _, _, cx| { if let Some(m) = &mut room.music { m.listening.forget() } wipe(room, false, cx) }))).into_any_element()
        } else { kit::button("music-forget", t!("Borrar…"), true, cx).on_click(cx.listener(move |room, _, _, cx| wipe(room, true, cx))).into_any_element() };
        rows.push(kit::row(t!("Borrar el historial"), if asks { t!("No se puede deshacer.") } else { "" }, None, Some(control), room.parts.sides.nav.lit == Some("Borrar el historial"), cx));
    }
    kit::group(t!("Historial"), None, rows, "", cx).into_any_element()
}
