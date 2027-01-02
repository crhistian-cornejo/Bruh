//! The terminals beside the chat, each conversation with its own: their panel at the right, its tabs and the commands of the chat that run in it
//! (`Sources/Room/{Terminals,TerminalView,Runs}.swift`). The shells are of `bruh_system::shell`, the cells of `bruh_core::term`.
mod page;
mod runs;
mod screen;
pub(crate) use screen::accents;
mod session;
mod tabs;

pub(crate) use page::add_button;
pub use page::stage;
pub use runs::{button as run_button, under as run_under};

use crate::question::{self, Asked};
use crate::{own::Owned, room::{Room, Side}, stage as window_stage};
use bruh_system::{chime::Chime, shell::{Heard, Shell}};
use futures::{SinkExt, StreamExt, channel::mpsc, executor::block_on};
use gpui::*;
use session::Step;
use std::{path::{Path, PathBuf}, time::{Duration, Instant}};

actions!(terminal, [Copy, Paste, SelectAll, NewTab, Toggle]);

/// What this part keeps in the window.
#[derive(Default)]
pub struct State {
    /// The ones of each conversation. By itself, the ones in front.
    pub(crate) tabs: Owned<tabs::Tabs>,
    focus: Option<FocusHandle>,
    keys: Option<Entity<screen::Keys>>,
    /// The keyboard is for the terminal as soon as it is drawn.
    wanted: bool,
    /// Where the cells are, and the pointer holding over them.
    bounds: Bounds<Pixels>,
    dragging: bool,
    metrics: Option<screen::Metrics>,
    accent: Option<(bool, (Hsla, Hsla))>,
}

impl State {
    /// That terminal, in front or not: what runs in one goes on while another conversation is looked at.
    fn one(&mut self, id: u64) -> Option<&mut session::Session> { self.tabs.all_mut().find_map(|tabs| tabs.get(id)) }
}
/// Another conversation comes to the front, with its own terminals.
pub fn turn(room: &mut Room, who: &str) {
    let state = &mut room.parts.terminal;
    state.tabs.turn(who, |_| tabs::Tabs::default());
    (state.wanted, state.dragging) = (false, false);
}
/// Closes the ones out of sight that nobody will come back to. `stays` is told whose they are and whether something runs in them.
pub fn drop(room: &mut Room, stays: impl Fn(&str, bool) -> bool) {
    for mut gone in room.parts.terminal.tabs.keep(|who, tabs| stays(who, tabs.busy())) { for one in &mut gone.all { one.close(); } }
}

/// Once, with the window just made.
pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let me = cx.weak_entity();
    let focus = cx.focus_handle();
    let keys = cx.new(|_| screen::Keys { room: me.clone(), marked: String::new() });
    (room.parts.terminal.focus, room.parts.terminal.keys) = (Some(focus), Some(keys));
    runs::start(room.desk.home.join("terminal-ejecutados.txt"), me.clone(), cx);
    let mac = cfg!(target_os = "macos");
    let inside = Some("Terminal");
    let mut all = vec![];
    if mac {
        all.extend([KeyBinding::new("cmd-c", Copy, inside), KeyBinding::new("cmd-v", Paste, inside), KeyBinding::new("cmd-a", SelectAll, inside), KeyBinding::new("cmd-t", NewTab, inside)]);
    } else {
        all.extend([KeyBinding::new("ctrl-shift-c", Copy, inside), KeyBinding::new("ctrl-shift-v", Paste, inside), KeyBinding::new("ctrl-v", Paste, inside), KeyBinding::new("ctrl-shift-a", SelectAll, inside), KeyBinding::new("ctrl-shift-t", NewTab, inside)]);
    }
    cx.bind_keys(all);
    // The keys of the window that a shell also uses are its own while it has the keyboard.
    if !mac { cx.bind_keys(["ctrl-b", "ctrl-w", "ctrl-n", "ctrl-q", "ctrl-,", "ctrl-."].map(|k| KeyBinding::new(k, gpui::NoAction {}, inside))); }
    let (me_toggle, main) = (me.clone(), window.window_handle());
    App::on_action(cx, move |_: &Toggle, cx| { let me = me_toggle.clone(); cx.defer(move |cx| { let _ = main.update(cx, |_, window, cx| me.update(cx, |room, cx| toggle(room, window, cx))); }); });
    App::on_action(cx, move |_: &NewTab, cx| { let _ = me.update(cx, |room, cx| { add_in_focused_pane(room, cx); }); });
    // Closing Bruh tells every shell and what it runs to leave.
    cx.on_app_quit(|room, _| { for tabs in room.parts.terminal.tabs.all_mut() { for one in &mut tabs.all { one.close(); } } async {} }).detach();
}
/// Something of the desk changed.
pub fn changed(_: &mut Room, _: &mut Window, _: &mut Context<Room>) {}
/// Nothing goes over the window, but with every frame the terminal in front follows the folder of the chat.
pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if room.side == Some(Side::Terminal) && room.parts.stage.roomy() {
        let (id, place) = (room.parts.terminal.tabs.now().id, place(room));
        open(room, id, &place, cx);
    } else if room.parts.terminal.focus.as_ref().is_some_and(|f| f.is_focused(window)) {
        // What is written goes back to the chat when the terminal leaves.
        room.fields.text.update(cx, |f, cx| f.focus(window, cx));
    }
    None
}
/// Its rows in Ajustes › Aspecto, if it has any.

