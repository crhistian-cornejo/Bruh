//! How the bar is laid out, as the user chose it. Mixed, the agents go over the conversations. Divided, only one of the two is seen,
//! with a switch at the top that goes from one to the other. The pages of Bruh are buttons at the foot, or a list at the top.
use super::*;
use crate::{feel::row, hotkeys::{self, Act}, speech::tip::{self, tip}, typing::menu};

pub const DIVIDED: &str = "barDivided";
pub const PAGES: &str = "barPagesAtTop";
const LANE: &str = "barLane";
const AWAY: &str = "barPagesAway";
/// How tall a page is in the list, and the foot that is only the user.
const LINE: f32 = 30.0;
const ME: f32 = 40.0;

/// What a divided bar shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lane { Agents, Threads }

/// A page with its way in the bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { Threads, Inbox, Pulls, Automations, Agents, Music }
impl Way {
    pub const ALL: [Way; 6] = [Way::Threads, Way::Inbox, Way::Pulls, Way::Automations, Way::Agents, Way::Music];
    pub fn title(self) -> &'static str {
        match self { Way::Threads => t!("Todos los hilos"), Way::Inbox => t!("Bandeja"), Way::Pulls => t!("Pull requests"), Way::Automations => t!("Automatizaciones"), Way::Agents => t!("Agentes"), Way::Music => t!("Música") }
    }
    pub fn icon(self) -> &'static str { match self { Way::Threads => "list", Way::Inbox => "inbox", Way::Pulls => "git-pull-request", Way::Automations => "calendar-clock", Way::Agents => "users", Way::Music => "music" } }
    /// Its name in the file of settings.
    fn key(self) -> &'static str { match self { Way::Threads => "threads", Way::Inbox => "inbox", Way::Pulls => "pulls", Way::Automations => "automations", Way::Agents => "agents", Way::Music => "music" } }
    fn open(self, room: &Room) -> bool {
        let page = room.parts.stage.page;
        match self { Way::Threads => page == Page::Threads || sides::list_beside(room), Way::Inbox => page == Page::Inbox, Way::Pulls => page == Page::Pulls, Way::Automations => page == Page::Automations,
            Way::Agents => page == Page::Agents && room.parts.crew.at == At::List, Way::Music => page == Page::Music }
    }
    /// Another click goes back to the chat.
    pub(super) fn turn(self, room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
        let back = match self { Way::Threads => room.parts.stage.page == Page::Threads, other => other.open(room) };
        let to = match self { _ if back => Page::Chat, Way::Threads => Page::Threads, Way::Inbox => Page::Inbox, Way::Pulls => Page::Pulls, Way::Automations => Page::Automations, Way::Music => Page::Music, Way::Agents => return room.show_agents(window, cx) };
        stage::open(room, to, window, cx);
    }
    /// Whether it goes with what a divided bar shows. Agents do automations too, and the music is of neither.
    fn belongs(self, lane: Option<Lane>) -> bool {
        match (lane, self) { (None, _) | (Some(_), Way::Automations) => true, (Some(Lane::Agents), way) => way == Way::Agents, (Some(Lane::Threads), way) => !matches!(way, Way::Agents | Way::Music) }
    }
    /// How many wait for the user there.
    fn waits(self, room: &Room) -> usize { match self { Way::Inbox => crate::inbox::waiting(room), Way::Pulls => crate::pulls::waiting(room), _ => 0 } }
}

impl Room {
    pub(crate) fn bar_divided(&self) -> bool { crate::interface::new() && self.body.prefs.on(DIVIDED, false) }
    pub(super) fn pages_at_top(&self) -> bool { crate::interface::new() && self.body.prefs.on(PAGES, false) }
    /// The one in sight, if the bar is divided.
    pub(super) fn lane(&self) -> Option<Lane> { self.bar_divided().then(|| if self.body.prefs.text(LANE) == "agents" { Lane::Agents } else { Lane::Threads }) }
    pub(crate) fn take_lane(&mut self, to: Lane, cx: &mut Context<Self>) {
        if self.lane() == Some(to) { return; }
        self.body.prefs.set(LANE, match to { Lane::Agents => "agents", Lane::Threads => "threads" });
        self.body.chimes.play(Chime::Fold);
        cx.notify();
    }
    /// Those of them that go with what is in sight.
    pub(super) fn ways_here(&self) -> Vec<Way> { let lane = self.lane(); self.ways().into_iter().filter(|w| w.belongs(lane)).collect() }
    /// The rest, for the menu of the user: what is not in the bar still has a way in.
    pub(super) fn ways_elsewhere(&self) -> Vec<Way> { let here = self.ways_here(); Way::ALL.into_iter().filter(|w| !here.contains(w)).collect() }
    /// From one to the other, with the keys. False when the bar shows both.
    pub(crate) fn swap_lane(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(now) = self.lane() else { return false };
        self.take_lane(if now == Lane::Agents { Lane::Threads } else { Lane::Agents }, cx);
        true
    }
    /// The pages the user wants in the bar.
    pub(crate) fn ways(&self) -> Vec<Way> { let away: Vec<String> = self.body.prefs.get(AWAY).unwrap_or_default(); Way::ALL.into_iter().filter(|w| !away.iter().any(|a| a == w.key())).collect() }
    pub(crate) fn turn_way(&mut self, way: Way, cx: &mut Context<Self>) {
        let mut away: Vec<String> = self.body.prefs.get(AWAY).unwrap_or_default();
        if away.iter().any(|a| a == way.key()) { away.retain(|a| a != way.key()) } else { away.push(way.key().into()) }
        self.body.prefs.set(AWAY, away);
        cx.notify();
    }

