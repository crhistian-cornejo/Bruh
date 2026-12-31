//! What the work says of itself: each step in a line, the closed list in one sentence (`StepWords.swift`) and an answer in the
//! order it happened (`Passage.swift`). Plain logic.
use bruh_core::model::{Item, Kind, Step};

/// Done and being done, for the verbs the steps begin with.
const VERBS: [(&str, &str); 21] = [("Consultó", "Consultando"), ("Editó", "Editando"), ("Leyó", "Leyendo"), ("Buscó", "Buscando"), ("Usó", "Usando"), ("Pensó", "Pensando"), ("Ejecutó", "Ejecutando"), ("Miró", "Mirando"), ("Abrió", "Abriendo"), ("Pulsó", "Pulsando"), ("Escribió", "Escribiendo"),
    ("Señaló", "Señalando"), ("Desplazó", "Desplazando"), ("Movió", "Moviendo"), ("Cerró", "Cerrando"), ("Mostró", "Mostrando"), ("Midió", "Midiendo"), ("Encargó", "Encargando"), ("Ordenó", "Ordenando"), ("Puso", "Poniendo"), ("Controló", "Controlando")];
const PLAIN_COMMAND: &str = "Ejecutó un comando";

/// Every line the steps and the work in course come with, as it is made: saved and compared in Spanish.
const KNOWN: [&str; 116] = [
    mark!("Consultó la memoria"), mark!("Consultando la memoria"),
    mark!("Ejecutó un comando"), mark!("Ejecutando un comando"), mark!("Pensó"), mark!("Pensando"),
    mark!("Escribiendo"), mark!("Escribiendo la respuesta"), mark!("Esperando tu respuesta"), mark!("Miró una carpeta"),
    mark!("Mirando una carpeta"), mark!("Buscó en el proyecto"), mark!("Buscando en el proyecto"), mark!("Buscó en internet"),
    mark!("Buscando en internet"), mark!("Leyó una página"), mark!("Leyendo una página"), mark!("Creó una imagen"),
    mark!("Ordenó sus tareas"), mark!("Ordenando sus tareas"), mark!("Abrió la web local"), mark!("Abriendo la web local"),
    mark!("Miró la web local"), mark!("Mirando la web local"), mark!("Pulsó en la web local"), mark!("Pulsando en la web local"),
    mark!("Escribió en la web local"), mark!("Escribiendo en la web local"), mark!("Leyó la consola"), mark!("Leyendo la consola"),
    mark!("Miró cómo se ve la web local"), mark!("Mirando cómo se ve la web local"), mark!("Desplazó la web local"), mark!("Desplazando la web local"),
    mark!("Miró tus comentarios de la web"), mark!("Mirando tus comentarios de la web"),
    mark!("Miró la pantalla"), mark!("Mirando la pantalla"), mark!("Miró la ventana"), mark!("Mirando la ventana"),
    mark!("Leyó la ventana"), mark!("Leyendo la ventana"), mark!("Dio varios pasos"), mark!("Señaló en la pantalla"),
    mark!("Señalando en la pantalla"), mark!("Pulsó en una app"), mark!("Pulsando en una app"), mark!("Escribió en una app"),
    mark!("Escribiendo en una app"), mark!("Pulsó teclas"), mark!("Pulsando teclas"), mark!("Desplazó la ventana"),
    mark!("Desplazando la ventana"), mark!("Movió una ventana"), mark!("Moviendo una ventana"), mark!("Usó el portapapeles"),
    mark!("Usando el portapapeles"), mark!("Cerró una app"), mark!("Cerrando una app"), mark!("Miró qué hay delante"),
    mark!("Mirando qué hay delante"), mark!("Leyó la página"), mark!("Leyendo la página"), mark!("Buscó en una web"),
    mark!("Buscando en una web"), mark!("Escribió sobre la pantalla"), mark!("Escribiendo sobre la pantalla"), mark!("Buscó archivos"),
    mark!("Buscando archivos"), mark!("Mostró archivos"), mark!("Mostrando archivos"), mark!("Buscó sitios"),
    mark!("Buscando sitios"), mark!("Cambió un ajuste"), mark!("Abrió algo"), mark!("Abriendo algo"),
    mark!("Mostró un archivo"), mark!("Mostrando un archivo"), mark!("Leyó un archivo"), mark!("Leyendo un archivo"),
    mark!("Usó una skill"), mark!("Usando una skill"), mark!("Buscó imágenes"), mark!("Buscando imágenes"),
    mark!("Puso un diseño en el lienzo"), mark!("Poniendo un diseño en el lienzo"), mark!("Miró el lienzo"), mark!("Mirando el lienzo"),
    mark!("Usó un conector"), mark!("Usando un conector"), mark!("Abrió los ajustes"), mark!("Abriendo los ajustes"),
    mark!("Buscó en un documento"), mark!("Buscando en un documento"), mark!("Leyó un documento"), mark!("Leyendo un documento"),
    mark!("Miró una página"), mark!("Mirando una página"), mark!("Midió el disco"), mark!("Midiendo el disco"),
    mark!("Miró el estado del equipo"), mark!("Mirando el estado del equipo"), mark!("Usó el ordenador"), mark!("Usando el ordenador"),
    mark!("Ejecutando pruebas"), mark!("Compilando el proyecto"), mark!("Revisando cambios"), mark!("Ejecutando comandos"),
    mark!("Revisando archivos"), mark!("Editando archivos"), mark!("Aplicando cambios"), mark!("Buscando en la web"),
    mark!("Creando"), mark!("Usando herramientas"), mark!("No pudo terminar"), mark!("Detenido")];
