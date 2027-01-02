//! Over the field of a new conversation: the project it is about, where it works and its branch, as three words on the ground of the
//! page. Once it begins they are of its surroundings (`room::panel::place`).
use crate::speech::tip::Named as _;
use super::{controls, menu::{self, Entry}, places};
use crate::look::Look;
use crate::room::Room;
use gpui::{prelude::*, *};

/// Less than half of the field with one line in it: a corner that takes all of a side is a capsule, and would not follow the corners
/// the user chose.
pub const COMPOSER: f32 = 20.0;

/// The line over the field. It has no ground of its own: only its words, each with what it opens.
pub fn view(room: &mut Room, project: Option<&str>, cx: &mut Context<Room>) -> Div {
    super::follow_head(room, cx);
    let l = Look::of(cx);
    let me = cx.entity().downgrade();
    let peers = room.peers.list();
    let chosen_peer = room.chat.is_none().then(|| room.target_peer.clone()).flatten().and_then(|id| peers.iter().find(|p| p.id == id).cloned());
    // Capy-style machine selector when starting a new conversation and at least one peer computer is linked.
    let machine = (room.chat.is_none() && !peers.is_empty()).then(|| {
        let of = me.clone();
        let label = chosen_peer.as_ref().map(|p| p.name.clone()).unwrap_or_else(|| places::here().to_owned());
        let tip = chosen_peer.as_ref().map(|p| tf!("Trabajará en «{name}»", name = p.name)).unwrap_or_else(|| t!("Elegir equipo").to_owned());
        word("pill-machine", "laptop", label, 180.0, tip, l, move |_, cx| of.upgrade().map(|room| machines(&room, cx)).unwrap_or_default(), cx)
    });
    if chosen_peer.is_some() {
        return div().w_full().h(px(28.0)).mb(px(5.0)).px(px(6.0)).flex().items_center().gap(px(6.0)).children(machine).child(div().flex_1());
    }
    let now = project.map(str::to_owned);
    let name = now.as_deref().map_or_else(|| t!("Elegir proyecto").to_owned(), |p| crate::remote::name_of(p));
    let of = me.clone();
    let chooser = word("pill-project", if project.is_some() { "folder" } else { "folder-dashed" }, name, 180.0, t!("Elegir proyecto").into(), l, move |_, cx| of.upgrade().map(|room| projects(&room, now.as_deref(), cx)).unwrap_or_default(), cx);
    let head = &room.parts.typing.head.1;
    let (branch, born) = (head.branch.clone(), head.born);
    let stand = places::stand(room);
    // Out of git there is nowhere else to work.
    let place = (project.is_some() && (born || stand.copy.is_some())).then(|| {
        let of = me.clone();
        let tip = stand.fixed.map_or_else(|| match &stand.copy { Some(copy) => tf!("Trabaja en su worktree, en la rama {branch}", branch = copy.branch), None if stand.apart => t!("Trabajará en una copia, sin tocar tu carpeta").into(), None => t!("Trabajará en tu carpeta").into() }, str::to_owned);
        word("pill-place", "laptop", format!("{} · {}", places::here(), stand.words()), 280.0, tip, l, move |_, cx| of.upgrade().map(|room| places::ways(&room, cx)).unwrap_or_default(), cx)
    });
    let branch = (project.is_some() && !branch.is_empty()).then(|| word("pill-branch", "git-branch", branch.clone(), 170.0, tf!("Rama de git: {}", branch), l, move |_, cx| me.upgrade().map(|room| places::branches(&room, cx)).unwrap_or_default(), cx));
    div().w_full().h(px(28.0)).mb(px(5.0)).px(px(6.0)).flex().items_center().gap(px(6.0)).children(machine).child(chooser).children(place).child(div().flex_1()).children(branch)
}

fn machines(room: &Entity<Room>, cx: &App) -> Vec<Entry> {
    let weak = room.downgrade();
    let current = room.read(cx).target_peer.clone();
    let peers = room.read(cx).peers.list();
    let mut rows = vec![Entry::header(t!("Dónde trabajar"))];
    {
        let weak = weak.clone();
        rows.push(Entry::row(places::here(), move |_, cx| {
            let _ = weak.update(cx, |room, cx| { room.target_peer = None; cx.notify(); });
        }).icon("laptop").on(current.is_none()));
    }
    if !peers.is_empty() {
        rows.push(Entry::line());
        for p in peers {
            let weak = weak.clone();
            let id = p.id.clone();
            let on = current.as_deref() == Some(id.as_str());
            let note = match p.health {
                bruh_link::Health::Online => t!("Conectado"),
                bruh_link::Health::Expiring => t!("Por caducar"),
                bruh_link::Health::Expired => t!("Caducado"),
                bruh_link::Health::Idle => t!("Enlazado"),
            };
            rows.push(Entry::row(p.name, move |_, cx| {
                let _ = weak.update(cx, |room, cx| { room.target_peer = Some(id.clone()); cx.notify(); });
            }).icon("monitor").note(note).on(on));
        }
    }
    rows
}
/// One of them: its icon, what it says and the arrow. It comes to its full ink under the pointer.
#[allow(clippy::too_many_arguments)]
fn word(id: &'static str, icon: &'static str, words: String, most: f32, tip: String, l: Look, entries: impl Fn(&mut Window, &mut App) -> Vec<Entry> + 'static, cx: &mut Context<Room>) -> Stateful<Div> {
    let (ink, soft) = (l.ink, l.soft);
    let face = div().group(id).h(px(26.0)).min_w_0().px(px(7.0)).flex().items_center().gap(px(6.0)).rounded(crate::look::corner::ROW).cursor_pointer().text_size(px(12.5)).line_height(px(16.0)).text_color(ink.opacity(0.72)).hover(move |d| d.bg(ink.opacity(0.06)).text_color(ink))
        .child(controls::sym(icon, 15.0, ink.opacity(0.72)).flex_none()).child(div().min_w_0().max_w(px(most)).truncate().child(words)).child(controls::sym("chevron-down", 11.0, soft).flex_none());
    let (open, label) = (menu::is_open(cx), SharedString::from(tip));
    menu::trigger(id, true, entries, face).min_w(px(44.0)).flex_shrink(1.0).when(!open, |d| d.says(label.clone(), "")).aria_label(label)
}
pub(crate) fn projects(room: &Entity<Room>, now: Option<&str>, cx: &App) -> Vec<Entry> {
    let weak = room.downgrade();
    let to = |title: String, path: Option<String>| { let weak = weak.clone(); Entry::row(title, move |window, cx| { let _ = weak.update(cx, |room, cx| { crate::typing::additions::set_project(room, path.clone(), window, cx); cx.notify(); }); }).roomy() };
    let mut rows = vec![to(t!("Sin proyecto").into(), None).icon("folder-dashed").on(now.is_none()), Entry::line()];
    let all = room.read(cx).desk.read(|s| s.prefs.projects.clone());
    let any = !all.is_empty();
    for path in all {
        let chosen = now == Some(path.as_str());
        rows.push(to(crate::remote::name_of(&path), Some(path)).art("folder").on(chosen));
    }
    // With no projects the line under «Sin proyecto» already parts them.
    if any { rows.push(Entry::line()); }
    rows.extend(crate::newproject::entries(&weak));
    rows
}