    /// Two buttons on one ground, and the patch of the chosen one that goes from one to the other.
    pub(super) fn lane_switch(&self, now: Lane, window: &mut Window, cx: &mut Context<Self>) -> Div {
        const WIDE: f32 = 30.0;
        let l = Look::of(cx);
        let goal = if now == Lane::Agents { 0.0 } else { 1.0 };
        let still = cx.reduce_motion();
        let at = window.use_keyed_state("bar-lane", cx, |_, _| crate::feel::Moving::new(goal));
        let (x, moving) = at.update(cx, |m, _| { if still { m.jump(goal) } else { m.to(goal, crate::feel::glide()) } (m.value(), m.moving()) });
        if moving { window.request_animation_frame(); }
        let keys = hotkeys::label(Act::Lane);
        // By night the patch is light over the ground: the colour of the cards would be a hole in it.
        let patch = if l.paper.l < 0.5 { l.ink.opacity(0.16) } else { l.float };
        let one = |lane: Lane, id: &'static str, icon: &'static str, words: &'static str, edge, cx: &mut Context<Self>| {
            let on = lane == now;
            // The one that is not seen may have someone waiting.
            let asks = !on && match lane {
                Lane::Agents => self.desk.read(|s| s.crew.members.iter().any(|m| crate::crew::badge::of(s, &m.profile.id).is_some_and(|n| n.why != crate::crew::badge::Why::Works)) || s.bands().iter().any(|c| c.news)),
                Lane::Threads => Way::Inbox.waits(self) > 0,
            };
            let button = crate::feel::tap(id, move |p, _, _| div().relative().w(px(WIDE)).h(px(24.0)).flex().items_center().justify_center().child(glyph(icon, 15.0 * p.scale, l.ink.opacity(if on { 1.0 } else { 0.55 + 0.35 * p.light })))
                .when(asks, |d| d.child(div().absolute().top(px(3.0)).right(px(4.0)).size(px(6.0)).rounded_full().bg(l.ink))))
                .w(px(WIDE)).h(px(24.0)).aria_label(words).on_click(cx.listener(move |room, _, _, cx| room.take_lane(lane, cx)));
            tip(SharedString::from(format!("tip {id}")), tip::named(words, &keys)).edge(edge).child(button)
        };
        div().relative().flex().flex_none().p(px(2.0)).rounded(corner::BUTTON).bg(l.ink.opacity(0.07))
            .child(div().absolute().top(px(2.0)).left(px(2.0 + WIDE * x)).w(px(WIDE)).h(px(24.0)).rounded(px(7.0)).bg(patch).shadow(vec![shadow(0.10, 2.0, 1.0)]))
            .child(one(Lane::Agents, "lane-agents", "users", t!("Agentes"), tip::Edge::Leading, cx)).child(one(Lane::Threads, "lane-threads", "list", t!("Hilos"), tip::Edge::Center, cx))
    }
    /// The pages one under another, and how much they take.
    pub(super) fn ways_list(&mut self, cx: &mut Context<Self>) -> (Option<AnyElement>, f32) {
        let ways = self.ways_here();
        if !self.pages_at_top() || ways.is_empty() { return (None, 0.0); }
        let l = Look::of(cx);
        let light = self.parts.sides.light("ways", cx);
        let tall = ways.len() as f32 * LINE + 10.0;
        let rows: Vec<AnyElement> = ways.into_iter().map(|way| {
            let (on, count) = (way.open(self), way.waits(self));
            row(&light, SharedString::from(format!("way-{}", way.key()))).aria_label(way.title()).w_full().h(px(LINE - 1.0)).px(px(geometry::EDGE)).flex().flex_none().items_center().gap(px(10.0)).rounded(corner::ROW).cursor_pointer()
                .when(on, |d| d.bg(l.ink.opacity(0.09)))
                .child(div().w(px(18.0)).flex_none().flex().justify_center().child(glyph(way.icon(), 15.0, l.ink.opacity(if on { 1.0 } else { 0.68 }))))
                .child(div().flex_1().min_w_0().truncate().text_size(text::BODY).line_height(px(17.0)).text_color(l.ink.opacity(if on { 1.0 } else { 0.78 })).child(way.title()))
                .when(count > 0, |d| d.child(div().flex_none().text_size(text::SMALL).text_color(l.soft).child(if count > 99 { "99+".to_owned() } else { count.to_string() })))
                .on_click(cx.listener(move |room, _, window, cx| way.turn(room, window, cx))).into_any_element()
        }).collect();
        (Some(lit(&light, l.ink.opacity(0.055)).flex_none().pt(px(6.0)).flex().flex_col().gap(px(1.0)).children(rows).into_any_element()), tall)
    }
    /// The foot when the pages are at the top: who uses it, and its menu.
    pub(super) fn me_row(&self, face: impl IntoElement, cx: &mut Context<Self>) -> AnyElement {
        let (l, me) = (Look::of(cx), cx.entity().downgrade());
        let name: SharedString = crate::owner::name().into();
        let inside = div().w_full().h(px(ME)).px(px(6.0)).flex().items_center().gap(px(9.0)).child(face)
            .child(div().flex_1().min_w_0().truncate().text_size(text::BODY).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).child(name.clone()))
            .child(glyph("chevron-up", 13.0, l.soft));
        menu::trigger("me", false, move |_, cx| me.update(cx, |room, cx| room.me_menu_entries(cx)).unwrap_or_default(), inside)
            .w_full().rounded(corner::ROW).cursor_pointer().aria_label(name).hover(move |s| s.bg(l.ink.opacity(0.055))).into_any_element()
    }
}