/// The folder of the chat or the agent in front, or home.
fn place(room: &Room) -> PathBuf {
    if let Some(agent) = &room.parts.sides.agent {
        return room.desk.read(|s| s.crew.member(agent).and_then(|m| m.profile.folder.clone())).map(PathBuf::from).filter(|p| p.is_dir()).unwrap_or_else(bruh_core::process::home);
    }
    let chat = room.of(|c| c.copy.as_ref().map(|c| c.path.clone()).or_else(|| c.project.clone())).flatten();
    chat.or_else(|| room.chat.is_none().then(|| room.new.folder()).flatten()).map(PathBuf::from).filter(|p| p.is_dir()).unwrap_or_else(bruh_core::process::home)
}

/// Whether a command is running in the terminals in front.
pub fn working(room: &Room) -> bool { room.parts.terminal.tabs.busy() }

/// Active terminal session id for the current conversation/agent.
pub(crate) fn current_id(room: &Room) -> u64 { room.parts.terminal.tabs.now().id }
/// Tab title for a terminal session in `pane_header` (folder name + index when duplicated, e.g. `dev-sandbox 2`).
pub(crate) fn tab_title(room: &Room, id: Option<u64>) -> String {
    let tabs = &room.parts.terminal.tabs;
    let id = id.unwrap_or_else(|| tabs.now().id);
    let name = tabs.name(id);
    if !name.is_empty() && name != t!("Terminal") {
        return name;
    }
    place(room)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| t!("Terminal").into())
}
/// Whether a specific terminal session is currently running a command.
pub(crate) fn tab_busy(room: &Room, id: Option<u64>) -> bool {
    let tabs = &room.parts.terminal.tabs;
    let id = id.unwrap_or_else(|| tabs.now().id);
    tabs.all.iter().find(|t| t.id == id).is_some_and(|t| t.working || t.busy())
}
/// Short folder path tooltip for a terminal tab.
pub(crate) fn tab_folder_tip(room: &Room, id: Option<u64>) -> Option<String> {
    let tabs = &room.parts.terminal.tabs;
    let id = id.unwrap_or_else(|| tabs.now().id);
    let folder = tabs.all.iter().find(|t| t.id == id)?.folder.as_deref()?;
    Some(match folder.strip_prefix(bruh_core::process::home()) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => Path::new("~").join(rest).display().to_string(),
        Err(_) => folder.display().to_string(),
    })
}
/// Select a specific terminal session when its top-level tab pill is clicked.
pub(crate) fn select_session(room: &mut Room, id: Option<u64>, cx: &mut Context<Room>) {
    if let Some(id) = id {
        if room.parts.terminal.tabs.all.iter().any(|t| t.id == id) {
            pick(room, id);
        }
    }
    show(room, cx);
}
/// Create a new shell session and open it directly as a top-level tab in `pane_idx` (zero nested sub-tabs).
pub(crate) fn add_in_panel(room: &mut Room, pane_idx: usize, cx: &mut Context<Room>) {
    let Some(id) = room.parts.terminal.tabs.add() else { return };
    room.parts.terminal.wanted = true;
    let place = place(room);
    open(room, id, &place, cx);
    let who = room.whose();
    room.parts.sides.deck.of_mut(&who).open_tab(pane_idx, crate::room::panel::deck::Tab::Terminal(Some(id)));
    room.side = Some(Side::Terminal);
    cx.notify();
}
/// Create a new shell session inside whichever pane is focused (`⌘T`).
pub(crate) fn add_in_focused_pane(room: &mut Room, cx: &mut Context<Room>) {
    let who = room.whose();
    let pane = room.parts.sides.deck.of(&who).map_or(0, |w| w.focused_pane());
    add_in_panel(room, pane, cx);
}
/// Close the underlying shell session when its top-level terminal tab is closed (asks first if a command is running).
pub(crate) fn close_session(room: &mut Room, id: u64, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.terminal.tabs.all.len() > 1 {
        ask_close(room, id, window, cx);
    }
}

