//! «Investigar a fondo»: the model of the conversation says what has to be found out, Perplexity looks for each question at once and the
//! model checks it and writes. The user sees the questions first and says once how many credits all of it may spend.
use super::helpers::{Caller, PASS, caller, patience};
use super::ASKS;
use crate::{Done, clients::{self, Ask, End}, desk::Desk, clients::Heard, hand::Hand, model::*, webs::Web};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc, time::{Duration, Instant}};

pub const TOOL: &str = "deep_research";
/// The questions of one round, and the ones of a whole turn.
const ROUND: usize = 5;
const MOST: usize = 10;
/// What is offered as the most to spend. Another figure may be written.
const CAPS: [u32; 3] = [10, 25, 50];
/// How often what is left is read, which spends nothing, and how many times in a row it may fail before all is stopped: with no
/// figure there is no limit.
const PACE: Duration = Duration::from_secs(6);
const BLIND: u32 = 5;

/// What the message carries when the user turned it on in the field.
pub const BRIEF: &str = "El usuario activó «Investigar a fondo». Hazlo así:
1. Divide el tema en 3 a 5 preguntas que no se pisen, cada una entendible por sí sola (fechas, lugares y nombres incluidos). Llama una vez a la herramienta deep_research de Bruh con todas: el usuario las ve y decide cuántos créditos se pueden gastar. Perplexity las investiga a la vez.
2. Comprueba lo que vuelva. Abre tú las páginas que sostienen los datos importantes, compara las respuestas entre sí y busca contradicciones y datos viejos. Si falta algo, vuelve a llamar a deep_research con preguntas nuevas: cuentan en el mismo tope.
3. Escribe el informe: primero la respuesta en pocas frases, después lo que la sostiene. Cada dato lleva justo detrás el enlace a la página que lo dice, [sitio](url). Di qué no pudiste confirmar, dónde no coinciden las fuentes y, al final, cuántos créditos se gastaron.
Si el usuario no lo permite, no insistas: dilo y contesta con tu propia búsqueda.";

/// One that goes on, or that ended in this turn.
#[derive(Clone, Default)]
pub struct Deep { pub turn: String, stage: Stage, /** The most it may spend, what there was when it began and what went. */ pub cap: f64, from: f64, pub spent: f64, pub over: bool, crew: Vec<String>, watched: bool }
#[derive(Clone, Default, PartialEq)]
enum Stage { /** The card is in sight. */ #[default] Asking, Working, /** Why nothing was spent. */ Refused(String) }

pub fn tool() -> Value {
    json!({"name": TOOL, "description": "Investiga a fondo con Perplexity: responde varias preguntas a la vez, cada una con sus fuentes. Úsala solo si el usuario activó «Investigar a fondo» o te pide una investigación a fondo: gasta sus créditos. Él ve las preguntas y pone el tope una sola vez por tarea",
        "inputSchema": {"type": "object", "properties": {
            "questions": {"type": "array", "maxItems": ROUND, "items": {"type": "object", "properties": {"name": {"type": "string", "description": "De qué va, en una a tres palabras"}, "question": {"type": "string", "description": "La pregunta completa, entendible por sí sola"}}, "required": ["name", "question"]}},
            "wait": {"type": "boolean", "description": "true, sin questions, para seguir esperando"}}, "required": []}})
}
fn read(input: &Value) -> Vec<(String, String)> {
    let text = |v: &Value| v.as_str().unwrap_or("").trim().to_owned();
    input["questions"].as_array().into_iter().flatten().map(|q| (text(&q["name"]), if q.is_string() { text(q) } else { text(&q["question"]) })).filter(|q| !q.1.is_empty())
        .map(|(name, question)| (if name.is_empty() { question.chars().take(28).collect() } else { name.chars().take(40).collect() }, question.chars().take(4_000).collect())).collect()
}
/// The figure in what the user chose or wrote: «25 créditos», «12,5».
fn figure(said: &str) -> Option<f64> {
    let digits: String = said.trim().chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit() || matches!(c, ',' | '.')).collect();
    digits.replace(',', ".").trim_end_matches('.').parse::<f64>().ok().filter(|n| *n > 0.0 && n.is_finite())
}
pub fn credits(n: f64) -> String {
    let (whole, part) = ((n * 100.0).round() as i64 / 100, (n * 100.0).round() as i64 % 100);
    let es = bruh_lang::now() == bruh_lang::Lang::Es;
    let digits = whole.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() { if i > 0 && (digits.len() - i) % 3 == 0 && digits.len() > 3 { out.push('\u{a0}'); } out.push(c); }
    if part > 0 { out.push(if es { ',' } else { '.' }); out += format!("{part:02}").trim_end_matches('0'); }
    out
}

