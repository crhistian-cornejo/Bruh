//! What can be done with git from the bar over the field and from the surroundings: one button that is always the next step, and the
//! rest in its menu, each with the reason when it cannot be done.
use super::{controls, git::Head, look_at_git, menu::{self, Entry}};
use crate::{feel::{tap, tint}, look::*, room::Room, speech::tip::Named as _};
use bruh_ui::components::{Button, Frame, Spinner, Tone};
use bruh_core::git::{next::{Act, Stand}, server};
use gpui::{prelude::*, *};
use std::path::{Path, PathBuf};

/// The order they have in the menu: from the files to the server, and then what comes from it.
const GROUPS: [&[Act]; 3] = [&[Act::Commit, Act::CommitPush, Act::CommitPull], &[Act::Push, Act::Open], &[Act::Pull, Act::Sync, Act::Update]];

pub fn label(act: Act, s: &Stand) -> String {
    let some = |n: usize, one: &'static str, all: String| if n == 1 { one.to_owned() } else { all };
    match act {
        Act::Commit => "Commit".into(),
        Act::CommitPush if s.branch == s.trunk => tf!("Commit y push a {trunk}", trunk = s.trunk),
        Act::CommitPush => t!("Commit y push").into(),
        Act::CommitPull => t!("Commit y pull request").into(),
        Act::Push if s.up == 0 => "Push".into(),
        Act::Push => some(s.up, t!("Subir 1 commit"), tf!("Subir {n} commits", n = s.up)),
        Act::Pull if s.down == 0 => "Pull".into(),
        Act::Pull => some(s.down, t!("Bajar 1 commit"), tf!("Bajar {n} commits", n = s.down)),
        Act::Sync => t!("Sincronizar").into(),
        Act::Update => tf!("Actualizar con {trunk}", trunk = s.trunk),
        Act::Open => t!("Abrir pull request").into(),
        Act::Abort => tf!("Cancelar el {what}", what = s.paused.unwrap_or("rebase")),
    }
}
/// The same in few words, for the bar.
fn brief(act: Act, s: &Stand) -> String {
    match act {
        Act::CommitPush => t!("Commit y push").into(), Act::CommitPull => t!("Commit y PR").into(), Act::Push => "Push".into(), Act::Pull => "Pull".into(), Act::Update => t!("Actualizar").into(), Act::Open => t!("Abrir PR").into(), Act::Abort => t!("Cancelar").into(),
        act => label(act, s),
    }
}
fn icon(act: Act) -> &'static str {
    match act { Act::Commit | Act::CommitPush => "check", Act::CommitPull | Act::Open => "git-pull-request", Act::Push => "arrow-up", Act::Pull => "arrow-down", Act::Sync => "refresh-cw", Act::Update => "git-merge", Act::Abort => "x" }
}
fn doing(act: Act) -> &'static str {
    match act { Act::Commit | Act::CommitPush | Act::CommitPull => t!("Escribiendo el commit…"), Act::Push => t!("Subiendo…"), Act::Pull => t!("Bajando…"), Act::Sync => t!("Sincronizando…"), Act::Update => t!("Actualizando…"), Act::Open => t!("Abriendo la pull request…"), Act::Abort => t!("Cancelando…") }
}
/// What one of them does that its name does not say.
fn tells(act: Act, s: &Stand) -> String {
    match act {
        Act::Commit | Act::CommitPush | Act::CommitPull => t!("El mensaje se escribe solo, a partir de los cambios").into(),
        Act::Sync => t!("Baja lo del servidor, pone tus commits encima y los sube").into(),
        // One that others have is not written again.
        Act::Update if s.upstream => tf!("Une {trunk} a tu rama, sin cambiar lo que ya subiste", trunk = s.trunk),
        Act::Update => tf!("Rebase: pone tus commits encima de lo último de {trunk}", trunk = s.trunk),
        Act::Abort => t!("Deja la carpeta como estaba antes").into(),
        _ => String::new(),
    }
}