/// Shows the panel of the terminal and gives it the keyboard.
pub fn show(room: &mut Room, cx: &mut Context<Room>) {
    if room.side != Some(Side::Terminal) {
        room.parts.terminal.tabs.settle();
        room.side = Some(Side::Terminal);
    }
    // The shell starts now, without waiting for the panel to be drawn.
    let (id, place) = (room.parts.terminal.tabs.now().id, place(room));
    open(room, id, &place, cx);
    let who = room.whose();
    room.parts.sides.deck.of_mut(&who).sync_side(Side::Terminal, None, None, None, Some(id));
    room.parts.terminal.wanted = true;
    cx.notify();
}
/// ⌘J: there and away.
pub fn toggle(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.side == Some(Side::Terminal) { room.side = None; return cx.notify(); }
    if !room.parts.stage.roomy() { window_stage::grow(room, window, cx); }
    show(room, cx);
}
fn pick(room: &mut Room, id: u64) {
    let state = &mut room.parts.terminal;
    state.tabs.pick(id);
    state.wanted = true;
}
/// With something running in it, it asks first.
fn ask_close(room: &mut Room, id: u64, window: &mut Window, cx: &mut Context<Room>) {
    if !room.parts.terminal.one(id).is_some_and(|t| t.at_work()) { return close(room, id, cx); }
    let asked = Asked::new("terminal", t!("¿Cerrar esta terminal?"), t!("Cerrar y detener"), move |room, _, cx| close(room, id, cx)).says(t!("Lo que está en marcha en ella se detendrá.")).loses();
    question::ask(room, asked, window, cx);
}
fn close(room: &mut Room, id: u64, cx: &mut Context<Room>) {
    let state = &mut room.parts.terminal;
    // The question may have been answered with another conversation in front.
    let Some(tabs) = state.tabs.all_mut().find(|tabs| tabs.all.iter().any(|t| t.id == id)) else { return };
    let ended = tabs.close(id);
    state.wanted = true;
    ran(room, ended, cx);
    cx.notify();
}

