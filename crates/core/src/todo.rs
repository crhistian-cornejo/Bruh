//! The list of steps a client keeps while it works (`Assistant/Todo.swift`).
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage { #[default] Waiting, Doing, Done, /// The turn failed while it was at it.
    Broken }
/// When it began and how long it took go in milliseconds; 0 is that it is not known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Todo { pub id: usize, pub text: String, pub state: Stage, pub began: u64, pub took: u64 }

/// Whether they say the same, whatever the times.
pub fn same(a: &[Todo], b: &[Todo]) -> bool { a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a.id, &a.text, a.state) == (b.id, &b.text, b.state)) }
/// The new list with the times of the one before. A step that was never seen at work has none: a client that marks several at once
/// does not say how long each took.
pub fn timed(old: &[Todo], mut list: Vec<Todo>, now: u64) -> Vec<Todo> {
    for t in &mut list {
        let was = old.iter().find(|o| o.text == t.text);
        (t.began, t.took) = match (t.state, was) {
            (Stage::Doing, Some(o)) if o.state == Stage::Doing => (o.began, 0),
            (Stage::Doing, _) => (now, 0),
            (Stage::Done, Some(o)) if o.state == Stage::Doing => (o.began, now.saturating_sub(o.began).max(1)),
            (Stage::Done, Some(o)) => (o.began, o.took),
            _ => (0, 0),
        };
    }
    list
}

/// The last checklist written in a text.
pub fn parse(text: &str) -> Vec<Todo> {
    if !["[ ]", "[x]", "[X]"].iter().any(|mark| text.contains(mark)) { return vec![]; }
    let (mut groups, mut open) = (Vec::<Vec<Todo>>::new(), false);
    for row in text.split('\n') {
        let line = row.trim();
        let mut chars = line.chars();
        let bullet = matches!(chars.next(), Some('-' | '*'));
        let mark: String = chars.clone().take(5).collect();
        if line.chars().count() <= 6 || !bullet || ![" [ ] ", " [x] ", " [X] "].contains(&mark.as_str()) { if !line.is_empty() { open = false; } continue; }
        if !open { groups.push(vec![]); open = true; }
        let Some(last) = groups.last_mut() else { continue };
        let state = if mark == " [ ] " { Stage::Waiting } else { Stage::Done };
        last.push(Todo { id: last.len(), text: line.chars().skip(6).collect(), state, ..Todo::default() });
    }
    let Some(mut list) = groups.pop().filter(|g| g.len() > 1) else { return vec![] };
    if let Some(next) = list.iter_mut().find(|t| t.state == Stage::Waiting) { next.state = Stage::Doing; }
    list
}
/// The lists that clients keep with a tool of their own, and the one of Bruh's, which has the same shape.
pub fn tool(name: &str, input: &Value) -> Option<Vec<Todo>> {
    matches!(name.to_lowercase().as_str(), "todowrite" | "todo_write").then(|| given(&input["todos"]))
}
pub fn given(rows: &Value) -> Vec<Todo> {
    let Some(rows) = rows.as_array().filter(|all| all.iter().all(Value::is_object)) else { return vec![] };
    rows.iter().take(30).enumerate().filter_map(|(id, row)| {
        let text = if row["content"].is_null() { &row["text"] } else { &row["content"] }.as_str()?;
        if text.trim().is_empty() { return None; }
        let state = match row["status"].as_str().unwrap_or("") { "completed" | "done" => Stage::Done, "in_progress" | "doing" => Stage::Doing, _ => Stage::Waiting };
        Some(Todo { id, text: text.chars().take(160).collect(), state, ..Todo::default() })
    }).collect()
}
/// Codex keeps its plan as steps with a status.
pub fn codex(plan: &Value) -> Vec<Todo> {
    plan.as_array().into_iter().flatten().enumerate().filter_map(|(id, row)| {
        let state = match row["status"].as_str().unwrap_or("") { "completed" => Stage::Done, "inProgress" => Stage::Doing, _ => Stage::Waiting };
        row["step"].as_str().map(|text| Todo { id, text: text.into(), state, ..Todo::default() })
    }).collect()
}
/// How much is done, from 0 to 1.
pub fn share(list: &[Todo]) -> f64 { if list.is_empty() { 0.0 } else { list.iter().filter(|t| t.state == Stage::Done).count() as f64 / list.len() as f64 } }
/// The one at work, or the one it broke at. Between two, the next one.
pub fn current(list: &[Todo]) -> Option<&Todo> { list.iter().find(|t| matches!(t.state, Stage::Doing | Stage::Broken)).or_else(|| list.iter().find(|t| t.state == Stage::Waiting)) }