/// Whether who answers has the tool: some clients take none of Bruh's, and Perplexity is the one that is asked.
pub fn may(client: Client, project: bool, access: Access) -> bool { client != Client::Perplexity && clients::tooled(client, project, !access.looks()) }
/// What the user is asked before anything is spent: the questions, and how much at most.
pub fn card(chat: &str, asked: &[String], left: f64) -> Approval {
    let options = CAPS.iter().filter(|c| **c as f64 <= left).map(|c| (tf!("{n} créditos", n = c), String::new())).collect();
    Approval { id: format!("deep-{}", id()), chat: chat.into(), title: t!("Investigar a fondo").into(), detail: asked.iter().enumerate().map(|(n, q)| format!("{}. {}", n + 1, q.replace('\n', " "))).collect::<Vec<_>>().join("\n"),
        reason: tf!("Te quedan {n} créditos. Se detiene al llegar al tope, aunque puede pasarse un poco.", n = credits(left.floor())), yes: t!("Investigar").into(),
        questions: vec![Question { id: "cap".into(), text: t!("¿Cuánto puede gastar como mucho?").into(), options, many: false }], ..Approval::default() }
}

impl Desk {
    /// Whether a message may ask for it: with no program there is no figure to hold the spending to.
    pub fn digs(&self) -> bool { self.connections.perplexity_line().is_some_and(|l| l.connected() && l.program().is_some()) }