/// Starts in the folder of the chat. When that changes it follows, unless something is running.
fn open(room: &mut Room, id: u64, place: &Path, cx: &mut Context<Room>) {
    if room.parts.terminal.one(id).is_some_and(|t| t.wants(place)) { begin(room, id, place, cx); }
}
fn begin(room: &mut Room, id: u64, place: &Path, cx: &mut Context<Room>) {
    let Some(one) = room.parts.terminal.one(id) else { return };
    let generation = one.begin(place);
    let (columns, rows, folder) = (one.grid.columns as u16, one.grid.rows as u16, place.to_owned());
    flush(room, id, cx);
    cx.spawn(async move |room, cx| {
        // A few pieces of room: a flood of text waits in the shell and not in front of the user.
        let (mut tell, mut news) = mpsc::channel::<Heard>(2);
        let shell = cx.background_executor().spawn(async move { Shell::start(&folder, columns, rows, move |heard| block_on(tell.send(heard)).is_ok()) }).await;
        let current = room.update(cx, |room, cx| {
            let Some(one) = room.parts.terminal.one(id).filter(|t| t.generation == generation) else { return false };
            one.started(shell);
            flush(room, id, cx);
            seen(room, id, cx);
            true
        });
        if !matches!(current, Ok(true)) { return; }
        while let Some(heard) = news.next().await {
            let going = room.update(cx, |room, cx| {
                let Some(one) = room.parts.terminal.one(id).filter(|t| t.generation == generation) else { return false };
                one.hear(heard);
                flush(room, id, cx);
                look(room, id, cx);
                seen(room, id, cx);
                true
            });
            if !matches!(going, Ok(true)) { break; }
        }
    }).detach();
    cx.notify();
}
/// Redraws only when what changed is in sight.
fn seen(room: &mut Room, id: u64, cx: &mut Context<Room>) {
    if room.parts.sides.drawn == Some(Side::Terminal) && room.parts.terminal.tabs.now().id == id { cx.notify(); }
}
/// Looks, a moment after it said something, whether a command is running.
fn look(room: &mut Room, id: u64, cx: &mut Context<Room>) {
    let Some(one) = room.parts.terminal.one(id).filter(|t| !t.looking) else { return };
    one.looking = true;
    cx.spawn(async move |room, cx| {
        cx.background_executor().timer(Duration::from_millis(250)).await;
        let _ = room.update(cx, |room, cx| {
            let Some(one) = room.parts.terminal.one(id) else { return };
            one.looking = false;
            let now = one.at_work();
            if one.working != now {
                one.working = now;
                // Its dot is in the terminal tabs and in the panel capsule, whichever panel tab is in front.
                if room.parts.sides.drawn.is_some() { cx.notify(); }
            }
        });
    }).detach();
}
/// How the commands of a terminal ended: their marks, their sound and the file.
fn flush(room: &mut Room, id: u64, cx: &mut Context<Room>) {
    let Some(ended) = room.parts.terminal.one(id).map(|t| std::mem::take(&mut t.ended)) else { return };
    ran(room, ended, cx);
}
fn ran(room: &mut Room, ended: Vec<(String, i32)>, cx: &mut Context<Room>) {
    if ended.is_empty() { return; }
    for (mark, code) in ended {
        cx.default_global::<runs::Runs>().end(&mark, code);
        // Cut short by the user is not a failure.
        room.body.chimes.play(if code == 0 { Chime::Ran } else if code < 0 { Chime::Stop } else { Chime::Fail });
    }
    runs::keep(cx);
    cx.refresh_windows();
}

fn write(room: &mut Room, text: &str, cx: &mut Context<Room>) {
    let id = room.parts.terminal.tabs.now().id;
    if room.parts.terminal.tabs.now_mut().type_in(text) {
        let folder = room.parts.terminal.tabs.now().folder.clone().unwrap_or_else(bruh_core::process::home);
        begin(room, id, &folder, cx);
    }
    look(room, id, cx);
}
fn copy(room: &mut Room, cx: &mut Context<Room>) {
    if let Some(text) = room.parts.terminal.tabs.now().copied() { cx.write_to_clipboard(ClipboardItem::new_string(text)); }
}
fn paste(room: &mut Room, cx: &mut Context<Room>) {
    let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) else { return };
    let text = bruh_core::term::pasted(&text, room.parts.terminal.tabs.now().grid.bracketed);
    write(room, &text, cx);
}