/// Bruh's own tool, for the clients that have none (`Toolbox`).
pub fn offered() -> Value {
    json!({"name": "tasks", "description": "La lista de tareas del trabajo en curso, que el usuario ve sobre el mensaje con el porcentaje de avance. Llámala al empezar cualquier trabajo de dos pasos o más, y otra vez cada vez que empiece o termine uno. Siempre con la lista completa.",
        "inputSchema": {"type": "object", "properties": {"items": {"type": "array", "items": {"type": "object", "properties": {"text": {"type": "string", "description": "Qué se hace, en pocas palabras"}, "status": {"type": "string", "enum": ["pending", "in_progress", "completed"]}}, "required": ["text", "status"]}}}, "required": ["items"]}})
}
/// What a turn is told so that it keeps the list and tells what it finds as it goes (`Brain.pace`).
pub const PACE: &str = "Si lo que pide necesita dos pasos o más, empieza llamando a la herramienta tasks con la lista de tareas completa, en frases cortas. El usuario la ve siempre encima del mensaje con el porcentaje de avance, así que vuelve a llamarla en cuanto empieces o termines cada una, con una sola en curso, y nunca marques como hecha una que no lo esté. Para una pregunta simple no hace falta. Si el trabajo tiene varias etapas, cuenta cada una en el chat: antes de empezarla, una o dos frases con qué encontraste y qué haces ahora, y luego las herramientas. No repitas al final lo que ya contaste. Sigue hasta completar todo lo que pidió el usuario, con cada punto si pidió varios. No pares para preguntar si continúas; si algo falla, prueba otro camino. Pregunta solo si falta una decisión que es suya. Al cerrar di qué quedó hecho y, si algo no pudo hacerse, qué y por qué.";

#[cfg(test)]
mod tests {
    use super::*;
    fn told(list: &[Todo]) -> Vec<(&str, Stage)> { list.iter().map(|t| (t.text.as_str(), t.state)).collect() }
    #[test]
    fn the_last_checklist_of_a_text() {
        let text = "- [ ] vieja\n- [ ] otra\n\nAhora:\n- [x] Mirar\n\n* [ ] Cambiar\n  - [ ] Probar\nfin";
        assert_eq!(told(&parse(text)), [("Mirar", Stage::Done), ("Cambiar", Stage::Doing), ("Probar", Stage::Waiting)]);
        for none in ["", "- [ ] una sola", "[ ] sin guion\n[ ] otra", "- [ ] \n- [ ] "] { assert!(parse(none).is_empty(), "{none}"); }
    }
    #[test]
    fn each_step_keeps_its_time() {
        let list = |a, b| vec![Todo { text: "a".into(), state: a, ..Todo::default() }, Todo { id: 1, text: "b".into(), state: b, ..Todo::default() }];
        let first = timed(&[], list(Stage::Doing, Stage::Waiting), 1_000);
        assert_eq!((first[0].began, first[1].began), (1_000, 0));
        // Said again, it began when it began.
        let again = timed(&first, list(Stage::Doing, Stage::Waiting), 1_900);
        assert!(again == first && same(&again, &list(Stage::Doing, Stage::Waiting)) && !same(&again, &list(Stage::Done, Stage::Doing)));
        let next = timed(&again, list(Stage::Done, Stage::Doing), 2_300);
        assert_eq!((next[0].took, next[1].began, next[1].took), (1_300, 2_300, 0));
        // It keeps it afterwards, and one that was never seen at work has none.
        assert_eq!(timed(&next, list(Stage::Done, Stage::Done), 9_300).iter().map(|t| t.took).collect::<Vec<_>>(), [1_300, 7_000]);
        assert_eq!(timed(&[], list(Stage::Done, Stage::Done), 5)[0].took, 0);
    }
    #[test]
    fn the_tools_of_each_client() {
        let input = json!({"todos": [{"content": "a", "status": "completed"}, {"content": " ", "status": "pending"}, {"text": "c", "status": "doing"}, {"content": "d"}]});
        let list = tool("TodoWrite", &input).unwrap();
        assert_eq!(told(&list), [("a", Stage::Done), ("c", Stage::Doing), ("d", Stage::Waiting)]);
        assert_eq!(list.iter().map(|t| t.id).collect::<Vec<_>>(), [0, 2, 3]);
        assert!(tool("Write", &input).is_none() && tool("todo_write", &json!({})).unwrap().is_empty());
        let plan = codex(&json!([{"step": "uno", "status": "completed"}, {"status": "pending"}, {"step": "dos", "status": "inProgress"}]));
        assert_eq!(told(&plan), [("uno", Stage::Done), ("dos", Stage::Doing)]);
        assert!(share(&plan) == 0.5 && current(&plan).unwrap().text == "dos" && share(&[]) == 0.0);
        let long = given(&Value::from((0..40).map(|_| json!({"content": "é".repeat(200)})).collect::<Vec<_>>()));
        assert!(long.len() == 30 && long[0].text.chars().count() == 160);
    }
}
