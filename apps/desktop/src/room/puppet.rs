//! Only to look at the window while it is made (`--features puppet`): it does what a script says and saves what is drawn. It never
//! goes in the app one builds to use.
use super::*;
mod bench;

/// One order for each line: `new`, `chat 0`, `side web`, `type hola`, `send`, `project /ruta`, `wait 2`, `shot /ruta.png`…
pub fn act(room: Entity<Room>, script: String, window: &mut Window, cx: &mut App) {
    window.spawn(cx, async move |cx| {
        for line in script.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
            if what == "wait" { cx.background_executor().timer(Duration::from_secs_f64(rest.parse().unwrap_or(1.0))).await; continue; }
            if what == "ready" { // until nothing works, at most so many seconds
                for _ in 0..(rest.parse::<u32>().unwrap_or(60) * 4) { cx.background_executor().timer(Duration::from_millis(250)).await; if !room.update(cx, |room, _| room.live()) { break; } }
                continue;
            }
            // The pointer itself, as the system would tell it: `mouse 120 300`, `mouse out`.
            if what == "mouse" {
                let _ = cx.update(|window, cx| {
                    let at = rest.split_once(' ').and_then(|(x, y)| Some(point(px(x.parse().ok()?), px(y.parse().ok()?))));
                    window.dispatch_event(match at {
                        Some(position) => PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers: Modifiers::default() }),
                        None => PlatformInput::MouseExited(MouseExitEvent { position: window.mouse_position(), pressed_button: None, modifiers: Modifiers::default() }),
                    }, cx);
                });
                continue;
            }
            // A whole press there: `click 120 300`. With a second place it is dragged to it: `click 120 300 200 300`, and `hold` does not let go.
            if what == "click" || what == "hold" || what == "rightclick" {
                let n: Vec<f32> = rest.split(' ').filter_map(|v| v.parse().ok()).collect();
                let _ = cx.update(|window, cx| if let [x, y, more @ ..] = &n[..] {
                    let (from, to) = (point(px(*x), px(*y)), if let [x, y] = more { point(px(*x), px(*y)) } else { point(px(*x), px(*y)) });
                    let (button, modifiers) = (if what == "rightclick" { MouseButton::Right } else { MouseButton::Left }, Modifiers::default());
                    window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: from, pressed_button: None, modifiers }), cx);
                    window.dispatch_event(PlatformInput::MouseDown(MouseDownEvent { button, position: from, modifiers, click_count: 1, first_mouse: false }), cx);
                    if to != from { window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: to, pressed_button: Some(button), modifiers }), cx); }
                    if what != "hold" { window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button, position: to, modifiers, click_count: 1 }), cx); }
                });
                continue;
            }
            // What `hold` carries, taken on to a place: `carry 120 300`, and let go there with `release 120 300`.
            if what == "release" || what == "carry" {
                let n: Vec<f32> = rest.split(' ').filter_map(|v| v.parse().ok()).collect();
                let at = if let [x, y] = n[..] { point(px(x), px(y)) } else { continue };
                let (button, modifiers) = (MouseButton::Left, Modifiers::default());
                let _ = cx.update(|window, cx| window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: at, pressed_button: Some(button), modifiers }), cx));
                cx.background_executor().timer(Duration::from_millis(300)).await;
                if what == "carry" { continue; }
                let _ = cx.update(|window, cx| window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button, position: at, modifiers, click_count: 1 }), cx));
                continue;
            }
            if what == "bench" { bench::run(&room, rest, cx).await; continue; }
            if what == "shot" { cx.background_executor().timer(Duration::from_millis(450)).await; }
            let done = cx.update(|window, cx| room.update(cx, |room, cx| {
                match what {
                    "new" => room.show(None, window, cx),
                    "chat" => { let id = room.desk.read(|s| s.chats.iter().filter(|c| !c.items.is_empty()).nth(rest.parse().unwrap_or(0)).map(|c| c.id.clone())); room.show(id, window, cx); }
                    "queue-demo" => if let Some(id) = room.chat.clone() {
                        room.desk.stand(|s| {
                            let live = s.live.entry(id.clone()).or_insert_with(|| bruh_core::desk::Live::pretend("", vec![]));
                            live.engine = Engine::new(Client::Codex, "gpt-6.3-astra", "medium");
                        });
                        room.desk.hold(&id, rest);
                    },
                    // Said while it works: `steer what is said|what is answered`; `asked`, the same for a question that does not stop it.
                    "steer" | "asked" => if let Some(id) = room.chat.clone() {
                        use bruh_core::quick::{QuickKind, QuickReply};
                        let (said, answer) = rest.split_once('|').unwrap_or((rest, ""));
                        let one = bruh_core::hand::Extra::new(said, vec![]);
                        let kind = if what == "steer" { QuickKind::Ack } else { QuickKind::Answer };
                        room.desk.stand(|s| {
                            s.live.entry(id.clone()).or_insert_with(|| bruh_core::desk::Live::pretend("", vec![]));
                            if !answer.is_empty() { s.quick.entry(id.clone()).or_default().push(QuickReply::pretend(&one.id, said, answer, kind)); }
                            if what == "steer" { s.adding.entry(id).or_default().push(one); }
                        });
                    },
                    "side" => { if rest == "canvas" { room.open_canvas(cx); } else { room.side = match rest { "web" => Some(Side::Web), "changes" => Some(Side::Changes), "routines" => Some(Side::Routines), "settings" => Some(Side::Settings), "terminal" => Some(Side::Terminal), "home" => Some(Side::Home), "threads" => Some(Side::Threads), "pulls" => Some(Side::Pulls), "files" => Some(Side::Files), "tasks" => Some(Side::Tasks), _ => None }; if let Some(s) = room.side { let who = room.whose(); let term = (s == Side::Terminal).then(|| crate::terminal::current_id(room)); room.parts.sides.deck.of_mut(&who).sync_side(s, None, None, None, term); } if let (Some(Side::Changes), Some(id)) = (room.side, &room.chat) { room.desk.look(id); } } }
                    "page" => if let Some((page, part)) = settings::Page::named(rest) { room.page = page; if let Some(part) = part { room.find_setting(part, page, cx); } },
                    // How far down the page of the settings is looked at.
                    "down" => { room.parts.sides.nav.scroll.set_offset(gpui::point(px(0.0), px(-rest.parse::<f32>().unwrap_or(0.0)))); cx.notify(); }
                    "attach" => room.attach(&[rest.into()], cx),
                    "point" => { let n: Vec<f64> = rest.split(' ').filter_map(|v| v.parse().ok()).collect(); if let [x, y, w, h] = n[..] { room.felt(crate::body::News::Cue(bruh_hands::Cue::Go { rect: bruh_hands::pointer::Bounds { x, y, w, h }, note: "Pulsa aquí".into(), ring: true, trip: 0.6 }), window, cx); } }
                    "language" => { room.body.prefs.set("language", rest); bruh_lang::set(bruh_lang::choose(rest)); room.say_in_the_new_language(cx); }
                    "letter" => { crate::dressing::choose_letter(rest, cx); crate::look::dress(Some(window), cx); cx.refresh_windows(); }
                    "wide" => { crate::dressing::choose_chat(rest.parse().unwrap_or(660.0)); cx.refresh_windows(); }
                    "corners" => { crate::dressing::choose_corners(rest.parse().unwrap_or(100.0)); cx.refresh_windows(); }
                    // What a setting keeps, as its page would: `pref barDivided true`.
                    "pref" => { let (key, value) = rest.split_once(' ').unwrap_or((rest, "true")); if key == crate::interface::PREF { crate::interface::wear(room, value == "true", cx); } room.body.prefs.set(key, serde_json::from_str(value).unwrap_or(serde_json::Value::from(value))); crate::coding::choose_size(room.body.prefs.number(crate::coding::SIZE, 12.0)); crate::coding::choose_colours(&room.body.prefs.text(crate::coding::COLOURS)); cx.refresh_windows(); }
                    "icons" => { let style = crate::symbols::Style::from_key(rest); room.body.prefs.set("iconStyle", style.key()); crate::symbols::set_style(style); cx.refresh_windows(); }
                    "cue" => room.felt(crate::body::News::Cue(if rest == "press" { bruh_hands::Cue::Press } else { bruh_hands::Cue::Leave }), window, cx),
                    "glass" => room.glass.shot(rest, cx),
                    "calling" => { room.line = CallLine { mine: rest.is_empty(), text: "Abre Notas y apunta la lista de la compra".into(), phase: Some(Phase::Listening), provider: "Phonic".into(), ..CallLine::default() }; }
                    "dictating" => {
                        if room.dictated.is_none() { crate::typing::voice::scripted(room, cx); }
                        room.felt(News::Heard(Heard::Dictation(Some(rest.into()))), window, cx);
                    }
                    // Drive the actual meter without touching a microphone. Mono signed 16-bit LE at 16 kHz.
                    "dictation-wave" => if let Ok(pcm) = std::fs::read(rest) {
                        let samples: Vec<_> = pcm.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
                        let meter = room.body.voice().meter();
                        meter.clear();
                        meter.add(&samples, 16_000.0);
                    },
                    "dictated" => if let Some(text) = room.dictated.clone() {
                        room.felt(News::Heard(Heard::Dictation(None)), window, cx);
                        room.felt(News::Heard(Heard::Dictated(if rest.is_empty() { text } else { rest.into() })), window, cx);
                    },
                    "type" => room.fields.text.update(cx, |f, cx| f.set_value(rest.replace("\\n", "\n"), window, cx)),
                    "send" => room.send(window, cx),
                    // The conversation in front gets that name, as when its short title arrives.
                    "title" => if let Some(id) = room.chat.clone() { room.desk.edit(&id, |c| { crate::decode::from(&id, &c.title); c.title = rest.into(); }); }
                    "stop" => room.stop(cx),
                    "goal" => { room.goal = true; room.fields.aim.update(cx, |f, cx| f.set_value(rest.to_owned(), window, cx)); }
                    // «dig on» without the program, which the photos never open.
                    "dig" => if rest == "on" { room.dig = true; cx.notify(); } else { crate::typing::dig::toggle(room, window, cx) },
                    // The card that asks how much it may spend, with those questions.
                    "dig-card" => { let (desk, chat) = (room.desk.clone(), room.chat.clone().unwrap_or_else(|| room.desk.start(room.new.clone())));
                        // An empty conversation shows its beginning, and not what it asks.
                        room.desk.edit(&chat, |c| if c.items.is_empty() { c.items.push(bruh_core::model::Item { id: "encargo".into(), mine: true, text: "¿Qué baterías de sodio se venden ya en 2026 y cuánto duran de verdad?".into(), ..Default::default() }) });
                        room.show(Some(chat.clone()), window, cx); let asked: Vec<String> = rest.split('|').map(|q| q.trim().to_owned()).collect(); std::thread::spawn(move || { let _ = desk.ask(bruh_core::crew::deep::card(&chat, &asked, 104_966.43)); }); }
                    "compare" => { room.comparing = true; room.compare = rest.split(' ').filter(|m| !m.is_empty()).map(|m| Engine::new(if m.starts_with("gpt") { Client::Codex } else { Client::Claude }, m, "low")).collect(); }
                    "project" => { room.desk.add_project(std::path::Path::new(rest)); room.new.project = Some(rest.into()); }
                    "model" => { let e = Engine::new(if rest.starts_with("gpt") { Client::Codex } else if rest.starts_with("grok") { Client::Grok } else if ["dos", "standard"].contains(&rest) { Client::Perplexity } else { Client::Claude }, rest, "medium"); room.new.engine = e; }
                    "access" => room.new.access = match rest { "auto" => Access::Auto, "read" => Access::Read, "plan" => Access::Plan, _ => Access::Ask },
                    "apart" => room.new.apart = rest != "no",
                    "steps" => { if let Some(c) = room.current() { room.open.extend(c.items.iter().map(|i| i.id.clone())); room.list.remeasure(); } }
                    "allow" | "deny" => { let a = room.desk.read(|s| s.approvals.first().map(|a| a.id.clone())); if let Some(a) = a { let done = room.desk.decide(&a, if what == "allow" { Answer::Allow } else { Answer::Deny }, false); room.say(done, cx); } }
                    "always" => { let a = room.desk.read(|s| s.approvals.first().map(|a| a.id.clone())); if let Some(a) = a { let done = room.desk.decide(&a, Answer::Always, false); room.say(done, cx); } }
                    // The first option of each question, and the plan that waits.
                    "choose" => { let a = room.desk.read(|s| s.approvals.first().cloned()); if let Some(a) = a { let all = a.questions.iter().map(|q| (q.id.clone(), q.options.iter().take(1).map(|o| o.0.clone()).collect())).collect(); let done = room.desk.decide(&a.id, Answer::Chosen(all), false); room.say(done, cx); } else { eprintln!("nada que elegir"); } }
                    "apply" => { let at = room.front().and_then(|c| c.items.iter().rev().find(|i| i.plan).map(|i| i.id.clone())); if let (Some(c), Some(i)) = (room.chat.clone(), at) { room.desk.apply(&c, &i, Access::Auto); } else { eprintln!("no hay plan"); } }
                    "fork" => { let at = room.front().and_then(|c| c.items.iter().rev().find(|i| !i.mine && i.client.is_some()).map(|i| i.id.clone())); if let (Some(c), Some(i)) = (room.chat.clone(), at) { room.fork_from(&c, &i, window, cx); } }
                    "rewind" => { let at = room.front().and_then(|c| c.items.iter().rev().find(|i| i.mine).map(|i| i.id.clone())); if let Some(i) = at { room.rewind(&i, rest == "files", window, cx); } }
                    "undo" => { let at = room.front().and_then(|c| c.items.iter().rev().find(|i| i.changes.is_some()).map(|i| i.id.clone())); if let (Some(c), Some(i)) = (room.chat.clone(), at) { let done = room.desk.undo(&c, &i).map(|n| eprintln!("deshizo {n}")); room.say(done, cx); } }
                    "compact" => { if let Some(c) = room.chat.clone() { let done = room.desk.compact(&c); room.say(done, cx); } }
                    "ask" => { let (desk, chat) = (room.desk.clone(), room.chat.clone().unwrap_or_else(|| room.desk.start(room.new.clone()))); room.show(Some(chat.clone()), window, cx); std::thread::spawn(move || eprintln!("respondió {:?}", desk.ask(Approval { id: "llamada:prueba".into(), chat, title: "¿Dejo que Bruh use el ratón y el teclado en Notas?".into(), reason: "«Permitir» vale hasta que termine la charla. Para enviar, borrar o pagar te preguntaré cada vez.".into(), yes: "Permitir".into(), lasting: true, ..Approval::default() }))); }
                    "visit" => room.visit(rest, window, cx),
                    "remote" => { let done = room.remote.turn(rest == "on"); room.say(done, cx); }
                    "invite" => { let done = room.remote.invite(); room.say(done, cx); if let (false, Some(c)) = (rest.is_empty(), &*room.remote.code.lock().unwrap()) { let _ = std::fs::write(rest, &c.code); } }
                    "link-prompt" => { let _ = room.remote.check_for_agent(bruh_link::words::Access::All, (!rest.is_empty()).then(|| rest.to_owned()), true); }
                    // What «Conectar el simulador» does, waited for off the thread that draws.
                    "simulator" if rest.is_empty() => { let remote = room.remote.clone(); std::thread::spawn(move || eprintln!("simulador {:?}", remote.pair_simulator())); }
                    "diff" => crate::review::open(room, None, None, cx),
                    "size" => { let (w, h) = rest.split_once('x').unwrap_or(("1180", "780")); window.resize(size(px(w.parse().unwrap_or(1180.0)), px(h.parse().unwrap_or(780.0)))); }
                    "cursor" => crate::cursor::picture(rest),
                    #[cfg(target_os = "macos")]
                    "finger" => if let Some(send) = crate::cursor::finger(rest == "down", window) { cx.spawn(async move |_, _| send()).detach() },
                    "still" => cx.set_reduce_motion(rest != "no"),
                    "activate" => { window.activate_window(); cx.activate(true); }
                    "quit" => cx.quit(),
                    "shot" | "film" | "floor" | "kept" | "only-bar" => {}
                    other => if !crate::parts::order(room, other, rest, window, cx) { eprintln!("no conozco «{other}»") },
                }
                cx.notify();
            }));
            if done.is_err() { return; }
            // How something moves: a frame after another, each with its moment in its name. `film /folder/name 900`, in milliseconds.
            // `film /folder/name 9000/250` draws all of them and keeps one each so many, for something long.
            if what == "film" {
                let (to, long) = rest.rsplit_once(' ').unwrap_or((rest, "600"));
                let (long, each) = long.split_once('/').map_or((long, 0), |(l, e)| (l, e.parse::<u128>().unwrap_or(0)));
                let (from, long, mut frames) = (std::time::Instant::now(), long.parse::<u128>().unwrap_or(600), Vec::<(u128, _)>::new());
                while from.elapsed().as_millis() < long {
                    let _ = cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(cx); let at = from.elapsed().as_millis(); if frames.last().is_none_or(|f| at >= f.0 + each) && let Ok(i) = window.render_to_image() { frames.push((at, i)); } });
                    cx.background_executor().timer(Duration::from_millis(8)).await;
                }
                for (at, i) in &frames { let _ = i.save(format!("{to}-{at:04}.png")); }
                eprintln!("película {to}: {}", frames.len());
            }
            // Where the first words of the conversation are in each frame, to know that nothing goes down while it works:
            // `floor 9000 260 46`, for how long and from which corner they are looked for.
            if what == "floor" {
                let n: Vec<u32> = rest.split(' ').filter_map(|n| n.parse().ok()).collect();
                let &[long, left, top] = &n[..] else { eprintln!("floor: ms x y"); continue };
                let (from, mut was, mut frames, mut took) = (std::time::Instant::now(), None, 0, vec![]);
                while from.elapsed().as_millis() < u128::from(long) {
                    let _ = cx.update(|window, cx| {
                        let began = std::time::Instant::now();
                        window.refresh(); window.draw(cx).clear(cx);
                        took.push(began.elapsed().as_secs_f64() * 1000.0);
                        let Ok(i) = window.render_to_image() else { return };
                        let dark = crate::look::Look::of(cx).ink.l > 0.5;
                        let word = |p: &[u8]| { let light = (u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) / 3; if dark { light > 190 } else { light < 90 } };
                        let at = (top * 2..i.height()).find(|&y| (left * 2..i.width()).filter(|&x| word(&i.get_pixel(x, y).0)).count() > 6).map(|y| y as f32 / 2.0);
                        frames += 1;
                        if let (Some(was), Some(at)) = (was, at) && f32::abs(at - was) > 0.4 { eprintln!("  {:>6} ms {was:>6.1} → {at:>6.1}{}", from.elapsed().as_millis(), if at > was { "  BAJA" } else { "" }); }
                        was = at.or(was);
                    });
                    cx.background_executor().timer(Duration::from_millis(8)).await;
                }
                took.sort_by(f64::total_cmp);
                eprintln!("suelo: {frames} fotogramas, dibujo mediana {:.1} ms, p95 {:.1}, máx {:.1}", took[took.len() / 2], took[took.len() * 95 / 100], took[took.len() - 1]);
            }
            // The same photograph with what the columns keep, as when only a small thing moves: it must be equal to the one of `shot`.
            if what == "kept" {
                use std::sync::atomic::Ordering::Relaxed;
                crate::pane::ALONE.store(true, Relaxed);
                for _ in 0..4 { let _ = cx.update(|window, cx| { room.update(cx, |room, cx| room.parts.panes.nudge(crate::pane::Kind::Column, cx)); window.draw(cx).clear(cx); }); cx.background_executor().timer(Duration::from_millis(60)).await; }
                let _ = cx.update(|window, cx| { room.update(cx, |room, cx| room.parts.panes.nudge(crate::pane::Kind::Column, cx)); crate::pane::DRAWN.with(|d| d.set([0; 9])); window.draw(cx).clear(cx); match window.render_to_image() { Ok(i) => { let _ = i.save(rest); eprintln!("foto {rest}, hechas de nuevo {:?}", crate::pane::DRAWN.with(|d| d.get())); } Err(e) => eprintln!("sin foto: {e}") } });
                crate::pane::ALONE.store(false, Relaxed);
            }
            // Only the bar moves, as with the pointer over it, and the column is given back as it was: whoever is in the music stays.
            if what == "only-bar" {
                use std::sync::atomic::Ordering::Relaxed;
                crate::pane::ALONE.store(true, Relaxed);
                let him = room.update(cx, |room, _| crate::tunes::who_dances(room));
                let mut lost = 0;
                for _ in 0..rest.parse().unwrap_or(8) {
                    let _ = cx.update(|window, cx| { room.update(cx, |room, cx| room.parts.panes.nudge(crate::pane::Kind::Rail, cx)); window.draw(cx).clear(cx); });
                    if room.update(cx, |room, _| crate::tunes::who_dances(room)) != him { lost += 1; }
                    cx.background_executor().timer(Duration::from_millis(60)).await;
                }
                crate::pane::ALONE.store(false, Relaxed);
                eprintln!("barra: él cambió en {lost} fotogramas");
            }
            // A window that is covered does not draw by itself.
            if what == "shot" { for _ in 0..3 { let _ = cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(cx); }); cx.background_executor().timer(Duration::from_millis(120)).await; }
                let _ = cx.update(|window, _| match window.render_to_image() { Ok(i) => { let _ = i.save(rest); eprintln!("foto {rest}"); } Err(e) => eprintln!("sin foto: {e}") }); }
        }
    }).detach();
}
