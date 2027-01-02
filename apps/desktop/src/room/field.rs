//! Where one writes: the composer of `ChatBubble.swift`. A new conversation has over it where it will work; in one that began it is a
//! line, with what answers and how full it is under it. Its pieces are in `typing/`.
use crate::speech::tip::Named as _;
use super::{*, rail::Carried};
use crate::feel::{Moving, ease_out, smooth};
use crate::typing::{self, additions, controls, pill, sheets, tray, voice};
use bruh_core::goal::State as GoalState;
use gpui_component::input::{Input, InputState};

/// How the field is called while a conversation is carried over it.
pub(super) const FIELD: &str = "field";

/// What the buttons take at the right of the field, three of them or four, with the air before them.
fn sides(buttons: usize) -> f32 { buttons as f32 * 31.0 + 10.0 }
/// A line of the field, and the least it is high.
const ROW: f32 = 28.0;
const LEAST: f32 = 29.0;
/// How the words lie in a field that is `wide` beside buttons that take `sides`: whether they still fit in one line next to them,
/// and, when they do not, whether the last line leaves the buttons room at its end.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Lies { Beside, Under { room: bool } }
impl Lies {
    fn of(text: &str, pills: usize, seen: Option<f32>, wide: f32, sides: f32, window: &Window, cx: &App) -> Lies {
        if text.is_empty() || wide <= 0.0 { return Lies::Beside; }
        // The air of the card and of the field itself.
        let inside = wide - 24.0;
        let last = text.rsplit('\n').next().unwrap_or("");
        let run = |len| TextRun { len, font: font(gpui_component::Theme::global(cx).font_family.clone()), color: black(), background_color: None, underline: None, strikethrough: None };
        // A pill is wider than the words it stands for: of several lines with some, the field itself has said where the last one ends.
        let extra = pills as f32 * 26.0;
        // So much in one paragraph is never one line, and it is not worth measuring.
        if last.len() > 6000 { return Lies::Under { room: false }; }
        let Ok(lines) = window.text_system().shape_text(last.to_owned().into(), text::LEAD, &[run(last.len())], Some(px(inside.max(40.0))), None) else { return Lies::Under { room: false } };
        let Some(line) = lines.first() else { return Lies::Under { room: true } };
        let end = line.position_for_index(last.len(), px(20.0)).unwrap_or_default();
        let (one, at) = (last.len() == text.len() && end.y < px(20.0), f32::from(end.x));
        if one && at + extra < inside - sides { return Lies::Beside; }
        let at = if pills > 0 { seen.unwrap_or(inside) } else { at };
        Lies::Under { room: at < inside - sides - 6.0 }
    }
    /// How much the buttons go up beside the words: of several lines, no further than the top of the last one.
    fn lift(self) -> f32 { match self { Lies::Beside => ROW, Lies::Under { room: true } => 20.0, Lies::Under { room: false } => -3.0 } }
}
/// The field with its buttons at the right of its last line. While all of it fits beside them they share the line; then the words have
/// the whole width, and the buttons go under them only when the last line gets to where they are.
fn flowing(field: impl IntoElement, buttons: Vec<AnyElement>, lies: Lies, sides: f32, lift: f32) -> Div {
    div().flex().flex_col().child(div().w_full().min_h(px(LEAST)).pl(px(4.0)).pr(px(if lies == Lies::Beside { sides } else { 4.0 })).child(field))
        .child(div().flex_none().mt(px(-lift)).h(px(ROW)).flex().justify_end().gap(px(3.0)).children(buttons))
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
    /// Under the line of a conversation that began, with no ground of its own: who answers, what it may do and how full it is.
    fn under(&mut self, access: Access, wide: f32, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let level = self.level();
        let tight = wide > 0.0 && wide < 440.0;
        let memory = additions::memory(self, tight, !tight, window, cx);
        let taken = 16.0 + 28.0 + 3.0 * 2.0 + additions::access_extra(access, level, tight, window, cx) + match (&memory, tight) { (None, _) => 0.0, (_, true) => 30.0, _ => 152.0 };
        let model = typing::picker::button(self, wide, taken - typing::picker::ROW, window, cx);
        div().relative().pt(px(4.0)).px(px(6.0)).flex().items_center().gap(px(2.0))
            .child(model).child(additions::access(access, level, tight, cx))
            .child(div().flex_1()).children(memory)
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
        // The documents at hand stand behind the highest of what docks there, and behind the field when nothing does.
        let sheets = sheets::view(self, window, cx);
        // In a group each one answers with its own model and its own permissions: nothing of that is chosen here, and the field is as
        // plain as the one of a single agent. Its project is chosen in the «+».
        let plain = crate::crew::bands::speaking(self);
        // Once it begins, its folder and its branch are of its surroundings, and the field is one line with the rest under it.
        let lean = crate::interface::new() && !plain && (begun || live);
        let tab = (!plain && !lean && (project.is_some() || !begun)).then(|| pill::view(self, project.as_deref(), cx));
        if lean { typing::follow_head(self, cx); }
        // What went wrong, said in orange over the field; a click puts it away.
        let notice = self.notice.clone().map(|n| rise("notice", div().id("notice").w_full().pr(px(self.parts.typing.cover.reach)).text_size(text::TINY).text_color(rgb(0xFF9F0A)).child(n).on_click(cx.listener(|room, _, _, cx| { room.notice = None; cx.notify(); })), cx));
        let told = crate::usage::told(self, window, cx);
        let goal = chat.and_then(|c| c.goal.clone().map(|g| self.aim_bar(&c.id, g, cx)));
        let swarm_bar = chat.and_then(|c| c.swarm.clone().filter(|s| s.active).map(|s| crate::swarm::status_bar(self, &c.id, s, cx)));
        let swarm_draft = crate::swarm::composer_bar(self, cx);
        let chips = self.chips(cx);
        let words = self.fields.text.read(cx).value().to_string();
        let linked = typing::linked::view(self, &words, cx).map(|v| rise("linked", v, cx));
        let aimed = self.aimed(FIELD, cx);
        let quote = self.parts.speech.quote.clone().map(|q| self.quote_chip(q, cx));
        let pointed = self.parts.speech.quote.is_none().then(|| crate::canvas::pointed_chip(self, cx)).flatten();
        let helpers = crate::crew::team::dock(self, window, cx);
        let tasks = typing::tasks::view(self, window, cx);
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
            // A group does not talk aloud: it has one button less.
            // What is suggested lies as what is written does, with one more among the buttons: the key that takes it.
            let hint = typing::prompts::shown(self, written, cx);
            let taken = sides(if plain { 3 } else { 4 }) + if hint.is_some() { typing::prompts::KEY } else { 0.0 };
            let lies = (plain || lean).then(|| {
                let f = self.fields.text.read(cx);
                let end = f.value().len();
                let seen = f.range_to_bounds(&(end..end)).map(|b| f32::from(b.origin.x - f.input_bounds().origin.x));
                match &hint { Some(words) => Lies::of(words, 0, None, wide, taken, window, cx), None => Lies::of(&f.value(), self.parts.crew.mention.pills(), seen, wide, taken, window, cx) }
            });
            let (field, key) = typing::prompts::wrap_field(self, field, written, window, cx);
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
            let call = controls::hover("call", 28.0, transparent_black(), move |p| { controls::sym("audio-lines", 18.0 * p.scale, l.ink) }, cx).says(talk, crate::hotkeys::label(crate::hotkeys::Act::Call)).aria_label(talk).on_click(cx.listener(|room, _, window, cx| room.talk_aloud(window, cx)));
            if let Some(lies) = lies {
                // At the pace the field grows, so that going under the words and a line more are one movement.
                let lift = crate::feel::follow("field-lift", lies.lift(), smooth(0.2), window, cx);
                let mut buttons: Vec<AnyElement> = key.into_iter().collect();
                buttons.extend([additions::add(cx).into_any_element(), dictate.into_any_element()]);
                if !plain { buttons.push(call.into_any_element()); }
                buttons.push(send.into_any_element());
                return flowing(field, buttons, lies, taken, lift);
            }
            let memory = additions::memory(self, tight, false, window, cx);
            let taken = 33.0 + if memory.is_some() { 33.0 } else { 0.0 } + if key.is_some() { typing::prompts::KEY + 2.0 } else { 0.0 } + additions::access_extra(access, self.level(), tight, window, cx);
            let model = typing::picker::button(self, wide, taken, window, cx);
            let row = div().flex().items_center().gap(px(5.0))
                .child(additions::add(cx)).child(additions::access(access, self.level(), tight, cx))
                .child(div().flex_1())
                .children(key).children(memory).child(model)
                .child(dictate)
                .child(call)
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
            .children(swarm_draft)
            .children(speaking)
            .children(writing)
            .child(crate::finish::lip(crate::dressing::field(pill::COMPOSER), -1.0, crate::finish::edge_light(&l)))
            .children(glow)
            .children(faces)
            .children(rage)
            .children(above);
        crate::scenery::over_land(0.0);
        // By the word it answers to, wherever that is in the field.
        let offered = suggestions.map(|list| deferred(list.occlude()).with_priority(1));
        let under = lean.then(|| self.under(access, wide, window, cx));
        div().flex_none().w_full().relative().flex().justify_center().px(px(crate::dressing::chat_air(self.parts.stage.roomy()))).pb(px(if lean { 7.0 } else { 14.0 })).pt(px(10.0))
            .child(div().w_full().max_w(px(crate::dressing::chat_wide())).flex().flex_col().gap(px(10.0)).children(notice).children(told)
                .child(div().relative().flex().flex_col().gap(px(6.0)).children(sheets).children(self.full_warning(cx)).children(self.phone_card(wide, cx).or_else(|| crate::spaces::card(self, wide, cx)).or_else(|| crate::science::offer(self, wide, cx))).children(goal).children(swarm_bar).child(div().flex().flex_col().children(helpers).child(div().relative().flex().flex_col().children(tasks).children(tab)
                    .child(div().relative().flex().flex_col().child(card).children(offered)).children(under)))))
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
        let said = draft.clone().unwrap_or_default();
        let stop = self.answering_here() && !ready;
        let wide = f32::from(at.get().size.width);
        let tight = wide > 0.0 && wide < 356.0;
        let (access, project) = chat.as_ref().map(|c| (c.access, c.project.clone())).unwrap_or((self.new.access, self.new.project.clone()));
        let begun = chat.as_ref().is_some_and(|c| !c.items.is_empty());
        let plain = crate::crew::bands::speaking(self);
        self.parts.typing.drawn_aside = true;
        let lean = crate::interface::new() && !plain && (begun || self.live());
        let tab = (!plain && !lean && (project.is_some() || !begun)).then(|| pill::view(self, project.as_deref(), cx));
        if lean { typing::follow_head(self, cx); }
        let under = lean.then(|| self.under(access, wide, window, cx));
        let field = div().min_h(px(29.0)).px(px(4.0)).flex().flex_col().justify_center().text_size(text::LEAD).text_color(if draft.is_some() { l.ink } else { l.soft })
            .child(div().line_clamp(6).child(draft.unwrap_or_else(|| if plain { t!("Escribe al grupo") } else { t!("Escribe a Bruh") }.into())));
        let round = |id: &'static str, art: &'static str, cx: &mut Context<Self>| controls::hover(id, 28.0, transparent_black(), move |p| controls::sym(art, 18.0 * p.scale, l.ink), cx);
        // A press on any of it falls on the same thing once it has the keyboard.
        let places = canvas(move |b, _, _| tools.set(b), |_, _, _, _| {}).absolute().inset_0();
        let send = typing::send::Send::default().button(ready, stop, String::new(), "", window, cx);
        let writing = if plain || lean {
            let taken = sides(if plain { 3 } else { 4 });
            let lies = Lies::of(&said, 0, None, wide, taken, window, cx);
            let mut buttons = vec![additions::add(cx).into_any_element(), round("dictate", "mic", cx).into_any_element()];
            if !plain { buttons.push(round("call", "audio-lines", cx).into_any_element()); }
            buttons.push(send.into_any_element());
            flowing(field, buttons, lies, taken, lies.lift())
        } else {
            let memory = additions::memory(self, tight, false, window, cx);
            let level = self.level();
            let taken = 33.0 + if memory.is_some() { 33.0 } else { 0.0 } + additions::access_extra(access, level, tight, window, cx);
            let model = typing::picker::button(self, wide, taken, window, cx);
            let row = div().flex().items_center().gap(px(5.0))
                .child(additions::add(cx)).child(additions::access(access, level, tight, cx)).child(div().flex_1())
                .children(memory).child(model).child(round("dictate", "mic", cx)).child(round("call", "audio-lines", cx))
                .child(send);
            div().flex().flex_col().gap(px(5.0)).child(field).child(row)
        };
        self.parts.typing.drawn_aside = false;
        self.parts.typing.composer_at.set(measured);
        self.swap_memory();
        self.chat = mine;
        let card = div().relative().flex().flex_col().gap(px(5.0)).p(px(7.0)).rounded(px(crate::dressing::field(pill::COMPOSER))).bg(crate::scenery::field(0.06, cx)).border_1().border_color(l.ink.opacity(0.1))
            .child(canvas(move |b, window, _| if at.replace(b).size.width != b.size.width { window.request_animation_frame(); }, |_, _, _, _| {}).absolute().inset_0())
            .child(writing);
        div().flex_none().w_full().flex().justify_center().px(px(crate::dressing::chat_air(self.parts.stage.roomy()))).pb(px(if lean { 7.0 } else { 14.0 })).pt(px(10.0))
            .child(div().w_full().max_w(px(crate::dressing::chat_wide())).relative().flex().flex_col().children(tab).child(card).children(under).child(places)).into_any_element()
    }
    /// What the message goes with, besides its files: each one can be taken off.
    fn chips(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        let l = Look::of(cx);
        let goal = self.goal;
        let swarm = self.parts.swarm.active;
        let comparing = self.comparing && self.chat.is_none();
        let dig = self.dig;
        let linked = self.parts.links.chosen.as_ref().map(|c| c.name.clone());
        if !goal && !swarm && !comparing && !dig && linked.is_none() { return None; }
        let chip = |id: &'static str, art: &'static str, words: &'static str, cx: &mut Context<Self>| {
            let off = SharedString::from(tf!("Quitar {words}", words = words));
            crate::feel::stir(id, div().id(id).flex().items_center().gap(px(4.0)).py(px(4.0)).px(px(7.0)).rounded(crate::look::corner::SMALL).bg(l.ink.opacity(0.08)).text_size(text::TINY).font_weight(FontWeight::MEDIUM).cursor_pointer().active(|s| s.opacity(0.82))
                .child(icon(art).size(px(14.0))).child(words).child(controls::sym("x", 12.0, l.soft))
                .says(off.clone(), "").aria_label(off)
                .on_click(cx.listener(move |room, _, _, cx| { match id { "goal-chip" => room.goal = false, "swarm-chip" => room.parts.swarm.active = false, "dig-chip" => room.dig = false, _ => room.comparing = false } cx.notify(); })))
        };
        // The app that goes with the next message, with its logo.
        let app = linked.map(|name| {
            let off = SharedString::from(tf!("Quitar {name}", name = name));
            crate::feel::stir("connector-off", div().id("connector-off").flex().items_center().gap(px(5.0)).py(px(4.0)).px(px(7.0)).rounded(crate::look::corner::SMALL).bg(l.ink.opacity(0.08)).text_size(text::TINY).font_weight(FontWeight::MEDIUM).cursor_pointer().active(|s| s.opacity(0.82))
                .child(crate::links::loose(&name, 14.0, &l)).child(name).child(controls::sym("x", 12.0, l.soft)).says(off.clone(), "").aria_label(off)
                .on_click(cx.listener(|room, _, _, cx| { room.parts.links.chosen = None; cx.notify(); })))
        });
        Some(div().flex().flex_wrap().gap(px(4.0)).children(app)
            .when(dig, |d| d.child(chip("dig-chip", "binoculars", t!("Investigar a fondo"), cx)))
            .when(goal, |d| d.child(chip("goal-chip", "target", t!("Objetivo"), cx)))
            .when(swarm, |d| d.child(chip("swarm-chip", "layers", t!("Enjambre"), cx)))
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
