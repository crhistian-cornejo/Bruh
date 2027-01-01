//! What a model needs to know to go on, asked in the middle of its turn: it waits with the card in sight, and what the user chooses
//! is the answer of its tool, not another message. Some clients have a tool for it and most do not; with this one all of them ask alike.
use super::*;
use crate::crew::helpers::patience;
use std::{sync::mpsc::{RecvTimeoutError, channel}, time::Instant};

/// How the cards of these begin. They stay when the turn ends without waiting for them.
pub(super) const KEY: &str = "ask_user-";
const MOST: usize = 4;

pub(super) const HINT: &str = "Cuando necesites que el usuario decida o aclare algo para seguir, pregúntaselo con la herramienta ask_user de Bruh: ve las opciones, tú esperas y su respuesta te llega en este mismo turno. No acabes el turno con la pregunta ni la escribas en un bloque ask, que solo sirve al terminar, para ofrecer por dónde seguir o pedir una cifra con range. Una clave, una contraseña o un token se piden siempre con request_secret, nunca por escrito.";

pub(super) fn offered() -> Value {
    json!({"name": "ask_user", "description": "Pregunta algo al usuario y espera su respuesta, que llega como resultado de esta llamada, sin acabar el turno. Úsala solo si de verdad no puedes decidirlo tú. De 1 a 4 preguntas cortas, con 2 a 4 opciones cada una; la que recomiendas, primero. Él siempre puede escribir otra respuesta. Si te dice que aún no ha contestado, llámala otra vez con wait.",
        "inputSchema": {"type": "object", "properties": {
            "questions": {"type": "array", "items": {"type": "object", "properties": {
                "question": {"type": "string"}, "multiSelect": {"type": "boolean", "description": "true si puede elegir varias"},
                "options": {"type": "array", "items": {"type": "object", "properties": {"label": {"type": "string", "description": "De una a cinco palabras"}, "description": {"type": "string", "description": "Qué implica elegirla"}}, "required": ["label"]}}}, "required": ["question", "options"]}},
            "wait": {"type": "boolean", "description": "true para seguir esperando la pregunta que ya está a la vista"}}, "required": []}})
}

/// One in sight. Its answer waits here for whoever asked, and `waited` are the calls that are there to take it.
pub(crate) struct Query { id: String, questions: Vec<Question>, end: Mutex<(Option<Ended>, usize)> }
#[derive(Clone)]
enum Ended { Said(Answer), /** The card was taken away: he wrote something instead, or stopped it. */ Gone }

/// Lenient, as a model writes it: an option may be only its words.
fn read(input: &Value) -> Vec<Question> {
    input["questions"].as_array().into_iter().flatten().filter(|q| !text(q, "question").trim().is_empty()).take(MOST).enumerate().map(|(n, q)| {
        let mut options: Vec<(String, String)> = vec![];
        for o in q["options"].as_array().into_iter().flatten() {
            let (label, about) = (o.as_str().unwrap_or_else(|| text(o, "label")).trim(), text(o, "description").trim());
            // The choices are kept by their words, so two alike would be one.
            if !label.is_empty() && !options.iter().any(|(l, _)| l == label) { options.push((label.into(), about.into())); }
        }
        Question { id: n.to_string(), text: text(q, "question").trim().into(), many: q["multiSelect"] == true, options }
    }).collect()
}
/// Each question with what was chosen. One alone, as words of the user, is only its answer.
fn told(questions: &[Question], chosen: &[(String, Vec<String>)], whole: bool) -> String {
    let of = |q: &Question| chosen.iter().find(|(id, _)| *id == q.id).map(|(_, a)| a.join(", ")).unwrap_or_default();
    match questions { [one] if !whole => of(one), all => all.iter().map(|q| format!("- {} {}", q.text, of(q))).collect::<Vec<_>>().join("\n") }
}