/// How the folder in sight stands, with the pull request of its conversation.
pub fn stand(room: &Room, head: &Head) -> Stand { head.stand(room.of(|c| c.ship.pull["state"] == "OPEN").unwrap_or(false)) }
/// What is being done there now, in words.
fn busy(room: &Room, folder: &Path) -> Option<String> {
    room.parts.typing.acting.as_ref().filter(|a| a.0 == folder).map(|a| room.of(|c| c.ship.busy.clone()).filter(|b| !b.is_empty()).unwrap_or_else(|| doing(a.1).into()))
}
/// Who works in the conversation has the files in its hands.
fn held(room: &Room, act: Act) -> Option<&'static str> { (room.live() && !matches!(act, Act::Push | Act::Open)).then(|| t!("Espera a que termine o detén la tarea.")) }

pub fn run(room: &mut Room, folder: PathBuf, act: Act, cx: &mut Context<Room>) {
    if room.parts.typing.acting.is_some() { return; }
    let (desk, chat) = (room.desk.clone(), room.chat.clone());
    let engine = room.of(|c| c.engine.clone()).unwrap_or_else(|| room.new.engine.clone());
    room.parts.typing.acting = Some((folder.clone(), act));
    room.notice = None;
    cx.notify();
    cx.spawn(async move |this, cx| {
        let (at, whose) = (folder.clone(), chat.clone());
        let done = cx.background_executor().spawn(async move {
            let words = if act.commits() || act == Act::Open { crate::life::commits::write(engine.client, &engine.model, &at, matches!(act, Act::CommitPull | Act::Open)) } else { Default::default() };
            let done = desk.act(&at, whose.as_deref(), act, &words, false);
            if let Some(chat) = &whose { desk.shipping_over(chat); }
            done
        }).await;
        let _ = this.update(cx, |room, cx| {
            room.parts.typing.acting = None;
            // The bar already tells what went up, came down and was committed.
            let quiet = matches!(act, Act::Commit | Act::Push | Act::Pull | Act::CommitPush);
            match done {
                Ok(said) => room.notice = (!quiet && room.chat == chat).then_some(said),
                Err(why) if server::clashed(&why) && room.chat == chat && chat.is_some() => room.parts.typing.clash = Some((folder, act, why)),
                Err(why) => room.notice = Some(why),
            }
            look_at_git(room, cx).detach();
            cx.notify();
        });
    }).detach();
}
/// Gives the union that clashed to the model of the conversation, that knows what its changes were for.
fn settle(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some((_, act, _)) = room.parts.typing.clash.take() else { return };
    let words = if act == Act::Sync { t!("Haz un rebase de esta rama sobre su rama del servidor y resuelve los conflictos conservando la intención de los dos lados. Comprueba que todo compila y pasan las pruebas. No hagas push.") }
        else { t!("Pon esta rama al día con la rama principal del servidor y resuelve los conflictos conservando la intención de los dos lados: rebase si nunca se subió, merge si ya se subió. Comprueba que todo compila y pasan las pruebas. No hagas push.") };
    if let Some(id) = room.chat.clone() { room.desk.send_with(&id, words, vec![]); }
    let _ = window;
    cx.notify();
}