/// A title as it is shown in the language of the app. What a model wrote itself stays as it wrote it.
pub fn shown(title: &str) -> String {
    if bruh_lang::now() == bruh_lang::Lang::Es { return title.into(); }
    if let Some(known) = KNOWN.iter().find(|k| **k == title) { return bruh_lang::tr(known).into(); }
    if let Some((edited, n)) = ["Editó ", "Editando "].iter().find_map(|v| Some((*v, title.strip_prefix(v)?.strip_suffix(" archivos")?))).filter(|(_, n)| n.parse::<usize>().is_ok()) {
        return if edited == "Editó " { tf!("Editó {n} archivos", n = n) } else { tf!("Editando {n} archivos", n = n) };
    }
    if let Some(time) = title.strip_prefix("Terminó en ") { return tf!("Terminó en {time}", time = time); }
    const STARTS: [(&str, &str); 10] = [
        ("Editó ", mark!("Editó {what}")),
        ("Editando ", mark!("Editando {what}")),
        ("Leyó ", mark!("Leyó {what}")),
        ("Leyendo ", mark!("Leyendo {what}")),
        ("Usó ", mark!("Usó {what}")),
        ("Usando ", mark!("Usando {what}")),
        ("Ejecutó ", mark!("Ejecutó {what}")),
        ("Ejecutando ", mark!("Ejecutando {what}")),
        ("Encargó ", mark!("Encargó {what}")),
        ("Encargando ", mark!("Encargando {what}"))];
    match STARTS.iter().find_map(|(start, whole)| Some((*whole, title.strip_prefix(start)?))) {
        Some((whole, what)) => bruh_lang::fill(bruh_lang::tr(whole), &[("what", &what)]),
        None => title.into(),
    }
}

fn now(title: &str) -> String {
    for (done, going) in VERBS { if let Some(rest) = title.strip_prefix(done) { if rest.is_empty() || rest.starts_with(' ') { return format!("{going}{rest}"); } } }
    title.to_owned()
}
pub(super) fn first_line(text: &str) -> String { text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(120).collect() }

/// The command as it would be typed, without the shell some clients wrap it in.
pub fn command(detail: &str) -> String {
    let text = detail.trim();
    let mut words = text.splitn(3, ' ');
    let (shell, flag, inside) = (words.next().unwrap_or(""), words.next().unwrap_or(""), words.next().unwrap_or("").trim());
    if ["sh", "bash", "zsh"].contains(&shell.rsplit('/').next().unwrap_or("")) && flag.starts_with('-') && flag.ends_with('c') && inside.len() >= 2 {
        if let Some(q) = inside.chars().next().filter(|q| (*q == '\'' || *q == '"') && inside.ends_with(*q)) {
            let inside = &inside[1..inside.len() - 1];
            return if q == '\'' { inside.replace("'\\''", "'") } else { inside.replace("\\\"", "\"").replace("\\$", "$") };
        }
    }
    detail.to_owned()
}
/// Its first line without moving to the folder first.
pub(super) fn brief(detail: &str) -> String {
    let text = command(detail);
    let mut rest = text.trim_start();
    loop {
        let cut = if rest.starts_with("cd ") || rest.starts_with("set -") { ["&&", ";", "\n"].iter().filter_map(|m| rest.find(m).map(|i| i + m.len())).min() }
        else { rest.split_once(' ').filter(|(a, _)| a.split_once('=').is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))).map(|(a, _)| a.len() + 1) };
        match cut { Some(i) => rest = rest[i..].trim_start(), None => break }
    }
    first_line(if rest.is_empty() { &text } else { rest })
}

