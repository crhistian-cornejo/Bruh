//! What each step says of itself while it goes up: what it is, its name and what it brought. Plain logic.
use super::said;
use bruh_core::{change::Code, model::{Kind, Step}, webs::host};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What { Think, Note, Search, Read, Edit, Run, Look, Web, Pages, Skill, Other(&'static str) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone { Plain, Good, Bad }

/// Whether it looks at a picture: it is known from what it asks for, before it comes.
fn pictured(s: &Step) -> bool {
    let end = s.detail.rsplit('.').next().unwrap_or("").to_lowercase();
    matches!(s.tool.as_str(), "look_at_screen" | "web_look" | "phone_look" | "imageview" | "view_image" | "doc_page" | "screenshot" | "take_screenshot")
        || matches!(s.tool.as_str(), "read" | "view_file" | "read_file") && matches!(end.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "heic")
}
/// It is about to bring a picture.
pub fn awaits(s: &Step) -> bool { s.running && s.pictures.is_empty() && pictured(s) }
fn what(s: &Step) -> What {
    if !s.pictures.is_empty() || awaits(s) { return What::Look; }
    match s.kind { Kind::Thinking => return What::Think, Kind::Note => return What::Note, Kind::Command => return What::Run, Kind::Edit => return What::Edit, Kind::Tool => {} }
    match s.tool.as_str() {
        "websearch" => What::Web,
        "webfetch" => What::Pages,
        "read" | "view_file" | "read_file" | "doc_read" => What::Read,
        "grep" | "glob" | "grep_search" | "find_by_name" | "search_files" | "doc_search" => What::Search,
        "ls" | "list_dir" | "list_directory" | "list_files" => What::Other("folder"),
        "skill" | "use_skill" => What::Skill,
        "todowrite" | "taskcreate" | "taskupdate" | "todo_write" => What::Other("list-checks"),
        "imagegeneration" | "generate_image" | "find_images" => What::Other("image"),
        t if t.starts_with("phone_") => What::Other("smartphone"),
        t if t.starts_with("web_") || matches!(t, "read_page" | "search_site" | "read_url_content") => What::Other("globe"),
        // Saved before the tool was kept, or from a client that does not name it: its words say it.
        _ if s.title == "Buscó en internet" => What::Web,
        _ if s.title == "Leyó una página" => What::Pages,
        _ if s.title == "Buscó en el proyecto" => What::Search,
        _ if object(&s.title, "Leyó ").is_some() => What::Read,
        _ => What::Other("wrench"),
    }
}
/// «steps.rs» of «Leyó steps.rs», and nothing of «Leyó la consola», that is said whole.
fn object<'a>(title: &'a str, verb: &str) -> Option<&'a str> {
    title.strip_prefix(verb).filter(|o| !o.is_empty() && !["un ", "una ", "la ", "el ", "los ", "las "].iter().any(|a| o.starts_with(a)))
}
fn lower(text: &str) -> String { let mut c = text.chars(); c.next().map(|f| f.to_lowercase().chain(c).collect()).unwrap_or_default() }

