//! The way back and forward through what was in front, as in a browser. Whoever takes the user somewhere says nothing: it is seen here
//! that it changed, before each drawing.
use super::{Front, list_beside};
use crate::{crew::At, room::Room, stage::{self, Page}};
use gpui::{Context, Window, actions};

actions!(trail, [Back, Ahead]);
/// How many steps are kept.
const MOST: usize = 60;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { Back, Ahead }
/// One place: a page, with the conversation or the agent that was in it, and whether the list of threads was beside.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Spot { Talk(Option<String>), Beside(Front), Agent(String), Page(Page) }

#[derive(Default)]
pub struct Trail { back: Vec<Spot>, ahead: Vec<Spot>, now: Option<Spot> }
impl Trail {
    pub fn can(&self, way: Way) -> bool { !match way { Way::Back => &self.back, Way::Ahead => &self.ahead }.is_empty() }
    fn note(&mut self, spot: Spot) {
        if self.now.as_ref() == Some(&spot) { return; }
        if let Some(old) = self.now.replace(spot) {
            self.back.push(old);
            if self.back.len() > MOST { self.back.remove(0); }
            self.ahead.clear();
        }
    }
    /// The next place that way that still is, leaving the one in front on the other side.
    fn step(&mut self, way: Way, there: impl Fn(&Spot) -> bool) -> Option<Spot> {
        let (from, to) = match way { Way::Back => (&mut self.back, &mut self.ahead), Way::Ahead => (&mut self.ahead, &mut self.back) };
        while let Some(spot) = from.pop() {
            if !there(&spot) || self.now.as_ref() == Some(&spot) { continue; }
            to.extend(self.now.replace(spot.clone()));
            return Some(spot);
        }
        None
    }
}

/// Whether the way back is the one beside the buttons of the window: then no page has another in its header.
pub fn alone(room: &Room) -> bool { crate::interface::new() && room.parts.stage.roomy() }
/// Whether there is something open inside the page in front: back goes up from it first.
fn deep(room: &Room) -> bool {
    if room.side == Some(super::Side::Settings) { return true; }
    let p = &room.parts;
    match p.stage.page {
        Page::Chat => crate::crew::helpers::inside(room).is_some(),
        Page::Agents => matches!(p.crew.at, At::Form | At::Band | At::Helper(_)),
        Page::Pulls => crate::pulls::reading(room),
        Page::Archived => p.archive.selected.is_some(),
        Page::Automations => p.sides.nav.auto.form.is_some(),
        Page::Inbox => crate::inbox::reading(room),
        Page::Music => crate::tunes::deep(room),
        _ => false,
    }
}
/// Up from what is open inside the page. Settings go through their own pages, and from the first one to what was behind them.
fn up(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.side == Some(super::Side::Settings) { return room.leave_settings(window, cx); }
    match room.parts.stage.page {
        Page::Agents if !matches!(room.parts.crew.at, At::Helper(_)) => crate::crew::go(room, At::List, window, cx),
        Page::Chat | Page::Agents => crate::crew::leave(room, window, cx),
        Page::Pulls => crate::pulls::up(room, cx),
        Page::Archived => { crate::archive::back(room, window, cx); }
        Page::Automations => { crate::room::settings::automations::page::back(room, window, cx); }
        Page::Inbox => crate::inbox::up(room, window, cx),
        Page::Music => { crate::tunes::back(room, cx); }
        _ => {}
    }
}
/// Whether that button does something. Of a page nobody came to from anywhere, back goes to the chat.
pub fn can(room: &Room, way: Way) -> bool {
    if room.side == Some(super::Side::Settings) { return way == Way::Back || !room.parts.sides.nav.next.is_empty(); }
    room.parts.sides.trail.can(way) || way == Way::Back && (deep(room) || room.parts.stage.page != Page::Chat)
}

/// Where the user is. Nothing in the middle of something, as a form: it is not a place to come back to.
fn here(room: &Room) -> Option<Spot> {
    if !room.parts.stage.roomy() { return None; }
    if list_beside(room) { return super::front(room).map(Spot::Beside); }
    Some(match room.parts.stage.page {
        Page::Chat if room.parts.stage.browsing || room.parts.stage.choosing => return None,
        Page::Chat => Spot::Talk(room.chat.clone()),
        Page::Agents => match &room.parts.crew.at { At::Chat(id) => Spot::Agent(id.clone()), At::List => Spot::Page(Page::Agents), _ => return None },
        page => Spot::Page(page),
    })
}
pub fn note(room: &mut Room) { if let Some(spot) = here(room) { room.parts.sides.trail.note(spot); } }

pub fn go(room: &mut Room, way: Way, window: &mut Window, cx: &mut Context<Room>) {
    if !room.parts.stage.roomy() { return; }
    if way == Way::Back && crate::interface::new() && deep(room) { up(room, window, cx); return cx.notify(); }
    if room.side == Some(super::Side::Settings) { return room.step_page(false, cx); }
    // What changed since the last drawing counts too.
    note(room);
    let (talks, crew) = room.desk.read(|s| (s.chats.iter().map(|c| c.id.clone()).collect::<Vec<_>>(), s.crew.members.iter().map(|m| m.profile.id.clone()).collect::<Vec<_>>()));
    let there = |spot: &Spot| match spot {
        Spot::Talk(Some(id)) | Spot::Beside(Front::Talk(id)) => talks.contains(id),
        Spot::Agent(id) | Spot::Beside(Front::Agent(id)) => crew.iter().any(|m| m == bruh_core::crew::owner(id)),
        _ => true,
    };
    let Some(spot) = room.parts.sides.trail.step(way, there) else {
        if way == Way::Back && room.parts.stage.page != Page::Chat { stage::open(room, Page::Chat, window, cx); }
        return;
    };
    match spot {
        Spot::Talk(id) => { super::alone_again(room, cx); room.show(id, window, cx) }
        Spot::Beside(who) => super::open_beside(room, who, window, cx),
        Spot::Agent(id) => { super::alone_again(room, cx); crate::crew::open(room, id, window, cx) }
        Spot::Page(Page::Agents) => room.show_agents(window, cx),
        Spot::Page(page) => stage::open(room, page, window, cx),
    }
    cx.notify();
}

#[cfg(test)]
mod tests {
    use super::{Page, Spot, Trail, Way};
    fn talk(id: &str) -> Spot { Spot::Talk(Some(id.into())) }
    #[test]
    fn it_goes_back_and_forward_and_a_new_place_cuts_what_was_ahead() {
        let mut t = Trail::default();
        for spot in [talk("a"), talk("a"), talk("b"), Spot::Page(Page::Threads)] { t.note(spot); }
        assert!(t.can(Way::Back) && !t.can(Way::Ahead));
        assert_eq!(t.step(Way::Back, |_| true), Some(talk("b")));
        // Arriving there is not a new step.
        t.note(talk("b"));
        assert_eq!(t.step(Way::Back, |_| true), Some(talk("a")));
        assert!(!t.can(Way::Back) && t.can(Way::Ahead));
        assert_eq!(t.step(Way::Ahead, |_| true), Some(talk("b")));
        t.note(talk("c"));
        assert!(!t.can(Way::Ahead));
        assert_eq!(t.step(Way::Back, |_| true), Some(talk("b")));
    }
    #[test]
    fn what_was_erased_is_passed_over() {
        let mut t = Trail::default();
        for id in ["a", "b", "c"] { t.note(talk(id)); }
        assert_eq!(t.step(Way::Back, |s| *s != talk("b")), Some(talk("a")));
        assert_eq!(t.step(Way::Back, |_| true), None);
    }
}
