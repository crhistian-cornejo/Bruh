//! Bruh for Mac and Windows, from one source. `bruh-native mcp <file>` is the thread between a client and the tools of Bruh.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#[macro_use]
extern crate bruh_lang;
mod aide;
mod alive;
mod archive;
mod body;
mod clients;
mod coding;
mod finish;
mod owner;
mod interface;
mod parts;
mod stage;
mod starts;
mod card;
mod canvas;
mod float;
mod callcard;
mod newproject;
mod science;
mod notch;
mod aside;
mod swarm;
mod spaces;
mod threads;
mod waits;
mod explorer;
mod library;
mod palette;
mod pane;
mod pulls;
mod question;
mod recent;
mod only;
mod tunes;
mod speech;
mod cards;
mod typing;
mod usage;
#[cfg(target_os = "macos")]
mod dock;
mod dock_cli;
mod sides;
mod shortcuts;
mod hotkeys;
mod computer;
mod simulator;
mod terminal;
mod review;
mod names;
mod outputs;
mod own;
mod scenery;
mod crew;
mod decode;
mod cursor;
mod face;
mod glass;
mod hello;
mod inbox;
mod landscape;
mod life;
mod look;
mod peers;
mod remote;
mod room;
mod social;
mod web;
mod zoom;
mod dressing;
mod quiz;
mod figures;
mod bases;
mod scholar;
mod tools;
mod links;
mod sound;
mod shown;
mod math;

// The pieces of every screen live in `crates/ui`. These are the names the window has always called them by.
pub(crate) use bruh_ui::{glass as frost, icons as symbols, motion as feel};
use bruh_core::{desk::Desk, store};
use gpui::{prelude::*, *};
use gpui_component::Root;
use std::{cell::OnceCell, collections::HashMap, path::Path, rc::Rc};

actions!(bruh, [Quit, NewChat, TogglePanel, StopTask]);

/// The words of the components themselves, in the language of the app.
pub(crate) fn set_component_locale() {
    gpui_component::set_locale(match bruh_lang::now() { bruh_lang::Lang::Es => "es", bruh_lang::Lang::En => "en", bruh_lang::Lang::Zh => "zh-CN" });
}