/// In the past when it ended, in the present while it runs.
pub fn label(step: &Step) -> String {
    let said = |title: &str| shown(&if step.running { now(title) } else { title.to_owned() });
    match step.kind {
        Kind::Thinking => said("Pensó"),
        Kind::Note => { let words = first_line(&step.detail); let words = words.trim_matches(|c: char| "#*_> ".contains(c)).replace("**", "").replace('`', ""); if words.is_empty() { t!("Nota").into() } else { words } }
        Kind::Command if step.title == PLAIN_COMMAND || step.title.is_empty() => { let b = brief(&step.detail); if b.is_empty() { said(PLAIN_COMMAND) } else { said(&format!("Ejecutó {b}")) } }
        _ => said(&step.title),
    }
}
/// Only public action names for the line of the work in course, never the command or its arguments.
pub fn progress(step: &Step) -> Option<String> {
    match step.kind {
        Kind::Edit => Some(shown(&now(&step.title))),
        Kind::Tool => Some(shown(&now(&step.title))),
        Kind::Command => {
            // What it runs, and not the folder it goes to first.
            let what = brief(&step.detail);
            let words: Vec<&str> = what.split_whitespace().take(3).collect();
            match (*words.first()?, words.get(1).copied().unwrap_or("")) {
                ("make" | "swift" | "npm" | "cargo", "test") | ("pytest", _) => Some(t!("Ejecutando pruebas").into()),
                ("make" | "swift" | "cargo", "build") | ("xcodebuild", _) => Some(t!("Compilando el proyecto").into()),
                ("git", "diff" | "status") => Some(t!("Revisando cambios").into()),
                ("rg" | "grep" | "find", _) => Some(t!("Buscando en el proyecto").into()),
                _ => (step.title != PLAIN_COMMAND && !step.title.is_empty()).then(|| shown(&now(&step.title))),
            }
        }
        _ => None,
    }
}
/// The title of the closed list: «Ejecutó 7 comandos y editó 2 archivos».
pub fn summary(steps: &[Step]) -> String {
    let mut order: Vec<(&str, usize)> = vec![];
    let mut seen = std::collections::HashSet::new();
    for step in steps {
        let t = step.title.as_str();
        let key = match step.kind {
            Kind::Thinking | Kind::Note => continue,
            Kind::Command => "command",
            Kind::Edit => { if !seen.insert(t.split_once(' ').map(|p| p.1).unwrap_or(t).to_owned()) { continue; } "edit" }
            Kind::Tool if t == "Buscó en internet" || t == "Leyó una página" => "web",
            Kind::Tool if t == "Buscó en el proyecto" => "search",
            Kind::Tool if t.starts_with("Leyó ") && !t.starts_with("Leyó la ") => { if !seen.insert(t.to_owned()) { continue; } "read" }
            Kind::Tool => "tool",
        };
        match order.iter_mut().find(|(k, _)| *k == key) { Some(e) => e.1 += 1, None => order.push((key, 1)) }
    }
    let parts: Vec<String> = order.iter().map(|(key, n)| match *key {
        "command" => if *n == 1 { t!("ejecutó un comando").into() } else { tf!("ejecutó {n} comandos", n = n) },
        "read" => if *n == 1 { t!("leyó un archivo").into() } else { tf!("leyó {n} archivos", n = n) },
        "edit" => if *n == 1 { t!("editó un archivo").into() } else { tf!("editó {n} archivos", n = n) },
        "search" => t!("buscó en los archivos").into(),
        "web" => t!("buscó en la web").into(),
        // One thing done, or the same one several times, says what it was; only a mix of them is «herramientas».
        _ => {
            let mut said = steps.iter().filter(|s| s.kind == Kind::Tool && !["Buscó en internet", "Leyó una página", "Buscó en el proyecto"].contains(&s.title.as_str()) && !(s.title.starts_with("Leyó ") && !s.title.starts_with("Leyó la "))).map(|s| s.title.trim());
            let first = said.next().unwrap_or("");
            if !first.is_empty() && first.chars().count() <= 40 && said.all(|t| t == first) { let first = shown(first); let mut c = first.chars(); c.next().map(|f| f.to_lowercase().chain(c).collect()).unwrap_or_default() }
            else if *n == 1 { t!("usó una herramienta").into() } else { tf!("usó {n} herramientas", n = n) }
        }
    }).collect();
    if parts.is_empty() { return t!("Pensó").into(); }
    let text = if parts.len() > 2 { tf!("dio {} pasos", steps.len()) } else { parts.join(t!(" y ")) };
    let mut c = text.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}