/// A step, or several pages read at once, that are one.
#[derive(Clone, Debug)]
pub struct Row<'a> { pub what: What, pub steps: Vec<&'a Step> }
pub fn rows(steps: &[Step]) -> Vec<Row<'_>> {
    let mut out: Vec<Row> = vec![];
    for s in steps {
        let what = what(s);
        // Asked for while another was still being read. One asked for after it goes up by itself.
        let with = |r: &Row| r.what == What::Pages && what == What::Pages && r.steps.iter().any(|o| o.ended == 0.0 || s.began < o.ended);
        match out.last_mut() { Some(r) if with(r) => r.steps.push(s), _ => out.push(Row { what, steps: vec![s] }) }
    }
    out
}
/// Going up, the changes of one file that follow each other are one row, that counts them all. In the list each one is still its own.
pub fn joined(rows: Vec<Row>) -> Vec<Row> {
    let mut out: Vec<Row> = vec![];
    for r in rows {
        let file = |r: &Row| if r.what == What::Edit { code(r.steps[0]).map(|c| c.path.clone()) } else { None };
        // What it thinks between one and the other is told by the line over them.
        match (file(&r), out.iter_mut().rev().find(|o| o.what != What::Think)) { (Some(f), Some(o)) if file(o).as_ref() == Some(&f) => o.steps.extend(r.steps), _ => out.push(r) }
    }
    out
}
/// The code a step reads or changes, for it to be seen as it does it. Nothing of what holds keys.
pub fn code(s: &Step) -> Option<&Arc<Code>> { s.code.as_ref().filter(|c| matches!(what(s), What::Read | What::Edit | What::Run) && !bruh_core::review::secret(&c.path)) }
impl<'a> Row<'a> {
    pub fn id(&self) -> &'a str { &self.steps[0].id }
    pub fn running(&self) -> bool { self.steps.iter().any(|s| s.running) }
    pub fn failed(&self) -> bool { self.steps.iter().all(|s| s.failed) }
    pub fn icon(&self) -> &'static str {
        match self.what {
            What::Think => "brain", What::Note => "message-circle", What::Search => "search", What::Read => "file-text", What::Edit => "pencil", What::Run => "terminal",
            What::Look => "image", What::Web => "globe", What::Pages => "book-open", What::Skill => "sparkles", What::Other(name) => name,
        }
    }
    /// The files a command changed, which its words do not say.
    pub fn touched(&self) -> Option<String> {
        let code = code(self.steps[0]).filter(|c| self.what == What::Run && c.changes() && !c.path.is_empty())?;
        let name = code.path.rsplit(['/', '\\']).next().unwrap_or(&code.path);
        Some(match code.also.len() { 0 => name.to_owned(), n => tf!("{name} y {n} más", name = name, n = n) })
    }
    /// The file it changes, when its kind has a logo: it says more than a pencil.
    pub fn file(&self) -> Option<String> { Some(self.name()).filter(|n| self.what == What::Edit && n.rsplit_once('.').is_some_and(|(_, end)| super::brand::known(&end.to_lowercase()))) }
    /// A command as it was typed, and not told in words.
    pub fn typed(&self) -> bool { self.what == What::Run && said::untitled(self.steps[0]) }
    /// What it does it to, and whole when that alone would not be understood.
    pub fn name(&self) -> String {
        let s = self.steps[0];
        let all = || said::label(s);
        let asked = || Some(said::first_line(&s.detail)).filter(|d| !d.is_empty()).unwrap_or_else(all);
        match self.what {
            What::Read | What::Look => object(&s.title, "Leyó ").map_or_else(all, str::to_owned),
            What::Edit => object(&s.title, "Editó ").map_or_else(all, |o| if o.ends_with(" archivos") { all() } else { o.to_owned() }),
            What::Search | What::Web => asked(),
            What::Run if self.typed() => Some(said::brief(&s.detail)).filter(|b| !b.is_empty()).unwrap_or_else(all),
            What::Run => said::shown(&s.title),
            What::Pages => match self.steps.len() { 1 => self.sites().first().map_or_else(all, |u| host(u).to_owned()), n => tf!("{n} páginas", n = n) },
            What::Skill => serde_json::from_str::<serde_json::Value>(&s.detail).ok().and_then(|v| ["skill", "name"].iter().find_map(|k| v[k].as_str().map(str::to_owned))).unwrap_or_else(all),
            _ => all(),
        }
    }
    /// Where the icon of each site is asked, once each: the ones a search found, or the ones being read.
    pub fn sites(&self) -> Vec<String> {
        let mut all: Vec<String> = vec![];
        for s in &self.steps {
            let mut add = |face: String| if !all.iter().any(|o| host(o) == host(&face)) { all.push(face); };
            for w in &s.webs { add(w.face()); }
            if self.what == What::Pages && s.webs.is_empty() && s.detail.starts_with("http") { add(s.detail.clone()); }
        }
        all
    }
    /// Whether a site is still being read.
    pub fn reads(&self, site: &str) -> bool { self.steps.iter().any(|s| s.running && (s.webs.iter().any(|w| host(&w.url) == host(site)) || host(&s.detail) == host(site))) }
    /// What it is doing, and once it is over what it brought. `found` is how many of its results have come into sight.
    pub fn meta(&self, found: usize) -> Vec<(String, Tone)> {
        let s = self.steps[0];
        let plain = |t: String| vec![(t, Tone::Plain)];
        let results = |n: usize| if n == 1 { t!("1 resultado").to_owned() } else { tf!("{n} resultados", n = n) };
        if self.what == What::Web && found > 0 { return plain(results(found)); }
        if self.running() {
            return match self.what {
                What::Think | What::Note => vec![],
                What::Search | What::Web => plain(lower(t!("Buscando"))),
                What::Read | What::Pages => plain(lower(t!("Leyendo"))),
                What::Edit => plain(lower(t!("Editando"))),
                What::Look | What::Skill => plain(t!("abriendo").into()),
                What::Run | What::Other(_) => plain(t!("en curso").into()),
            };
        }
        if self.failed() {
            return vec![(match said::broke(s) { Some(1) => t!("1 falla").into(), Some(n) => tf!("{n} fallan", n = n), None => t!("falló").into() }, Tone::Bad)];
        }
        let count = s.brought as usize;
        let brought = match self.what {
            What::Read if count > 0 => plain(if count == 1 { t!("1 línea").into() } else { tf!("{n} líneas", n = count) }),
            What::Search if count > 0 && (s.tool == "glob" || s.output.starts_with("Found ")) => plain(if count == 1 { t!("1 archivo").into() } else { tf!("{n} archivos", n = count) }),
            What::Search if count > 0 || s.output.starts_with("No ") => plain(results(count)),
            What::Edit => said::lines(&[s.clone()]).map(|(more, less)| [(more, "+", Tone::Good), (less, "−", Tone::Bad)].into_iter().filter(|p| p.0 > 0).map(|(n, mark, tone)| (format!("{mark}{n}"), tone)).collect()).unwrap_or_default(),
            What::Run => said::passed(s).map(|n| plain(if n == 1 { t!("1 pasa").into() } else { tf!("{n} pasan", n = n) })).unwrap_or_default(),
            What::Look => s.pictures.last().filter(|p| p.wide > 0).map(|p| plain(format!("{} × {}", p.wide, p.high))).unwrap_or_default(),
            What::Pages => plain(if self.steps.len() == 1 { t!("leída").into() } else { t!("leídas").into() }),
            What::Skill => plain(t!("lista").into()),
            _ => vec![],
        };
        // With nothing else to say, how long it took.
        if brought.is_empty() && self.what != What::Note { self.lasted() } else { brought }
    }
    fn lasted(&self) -> Vec<(String, Tone)> { said::lasted(std::slice::from_ref(self.steps[0])).map(|t| vec![(bruh_core::crew::helpers::length(t), Tone::Plain)]).unwrap_or_default() }
    /// All it has to say is how long it took.
    pub fn meta_is_time(&self) -> bool { !self.running() && !self.failed() && self.meta(0) == self.lasted() }
    /// What is being done while this one is at work, for the line over them.
    pub fn doing(&self) -> Option<String> {
        let s = self.steps[0];
        Some(match self.what {
            What::Think | What::Note => return None,
            What::Look => t!("Mirando imágenes").into(), What::Web => t!("Buscando en internet").into(), What::Pages => t!("Leyendo páginas").into(),
            What::Search => t!("Buscando en el proyecto").into(), What::Read => t!("Leyendo archivos").into(), What::Edit => t!("Editando archivos").into(),
            // The ones that are known by what they run; the rest are named in their row.
            What::Run => said::progress(&Step { title: String::new(), ..s.clone() }).unwrap_or_else(|| t!("Ejecutando comandos").into()),
            What::Skill => t!("Usando una skill").into(),
            What::Other(_) => return said::progress(s),
        })
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::{Tone, What, rows};
    use bruh_core::{model::{Kind, Step}, pictures::Picture, webs::Web};
    fn tool(tool: &str, title: &str, detail: &str) -> Step { Step { id: title.into(), kind: Kind::Tool, tool: tool.into(), title: title.into(), detail: detail.into(), ..Step::default() } }
    fn said(s: Step) -> (String, String) { let s = [s]; let r = &rows(&s)[0]; (r.name(), r.meta(0).into_iter().map(|m| m.0).collect::<Vec<_>>().join(" ")) }
    fn both(a: &str, b: &str) -> (String, String) { (a.into(), b.into()) }

    #[test]
    fn each_row_has_its_name_and_what_it_brought() {
        assert_eq!(said(Step { brought: 286, ..tool("read", "Leyó steps.rs", "/x/steps.rs") }), both("steps.rs", "286 líneas"));
        assert_eq!(said(Step { running: true, ..tool("read", "Leyó steps.rs", "/x/steps.rs") }), ("steps.rs".to_owned(), "leyendo".to_owned()));
        assert_eq!(said(Step { brought: 3, output: "Found 3 files".into(), ..tool("grep", "Buscó en el proyecto", "with_easing") }), both("with_easing", "3 archivos"));
        assert_eq!(said(Step { brought: 1, ..tool("grep", "Buscó en el proyecto", "with_easing") }), both("with_easing", "1 resultado"));
        assert_eq!(said(Step { output: "No matches found".into(), ..tool("grep", "Buscó en el proyecto", "zzz") }), both("zzz", "0 resultados"));
        assert_eq!(said(Step { kind: Kind::Edit, ..tool("edit", "Editó steps.rs", "- a\n+ b\n+ c") }), both("steps.rs", "+2 −1"));
        assert_eq!(said(Step { kind: Kind::Edit, added: 12, removed: 3, ..tool("edit_file", "Editó steps.rs", "/x/steps.rs") }), both("steps.rs", "+12 −3"));
        let edit = |title: &str| { let s = [Step { kind: Kind::Edit, ..tool("edit", title, "") }]; rows(&s)[0].file() };
        assert_eq!((edit("Editó steps.rs"), edit("Editó 3 archivos"), edit("Editó LICENSE")), (Some("steps.rs".into()), None, None));
        assert_eq!(said(tool("skill", "Usó Skill", r#"{"skill":"motion-design"}"#)), both("motion-design", "lista"));
        assert_eq!(said(Step { pictures: vec![Picture { path: "/x/a.png".into(), wide: 1920, high: 1146 }], ..tool("read", "Leyó chat-claro.png", "/x/chat-claro.png") }), both("chat-claro.png", "1920 × 1146"));
        // What is not said by its thing alone is said whole, and with nothing to count it says how long it took.
        assert_eq!(said(Step { began: 10.0, ended: 13.2, ..tool("web_console", "Leyó la consola", "") }), both("Leyó la consola", "3 s"));
    }
    #[test]
    fn commands_say_how_they_went() {
        let run = |title: &str, output: &str, failed: bool| Step { kind: Kind::Command, output: output.into(), failed, ..tool("bash", title, "cd /x && cargo test -p app") };
        let one = |s: Step| { let s = [s]; let r = &rows(&s)[0]; (r.typed(), r.name(), r.meta(0)) };
        assert_eq!(one(run("Ejecutó un comando", "test result: ok. 12 passed; 0 failed", false)), (true, "cargo test -p app".into(), vec![("12 pasan".into(), Tone::Plain)]));
        assert_eq!(one(run("Pasa las pruebas", "test result: FAILED. 11 passed; 1 failed", true)), (false, "Pasa las pruebas".into(), vec![("1 falla".into(), Tone::Bad)]));
        assert_eq!(one(run("Pasa las pruebas", "error: no", true)).2, [("falló".to_owned(), Tone::Bad)]);
        // The line over them says the kind, and not what each row already says.
        let doing = |s: Step| { let s = [Step { running: true, ..s }]; rows(&s)[0].doing() };
        assert_eq!(doing(run("Pasa las pruebas", "", false)).as_deref(), Some("Ejecutando pruebas"));
        assert_eq!(doing(Step { detail: "ls".into(), ..run("Mira qué hay", "", false) }).as_deref(), Some("Ejecutando comandos"));
        assert_eq!(doing(tool("read", "Leyó a.rs", "/x/a.rs")).as_deref(), Some("Leyendo archivos"));
    }
    #[test]
    fn pages_read_at_once_are_one_row() {
        let page = |url: &str, began: f64, ended: f64| Step { began, ended, running: ended == 0.0, webs: vec![Web::new("", url)], ..tool("webfetch", "Leyó una página", url) };
        let all = [page("https://web.dev/a", 1.0, 0.0), page("https://www.w3.org/b", 1.1, 2.0), page("https://web.dev/c", 1.2, 0.0)];
        let r = rows(&all);
        assert_eq!((r.len(), r[0].name().as_str(), r[0].sites().len()), (1, "3 páginas", 2));
        assert!(r[0].reads("https://web.dev/a") && !r[0].reads("https://www.w3.org/b"));
        // One after the other, each goes up by itself.
        let all = [page("https://web.dev/a", 1.0, 2.0), page("https://www.w3.org/b", 3.0, 4.0)];
        assert_eq!(rows(&all).iter().map(|r| r.name()).collect::<Vec<_>>(), ["web.dev", "w3.org"]);
    }
    #[test]
    fn changes_of_one_file_that_follow_go_up_as_one() {
        use super::{joined, code};
        let edit = |id: &str, path: &str| Step { id: id.into(), kind: Kind::Edit, code: bruh_core::change::given("Edit", &serde_json::json!({"file_path": path, "old_string": "a", "new_string": "b"})).map(Into::into), ..tool("edit", "Editó a.rs", "- a\n+ b") };
        let all = [edit("1", "/x/a.rs"), Step { kind: Kind::Thinking, ..tool("", "Pensó", "") }, edit("2", "/x/a.rs"), edit("3", "/y/a.rs"), Step { kind: Kind::Note, ..tool("", "Nota", "") }, edit("4", "/y/a.rs"), Step { code: None, ..edit("5", "/y/a.rs") }];
        let ids = |rows: Vec<super::Row>| rows.iter().map(|r| r.steps.iter().map(|s| s.id.clone()).collect::<Vec<_>>().join("+")).collect::<Vec<_>>();
        assert_eq!(ids(joined(rows(&all))), ["1+2", "Pensó", "3", "Nota", "4", "5"]);
        assert_eq!(rows(&all).len(), 7);
        assert!(code(&edit("1", "/x/a.rs")).is_some() && code(&edit("1", "/x/.env")).is_none() && code(&edit("1", "/x/id_rsa")).is_none());
    }
    #[test]
    fn a_picture_is_known_before_it_comes() {
        let asked = [Step { running: true, ..tool("read", "Leyó a.png", "/x/a.png") }, Step { running: true, ..tool("read", "Leyó a.rs", "/x/a.rs") }, tool("read", "Leyó a.png", "/x/a.png")];
        assert_eq!(rows(&asked).iter().map(|r| r.what).collect::<Vec<_>>(), [What::Look, What::Read, What::Read]);
    }
}