fn main() {
    // Forward GPUI's Subsecond patch logs to stderr in hot-reload sessions; Bruh has no global logger otherwise.
    #[cfg(all(debug_assertions, feature = "hot-reload"))]
    {
        struct HotLog;
        impl log::Log for HotLog {
            fn enabled(&self, meta: &log::Metadata) -> bool { meta.target().starts_with("gpui::hot_reload") }
            fn log(&self, record: &log::Record) { if self.enabled(record.metadata()) { eprintln!("[hot-reload] {}", record.args()); } }
            fn flush(&self) {}
        }
        static HOT_LOG: HotLog = HotLog;
        let _ = log::set_logger(&HOT_LOG).map(|()| log::set_max_level(log::LevelFilter::Info));
    }
    // The memory of the Mac read it already from `Info.plist`: it is for Bruh and not for the agents and commands it starts.
    // SAFETY: nothing else runs yet.
    #[cfg(target_os = "macos")]
    unsafe { std::env::remove_var("MallocSpaceEfficient") };
    #[cfg(target_os = "macos")]
    if bruh_hands::mac::checked() { return; }
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Grok's file of tools is the same for every turn, so the door of each comes in the environment.
    if args == ["mcp"] { if let Some(door) = std::env::var_os("BRUH_DOOR") { return bruh_core::door::serve(Path::new(&door)); } }
    if let [mode, file, rest @ ..] = &args[..] && mode == "tool" { std::process::exit(bruh_core::door::shell::run(Path::new(file), rest)); }
    if let [mode, file] = &args[..] { if mode == "mcp" { return bruh_core::door::serve(Path::new(file)); } }
    // Talking with the agents from a terminal, with the app open.
    if let [mode, rest @ ..] = &args[..] && mode == "chat" {
        let home = store::home();
        bruh_lang::set(bruh_lang::choose(&bruh_system::prefs::Prefs::at(home.join("sistema.json")).text("language")));
        std::process::exit(bruh_core::door::chat::run(&home, rest));
    }
    // Headless peer/phone host for Mac Mini or servers without opening a GPUI window.
    if let [mode, rest @ ..] = &args[..] && mode == "dock" {
        std::process::exit(dock_cli::run(rest));
    }
    let Some(mut only) = only::take(&store::home()) else { return };
    let (knock, mut knocks) = futures::channel::mpsc::unbounded();
    only.listen(move || { let _ = knock.unbounded_send(()); });
    #[cfg(target_os = "macos")]
    bruh_system::simulator::tools_path(bruh_core::process::path());
    let desk = Desk::open(store::home(), HashMap::new());
    // Before anything says a word.
    let sys_prefs = bruh_system::prefs::Prefs::at(desk.home.join("sistema.json"));
    bruh_lang::set(bruh_lang::choose(&sys_prefs.text("language")));
    bruh_ui::tips::stay_clear_of(scenery::rim);
    bruh_ui::beat::heed(bruh_ui::beat::Mood { saving: scenery::power::saving, resting: scenery::power::resting });
    bruh_ui::components::menu::inside(scenery::rim);
    symbols::set_style(symbols::Style::from_key(&sys_prefs.text("iconStyle")));
    let own_pointer = sys_prefs.on("ownPointer", true);
    zoom::choose(sys_prefs.number(zoom::KEY, zoom::USUAL as f64));
    dressing::choose_chat(sys_prefs.number(dressing::CHAT, dressing::WIDTHS[0] as f64));
    dressing::choose_corners(sys_prefs.number(dressing::CORNERS, 100.0));
    interface::choose(sys_prefs.on(interface::PREF, true));
    coding::choose_size(sys_prefs.number(coding::SIZE, 12.0));
    coding::choose_colours(&sys_prefs.text(coding::COLOURS));
    let letter = sys_prefs.text(dressing::LETTER);
    // And the language he is spoken to in, from what was last said to him.
    desk.read(|s| { let mut last: Vec<_> = s.talks().collect(); last.sort_by(|a, b| b.updated.total_cmp(&a.updated)); last.iter().take(6).flat_map(|c| c.items.iter().rev().filter(|i| i.mine).take(4)).find_map(|i| bruh_lang::tongue(&i.text)).map(bruh_lang::speak) });
    let app = gpui_platform::application().with_assets(typing::Assets);
    // The window and what it shows, for the Dock to ask for them.
    let front: Rc<OnceCell<(AnyWindowHandle, WeakEntity<room::Room>)>> = Rc::default();
    let asked = front.clone();
    app.on_reopen(move |cx| if let Some((window, room)) = asked.get() { let room = room.clone(); window.update(cx, |_, window, cx| room.update(cx, |room, cx| stage::reopen(room, window, cx)).ok()).ok(); });
    let asked = front.clone();
    let (links, mut threads) = futures::channel::mpsc::unbounded();
    app.on_open_urls(move |urls| {
        if let Some(id) = urls.iter().find_map(|url| bruh_core::git::thread(url)) { let _ = links.unbounded_send(id.to_owned()); }
    });
    let target = front.clone();
    app.run(move |cx| {
        cx.spawn(async move |cx| while let Some(id) = futures::StreamExt::next(&mut threads).await {
            if let Some((window, room)) = target.get() {
                let _ = window.update(cx, |_, window, cx| room.update(cx, |room, cx| {
                    if room.desk.read(|s| s.chat(&id).is_some()) {
                        stage::open(room, stage::Page::Chat, window, cx);
                        room.show(Some(id), window, cx);
                    }
                }));
            }
        }).detach();
        cx.spawn(async move |cx| while futures::StreamExt::next(&mut knocks).await.is_some() {
            if let Some((window, room)) = asked.get() { let room = room.clone(); window.update(cx, |_, window, cx| room.update(cx, |room, cx| stage::reopen(room, window, cx)).ok()).ok(); }
        }).detach();
        gpui_component::init(cx);
        // Its own words: the menu of a field, the search in a code.
        set_component_locale();
        dressing::load(cx);
        dressing::choose_letter(&letter, cx);
        look::dress(None, cx);
        cursor::start(own_pointer, cx);
        pane::watch(cx);
        // The ones the user can change are in `hotkeys`.
        cx.bind_keys([KeyBinding::new(if cfg!(target_os = "macos") { "cmd-q" } else { "ctrl-q" }, Quit, None)]);
        cx.on_action(|_: &Quit, cx| cx.quit());
        let closing = desk.clone();
        cx.on_app_quit(move |cx| { inbox::note::stop(cx); let desk = closing.clone(); async move { desk.close(); bruh_core::flow::chrome::close(); if let Some(line) = bruh_system::waline::line() { line.stop(); } } }).detach();
        cx.on_window_closed(|cx, _| if cx.windows().is_empty() { cx.quit() }).detach();
        // Out of sight until it is asked for, and without a frame of its own: it is a card beside him or the big chat, and `stage` makes
        // it one or the other. As a panel, writing in the card does not take the front from the app in use.
        let options = WindowOptions {
            focus: false, show: false, kind: WindowKind::PopUp, is_movable: false, titlebar: None, window_background: WindowBackgroundAppearance::Transparent,
            window_bounds: Some(WindowBounds::centered(None, size(px(416.0), px(526.0)), cx)), ..WindowOptions::default()
        };
        cx.open_window(options, move |window, cx| {
            window.observe_window_appearance(|w, cx| {
                look::dress(Some(w), cx);
                #[cfg(target_os = "macos")]
                cx.spawn(async move |_| stage::under::dress()).detach();
            }).detach();
            let room = cx.new(|cx| room::Room::new(desk, window, cx));
            shortcuts::install(&room, window, cx);
            #[cfg(feature = "puppet")]
            if let Some(script) = std::env::var("BRUH_SCRIPT").ok().and_then(|f| std::fs::read_to_string(f).ok()) { room::puppet::act(room.clone(), script, window, cx); }
            let _ = front.set((window.window_handle(), room.downgrade()));
            cx.new(|cx| Root::new(room, window, cx))
        }).detach();
    });
    drop(only);
}