fn lower(text: &str) -> String { let mut c = text.chars(); c.next().map(|f| f.to_lowercase().chain(c).collect()).unwrap_or_default() }
fn upper(text: &str) -> String { let mut c = text.chars(); c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default() }
/// Nobody told what the command is for: it is said as it was typed.
pub(super) fn untitled(step: &Step) -> bool { step.title.is_empty() || step.title == PLAIN_COMMAND }
/// The numbers before a word, as in «480 passed; 2 failed».
fn counted(step: &Step, word: &str) -> usize {
    let words: Vec<&str> = step.output.split(|c: char| c.is_whitespace() || ",;:()".contains(c)).filter(|w| !w.is_empty()).collect();
    words.windows(2).filter(|w| w[1] == word).filter_map(|w| w[0].parse::<usize>().ok()).sum()
}
/// How many tests a command says that passed. Nothing when one failed, or when only a part of what it said is known: a wrong
/// number is worse than none.
pub(super) fn passed(step: &Step) -> Option<usize> {
    if step.kind != Kind::Command || step.failed || step.output.starts_with('…') || command(&step.detail).contains('|') || counted(step, "failed") > 0 { return None; }
    Some(counted(step, "passed")).filter(|n| *n > 0)
}
/// How many of its tests did not pass, when it failed for them.
pub(super) fn broke(step: &Step) -> Option<usize> { Some(counted(step, "failed")).filter(|n| step.kind == Kind::Command && *n > 0) }
/// A stretch of work once it is over, with the process hidden: what matters most of it by its name, and the rest counted.
/// «Editó letter.rs y pasó 491 pruebas».
pub fn told(steps: &[Step]) -> String {
    let mut files: Vec<&str> = vec![];
    let (mut edits, mut tests, mut commands, mut seen, mut pictures, mut reads, mut searches, mut webs) = (0, 0, vec![], vec![], 0, vec![], 0, 0);
    let mut others: Vec<(&str, usize)> = vec![];
    for s in steps {
        let title = s.title.trim();
        match s.kind {
            Kind::Thinking | Kind::Note => {}
            Kind::Edit => { edits += 1; if !files.contains(&title) { files.push(title); } }
            Kind::Command => match passed(s) { Some(n) => tests += n, None => commands.push(s) },
            _ if !s.pictures.is_empty() => { pictures += s.pictures.len(); seen.push(s); }
            _ if title == "Buscó en internet" || title == "Leyó una página" => webs += 1,
            _ if title == "Buscó en el proyecto" => searches += 1,
            _ if title.starts_with("Leyó ") && !title.starts_with("Leyó la ") => if !reads.contains(&title) { reads.push(title); },
            _ => match others.iter_mut().find(|(t, _)| *t == title) { Some(o) => o.1 += 1, None => others.push((title, 1)) },
        }
    }
    // Each with how many steps it stands for, the ones that change something first.
    let mut parts: Vec<(String, usize)> = vec![];
    match files.as_slice() { [] => {} [one] => parts.push((lower(&shown(one)), edits)), all => parts.push((tf!("editó {n} archivos", n = all.len()), edits)) }
    if tests > 0 { parts.push((if tests == 1 { t!("pasó una prueba").into() } else { tf!("pasó {n} pruebas", n = tests) }, steps.iter().filter(|s| passed(s).is_some()).count())); }
    match others.as_slice() { [] => {} [(one, n)] if one.chars().count() <= 40 => parts.push((lower(&shown(one)), *n)), all => { let n = all.iter().map(|o| o.1).sum(); parts.push((tf!("usó {n} herramientas", n = n), n)); } }
    match seen.as_slice() { [] => {} [one] if pictures == 1 => parts.push((lower(&label(one)), 1)), all => parts.push((tf!("miró {n} imágenes", n = pictures), all.len())) }
    // One that says in words what it does is told with them.
    match commands.as_slice() { [] => {} [one] if one.title != PLAIN_COMMAND && !one.title.is_empty() && one.title.chars().count() <= 48 => parts.push((shown(&one.title), 1)), [_] => parts.push((t!("ejecutó un comando").into(), 1)), all => parts.push((tf!("ejecutó {n} comandos", n = all.len()), all.len())) }
    if webs > 0 { parts.push((t!("buscó en la web").into(), webs)); }
    // Reading and searching go before anything else that is done: they are told when there is room, and never counted as more.
    match reads.as_slice() { [] => {} [one] => parts.push((lower(&shown(one)), 0)), all => parts.push((tf!("leyó {n} archivos", n = all.len()), 0)) }
    if searches > 0 { parts.push((t!("buscó en los archivos").into(), 0)); }
    let more: usize = parts.iter().skip(2).map(|p| p.1).sum();
    let two = parts.iter().take(2).map(|p| p.0.as_str()).collect::<Vec<_>>();
    upper(&match (two.as_slice(), more) {
        ([], _) => t!("Pensó").to_owned(),
        (all, 0) => all.join(t!(" y ")),
        (all, 1) => tf!("{what} y un paso más", what = all.join(", ")),
        (all, n) => tf!("{what} y {n} pasos más", what = all.join(", "), n = n),
    })
}
/// The lines a stretch put and took away. Nothing when one of its edits does not say them.
pub fn lines(steps: &[Step]) -> Option<(usize, usize)> {
    let mut all = (0, 0);
    let mut edits = steps.iter().filter(|s| s.kind == Kind::Edit && !s.failed).peekable();
    edits.peek()?;
    for s in edits {
        if s.added + s.removed > 0 { all = (all.0 + s.added as usize, all.1 + s.removed as usize); continue; }
        // Kept before its client's own count was.
        let side = |mark: &str| s.detail.lines().filter_map(|l| l.strip_prefix(mark)).collect::<Vec<_>>();
        let (old, new) = (side("- "), side("+ "));
        // Cut to be kept, or only the name of the file.
        if old.len() + new.len() == 0 || old.len() + new.len() != s.detail.lines().count() { return None; }
        let (more, less) = bruh_core::clients::between(&old, &new);
        all = (all.0 + more, all.1 + less);
    }
    (all != (0, 0)).then_some(all)
}
/// How long a stretch took, from its first step to the end of its last. Nothing under a second, or when it was not kept.
pub fn lasted(steps: &[Step]) -> Option<f64> {
    let began = steps.iter().map(|s| s.began).filter(|t| *t > 0.0).fold(f64::MAX, f64::min);
    let ended = steps.iter().map(|s| s.ended).fold(0.0, f64::max);
    Some(ended - began).filter(|t| *t >= 1.0)
}
/// The last whole sentence of what it is thinking: one that is half said would change with each letter.
pub fn sentence(thought: &str) -> Option<String> {
    let mut found = None;
    for line in thought.split_inclusive('\n') {
        let mut from = 0;
        let whole = line.ends_with('\n');
        for (i, c) in line.char_indices() {
            let next = line[i + c.len_utf8()..].chars().next();
            // A dot inside of a name or a number ends nothing.
            if "。！？".contains(c) || ".!?…".contains(c) && next.is_some_and(char::is_whitespace) { found = Some(&line[from..i + c.len_utf8()]).filter(|t| t.chars().count() > 3).or(found); from = i + c.len_utf8(); }
        }
        if whole && line[from..].trim().chars().count() > 3 { found = Some(&line[from..]); }
    }
    let clean = found?.trim().trim_start_matches(|c: char| "#*->_ ".contains(c)).replace("**", "").replace('`', "");
    let clean = clean.trim_end_matches(['.', ':', '*', ' ']).to_owned();
    (!clean.is_empty()).then_some(clean)
}
pub fn errors(steps: &[Step]) -> Option<String> { match steps.iter().filter(|s| s.failed).count() { 0 => None, 1 => Some(t!("1 error").into()), n => Some(tf!("{n} errores", n = n)) } }

