//! What each task says under its name and the sign it goes with: they are of the steps that were done while it was at work.
//! Plain logic.
use crate::speech::{brand, rows::{self, Row, What}, said};
use bruh_core::{model::{Kind, Step}, todo::{Stage, Todo}};

#[derive(Clone, Debug, PartialEq)]
pub enum Art { /// A page, by the icon of its site.
    Site(String), /// A file whose language has a logo.
    File(String), Icon(&'static str) }
#[derive(Clone, Debug, PartialEq)]
pub struct Face { pub art: Art, pub under: String }

/// The ones of a list, in its order.
pub fn all(list: &[Todo], steps: &[Step]) -> Vec<Face> { list.iter().map(|t| of(t, steps)).collect() }
fn of(task: &Todo, steps: &[Step]) -> Face {
    let guess = || Art::Icon(guessed(&task.text));
    let rows: Vec<Row> = rows::rows(within(task, steps)).into_iter().filter(|r| !matches!(r.what, What::Think | What::Note) && !listing(r.steps[0])).collect();
    let Some(last) = rows.last() else { return Face { art: guess(), under: String::new() } };
    // A file with a logo or a site tells more than a magnifying glass, wherever it came.
    let art = rows.iter().rev().find_map(|r| drawn(r)).unwrap_or_else(|| Art::Icon(last.icon()));
    let under = if task.state == Stage::Doing { said::progress(last.steps[last.steps.len() - 1]).filter(|_| last.running()).unwrap_or_else(|| alone(last)) }
        else if rows.len() == 1 { alone(last) } else { said::summary(within(task, steps)) };
    Face { art, under }
}
/// The steps that began while it was at work. They come in the order they began, so they are all together.
fn within<'a>(task: &Todo, steps: &'a [Step]) -> &'a [Step] {
    if task.began == 0 { return &[]; }
    let from = task.began as f64 / 1000.0;
    let to = if task.state == Stage::Done { from + task.took as f64 / 1000.0 } else { f64::INFINITY };
    let first = steps.iter().position(|s| s.began >= from).unwrap_or(steps.len());
    let many = steps[first..].iter().take_while(|s| s.began < to).count();
    &steps[first..first + many]
}
/// Keeping the list itself is not part of any task.
fn listing(s: &Step) -> bool { s.kind == Kind::Tool && matches!(s.tool.as_str(), "todowrite" | "todo_write" | "taskcreate" | "taskupdate" | "update_plan" | "tasks") }
fn drawn(r: &Row) -> Option<Art> {
    match r.what {
        What::Edit | What::Read => { let name = r.name(); let end = name.rsplit_once('.')?.1.to_lowercase(); brand::known(&end).then_some(Art::File(name)) }
        What::Web | What::Pages => r.sites().into_iter().next().map(Art::Site),
        _ => None,
    }
}
/// «tema.css, 48 líneas».
fn alone(r: &Row) -> String {
    let brought: Vec<String> = if r.running() || r.meta_is_time() { vec![] } else { r.meta(0).into_iter().map(|m| m.0).collect() };
    if brought.is_empty() { r.name() } else { format!("{}, {}", r.name(), brought.join(" ")) }
}
/// The sign of one nothing is known of yet, from the first word that says what it is.
fn guessed(text: &str) -> &'static str {
    const SAID: [(&str, &[&str]); 10] = [
        ("git-pull-request", &["pull", "commit", "push", "rama", "git", "merge", "branch", "unir"]),
        ("terminal", &["prob", "prueb", "test", "compil", "build", "comando", "ejecut", "instal", "run", "windows"]),
        ("search", &["busc", "investig", "search", "find", "encontr", "causa"]),
        ("globe", &["web", "página", "page", "internet", "naveg", "sitio", "site"]),
        ("image", &["foto", "imag", "captur", "picture", "photo", "screenshot"]),
        ("palette", &["color", "diseñ", "design", "estil", "tema", "theme", "esquin"]),
        ("pencil", &["edit", "escrib", "cambi", "arregl", "corrig", "crea", "mont", "implement", "añad", "write", "fix", "add", "change", "pon", "hac"]),
        ("file-text", &["le", "revis", "read", "review", "check", "comprob", "mir", "analiz", "informe", "document"]),
        ("message-circle", &["cont", "avis", "dec", "tell", "mensaj", "message", "respond", "explic"]),
        ("list-checks", &["orden", "plan", "list", "prepar"]),
    ];
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2)
        .find_map(|w| SAID.iter().find(|(_, starts)| starts.iter().any(|s| w.starts_with(s))).map(|s| s.0)).unwrap_or("circle-dashed")
}

#[cfg(test)]
mod tests {
    use super::{Art, all, guessed};
    use bruh_core::{model::{Kind, Step}, todo::{Stage, Todo}};
    fn step(kind: Kind, title: &str, tool: &str, began: f64) -> Step { Step { kind, title: title.into(), tool: tool.into(), began, ended: began + 1.0, ..Step::default() } }
    fn task(text: &str, state: Stage, began: u64, took: u64) -> Todo { Todo { text: text.into(), state, began, took, ..Todo::default() } }

    #[test]
    fn each_one_tells_what_was_done_for_it() {
        let steps = vec![
            step(Kind::Tool, "Ordenó sus tareas", "todowrite", 10.1),
            Step { brought: 12, ..step(Kind::Tool, "Leyó informe.md", "read", 11.0) },
            step(Kind::Tool, "Ordenó sus tareas", "todowrite", 20.1),
            step(Kind::Edit, "Editó tema.css", "edit", 21.0),
            step(Kind::Edit, "Editó tema.css", "edit", 23.0),
            step(Kind::Command, "Pasó las pruebas", "bash", 24.0),
        ];
        let list = [task("Leer el informe", Stage::Done, 10_000, 10_000), task("Cambiar el tema", Stage::Doing, 20_000, 0), task("Abrir la pull request", Stage::Waiting, 0, 0)];
        let faces = all(&list, &steps);
        assert_eq!(faces[0].art, Art::File("informe.md".into()));
        assert!(faces[0].under.starts_with("informe.md, 12"), "{}", faces[0].under);
        assert_eq!((&faces[1].art, faces[1].under.is_empty()), (&Art::File("tema.css".into()), false));
        // Nothing was done for it: nothing is said that was not.
        assert_eq!((&faces[2].art, faces[2].under.as_str()), (&Art::Icon("git-pull-request"), ""));
    }
    #[test]
    fn one_to_come_has_the_sign_of_what_it_says() {
        assert_eq!(["Buscar la causa", "Probar la web", "Escribir el resumen", "Xyz"].map(guessed), ["search", "terminal", "pencil", "circle-dashed"]);
    }
}
