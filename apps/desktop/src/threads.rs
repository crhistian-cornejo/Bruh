//! The threads of a conversation: what the model proposes under its answer, how those that were opened go, and the way back from
//! one to where it came from. What they are is of `bruh_core::desk::threads`; here is how it looks.
use crate::{feel::tap, look::*, room::Room, sides::state_mark_shape, speech::tip::tip};
use bruh_core::{desk::Status, model::{Chat, Offer}};
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};

/// What follows `/hilo` in what was written, if it asks for one.
pub fn told(words: &str) -> Option<&str> {
    let rest = ["/hilo", "/thread"].into_iter().find_map(|mark| words.strip_prefix(mark))?;
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| rest.trim())
}
/// Starts one with what was written, and stays in the conversation: its card says how it goes.
pub fn ask(room: &mut Room, words: &str, cx: &mut Context<Room>) {
    let Some(chat) = room.chat.clone() else { room.notice = Some(t!("Primero empieza la conversación.").into()); return cx.notify() };
    if words.is_empty() { room.notice = Some(t!("Escribe el encargo después de /hilo.").into()); return cx.notify(); }
    let files = std::mem::take(&mut room.files);
    match room.desk.new_thread(&chat, words, files.clone()) {
        Ok(_) => { room.body.chimes.play(Chime::Send); room.remeasure(); }
        Err(why) => { room.files = files; room.notice = Some(why); }
    }
    cx.notify();
}
/// It begins to work and he stays where he is: another click on the same row goes to it.
fn open(room: &mut Room, chat: &str, offer: &str, cx: &mut Context<Room>) {
    match room.desk.open_thread(chat, offer) {
        Ok(_) => { room.body.chimes.play(Chime::Send); room.remeasure(); }
        Err(why) => room.notice = Some(why),
    }
    cx.notify();
}
/// The first line of what it brought, without its marks.
pub(crate) fn gist(report: &str) -> String { report.lines().map(str::trim).find(|l| !l.is_empty()).map(crate::speech::replies::brief).unwrap_or_default() }