/// Runs a command of the chat in a terminal of Bruh. `false` when something else is running in all of them.
pub fn play(room: &mut Room, command: &str, mark: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let place = place(room);
    let Some(id) = room.parts.terminal.tabs.ready(&place) else { if room.parts.stage.roomy() { show(room, cx); } return false };
    cx.default_global::<runs::Runs>().start(mark);
    if !room.parts.stage.roomy() { window_stage::grow(room, window, cx); }
    show(room, cx);
    open(room, id, &place, cx);
    if !room.parts.terminal.one(id).is_some_and(|t| t.alive()) { begin(room, id, &place, cx); }
    let Some(one) = room.parts.terminal.one(id) else { return true };
    if one.ask(command, mark) { follow(id, cx); }
    flush(room, id, cx);
    cx.refresh_windows();
    true
}
/// Waits for the shell to take the command and then for how it ends.
fn follow(id: u64, cx: &mut Context<Room>) {
    cx.spawn(async move |room, cx| {
        let since = Instant::now();
        loop {
            cx.background_executor().timer(Duration::from_millis(100)).await;
            let step = room.update(cx, |room, cx| {
                let step = room.parts.terminal.one(id).map_or(Step::Gone, |t| t.settle(since));
                flush(room, id, cx);
                if step == Step::Sent { look(room, id, cx); }
                step
            });
            match step { Ok(Step::Wait) => continue, Ok(Step::Sent) => break, _ => return }
        }
        let sent = Instant::now();
        loop {
            cx.background_executor().timer(Duration::from_millis(200)).await;
            let done = room.update(cx, |room, cx| {
                let done = room.parts.terminal.one(id).is_none_or(|t| t.follow(sent));
                flush(room, id, cx);
                done
            });
            if !matches!(done, Ok(false)) { return; }
        }
    }).detach();
}

impl Room {
    /// The button of the terminal, in the tabs of the panel.
    pub(crate) fn open_terminal(&mut self, cx: &mut Context<Room>) { show(self, cx) }
}

/// An order of the script that looks at the window. `true` when it was for this part.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let (first, more) = rest.split_once(' ').unwrap_or((rest, ""));
    let unescaped = |t: &str| t.replace("\\e", "\x1b").replace("\\r", "\r").replace("\\n", "\n").replace("\\a", "\x07").replace("\\t", "\t");
    if what != "term" { return false; }
    let id = room.parts.terminal.tabs.now().id;
    match first {
        "show" => toggle(room, window, cx),
        "loose" => room.new.project = None,
        // Fixed words for the pictures, without a shell to say anything else.
        "feed" => { let one = room.parts.terminal.tabs.now_mut(); if one.alive() { let folder = one.folder.clone().unwrap_or_default(); one.close(); one.folder = Some(folder); one.stays = true; one.grid.feed(b"\x1bc"); } one.grid.feed(unescaped(more).as_bytes()); }
        "type" => write(room, &unescaped(more), cx),
        "key" => { if let Some(text) = screen::sequence(more, Modifiers::default(), false) { write(room, &text, cx) } }
        "new" => add_in_focused_pane(room, cx),
        "close" => close(room, id, cx),
        "ask-close" => ask_close(room, id, window, cx),
        "pick" => { if let Some(id) = more.parse::<usize>().ok().and_then(|n| room.parts.terminal.tabs.all.get(n)).map(|t| t.id) { pick(room, id) } }
        "roll" => room.parts.terminal.tabs.now_mut().roll(more.parse().unwrap_or(0.0)),
        "select" => { let n: Vec<usize> = more.split(' ').filter_map(|v| v.parse().ok()).collect(); if let [a, b, c, d] = n[..] { room.parts.terminal.tabs.now_mut().pick = Some(((a, b), (c, d))); } }
        "copy" => copy(room, cx),
        // The button of the n-th block of commands of the chat in front, as if pressed.
        "card" => {
            let chat = room.current();
            let block = chat.iter().flat_map(|c| &c.items).filter(|i| !i.mine).flat_map(|i| i.text.split("```").skip(1).step_by(2).filter_map(move |b| { let (language, code) = b.split_once('\n')?; let command = bruh_core::term::commands(code.trim_end(), language)?; Some((bruh_system::shell::mark(&format!("{}\n{command}", i.id)), command)) })).nth(more.parse().unwrap_or(0));
            if let Some((mark, command)) = block { window.defer(cx, move |window, cx| runs::press(&mark, &command, window, cx)); }
        }
        "play" => { let mark = bruh_system::shell::mark(more); eprintln!("ejecutar: {}", play(room, more, &mark, window, cx)); }
        "say" => { let grid = &room.parts.terminal.tabs.now().grid; eprintln!("--- {}x{}\n{}\n---", grid.columns, grid.rows, grid.text((0, 0), (grid.count() - 1, grid.columns)).trim_end()); }
        _ => eprintln!("no conozco «term {rest}»"),
    }
    cx.notify();
    true
}