    pub fn deep_research(self: &Arc<Self>, chat: &str, input: &Value) -> Done<String> {
        if chat.starts_with(PASS) || chat.starts_with(ASKS) { return Err("Solo se investiga a fondo desde una conversación. Busca tú.".into()); }
        let Some((who, alone)) = self.read(|s| Some((caller(s, chat)?, s.chat(chat)?.automation.is_some()))) else { return Err("Esa tarea ya terminó.".into()) };
        if alone { return Err("Investigar a fondo gasta créditos, y en una automatización no hay nadie que lo apruebe. Busca tú.".into()); }
        if !self.digs() { return Err("Para investigar a fondo hace falta el programa de Perplexity con la sesión iniciada (Ajustes → Conectores). Dilo y busca tú.".into()); }
        let asked = read(input);
        if asked.len() > ROUND { return Err(format!("Como mucho {ROUND} preguntas a la vez. Junta las que se parezcan.")); }
        let there = self.read(|s| s.crew.helpers.deep.get(chat).filter(|d| d.turn == who.turn).cloned());
        match (there, asked.is_empty()) {
            (None, true) => return Err("Falta questions, con las preguntas que hay que investigar.".into()),
            (None, false) => {
                self.change(|s| s.crew.helpers.deep.insert(chat.into(), Deep { turn: who.turn.clone(), ..Deep::default() }));
                let (desk, chat, turn) = (self.clone(), chat.to_owned(), who.turn.clone());
                std::thread::spawn(move || desk.approve(&chat, &turn, asked));
            }
            (Some(_), true) => {}
            (Some(d), false) => match d.stage {
                Stage::Asking => return Err("El usuario todavía no ha contestado a las preguntas de antes. Espera con wait: true.".into()),
                Stage::Refused(why) => return Err(why),
                Stage::Working if d.over => return Err(format!("Se llegó al tope de {} créditos que puso el usuario. Escribe el informe con lo que hay y di qué falta.", credits(d.cap))),
                Stage::Working if d.crew.len() + asked.len() > MOST => return Err(format!("Esta tarea ya investigó {} preguntas, y el máximo es {MOST}. Termina con lo que hay.", d.crew.len())),
                Stage::Working => self.dig(chat, &who.turn, asked),
            },
        }
        self.gathered(chat, &who)
    }
    /// Shows the questions and waits for the figure. Nothing is spent before.
    fn approve(self: &Arc<Self>, chat: &str, turn: &str, asked: Vec<(String, String)>) {
        let refuse = |why: String| self.deep(chat, turn, |d| d.stage = Stage::Refused(why));
        let Some(line) = self.connections.perplexity_line() else { return };
        let Some(left) = line.credits() else { return refuse("No pude leer cuántos créditos de Perplexity quedan, y sin eso no hay tope que valga. No se gastó nada. Dilo y busca tú.".into()) };
        let item = card(chat, &asked.iter().map(|a| a.1.clone()).collect::<Vec<_>>(), left);
        if item.questions[0].options.is_empty() { return refuse(format!("A Perplexity solo le quedan {} créditos para programas. No se gastó nada. Dilo y busca tú.", credits(left))); }
        let cap = match self.ask(item) { Answer::Chosen(all) => all.iter().flat_map(|a| &a.1).find_map(|a| figure(a)), _ => None };
        let Some(cap) = cap else { return refuse("El usuario no quiso investigar a fondo. No se gastó nada; no lo intentes por otra vía. Contesta con tu propia búsqueda.".into()) };
        if cap > left { return refuse(format!("El tope pedido, {} créditos, es más de lo que queda ({}). No se gastó nada: díselo.", credits(cap), credits(left))); }
        self.deep(chat, turn, |d| (d.cap, d.from) = (cap, left));
        self.dig(chat, turn, asked);
    }
    fn deep(&self, chat: &str, turn: &str, make: impl FnOnce(&mut Deep)) { self.change(|s| if let Some(d) = s.crew.helpers.deep.get_mut(chat).filter(|d| d.turn == turn) { make(d) }) }
    /// Puts one to work for each question, all at once.
    fn dig(self: &Arc<Self>, chat: &str, turn: &str, asked: Vec<(String, String)>) {
        // The card may have been answered as the turn ended.
        if !self.read(|s| caller(s, chat).is_some_and(|c| c.turn == turn && !c.hand.stopped())) { return; }
        let (model, effort) = self.connections.perplexity_line().map(|l| l.chosen()).unwrap_or_default();
        let parts = asked.into_iter().map(|(name, question)| {
            let brief = format!("{question}\n\n{}", "Busca en la web y contesta con datos concretos y sus fechas. Pon junto a cada dato la fuente que lo dice, con preferencia por las primarias. Si las fuentes no coinciden o no lo encuentras, dilo. No crees archivos.");
            (name, Engine::new(Client::Perplexity, &model, &effort), question, brief)
        }).collect();
        let ids = self.hire(chat, parts, false);
        let watch = self.change(|s| s.crew.helpers.deep.get_mut(chat).filter(|d| d.turn == turn).is_some_and(|d| { d.crew.extend(ids); d.stage = Stage::Working; !std::mem::replace(&mut d.watched, true) }));
        if watch { let (desk, chat, turn) = (self.clone(), chat.to_owned(), turn.to_owned()); std::thread::spawn(move || desk.watch_credits(&chat, &turn)); }
    }
    /// Reads what is left while some work, and stops them all at the limit.
    fn watch_credits(self: &Arc<Self>, chat: &str, turn: &str) {
        let mut blind = 0;
        loop {
            let from = Instant::now();
            // The one who says there is nobody left is the one that lets another watch begin.
            let busy = self.change(|s| {
                let working: Vec<String> = s.crew.helpers.of(chat).iter().filter(|h| h.working()).map(|h| h.id.clone()).collect();
                let Some(d) = s.crew.helpers.deep.get_mut(chat).filter(|d| d.turn == turn) else { return false };
                d.watched = d.crew.iter().any(|c| working.contains(c));
                d.watched
            });
            let left = self.connections.perplexity_line().and_then(|l| l.credits());
            blind = if left.is_some() { 0 } else { blind + 1 };
            let stop = self.change(|s| s.crew.helpers.deep.get_mut(chat).filter(|d| d.turn == turn).is_some_and(|d| {
                if let Some(left) = left { d.spent = d.spent.max(d.from - left); }
                d.over |= d.spent >= d.cap || blind >= BLIND;
                d.over
            }));
            if !busy { return; }
            if stop { self.halt(chat, turn, if blind >= BLIND { t!("Se detuvo: no pude leer cuántos créditos quedan.") } else { t!("Se detuvo: llegó al tope de créditos.") }); }
            while from.elapsed() < PACE { if self.closed() { return; } std::thread::sleep(Duration::from_millis(200)); }
        }
    }
    fn halt(&self, chat: &str, turn: &str, why: &str) {
        self.change(|s| {
            let Some(crew) = s.crew.helpers.deep.get(chat).filter(|d| d.turn == turn).map(|d| d.crew.clone()) else { return };
            s.crew.helpers.halt(chat, &crew, why);
        });
    }
    /// Waits for the ones of this turn, as long as its client lets a call take.
    fn gathered(self: &Arc<Self>, chat: &str, who: &Caller) -> Done<String> {
        let limit = Instant::now() + Duration::from_secs(patience(who.engine.client));
        loop {
            who.hand.touch();
            let now = self.read(|s| {
                let d = s.crew.helpers.deep.get(chat).filter(|d| d.turn == who.turn)?;
                caller(s, chat).filter(|c| c.turn == who.turn && !c.hand.stopped())?;
                Some((d.stage.clone(), s.crew.helpers.of(chat).iter().any(|h| h.working() && d.crew.contains(&h.id))))
            });
            match now {
                None => return Err("Esa tarea ya terminó.".into()),
                Some((Stage::Refused(why), _)) => return Err(why),
                Some((Stage::Working, false)) => break,
                Some(_) if Instant::now() >= limit => return Ok("Todavía no ha terminado: o el usuario no ha contestado, o Perplexity sigue buscando. Llama otra vez a deep_research con wait: true, las veces que haga falta.".into()),
                Some(_) => std::thread::sleep(Duration::from_millis(80)),
            }
        }
        // What was just spent is read again, so the figure told is the last.
        let left = self.connections.perplexity_line().and_then(|l| l.credits());
        Ok(self.change(|s| {
            let Some(d) = s.crew.helpers.deep.get_mut(chat) else { return String::new() };
            if let Some(left) = left { d.spent = d.spent.max(d.from - left); d.over |= d.spent >= d.cap; }
            let d = d.clone();
            let told = s.crew.helpers.told(chat, &d.crew);
            let how = if d.over { "Se llegó al tope: no hay más preguntas. Di qué quedó sin responder." } else { "Comprueba ahora los datos importantes en sus páginas. Si falta algo, puedes pedir otra ronda." };
            format!("{told}\n\nGastado: {} de {} créditos. {how}", credits(d.spent), credits(d.cap))
        }))
    }
    /// The part of one that Perplexity does: only the question goes to its cloud, with none of the orders of the house.
    pub(super) fn work_question(self: &Arc<Self>, chat: &str, helper: &str, run: u64, engine: &Engine, words: String, hand: Arc<Hand>) {
        let line = self.connections.perplexity_line().filter(|l| l.connected());
        let mut engine = engine.clone();
        if !engine.effort.is_empty() { engine.effort = self.offered(&engine); }
        let began = now();
        let mut end = match line.as_ref().and_then(|l| l.program()) {
            Some(program) => {
                let ask = Ask { engine, prompt: words, program: Some(program), home: self.home.clone(), ..Ask::default() };
                clients::chat(&ask, &hand, &mut |heard| self.helper_hear(chat, helper, run, Client::Perplexity, &hand, heard), &mut |text, _| self.helper_hear(chat, helper, run, Client::Perplexity, &hand, Heard::Draft(text.into())))
            }
            None => End { text: t!("Inicia sesión en Perplexity en Ajustes → Conectores.").into(), ..End::default() },
        };
        if let Some(line) = &line { line.spent(); }
        let webs = crate::webs::consulted(&end.steps);
        if end.ok {
            if !end.files.is_empty() { self.hand_over(chat, end.files.clone()); }
            // The ones it cited are already links in its words.
            let rest: Vec<String> = webs.iter().filter(|w| !end.text.contains(&format!("]({})", w.url))).map(|w| format!("- [{}]({})", if w.title.is_empty() { &w.url } else { &w.title }, w.url)).collect();
            if !rest.is_empty() { end.text += &format!("\n\n{}\n{}", t!("Otras fuentes:"), rest.join("\n")); }
        }
        self.sourced(chat, helper, webs, began);
        self.settle_helper(chat, helper, run, end, false);
    }
    /// The pages somebody else looked at for this turn: its answer may cite them, and the chat shows them as any other search.
    pub(crate) fn sourced(&self, chat: &str, by: &str, webs: Vec<Web>, began: f64) {
        if webs.is_empty() { return; }
        let step = Step { id: format!("{FOUND}{by}"), title: t!("Buscó en la web").into(), tool: "websearch".into(), detail: "Perplexity".into(), brought: webs.len() as u32, webs, began, ended: now(), ..Step::default() };
        self.change(|s| if let Some(live) = s.live.get_mut(chat) { live.found.push(step.clone()); step.join(&mut live.steps); });
    }
}
/// How the steps begin that no client of the turn told.
pub(crate) const FOUND: &str = "perplexity·";
/// The steps of an answer with the ones somebody else did for it. Its client does not know them.
pub(crate) fn with_found(steps: &mut Vec<Step>, found: Vec<Step>) {
    for step in found {
        if steps.iter().any(|s| s.id == step.id) { continue; }
        let at = steps.iter().position(|s| s.began > step.began).unwrap_or(steps.len());
        steps.insert(at, step);
    }
}
pub(super) type Kept = HashMap<String, Deep>;