/// Under the answer that proposed them, one row each: first what it is and a button that starts it, and then how it goes.
pub fn cards(room: &Room, chat: &str, offers: &[Offer], window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if offers.is_empty() { return None; }
    let l = Look::of(cx);
    let rows: Vec<AnyElement> = offers.iter().enumerate().map(|(n, o)| {
        let born = o.chat.as_ref().and_then(|id| room.desk.read(|s| s.chat(id).map(|c| {
            let status = s.status_of(c);
            let shape = if status == Status::Working { crate::speech::matrix::Shape::from_chat(s, id) } else { crate::speech::matrix::Shape::Thinking };
            (id.clone(), c.title.clone(), status, shape, c.born.clone().unwrap_or_default())
        })));
        let key = format!("offer {}", o.id);
        let title = born.as_ref().map_or(&o.title, |b| &b.1).clone();
        let under = match &born {
            None if o.chat.is_some() => t!("Este hilo ya no está").to_owned(),
            None => o.why.clone(),
            Some((_, _, Status::Working, _, _)) => t!("Trabajando").into(),
            Some((_, _, Status::Waiting, _, _)) => t!("Te necesita").into(),
            Some((_, _, _, _, b)) if b.report.is_empty() => t!("Sin informe todavía").into(),
            Some((_, _, _, _, b)) => gist(&b.report),
        };
        // While it works, the step it is at; and what it saw stays beside it, also once it is over.
        let going = born.as_ref().map(|(id, _, status, _, b)| {
            let (steps, live) = room.desk.read(|s| match s.live.get(id) {
                Some(l) => (l.steps.clone(), true),
                None => (s.chat(id).and_then(|c| c.items.get(b.from.min(c.items.len())..)?.iter().rev().find(|i| !i.mine).map(|i| i.steps.clone())).unwrap_or_default(), false),
            });
            crate::speech::ticker(&key, &steps, (!live || *status != Status::Working).then(|| under.clone()), window, cx)
        });
        let (doing, heap) = going.map_or((None, None), |(line, heap)| (Some(line), heap));
        let words = div().flex_1().min_w_0().flex().flex_col().gap(px(1.0))
            .child(div().truncate().text_size(px(12.5)).line_height(px(16.0)).font_weight(FontWeight::MEDIUM).child(title))
            .map(|d| match doing { Some(line) => d.child(line), None if !under.is_empty() => d.child(div().text_size(px(11.5)).line_height(px(15.0)).text_color(l.soft).child(under)), None => d });
        let row = div().id(SharedString::from(key.clone())).w_full().px(px(12.0)).py(px(9.0)).flex().items_center().gap(px(10.0)).when(n > 0, |d| d.border_t_1().border_color(l.ink.opacity(0.08)))
            .child(glyph("git-fork", 15.0, l.soft)).child(words);
        match born {
            Some((id, _, status, shape, _)) => {
                let mark = if status == Status::Idle { div().into_any_element() } else { state_mark_shape(&key, &status, shape, cx) };
                crate::look::ends(row, n == 0, n + 1 == offers.len(), 11.0).cursor_pointer().hover(|s| s.bg(l.ink.opacity(0.04))).children(heap).child(div().flex_none().child(mark)).child(glyph("chevron-right", 12.0, l.faint))
                    .aria_label(t!("Abrir el hilo")).on_click(cx.listener(move |room, _, window, cx| room.show(Some(id.clone()), window, cx))).into_any_element()
            }
            // Erased by the user: it is not offered again.
            None if o.chat.is_some() => row.opacity(0.6).into_any_element(),
            None => {
                let (chat, offer) = (chat.to_owned(), o.id.clone());
                let start = tap(SharedString::from(format!("start {key}")), move |p, _, _| div().h(px(26.0)).px(px(11.0)).flex().items_center().rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(0.08 + 0.06 * p.light)).text_size(px(12.0 * p.scale)).line_height(px(15.0)).font_weight(FontWeight::MEDIUM).child(t!("Abrir hilo")))
                    .h(px(26.0)).flex_none().on_click(cx.listener(move |room, _, _, cx| open(room, &chat, &offer, cx)));
                // The whole errand can be read before it goes: it was the model who wrote it.
                row.child(tip(SharedString::from(format!("tip {key}")), o.task.chars().take(700).collect::<String>()).child(start)).into_any_element()
            }
        }
    }).collect();
    Some(div().w_full().rounded(px(12.0)).bg(l.ink.opacity(0.03)).border_1().border_color(l.ink.opacity(0.11)).overflow_hidden().flex().flex_col().children(rows).into_any_element())
}
/// Over the first message of a thread: where it came from, one click away.
pub fn origin(room: &Room, chat: &Chat, cx: &mut Context<Room>) -> Option<Div> {
    chat.born.as_ref()?;
    let l = Look::of(cx);
    let (id, name) = room.desk.read(|s| s.chat(chat.parent.as_deref()?).map(|c| (c.id.clone(), c.title.clone())))?;
    let words = tf!("Hilo de «{}»", crate::cards::files::middle(&name, 48));
    let pill = tap("thread-origin", move |p, _, _| div().h(px(26.0)).px(px(11.0)).flex().items_center().gap(px(6.0)).rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(0.05 + 0.05 * p.light)).text_size(px(12.0)).line_height(px(15.0)).text_color(l.soft)
        .child(glyph("git-fork", 13.0, l.soft)).child(words.clone())).h(px(26.0)).on_click(cx.listener(move |room, _, window, cx| room.show(Some(id.clone()), window, cx)));
    Some(div().w_full().flex().justify_center().pb(px(12.0)).child(tip("tip thread-origin", t!("Volver a la conversación")).child(pill)))
}