fn entries(room: &Entity<Room>, folder: &Path, cx: &App) -> Vec<Entry> {
    let state = room.read(cx);
    let s = stand(state, &state.parts.typing.head.1);
    let weak = room.downgrade();
    let row = |act: Act| {
        let (weak, folder) = (weak.clone(), folder.to_owned());
        let why = held(state, act).or_else(|| s.refuses(act));
        let entry = Entry::row(label(act, &s), move |_, cx| { let _ = weak.update(cx, |room, cx| run(room, folder.clone(), act, cx)); }).icon(icon(act)).enabled(why.is_none());
        match why.map(str::to_owned).unwrap_or_else(|| tells(act, &s)) { n if n.is_empty() => entry, n => entry.note(n) }
    };
    if s.paused.is_some() { return vec![row(Act::Abort)]; }
    let mut all = vec![];
    for group in GROUPS {
        // What makes no sense here is not there: without a server there is nothing to push to.
        let some: Vec<Entry> = group.iter().filter(|a| s.remote || matches!(a, Act::Commit | Act::Update)).filter(|a| s.github || !matches!(a, Act::CommitPull | Act::Open)).filter(|a| s.branch != s.trunk || **a != Act::Update).map(|a| row(*a)).collect();
        if some.is_empty() { continue; }
        if !all.is_empty() { all.push(Entry::line()); }
        all.extend(some);
    }
    all
}
/// The next step, and its menu beside it. With nothing left to do only the menu stays.
fn chip_as(prefix: &'static str, room: &Room, head: &Head, folder: &Path, worded: bool, l: &Look, cx: &mut Context<Room>) -> Option<AnyElement> {
    if head.branch.is_empty() && head.paused.is_none() || !head.born { return None; }
    let (ink, soft) = (l.ink, l.soft);
    let s = stand(room, head);
    let now = busy(room, folder);
    let me = cx.entity().downgrade();
    let place = folder.to_owned();
    let more_id = SharedString::from(format!("{prefix}-acts"));
    let act_id = SharedString::from(format!("{prefix}-act"));
    let more = menu::trigger(more_id, false, move |_, cx| me.upgrade().map(|room| entries(&room, &place, cx)).unwrap_or_default(),
        div().w(px(20.0)).h(px(22.0)).flex().items_center().justify_center().rounded(crate::look::corner::SMALL).cursor_pointer().hover(move |d| d.bg(ink.opacity(0.08))).child(controls::sym(if s.next().is_none() && now.is_none() { "ellipsis" } else { "chevron-down" }, 12.0, soft))).flex_none().aria_label(t!("Más acciones de git"));
    let main = now.map(|now| div().h(px(22.0)).px(px(6.0)).flex().items_center().gap(px(5.0)).text_color(soft).child(Spinner::new(soft)).when(worded, |d| d.child(now)).into_any_element()).or_else(|| {
        let act = s.next()?;
        let off = held(room, act);
        let (words, sign, to) = (brief(act, &s), icon(act), folder.to_owned());
        let tip = off.map(str::to_owned).unwrap_or_else(|| { let t = tells(act, &s); if t.is_empty() { label(act, &s) } else { t } });
        Some(tap(act_id, move |p, _, _| {
            let tone = tint(ink.opacity(0.85), ink, p.light);
            div().h(px(22.0)).px(px(if worded { 7.0 } else { 4.0 })).flex().items_center().gap(px(4.0)).rounded(crate::look::corner::SMALL).bg(ink.opacity(0.07 + 0.06 * p.light)).when(off.is_some(), |d| d.opacity(0.5)).text_color(tone).child(controls::sym(sign, 13.0 * p.scale, tone)).when(worded, |d| d.font_weight(FontWeight::MEDIUM).whitespace_nowrap().child(words.clone()))
        }).flex_none().says(tip, "").aria_label(SharedString::from(label(act, &s))).when(off.is_none(), |d| d.on_click(cx.listener(move |room, _, _, cx| run(room, to.clone(), act, cx)))).into_any_element())
    });
    Some(div().flex().flex_none().items_center().gap(px(1.0)).children(main).child(more).into_any_element())
}
/// Inline status pill for the Entorno branch row when the repo is clean («Todo al día · ⋯»).
/// Opening its menu stops propagation so clicking the pill doesn't navigate away from the branch row.
pub fn clean_pill(room: &Room, head: &Head, folder: &Path, l: &Look, cx: &mut Context<Room>) -> Option<AnyElement> {
    if head.branch.is_empty() || head.paused.is_some() || !head.born { return None; }
    if room.parts.typing.clash.as_ref().is_some_and(|c| c.0 == folder) { return None; }
    let s = stand(room, head);
    if s.next().is_some() || busy(room, folder).is_some() { return None; }
    let (ink, soft) = (l.ink, l.soft);
    let me = cx.entity().downgrade();
    let place = folder.to_owned();
    let face = div()
        .h(px(22.0))
        .px(px(8.0))
        .flex()
        .items_center()
        .gap(px(5.0))
        .rounded(crate::look::corner::BUTTON)
        .bg(ink.opacity(0.06))
        .hover(move |d| d.bg(ink.opacity(0.11)))
        .cursor_pointer()
        .text_size(px(11.5))
        .line_height(px(14.0))
        .text_color(soft)
        .whitespace_nowrap()
        .child(t!("Todo al día"))
        .child(controls::sym("ellipsis", 11.0, soft));
    Some(
        div()
            .flex_none()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                menu::trigger("place-acts-clean", false, move |_, cx| me.upgrade().map(|room| entries(&room, &place, cx)).unwrap_or_default(), face)
                    .aria_label(t!("Más acciones de git")),
            )
            .into_any_element(),
    )
}
/// Compact inline git row under the Entorno branch row: omitted when clean (covered by `clean_pill`),
/// otherwise shows status text and the action pill side-by-side on one row (plus any clash card below).
pub fn place_card(room: &Room, head: &Head, folder: &Path, l: &Look, cx: &mut Context<Room>) -> Option<AnyElement> {
    if head.branch.is_empty() && head.paused.is_none() || !head.born { return None; }
    let s = stand(room, head);
    let has_clash = room.parts.typing.clash.as_ref().is_some_and(|c| c.0 == folder);
    if s.next().is_none() && busy(room, folder).is_none() && !has_clash && head.paused.is_none() {
        return None;
    }
    let words = standing(&s);
    let chip = chip_as("place", room, head, folder, true, l, cx);
    Some(
        div()
            .pl(px(36.0))
            .pr(px(8.0))
            .pt(px(2.0))
            .pb(px(6.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(words))
                    .children(chip),
            )
            .children(clash(room, folder, l, cx))
            .into_any_element(),
    )
}
/// How it stands in one line, for the surroundings: only what is not where it should be.
pub fn standing(s: &Stand) -> String {
    let mut all: Vec<String> = vec![];
    if let Some(what) = s.paused { all.push(tf!("{what} a medias", what = what)); }
    if s.files > 0 { all.push(tf!("{} por confirmar", bruh_core::desk::counted(s.files))); }
    if s.up > 0 { all.push(if s.up == 1 { t!("1 commit por subir").into() } else { tf!("{n} commits por subir", n = s.up) }); }
    if s.down > 0 { all.push(if s.down == 1 { t!("1 commit por bajar").into() } else { tf!("{n} commits por bajar", n = s.down) }); }
    if s.over > 0 { all.push(tf!("{trunk} va {n} por delante", trunk = s.trunk, n = s.over)); }
    if all.is_empty() { t!("Todo al día").into() } else { all.join(" · ") }
}
/// A union that clashed: what happened, and who can settle it.
pub fn clash(room: &Room, folder: &Path, l: &Look, cx: &mut Context<Room>) -> Option<AnyElement> {
    let (_, _, why) = room.parts.typing.clash.as_ref().filter(|c| c.0 == folder)?;
    let act = |id: &'static str, words: &'static str, main: bool| Button::new(id, words).frame(Frame::SMALL).tone(if main { Tone::Ink } else { Tone::Grey });
    Some(div().w_full().p(px(10.0)).rounded(px(10.0)).bg(l.ink.opacity(0.05)).flex().flex_col().gap(px(8.0)).text_size(px(12.5)).line_height(px(17.0)).child(why.clone())
        .child(div().flex().flex_wrap().gap(px(8.0))
            .child(act("clash-ask", t!("Que lo resuelva"), true).on_click(cx.listener(|room, _, window, cx| settle(room, window, cx))))
            .child(act("clash-leave", t!("Dejarlo"), false).on_click(cx.listener(|room, _, _, cx| { room.parts.typing.clash = None; cx.notify(); }))))
        .into_any_element())
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::{Act, Stand, label, standing, tells};
    #[test]
    fn it_says_how_many_and_where_to() {
        let s = Stand { branch: "main".into(), trunk: "main".into(), up: 2, down: 1, files: 3, ..Stand::default() };
        assert_eq!((label(Act::Push, &s), label(Act::Pull, &s), label(Act::CommitPush, &s)), ("Subir 2 commits".into(), "Bajar 1 commit".into(), "Commit y push a main".into()));
        assert_eq!(standing(&s), "3 archivos por confirmar · 2 commits por subir · 1 commit por bajar");
        assert_eq!(standing(&Stand { files: 0, up: 0, down: 0, ..s }), "Todo al día");
    }
    #[test]
    fn updating_says_when_it_writes_history_again() {
        let s = Stand { trunk: "main".into(), ..Stand::default() };
        assert!(tells(Act::Update, &s).starts_with("Rebase") && !tells(Act::Update, &Stand { upstream: true, ..s }).starts_with("Rebase"));
    }
}