impl Desk {
    /// The turn of who calls goes on. Whoever waits for the user is at work, though its client says nothing meanwhile.
    pub fn goes_on(&self, who: &str) -> bool { self.hand_of(who).is_some_and(|(hand, _)| { hand.touch(); !hand.stopped() }) }
    /// How long a call of who calls may wait.
    pub fn patience(&self, who: &str) -> Duration { Duration::from_secs(self.hand_of(who).map_or(45, |(_, client)| patience(client))) }
    pub(super) fn hand_of(&self, who: &str) -> Option<(Arc<Hand>, Client)> {
        self.read(|s| match who.strip_prefix(ASKS) {
            Some(agent) => Some((s.crew.live.get(agent)?.hand.clone(), s.crew.member(agent)?.profile.client)),
            None => s.live.get(who).map(|l| (l.hand.clone(), l.engine.client)),
        })
    }
    /// The `ask_user` tool. `who` is who calls: a conversation at work.
    pub fn ask_user(self: &Arc<Self>, who: &str, input: &Value) -> Done<String> {
        if who.starts_with(helpers::PASS) || who.starts_with(ASKS) { return Err("Aquí no puedes preguntar al usuario. Decide tú lo más razonable y dilo en tu respuesta.".into()); }
        let Some((live, alone)) = self.read(|s| Some((s.live.get(who)?.clone(), s.chat(who)?.automation.is_some()))) else { return Err("Esa tarea ya terminó.".into()) };
        if alone { return Err("En una automatización no hay nadie delante. Decide tú lo más razonable y dilo en tu respuesta.".into()); }
        let questions = read(input);
        let query = {
            let mut all = self.queries.lock().unwrap();
            match all.get(who) {
                // The same one again is to go on waiting, as after a call that its client cut.
                Some(there) if questions.is_empty() || there.questions == questions => there.clone(),
                Some(_) => return Err("Ya hay una pregunta tuya a la vista. Espera su respuesta con wait antes de hacer otra.".into()),
                None if questions.is_empty() => return Err(if input["wait"] == true { "No hay ninguna pregunta esperando." } else { "Falta questions, con al menos una pregunta." }.into()),
                None => { let new = Arc::new(Query { id: format!("{KEY}{}", id()), questions, end: Mutex::default() }); all.insert(who.into(), new.clone()); self.put(who, &new, &live.hand); new }
            }
        };
        query.end.lock().unwrap().1 += 1;
        let limit = Instant::now() + Duration::from_secs(patience(live.engine.client));
        let ended = loop {
            {
                let mut end = query.end.lock().unwrap();
                if end.0.is_some() || live.hand.stopped() || Instant::now() >= limit { end.1 -= 1; break end.0.clone(); }
            }
            // Whoever waits for the user is at work, though its client says nothing meanwhile.
            live.hand.touch();
            std::thread::sleep(Duration::from_millis(80));
        };
        match ended {
            Some(Ended::Said(Answer::Chosen(all))) => Ok(format!("El usuario respondió:\n{}\nSigue con eso.", told(&query.questions, &all, true))),
            Some(Ended::Said(_)) => Ok("El usuario omitió la pregunta. Decide tú lo más razonable, dilo y sigue.".into()),
            Some(Ended::Gone) if !live.hand.stopped() => Ok("El usuario no eligió ninguna opción: te escribió un mensaje, que te llega ahora. Hazle caso.".into()),
            None if !live.hand.stopped() => Ok("El usuario todavía no ha contestado y la pregunta sigue a la vista. Llama otra vez a ask_user con wait: true, las veces que haga falta, o avanza en lo que no dependa de ella. No decidas por él.".into()),
            _ => Err("Esa tarea ya terminó.".into()),
        }
    }
    /// Puts the card in sight, and somebody to hear what is answered however long it takes.
    fn put(self: &Arc<Self>, chat: &str, query: &Arc<Query>, hand: &Arc<Hand>) {
        let (say, hear) = channel();
        self.own.lock().unwrap().insert(query.id.clone(), say);
        let title: String = t!("Tengo una pregunta").into();
        self.change(|s| s.approvals.push(Approval { id: query.id.clone(), chat: chat.into(), title: title.clone(), questions: query.questions.clone(), ..Approval::default() }));
        hand.asked(&query.id, Value::Null);
        self.say(chat, &title);
        let (desk, chat, query, hand) = (Arc::downgrade(self), chat.to_owned(), query.clone(), hand.clone());
        std::thread::spawn(move || {
            let mut last = false;
            let ended = loop {
                let heard = hear.recv_timeout(Duration::from_millis(250));
                let Some(desk) = desk.upgrade() else { return };
                match heard {
                    Ok(answer) => break Ended::Said(answer),
                    Err(RecvTimeoutError::Disconnected) => break Ended::Gone,
                    // The card is gone and nothing was said. Looked at twice, as the answer may be on its way.
                    Err(_) if last || desk.closed.load(Ordering::SeqCst) => break Ended::Gone,
                    Err(_) => last = !desk.read(|s| s.chat(&chat).is_some() && s.approvals.iter().any(|a| a.id == query.id)),
                }
            };
            let Some(desk) = desk.upgrade() else { return };
            desk.own.lock().unwrap().remove(&query.id);
            hand.withdraw(&query.id);
            desk.change(|s| s.approvals.retain(|a| a.id != query.id));
            { let mut all = desk.queries.lock().unwrap(); if all.get(&chat).is_some_and(|q| q.id == query.id) { all.remove(&chat); } }
            let nobody = { let mut end = query.end.lock().unwrap(); end.0 = Some(ended.clone()); end.1 == 0 };
            // Its client did not wait: what was chosen goes as words of the user, into the turn if it goes on or in a new one.
            if let (true, Ended::Said(Answer::Chosen(all))) = (nobody, ended) { desk.send(&chat, &told(&query.questions, &all, false)); }
        });
    }
    /// He writes instead of choosing. The model would not read it until its question had an answer, so it stops waiting.
    pub(super) fn answered_in_words(&self, chat: &str) {
        let secret = self.read(|s| s.approvals.iter().any(|a| a.chat == chat && !a.secrets.is_empty()));
        if secret || self.queries.lock().unwrap().contains_key(chat) { self.change(|s| s.approvals.retain(|a| a.chat != chat || !a.id.starts_with(KEY) && a.secrets.is_empty())); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_a_model_writes_is_read_leniently() {
        let all = read(&json!({"questions": [{"question": " ¿Cuál? ", "options": ["Una", {"label": "Dos", "description": "La otra"}, {"label": "Una"}, {"label": " "}]}, {"question": ""}, {"question": "¿Y cómo?", "multiSelect": true}]}));
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].text.as_str(), all[0].options.clone()), ("¿Cuál?", vec![("Una".into(), "".into()), ("Dos".into(), "La otra".into())]));
        assert!(all[1].many && all[1].options.is_empty() && all[0].id != all[1].id);
        let chosen = [("0".to_owned(), vec!["Dos".to_owned()]), ("1".to_owned(), vec!["a".to_owned(), "b".to_owned()])];
        assert_eq!(told(&all[..1], &chosen, false), "Dos");
        assert_eq!(told(&all, &chosen, false), "- ¿Cuál? Dos\n- ¿Y cómo? a, b");
    }
}