/// `threads offer título|por qué`, `threads born título|informe`, `threads work a.png …` for three that work, `threads open`, `threads back`.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    use bruh_core::model::{Born, Item, id};
    if what != "threads" { return false; }
    let Some(chat) = room.chat.clone() else { return true };
    let (what, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    let (title, said) = rest.split_once('|').unwrap_or((rest, ""));
    match what {
        "offer" => room.desk.edit(&chat, |c| if let Some(i) = c.items.iter_mut().rev().find(|i| !i.mine) { i.offers.push(Offer { id: id(), title: title.into(), why: said.into(), task: said.into(), ..Offer::default() }); }),
        // One that already ended, with no model.
        "born" => {
            let at = room.desk.read(|s| s.chat(&chat).and_then(|c| c.items.iter().rev().find(|i| !i.mine).map(|i| i.id.clone())));
            if let Some(Ok(new)) = at.map(|at| room.desk.fork(&chat, &at, false)) {
                room.desk.edit(&new, |c| {
                    let engine = c.engine.clone();
                    c.title = title.into();
                    c.born = Some(Born { from: c.items.len(), report: said.into(), ..Born::default() });
                    for i in &mut c.items { i.offers.clear(); }
                    c.items.push(Item::mine(title));
                    c.items.push(Item { client: Some(engine.client), model: engine.model, ..Item::note(said, false) });
                });
                room.desk.edit(&chat, |c| if let Some(i) = c.items.iter_mut().rev().find(|i| !i.mine) { i.offers.push(Offer { id: id(), title: title.into(), chat: Some(new), ..Offer::default() }); });
            }
        }
        // Three at once, each at its pace, and what they bring at the end.
        "work" => {
            use bruh_core::{desk::Live, model::{Kind, Step, now}, pictures::Picture};
            let files: Vec<String> = [title, said].join("").split(' ').filter(|f| !f.is_empty()).map(str::to_owned).collect();
            let step = |tool: &str, title: &str, detail: &str| Step { id: id(), kind: match tool { "bash" => Kind::Command, "edit" => Kind::Edit, _ => Kind::Tool }, tool: tool.into(), title: title.into(), detail: detail.into(), ..Step::default() };
            let look = |n: usize| { let f = files.get(n).cloned().unwrap_or_default(); Step { pictures: Picture::of(std::path::Path::new(&f)).into_iter().collect(), ..step("read", &format!("Leyó {}", f.rsplit('/').next().unwrap_or("")), &f) } };
            let all = [
                ("Chat: que se lea en oscuro", "El gris sube un punto; ya se distingue", vec![step("read", "Leyó steps.rs", "/x/steps.rs"), look(0), look(3), step("edit", "Editó steps.rs", "- a\n+ b"), look(4), step("bash", "Ejecutó un comando", "cargo test -p app steps")]),
                ("Notch: pasos en una línea", "Cabe en una línea y no crece al cambiar", vec![step("grep", "Buscó en el proyecto", "fn island"), step("read", "Leyó work.rs", "/x/work.rs"), step("edit", "Editó work.rs", "- a\n+ b"), step("bash", "Ejecutó un comando", "cargo test -p app notch")]),
                ("Marca: las doce formas", "Todas llevan el mismo degradado", vec![step("grep", "Buscó en el proyecto", "brand-identity"), look(5), step("read", "Leyó marca.py", "/x/marca.py"), look(2), step("read", "Leyó README.md", "/x/README.md")]),
            ];
            let at = room.desk.read(|s| s.chat(&chat).and_then(|c| c.items.iter().rev().find(|i| !i.mine).map(|i| i.id.clone())));
            for (n, (title, report, steps)) in all.into_iter().enumerate() {
                let Some(Ok(new)) = at.as_ref().map(|at| room.desk.fork(&chat, at, false)) else { continue };
                room.desk.edit(&new, |c| { c.title = title.into(); c.born = Some(Born { from: c.items.len(), ..Born::default() }); for i in &mut c.items { i.offers.clear(); } });
                room.desk.edit(&chat, |c| if let Some(i) = c.items.iter_mut().rev().find(|i| !i.mine) { i.offers.push(Offer { id: id(), title: title.into(), chat: Some(new.clone()), ..Offer::default() }); });
                room.desk.stand(|s| { s.live.insert(new.clone(), Live::pretend("", vec![])); });
                cx.spawn_in(window, async move |room, cx| {
                    let clock = cx.background_executor().clone();
                    clock.timer(std::time::Duration::from_millis(600 + 260 * n as u64)).await;
                    for s in &steps {
                        let _ = room.update(cx, |room, _| room.desk.stand(|d| if let Some(l) = d.live.get_mut(&new) { for o in &mut l.steps { (o.running, o.ended) = (false, now()); } l.steps.push(Step { running: s.pictures.is_empty(), began: now(), ..s.clone() }); }));
                        clock.timer(std::time::Duration::from_millis(1250)).await;
                    }
                    let _ = room.update(cx, |room, _| {
                        room.desk.stand(|d| { d.live.remove(&new); });
                        room.desk.edit(&new, |c| { c.born = Some(Born { report: report.into(), ..c.born.clone().unwrap_or_default() }); c.items.push(Item { steps: steps.clone(), ..Item::note(report, false) }); });
                    });
                }).detach();
            }
        }
        "open" => { let first = room.desk.read(|s| s.threads(&chat).next().map(|c| c.id.clone())); if first.is_some() { room.show(first, window, cx); } }
        "back" => { let of = room.desk.read(|s| s.chat(&chat).and_then(|c| c.parent.clone())); if of.is_some() { room.show(of, window, cx); } }
        _ => {}
    }
    room.remeasure();
    cx.notify();
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_whole_word_asks_for_one() {
        assert_eq!((super::told("/hilo revisa esto"), super::told("/thread"), super::told("/hilos x"), super::told("ver /hilo")), (Some("revisa esto"), Some(""), None, None));
        assert_eq!(super::gist("\n## **Listo**\nmás"), "Listo");
    }
}
