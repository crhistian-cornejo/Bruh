//! Where one writes: the composer of `ChatBubble.swift`, with the project tab behind it. Its pieces are in `typing/`.
use crate::speech::tip::Named as _;
use super::{*, rail::Carried};
use crate::feel::{Moving, ease_out, smooth};
use crate::typing::{self, additions, controls, pill, sheets, tray, voice};
use bruh_core::goal::State as GoalState;
use gpui_component::input::{Input, InputState};

/// The widest the column gets in the big window (`readable()` in `Room.swift`).
pub(crate) const READABLE: f32 = 660.0;
/// How the field is called while a conversation is carried over it.
pub(super) const FIELD: &str = "field";

/// What the buttons take at the sides of the field when it is all one line.
const SIDES: f32 = 102.0;
/// The field with its buttons beside it. As it grows they stay by its last line.
fn one_line(add: impl IntoElement, field: impl IntoElement, dictate: impl IntoElement, send: impl IntoElement) -> Div {
    div().flex().items_end().gap(px(5.0)).child(add).child(div().flex_1().min_w_0().child(field)).child(dictate).child(send)
}

impl Room {
    /// Changes the conversation in front, or what the next one starts with, and remembers it for the ones after.
    pub(crate) fn set(&mut self, cx: &mut Context<Self>, one: impl Fn(&mut Engine, &mut Access, &mut bool)) {
        match self.chat.clone() {
            Some(id) => self.desk.edit(&id, |c| one(&mut c.engine, &mut c.access, &mut c.apart)),
            None => { one(&mut self.new.engine, &mut self.new.access, &mut self.new.apart); let n = self.new.clone(); self.desk.prefer(|p| { p.engine = n.engine; p.access = n.access; p.apart = n.apart; }); }
        }
        cx.notify();
    }
    pub(crate) fn composer(&mut self, chat: Option<&Chat>, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        // The conversation he has up there leaves the field for writing.
        let calling = (self.body.calling() || self.line.phase.is_some()) && !crate::callcard::above(self);
        let l = Look::of(cx);
        let live = self.live();
        // Narrower than the small card, the effort beside the model does not fit; its own width says it, in any window.
        let wide = f32::from(self.parts.typing.composer_at.get().size.width);
        let tight = wide > 0.0 && wide < 356.0;
        let (access, project) = chat.map(|c| (c.access, c.project.clone())).unwrap_or((self.new.access, self.new.project.clone()));
        let written = !self.fields.text.read(cx).value().trim().is_empty() || !self.files.is_empty() || !self.parts.typing.coming.is_empty() || self.parts.social.has_pending();
        // With a place of the canvas to fill, the button makes it.
        let makes = crate::canvas::asking(self).is_some();
        let ready = written || crate::canvas::pointed(self).is_some() && !makes || (self.goal && !self.fields.aim.read(cx).value().trim().is_empty());
        let begun = chat.is_some_and(|c| !c.items.is_empty());
        let middle = !begun && !live && self.parts.stage.roomy();
        crate::scenery::over_land(crate::feel::follow("field-plate", if middle { 1.0 } else { 0.0 }, smooth(0.42), window, cx));
        let suggestions = typing::suggestions(self, window, cx);
        // A new conversation chooses its project there; one that began only says the one it has.
        // The documents at hand stand behind the highest of what docks there, and behind the field when nothing does.
        let sheets = sheets::view(self, window, cx);
        // In a group each one answers with its own model and its own permissions: nothing of that is chosen here, and the field is as
        // plain as the one of a single agent. Its project is chosen in the «+».
        let plain = crate::crew::bands::speaking(self);
        let tab = (project.is_some() || !begun && !plain).then(|| pill::view(self, project.as_deref(), begun, window, cx));
        // What went wrong, said in orange over the field; a click puts it away.
        let notice = self.notice.clone().map(|n| rise("notice", div().id("notice").w_full().pr(px(self.parts.typing.cover.reach)).text_size(text::TINY).text_color(rgb(0xFF9F0A)).child(n).on_click(cx.listener(|room, _, _, cx| { room.notice = None; cx.notify(); })), cx));
        let told = crate::usage::told(self, window, cx);
        let goal = chat.and_then(|c| c.goal.clone().map(|g| self.aim_bar(&c.id, g, cx)));
        let chips = self.chips(cx);
        let words = self.fields.text.read(cx).value().to_string();
        let linked = typing::linked::view(self, &words, cx).map(|v| rise("linked", v, cx));
        let aimed = self.aimed(FIELD, cx);
        let quote = self.parts.speech.quote.clone().map(|q| self.quote_chip(q, cx));
        let pointed = self.parts.speech.quote.is_none().then(|| crate::canvas::pointed_chip(self, cx)).flatten();
        let helpers = crate::crew::team::dock(self, window, cx);
        let tasks = typing::tasks::view(self, tab.is_some(), window, cx);
        let files = self.files.clone();
        let apart = crate::outputs::asking(self).map(str::to_owned);
        let tray = files.iter().any(|f| Some(f) != apart.as_ref() && (tray::is_image(f) || crate::sound::is_audio(f))).then(|| tray::view(&files, apart.as_deref(), cx));
        let asked = crate::outputs::chip(self, cx).map(|c| rise("asked-rise", c, cx));
        let socials = crate::social::composer_tray(self, cx);
        // While they talk, or while one dictates, something else takes the place of the field and its buttons.
        // What is dictated to the box of the canvas is seen there.
        let aside = crate::canvas::dictating(self).is_some();
        let speaking = if calling { Some(voice::live(self, window, cx)) } else { self.dictated.clone().filter(|_| !aside).map(|words| voice::dictation(self, words, window, cx)) };
        if speaking.is_some() { typing::prompts::restore_placeholder(self, window, cx); }
        // The apps come out from behind its foot; as the tray closes, the field comes down over it.
        let apps = crate::links::tray(self, begun || plain, speaking.is_some(), window, cx);
        let foot = apps.as_ref().map(|t| t.tall);
        let active_voice = speaking.is_some();
        let swelling = !self.parts.canvas.ui.dictates && voice::swelling(self, cx);
        let inner_glow = (active_voice || swelling).then(|| voice::inner_glow(self, active_voice, window, cx));
        let glow = (active_voice || swelling).then(|| voice::glow(self, active_voice, window, cx));
        let writing = speaking.is_none().then(|| {
            let me = cx.entity().downgrade();
            // The smallest size brings no air above or below, and 4 at the sides: with the card's 8, the text starts where Swift's does.
            let field = div().child(bruh_ui::components::plain_area(&self.fields.text).text_size(text::LEAD).token(crate::crew::mention::piece(self)).when(crate::crew::mention::any(self), |f| f.line_height(px(crate::speech::PILLED))).on_paste(move |item, window, cx| {
                let _ = me.update(cx, |room, _| { room.parts.typing.rage.note_paste(); room.parts.typing.scene.note_paste(); });
                crate::pulls::field::paste(item, &me, window, cx) || crate::social::paste(item, &me, window, cx) || tray::paste(item, &me, cx)
            }).aria_label(t!("Mensaje para Bruh")));
            let field = typing::prompts::wrap_field(self, field, if plain { wide - SIDES } else { wide }, written, window, cx);
            let field = self.parts.typing.grow.around(field, window, cx);
            // The words that were sent are still on the glass: what the empty field says waits behind it.
            let field = div().when(words.is_empty() && self.parts.typing.scene.covers(), |d| d.invisible()).child(field);
            // One button: with a task at work and nothing to add, it stops it.
            let stop = self.answering_here() && !ready;
            let (words, keys) = if stop { (t!("Detener"), crate::hotkeys::label(crate::hotkeys::Act::Stop)) } else if makes { (t!("Crear"), "↩".to_owned()) } else if live { (crate::aside::sending(self, self.chat.as_deref(), &self.fields.text.read(cx).value(), self.parts.links.chosen.clone()), "↩".to_owned()) } else { (t!("Enviar"), "↩".to_owned()) };
            let keys = if !ready && !stop { String::new() } else if cfg!(windows) && keys == "↩" { t!("Intro").to_owned() } else { keys };
            let talk = if crate::callcard::above(self) { t!("Terminar la charla") } else { t!("Hablar en vivo") };
            let send = self.parts.typing.send.button(ready, stop, words.into(), keys, window, cx)
                .on_click(cx.listener(move |room, _, window, cx| if stop { room.stop(cx) } else { room.send(window, cx) }));
            // Adjacent composer icons share identical 18px size, weight, color, and spacing (design rule 7.4).
            let dictate = controls::hover("dictate", 28.0, transparent_black(), move |p| { controls::sym("mic", 18.0 * p.scale, l.ink) }, cx).says(t!("Dictar"), "").aria_label(t!("Dictar")).on_click(cx.listener(|room, _, _, cx| room.dictate(cx)));
            if plain { return one_line(additions::add(cx), field, dictate, send); }
            let memory = additions::memory(self, tight, window, cx);
            let taken = 33.0 + if memory.is_some() { 33.0 } else { 0.0 } + additions::access_extra(access, self.level(), tight, window, cx);
            let model = typing::picker::button(self, wide, taken, window, cx);
            let row = div().flex().items_center().gap(px(5.0))
                .child(additions::add(cx)).child(additions::access(access, self.level(), tight, cx)).child(additions::draws(crate::canvas::wanted(self).is_some(), cx))
                .child(div().flex_1())
                .children(memory).child(model)
                .child(dictate)
                .child(controls::hover("call", 28.0, transparent_black(), move |p| { controls::sym("audio-lines", 18.0 * p.scale, l.ink) }, cx).says(talk, crate::hotkeys::label(crate::hotkeys::Act::Call)).aria_label(talk).on_click(cx.listener(|room, _, window, cx| room.talk_aloud(window, cx))))
                .child(send);
            div().flex().flex_col().gap(px(5.0)).child(field).child(row)
        });
        let (at, resized) = (self.parts.typing.composer_at.clone(), cx.entity().downgrade());
        // With something to send the edge takes the colour of the landscape; under the pointer, a little more ink.
        let full = written || self.parts.speech.quote.is_some();
        let (line, near) = rim(full, false, window, cx);
        let rage = speaking.is_none().then(|| typing::rage::overlay(&mut self.parts.typing.rage, self.fields.text.clone(), window, cx)).flatten();
        let faces = speaking.is_none().then(|| crate::crew::mention::overlay(self)).flatten();
        let deep = self.dig;
        let (under, above) = speaking.is_none().then(|| typing::scene::layers(self, crate::dressing::field(pill::COMPOSER) - 1.0, deep, window, cx)).flatten().unzip();
        // The border takes one of the 8 points of air, as Swift draws it over them.
        let card = div().id("composer").relative().flex().flex_col().gap(px(5.0)).p(px(7.0)).rounded(px(crate::dressing::field(pill::COMPOSER))).bg(crate::scenery::field(0.06, cx)).border_1().border_color(if aimed { l.ink.opacity(0.6) } else { line })
            // A conversation carried from the bar: it goes with the message.
            .on_drag_move::<Carried>(cx.listener(|room, ev: &DragMoveEvent<Carried>, _, cx| if room.chat.as_ref() != Some(&ev.drag(cx).id) { room.aim(FIELD, ev, cx) }))
            .on_drop(cx.listener(|room, held: &Carried, window, cx| typing::linked::drop(room, &held.id, window, cx)))
            .on_hover(move |on, _, cx| near.update(cx, |v, cx| { *v = *on; cx.notify(); }))
            .child(canvas(move |b, _, cx| {
                // What goes over the field is chosen by its width: with a new one it is drawn again, or it would stay as in the last.
                if at.replace(b).size.width != b.size.width { let me = resized.clone(); cx.defer(move |cx| { let _ = me.update(cx, |_, cx| cx.notify()); }); }
                crate::scenery::field_at(f32::from(b.center().x)); }, |_, _, _, _| {}).absolute().inset_0())
            .children(under)
            .children(inner_glow)
            .children(quote)
            .children(pointed)
            .children(socials)
            .children(asked)
            .children(tray)
            .children(chips)
            .children(linked)
            .when(self.goal, |d| d.child(rise("goal-fields", div().flex().flex_col().gap(px(2.0)).text_size(text::BODY).child(bare(&self.fields.aim)).child(bare(&self.fields.check)).child(div().mx(px(4.0)).h(px(1.0)).bg(l.ink.opacity(0.10))), cx)))
            .children(speaking)
            .children(writing)
            .child(crate::finish::lip(crate::dressing::field(pill::COMPOSER), -1.0, crate::finish::edge_light(&l)))
            .children(glow)
            .children(faces)
            .children(rage)
            .children(above);
        crate::scenery::over_land(0.0);
        let offered = suggestions.map(|list| deferred(div().absolute().left_0().bottom(relative(1.0)).pb(px(10.0)).w_full().occlude().child(rise("suggestions", div().child(list), cx))).with_priority(1));
        div().flex_none().w_full().relative().flex().justify_center().px(px(14.0)).pb(px(14.0)).pt(px(10.0))
            .child(div().w_full().max_w(px(READABLE)).flex().flex_col().gap(px(10.0)).children(notice).children(told)
                .child(div().relative().flex().flex_col().gap(px(6.0)).children(sheets).children(self.full_warning(cx)).children(self.phone_card(wide, cx).or_else(|| crate::spaces::card(self, wide, cx)).or_else(|| crate::science::offer(self, wide, cx))).children(goal).child(div().flex().flex_col().children(helpers).child(div().relative().flex().flex_col().children(offered).children(tasks).children(tab)
                    .child(div().relative().flex().flex_col().children(apps.map(|t| t.view)).child(card).children(foot.map(|tall| div().flex_none().h(px(tall)))))))))
            .into_any_element()
    }
    /// The composer of the half of a divided chat that does not have the keyboard: the same buttons, saying what they say of its own
    /// conversation. It is only drawn. The press is of `divide`, which gives it the keyboard and hands the press on.
    pub(super) fn composer_aside(&mut self, id: Option<String>, at: Rc<std::cell::Cell<Bounds<Pixels>>>, tools: Rc<std::cell::Cell<Bounds<Pixels>>>, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        // The pieces ask the room for the conversation in front. For as long as they are made it is this one, with what is
        // remembered of it: with one memory for both, each frame would copy two chats and read two folders again.
        let mine = std::mem::replace(&mut self.chat, id);
        self.swap_memory();
        let measured = self.parts.typing.composer_at.replace(at.get());
        let chat = self.front();
        let key = self.chat.clone().unwrap_or_default();
        let draft = self.drafts.get(&key).map(|v| v.text().to_string()).filter(|v| !v.trim().is_empty());
        let ready = draft.is_some() || self.draft_files.contains_key(&key);
        let stop = self.answering_here() && !ready;
        let wide = f32::from(at.get().size.width);
        let tight = wide > 0.0 && wide < 356.0;
        let (access, project) = chat.as_ref().map(|c| (c.access, c.project.clone())).unwrap_or((self.new.access, self.new.project.clone()));
        let begun = chat.as_ref().is_some_and(|c| !c.items.is_empty());
        let plain = crate::crew::bands::speaking(self);
        let tab = (project.is_some() || !begun && !plain).then(|| pill::view(self, project.as_deref(), begun, window, cx));
        let field = div().min_h(px(29.0)).px(px(4.0)).flex().flex_col().justify_center().text_size(text::LEAD).text_color(if draft.is_some() { l.ink } else { l.soft })
            .child(div().line_clamp(6).child(draft.unwrap_or_else(|| if plain { t!("Escribe al grupo") } else { t!("Escribe a Bruh") }.into())));
        let round = |id: &'static str, art: &'static str, cx: &mut Context<Self>| controls::hover(id, 28.0, transparent_black(), move |p| controls::sym(art, 18.0 * p.scale, l.ink), cx);
        let places = canvas(move |b, _, _| tools.set(b), |_, _, _, _| {}).absolute().inset_0();
        let send = typing::send::Send::default().button(ready, stop, String::new(), "", window, cx);
        let writing = if plain { one_line(additions::add(cx), field, round("dictate", "mic", cx), send).relative().child(places) } else {
            let memory = additions::memory(self, tight, window, cx);
            let (level, on_canvas) = (self.level(), crate::canvas::wanted(self).is_some());
            let taken = 33.0 + if memory.is_some() { 33.0 } else { 0.0 } + additions::access_extra(access, level, tight, window, cx);
            let model = typing::picker::button(self, wide, taken, window, cx);
            let row = div().relative().flex().items_center().gap(px(5.0)).child(places)
                .child(additions::add(cx)).child(additions::access(access, level, tight, cx)).child(additions::draws(on_canvas, cx)).child(div().flex_1())
                .children(memory).child(model).child(round("dictate", "mic", cx)).child(round("call", "audio-lines", cx))
                .child(send);
            div().flex().flex_col().gap(px(5.0)).child(field).child(row)
        };
        self.parts.typing.composer_at.set(measured);
        self.swap_memory();
        self.chat = mine;
        let card = div().relative().flex().flex_col().gap(px(5.0)).p(px(7.0)).rounded(px(crate::dressing::field(pill::COMPOSER))).bg(crate::scenery::field(0.06, cx)).border_1().border_color(l.ink.opacity(0.1))
            .child(canvas(move |b, window, _| if at.replace(b).size.width != b.size.width { window.request_animation_frame(); }, |_, _, _, _| {}).absolute().inset_0())
            .child(writing);
        div().flex_none().w_full().flex().justify_center().px(px(14.0)).pb(px(14.0)).pt(px(10.0))
            .child(div().w_full().max_w(px(READABLE)).relative().flex().flex_col().children(tab).child(card)).into_any_element()
    }
    /// What the message goes with, besides its files: each one can be taken off.
    fn chips(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        let l = Look::of(cx);
        let goal = self.goal;
        let comparing = self.comparing && self.chat.is_none();
        let dig = self.dig;
        if !goal && !comparing && !dig { return None; }
        let chip = |id: &'static str, art: &'static str, words: &'static str, cx: &mut Context<Self>| {
            let off = SharedString::from(tf!("Quitar {words}", words = words));
            crate::feel::stir(id, div().id(id).flex().items_center().gap(px(4.0)).py(px(4.0)).px(px(7.0)).rounded_full().bg(l.ink.opacity(0.08)).text_size(text::TINY).font_weight(FontWeight::MEDIUM).cursor_pointer().active(|s| s.opacity(0.82))
                .child(icon(art).size(px(14.0))).child(words).child(controls::sym("x", 12.0, l.soft))
                .says(off.clone(), "").aria_label(off)
                .on_click(cx.listener(move |room, _, _, cx| { match id { "goal-chip" => room.goal = false, "dig-chip" => room.dig = false, _ => room.comparing = false } cx.notify(); })))
        };
        Some(div().flex().gap(px(4.0))
            .when(dig, |d| d.child(chip("dig-chip", "binoculars", t!("Investigar a fondo"), cx)))
            .when(goal, |d| d.child(chip("goal-chip", "target", t!("Objetivo"), cx)))
            .when(comparing, |d| d.child(chip("compare-chip", "scales", t!("Comparar"), cx))))
    }
    /// The goal that is being worked for, over the field.
    fn aim_bar(&mut self, id: &str, g: bruh_core::goal::Goal, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let (go, off) = (id.to_owned(), id.to_owned());
        let line = match g.state {
            GoalState::Active => if g.rounds == 0 { t!("En marcha").into() } else { tf!("Vuelta {} de {}", g.rounds, g.limit) },
            GoalState::Done => t!("Cumplido").into(), GoalState::Waiting => g.until.map_or_else(|| t!("Espero a que vuelva la cuota").into(), |t| tf!("Espero a que vuelva la cuota, a las {hour}", hour = hour(t))),
            GoalState::Paused | GoalState::Blocked => if g.note.is_empty() { t!("En pausa").into() } else { g.note.clone() },
        };
        div().flex().items_center().gap(px(7.0)).px(px(12.0)).py(px(7.0)).rounded(corner::PANEL).bg(crate::scenery::field(0.06, cx)).border_1().border_color(l.ink.opacity(0.10)).text_size(text::NOTE).child(glyph(if g.state == GoalState::Done { "circle-check" } else { "target" }, 16.0, l.ink))
            .child(div().flex_1().min_w_0().flex().flex_col().child(div().truncate().font_weight(FontWeight::MEDIUM).child(g.aim)).child(div().text_color(l.soft).child(line)))
            .when(matches!(g.state, GoalState::Paused | GoalState::Blocked | GoalState::Waiting), |d| d.child(button("goal-go", t!("Seguir"), false, cx).on_click(cx.listener(move |room, _, _, _| room.desk.resume(&go)))))
            .child(round("goal-off", "x", t!("Quitar el objetivo"), cx).on_click(cx.listener(move |room, _, _, _| room.desk.unaim(&off)))).into_any_element()
    }
}
/// The colour of the edge of the field, and where to say whether the pointer is over it: 0.15 s for the pointer, a soft
/// 0.3 s for what is written. While one dictates or talks the light takes its place.
pub(crate) fn rim(full: bool, speaking: bool, window: &mut Window, cx: &mut Context<Room>) -> (Hsla, Entity<bool>) {
    let near = window.use_keyed_state("composer-near", cx, |_, _| false);
    let kept = window.use_keyed_state("composer-line", cx, |_, _| (Moving::new(0.0), Moving::new(if full { 1.0 } else { 0.0 })));
    let (over, filled, still) = (if *near.read(cx) { 1.0 } else { 0.0 }, if full { 1.0 } else { 0.0 }, cx.reduce_motion());
    let (over, filled, moving) = kept.update(cx, |(a, b), _| {
        if still { a.jump(over); b.jump(filled) } else { a.ease(over, 0.15, ease_out); b.to(filled, smooth(0.3)) }
        (a.value(), b.value(), a.moving() || b.moving())
    });
    if moving { window.request_animation_frame(); }
    let ink = Look::of(cx).ink;
    let plain = ink.opacity(0.1 + 0.1 * over);
    let line = crate::scenery::edge(true, cx).map_or(plain, |accent| crate::feel::tint(plain, accent, filled));
    (if speaking { line.opacity(0.0) } else { line }, near)
}
/// A field of the goal, written as the message is: no box of its own.
fn bare(state: &Entity<InputState>) -> Input { bruh_ui::components::plain_input(state).text_size(text::BODY) }
pub(super) fn hour(at: f64) -> String { use bruh_core::routine::at_hour; at_hour(at) }