#[derive(Clone, Debug, PartialEq)]
pub enum Passage { Work(Vec<Step>), Words(String, String), /** Where its client compacted the conversation. */ Compacted(Step) }
impl Passage {
    pub fn id(&self) -> String { match self { Passage::Work(steps) => format!("w{}", steps.first().map(|s| s.id.as_str()).unwrap_or("")), Passage::Words(id, _) => format!("t{id}"), Passage::Compacted(s) => format!("c{}", s.id) } }
}
/// All of the work as one list, for who wants only the answer in sight: what was said on the way goes in with the steps, where it
/// was said. With nothing done, there is nothing to put it in.
pub fn gathered(parts: Vec<Passage>) -> Vec<Passage> {
    if !parts.iter().any(|p| matches!(p, Passage::Work(_))) { return parts; }
    vec![Passage::Work(parts.into_iter().flat_map(|p| match p {
        Passage::Work(steps) => steps,
        Passage::Words(id, said) => vec![Step { id, kind: Kind::Note, title: "Nota".into(), detail: said, ..Step::default() }],
        Passage::Compacted(step) => vec![step],
    }).collect())]
}
/// Nobody says whether what is being written is the answer or a word before the next step. Something this long, or with the form of
/// a document, is taken for the answer; the rest waits until it is known.
pub fn answers(text: &str) -> bool { text.chars().count() > 280 || text.lines().any(|l| ["#", "```", "|"].iter().any(|mark| l.starts_with(mark))) }
/// How long a row of the list took, the short ones too. Nothing when it was not kept.
pub(super) fn spent(steps: &[&Step]) -> Option<String> {
    let began = steps.iter().map(|s| s.began).filter(|t| *t > 0.0).fold(f64::MAX, f64::min);
    let took = steps.iter().map(|s| s.ended).fold(0.0, f64::max) - began;
    if took <= 0.0 { return None; }
    if took < 0.9995 { return Some(format!("{} ms", ((took * 1000.0).round() as u32).max(1))); }
    if took >= 9.95 { return Some(bruh_core::crew::helpers::length(took)); }
    let short = format!("{took:.1}");
    Some(tf!("{s} s", s = if bruh_lang::now() == bruh_lang::Lang::Es { short.replace('.', ",") } else { short }))
}
/// A thought nobody told what it was is still time that went by.
pub fn visible(s: &Step) -> bool { s.running || !matches!(s.kind, Kind::Thinking | Kind::Note) || !s.detail.is_empty() || s.kind == Kind::Thinking && lasted(std::slice::from_ref(s)).is_some() }
/// An answer in the order it happened: some steps, what was said then, more steps. What is left of the text is the answer itself.
pub fn split(steps: &[Step], text: &str, live: bool) -> (Vec<Passage>, String) { cut(steps, text, live, !live) }
/// The same for a message of the conversation. One that was cut by what the user added does not have to close with words.
pub fn split_item(item: &Item) -> (Vec<Passage>, String) { cut(&item.steps, &item.text, false, !item.part) }
fn cut(steps: &[Step], text: &str, live: bool, closes: bool) -> (Vec<Passage>, String) {
    let (mut parts, mut group, mut rest) = (vec![], vec![], text.trim().to_owned());
    let shown: Vec<&Step> = steps.iter().filter(|s| visible(s)).collect();
    let last = shown.iter().rposition(|s| s.kind != Kind::Note || s.is_compacted()).map(|i| i as isize).unwrap_or(-1);
    for (i, step) in shown.iter().enumerate() {
        if step.is_compacted() {
            if !group.is_empty() { parts.push(Passage::Work(std::mem::take(&mut group))); }
            parts.push(Passage::Compacted((*step).clone()));
            continue;
        }
        if step.kind != Kind::Note { group.push((*step).clone()); continue; }
        let said = step.detail.trim();
        if said.is_empty() { continue; }
        // With nothing done after it, it is still the answer being written.
        if i as isize > last && (live || rest.contains(said)) { continue; }
        if !group.is_empty() { parts.push(Passage::Work(std::mem::take(&mut group))); }
        parts.push(Passage::Words(step.id.clone(), said.to_owned()));
        // Some clients send the whole text each time, and some only what was said last.
        if let Some(r) = rest.strip_prefix(said) { rest = r.trim_start().to_owned(); } else if live && said.starts_with(&rest) { rest.clear(); }
    }
    if !group.is_empty() { parts.push(Passage::Work(group)); }
    // A finished answer always closes with words.
    if closes && rest.is_empty() { if let Some(i) = parts.iter().rposition(|p| matches!(p, Passage::Words(..))) {
        let Passage::Words(_, said) = parts.remove(i) else { unreachable!() };
        rest = said;
        // What was on both sides of it is one list again.
        if i > 0 && i < parts.len() { if let (Passage::Work(a), Passage::Work(b)) = (&parts[i - 1], &parts[i]) { let all = a.iter().chain(b).cloned().collect(); parts.splice(i - 1..=i, [Passage::Work(all)]); } }
    } }
    // Defensively strip any raw reaction/reply marks that may exist in older saved turns.
    for part in &mut parts {
        if let Passage::Words(_, said) = part {
            let clean = bruh_core::reply::strip(said, live).1;
            if clean != *said { *said = clean; }
        }
    }
    let clean_rest = bruh_core::reply::strip(&rest, live).1;
    if clean_rest != rest { rest = clean_rest; }
    (parts, rest)
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::{Passage, answers, command, gathered, label, lasted, lines, progress, sentence, spent, split, split_item, summary, told};
    use bruh_core::model::{Item, Kind, Step};
    fn step(kind: Kind, title: &str, detail: &str) -> Step { Step { id: title.into(), kind, title: title.into(), detail: detail.into(), ..Step::default() } }

    #[test]
    fn each_step_in_a_line() {
        let mut c = step(Kind::Command, "Ejecutó un comando", "zsh -lc 'cd /a/b && RUST_LOG=1 cargo test -p x'");
        assert_eq!(command(&c.detail), "cd /a/b && RUST_LOG=1 cargo test -p x");
        assert_eq!(label(&c), "Ejecutó cargo test -p x");
        c.running = true;
        assert_eq!(label(&c), "Ejecutando cargo test -p x");
        assert_eq!(progress(&step(Kind::Command, "Ejecutó un comando", "cargo test")).as_deref(), Some("Ejecutando pruebas"));
        assert_eq!(progress(&step(Kind::Edit, "Editó a.rs", "")).as_deref(), Some("Editando a.rs"));
        assert_eq!(label(&step(Kind::Note, "Nota", "## **Voy** a `ver`")), "Voy a ver");
    }
    #[test]
    fn the_closed_list_in_a_sentence() {
        assert_eq!(summary(&[step(Kind::Command, "Ejecutó un comando", ""), step(Kind::Edit, "Editó a", ""), step(Kind::Edit, "Editó a", "")]), "Ejecutó un comando y editó un archivo");
        assert_eq!(summary(&[step(Kind::Command, "x", ""), step(Kind::Tool, "Leyó a", ""), step(Kind::Edit, "Editó a", "")]), "Dio 3 pasos");
        assert_eq!(summary(&[step(Kind::Thinking, "Pensó", "…")]), "Pensó");
    }
    #[test]
    fn a_stretch_that_is_over() {
        let run = |title: &str, line: &str, output: &str| Step { output: output.into(), ..step(Kind::Command, title, line) };
        let edit = step(Kind::Edit, "Editó letter.rs", "- a\n- b\n- c\n+ a\n+ x\n+ y\n+ c");
        let tests = run("Ejecutó un comando", "cargo test", "test result: ok. 480 passed; 0 failed; 1 ignored\ntest result: ok. 11 passed; 0 failed");
        assert_eq!(told(&[edit.clone(), edit.clone(), tests.clone()]), "Editó letter.rs y pasó 491 pruebas");
        assert_eq!(told(&[step(Kind::Thinking, "Pensó", "…")]), "Pensó");
        assert_eq!(told(&[step(Kind::Tool, "Leyó a.rs", ""), step(Kind::Tool, "Buscó en el proyecto", ""), edit.clone(), step(Kind::Command, "Ejecutó un comando", "ls")]), "Editó letter.rs y ejecutó un comando");
        assert_eq!(told(&[edit.clone(), tests.clone(), step(Kind::Tool, "Abrió la web local", ""), step(Kind::Tool, "Buscó en internet", ""), step(Kind::Tool, "Leyó a.rs", "")]), "Editó letter.rs, pasó 491 pruebas y 2 pasos más");
        // Half of what it said, or one that failed, has no number.
        for bad in [run("Ejecutó un comando", "cargo test | tail -3", "ok. 11 passed; 0 failed"), run("Ejecutó un comando", "cargo test", "FAILED. 480 passed; 2 failed"), run("Ejecutó un comando", "cargo test", "…ok. 11 passed; 0 failed")] { assert_eq!(told(&[bad]), "Ejecutó un comando"); }
        assert_eq!(told(&[run("Mirar el disco", "df -h", "")]), "Mirar el disco");
        assert_eq!(lines(std::slice::from_ref(&edit)), Some((2, 1)));
        // Told by its client, only the name of the file is enough.
        assert_eq!(lines(&[edit.clone(), Step { added: 4, removed: 1, ..step(Kind::Edit, "Editó b.rs", "/x/b.rs") }]), lines(&[edit.clone()]).map(|l| (l.0 + 4, l.1 + 1)));
        // One that was written whole does not say what it had before.
        assert_eq!(lines(&[edit, step(Kind::Edit, "Editó b.rs", "/x/b.rs")]), None);
        let timed = |began: f64, ended: f64| Step { began, ended, ..Step::default() };
        assert_eq!(lasted(&[timed(10.0, 12.0), timed(11.0, 17.5)]), Some(7.5));
        assert_eq!((lasted(&[timed(0.0, 0.0)]), lasted(&[timed(5.0, 5.2)])), (None, None));
    }
    #[test]
    fn all_of_the_work_in_one_list() {
        let steps = [step(Kind::Note, "n", "Miro."), step(Kind::Tool, "Leyó a", ""), step(Kind::Note, "m", "Ahora b."), bruh_core::model::Step::compacted("Conversación compactada".into()), step(Kind::Tool, "Leyó b", ""), step(Kind::Note, "z", "Hecho.")];
        for (live, rest) in [(true, ""), (false, "Hecho.")] {
            let (parts, last) = split(&steps[..if live { 5 } else { 6 }], rest, live);
            assert!(parts.len() > 3);
            let all = gathered(parts);
            // In the order it happened, with the answer apart, and known by the same name while it works and after.
            assert!(matches!(&all[..], [Passage::Work(w)] if w.len() == 5 && w[2].detail == "Ahora b." && w[2].kind == Kind::Note) && all[0].id() == "wn" && last == rest);
        }
        // Only words: they are said as they were.
        let (parts, _) = split_item(&Item { steps: vec![step(Kind::Note, "n", "Miro.")], text: "Otra cosa".into(), ..Item::default() });
        assert_eq!(gathered(parts.clone()), parts);
        assert!(!answers("Miro primero dónde se mide.") && answers("## Resultado") && answers(&"palabra ".repeat(40)));
        let timed = |began: f64, ended: f64| Step { began, ended, ..Step::default() };
        let said = |all: &[Step]| spent(&all.iter().collect::<Vec<_>>());
        assert_eq!([said(&[timed(5.0, 5.14)]), said(&[timed(5.0, 6.3)]), said(&[timed(5.0, 6.0), timed(5.5, 77.0)]), said(&[timed(5.0, 0.0)])], [Some("140 ms".into()), Some("1,3 s".into()), Some("1 min 12 s".into()), None]);
    }
    #[test]
    fn what_it_is_thinking_now() {
        assert_eq!(sentence("Miro el ancho"), None);
        assert_eq!(sentence("Miro el ancho de said.rs. Ahora el").as_deref(), Some("Miro el ancho de said.rs"));
        assert_eq!(sentence("**Reviso** `a.rs` primero\n\nY lue").as_deref(), Some("Reviso a.rs primero"));
        assert_eq!(sentence("¿Y si falla? Pues lo repito. ").as_deref(), Some("Pues lo repito"));
    }
    #[test]
    fn what_was_said_between_the_steps() {
        let line = || bruh_core::model::Step::compacted("Conversación compactada".into());
        let halved = [step(Kind::Tool, "Leyó a", ""), line(), step(Kind::Tool, "Leyó b", "")];
        for live in [true, false] { let (parts, rest) = split(&halved, if live { "" } else { "Hecho." }, live); assert!(matches!(&parts[..], [Passage::Work(a), Passage::Compacted(_), Passage::Work(b)] if a.len() == 1 && b.len() == 1) && rest == if live { "" } else { "Hecho." }); }
        // An answer never takes the words of the line for its own.
        let (parts, rest) = split(&[step(Kind::Tool, "Leyó a", ""), line()], "", false);
        assert!(matches!(&parts[..], [Passage::Work(_), Passage::Compacted(_)]) && rest.is_empty());
        let steps = [step(Kind::Note, "n", "Miro."), step(Kind::Tool, "Leyó a", ""), step(Kind::Note, "m", "Hecho.")];
        let (parts, rest) = split(&steps, "Miro.\n\nHecho.", false);
        assert_eq!(rest, "Hecho.");
        assert!(matches!(&parts[..], [Passage::Words(_, a), Passage::Work(w)] if a == "Miro." && w.len() == 1));
        let (parts, rest) = split(&steps[..2], "Miro.", true);
        assert_eq!((parts.len(), rest.as_str()), (2, ""));
        // Cut in the middle, each thing stays where it was.
        let part = Item { steps: steps[..2].to_vec(), part: true, ..Item::default() };
        let (parts, rest) = split_item(&part);
        assert!(matches!(&parts[..], [Passage::Words(..), Passage::Work(_)]) && rest.is_empty());
    }
}
