//! A computer with made-up work, to try the phone without touching the real one:
//! `cargo run -p bruh_link --example mac -- [file where the code is written]`.
//! `BRUH_PORT` puts it on another port, to have two at once. It forgets everything when it closes. Each line it prints is something the phone did.
use bruh_link::{
    Desk, Host, Identity, Options, Page, State, Update,
    invite::Qr,
    now,
    words::{AGENT, Access, AutomationRun, Github, Review, Agent, Archive, Automation, Quick, Skin, Stored, Approval, Changes, Choice, Engine, Family, Item, Model, Named, Project, Question, Quote, Reaction, Day, Made as Handed, Remark, Sight, Step, Stretch, Stride, Work, Setup, Sheet, Skill, Spending, Status, Talk, Theme, Todo, Tone, Usage, Changed, Diff, Files, Row},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

/// The icon a computer sends for an app of its own, one Bruh brings no logo of.
const ICON: &str = "iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAYAAACqaXHeAAACZklEQVR42uXQZW4kUQwEYB/Q0jIz815mmZkpy8zMcKFay5JbnaRnMknKT5p+lr76XWXZr/+kZhZ/qyb79M9sYEyMvMni90ww5obuk736axj0xMCNFj8HQc907pQ9+qMLemraVovvU6HnJu2V3fqtDZVoNlt8bUMlms2yS7+0oRLNZovPAZXx3bJTPwVUxndbfAyojO+WHfohoDK+2+J9QEldV7iD75bt+i6ghFGuUBffbfE2INNcLrmT75Zt+iYgy3wusZfvtngdkIFxSd18t2zVVwEZGJfUzXdbvAxgY15CP98tW/RFABvzEvr5bovnAUwZR+7ou2WzPgtgyjhyR99t8TSAJfOIPX23bNInASyZR+zpuy0eB7DkPoDW03fLRn0UwJJ5xJ6+2+JhAEOJI3X13bJBHwQwlDhSV99tcT+AocwDKF19t6zXewEMJY7U1Xdb3A1gKPMASlffLet0IoChxJG6+m6LOwEMZR5A6eq7Za3eDmDJPGJP321xK4Al9wG0nr5b1ujNAJbMI/b03RY3AlhyH0Dr6btltV4PYMo4ckffbXEtgCnnAdSOvltW6dUANuYl9PPdFlcC2LgPoPfz3bJSLwdkYFxSN99tcSkgA+cBKd18t6zQiwFZ5nOJvXy3xYWATHMbn9rJd8tyPR9QwihXqIvvtjgXUFL38KIdfLcs07MBlfHdFmcCKuO7ZameDqiM77Y41YZKNJtliZ5sQyWazRYn2lCJZrMs1uNToecm7bU41gU9NW2rLNKjg6BnOndaHBkGPTFwoyzUwzPBmBu6z+LQbGBMjLxJFujBqlkcqNp/NyiZDkS+BGgAAAAASUVORK5CYII=";
const SHOWCASE: &str = include_str!("showcase.md");

#[derive(Default)]
struct Room {
    state: State,
    pages: Vec<Page>,
    /// What is left to write in each conversation.
    writing: Vec<(String, String)>,
    /// And of each question answered apart: its conversation, its id and the words.
    apart: Vec<(String, String, String)>,
    /// With `BRUH_SIGHTS`, how long one has been looking at captures.
    looked: u32,
    /// The conversations put away, each with its page.
    away: Vec<(Stored, Page)>,
    count: u32,
    /// The agents as their editor shows them.
    sheets: Vec<Sheet>,
}
#[derive(Default)]
struct Made(Mutex<Room>);

fn item(id: &str, mine: bool, text: &str) -> Item {
    Item { id: id.into(), mine, text: text.into(), model: if mine { "" } else { "Opus 5.6" }.into(), client: if mine { "" } else { "claude" }.into(), at: now(), ..Item::default() }
}
fn engine(client: &str, model: &str, effort: &str) -> Engine {
    Engine { client: client.into(), model: model.into(), effort: effort.into() }
}
fn talk(id: &str, title: &str, project: &str, status: Status, line: &str, ago: u64) -> Talk {
    Talk { id: id.into(), title: title.into(), project: project.into(), model: "Opus 5.6".into(), engine: engine("claude", "opus", "high"), status, line: line.into(), at: now() - ago, changes: None, news: status == Status::Ready, done: false, auto: false, failed: false, claim: None }
}
fn usage(name: &str, span: &str, used: f32, left: u64, plan: &str, minutes: u32) -> Usage {
    Usage { name: name.into(), span: span.into(), used, resets: Some(now() + left), plan: plan.into(), minutes }
}
/// The quote of a message, short as the real computer cuts it.
fn quote(of: &Item, author: &str) -> Quote {
    let plain: String = of.text.replace("**", "").replace('`', "").split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = plain.chars().take(179).collect();
    Quote { to: of.id.clone(), author: author.into(), text: if cut.len() < plain.len() { cut + "…" } else { cut } }
}
fn felt(by: &str, emoji: &str) -> Reaction {
    Reaction { by: by.into(), emoji: emoji.into() }
}
fn agent(name: &str, tone: u32, colors: [u32; 7], role: &str, model: &str, status: Status, line: &str, ago: u64) -> Agent {
    Agent { changes: None, id: format!("{AGENT}{}", name.to_lowercase()), name: name.into(), tone, colors: colors.to_vec(), role: role.into(), model: model.into(), client: if model.starts_with("GPT") { "codex" } else { "claude" }.into(), engine: if model.starts_with("GPT") { engine("codex", "sol", "medium") } else { engine("claude", "opus", "high") }, status, line: line.into(), at: now() - ago, sound: String::new(), spent: Spending::default() }
}

/// As many tasks as said, the last ones with what each spent.
fn spending(tasks: u32, bars: &[u64]) -> Spending {
    let before = u64::from(tasks) - bars.len() as u64;
    Spending { bars: bars.to_vec(), tasks, total: bars.iter().sum::<u64>() + before * 38_000, now: false }
}

/// The sand backdrop, with the numbers a computer would send for it.
fn sand() -> Theme {
    let tone = |accent, ground| Tone { accent: Some(accent), ground: Some(ground) };
    Theme { light: tone(0x8A6A32, 0xF1E6D3), dark: tone(0xA98A52, 0x272119) }
}

/// A long talk with many questions, to try the rail of the prompts.
fn walk() -> Vec<Item> {
    let asked = [
        ("Quiero caminar el sábado por la sierra. ¿Por dónde empiezo?", "Por la senda del río: son **9 km**, casi llanos, y hay sombra la mitad del camino."),
        ("¿Cuánto se tarda sin prisa?", "Unas tres horas, contando dos paradas cortas y las fotos del puente."),
        ("¿Y si llueve por la mañana?", "Sal a partir de las once. El suelo de piedra seca pronto, pero el tramo junto a la presa queda resbaladizo: ve con suela que agarre."),
        ("Hazme la lista de lo que llevo.", "- Agua, un litro y medio\n- Algo de fruta y frutos secos\n- Chubasquero ligero\n- Gorra\n- Cargador pequeño"),
        ("¿Dónde aparco?", "En la explanada de la ermita. A las nueve aún hay sitio; a las once, casi nunca."),
        ("¿Se puede ir con el perro?", "Sí, atado. En la zona de las aves, de marzo a julio, no se puede salir de la senda."),
        ("¿Hay algún sitio para comer después?", "La venta del cruce cierra a las cuatro. Tienen menú de cuchara y conviene llamar antes."),
        ("Cambia la ruta por una más corta, que venga mi madre.", "La del mirador: **4 km** de ida y vuelta, con un banco a mitad y sin escalones."),
        ("¿A qué hora se pone el sol?", "A las seis menos diez. Para volver con luz, empieza la bajada a las cinco."),
        ("Resúmeme el plan en tres líneas.", "1. Salir a las diez desde la ermita\n2. Ruta del mirador, 4 km\n3. Comer en el cruce antes de las tres"),
    ];
    asked.iter().enumerate().flat_map(|(n, (q, a))| [item(&format!("p{n}"), true, q), item(&format!("q{n}"), false, a)]).collect()
}

const ANA: [u32; 7] = [0xffeadb, 0xfa9f78, 0xf08335, 0xffc157, 0xfff0a3, 0xd65e4d, 0xfff1cc];
const RUI: [u32; 7] = [0xdbffe5, 0x78fa8d, 0x35f069, 0x57ffa9, 0xa3ffe3, 0x50d64d, 0xccffea];

fn named(id: &str, name: &str) -> Named {
    Named { id: id.into(), name: name.into() }
}
fn setup() -> Setup {
    let efforts = vec![named("low", "Bajo"), named("medium", "Medio"), named("high", "Alto"), named("max", "Máximo")];
    let model = |id: &str, name: &str, about: &str, levels: &[Named]| Model { id: id.into(), name: name.into(), levels: levels.to_vec(), about: about.into(), preferred: String::new() };
    Setup {
        families: vec![
            Family { id: "claude".into(), name: "Claude".into(), models: vec![model("opus", "Opus 5.6", "Trabajo complejo", &efforts), model("sonnet", "Sonnet 5.6", "Día a día", &efforts), model("haiku", "Haiku 5.5", "El más rápido", &[])] },
            Family { id: "codex".into(), name: "GPT".into(), models: vec![model("sol", "GPT-6.2 Sol", "Rápido, para código", &efforts[..3])] },
        ],
        engine: Engine::default(),
        connectors: ["Linear", "Notion", "Gmail", "ElevenLabs MCP", "Obsidian", "Mi CRM"].map(String::from).to_vec(),
        keys: [("ElevenLabs MCP".to_string(), "elevenlabs".to_string())].into(),
        icons: [("obsidian".to_string(), ICON.to_string())].into(),
        sounds: vec![named("arpa", "Arpa"), named("marimba", "Marimba"), named("cristal", "Cristal"), named("silencio", "Sin sonido")],
        shapes: [("lock", "Mechón"), ("stone", "Piedra"), ("bear", "Osito"), ("rabbit", "Conejo"), ("antenna", "Antena"), ("ears", "Orejas")].map(|(id, name)| named(id, name)).to_vec(),
        skins: vec![
            Skin { id: "0".into(), name: "Azul".into(), colors: vec![0xdbedff, 0x78c5fa, 0x34a1f0, 0x5780ff, 0xa3afff, 0x4dd5d6, 0xccd6ff] },
            Skin { id: "1".into(), name: "Naranja".into(), colors: ANA.to_vec() },
            Skin { id: "2".into(), name: "Verde".into(), colors: RUI.to_vec() },
            Skin { id: "4".into(), name: "Violeta".into(), colors: vec![0xe6dbff, 0x9f78fa, 0x8335f0, 0xc157ff, 0xf0a3ff, 0x5e4dd6, 0xf1ccff] },
            Skin { id: "13".into(), name: "Tinta".into(), colors: vec![0x8a8698, 0x34313f, 0x1d1b25, 0x131119, 0x0b0a10, 0x4a4658, 0x2a2734] },
        ],
    }
}
const SKILLS: [(&str, &str); 7] = [
    ("revisar", "Revisa los cambios antes de subirlos"),
    ("publicar", "Sube la rama y abre la revisión"),
    ("pruebas", "Escribe las pruebas que faltan"),
    ("resumen", "Resume lo hecho en la semana"),
    ("diseno", "Propone una interfaz y la compara"),
    ("traducir", "Pasa los textos a otro idioma"),
    ("frontend-design", "De un plugin: pantallas con criterio"),
];
const FILES: [&str; 9] = [
    "src/checkout.ts", "src/total.ts", "src/pago/redondeo.ts", "src/pago/redondeo.test.ts", "portada/portada.css", "portada/logo.svg", "README.md", "package.json",
    "docs/pagos con tarjeta.md",
];

/// What the answer about the card payment changed: the same figures its «+84 −12» counts.
fn changed() -> Vec<Changed> {
    [("src/checkout.ts", 41, 8, "M"), ("src/pago/redondeo.ts", 31, 0, "A"), ("src/total.ts", 12, 4, "M")]
        .map(|(path, added, removed, kind)| Changed { path: path.into(), added, removed, kind: kind.into() }).to_vec()
}
/// The lines of one of them; `whole` shows what the gaps leave out.
fn diff(path: &str, whole: bool) -> Diff {
    let row = |kind: u8, old: u32, new: u32, text: &str| Row { kind, old, new, text: text.into(), mark: vec![] };
    let gap = |at: u32, words: &str| row(3, at, at, words);
    let mut rows = match path {
        "src/pago/redondeo.ts" => (1..=31).map(|n| row(1, 0, n, match n % 5 { 1 => "/** Redondea una sola vez, al final. */", 2 => "export function redondear(total: number): number {", 3 => "    return Math.round(total * 100) / 100;", 4 => "}", _ => "" })).collect(),
        "noviembre.md" => (1..=210).map(|n| row(1, 0, n, "- El sábado fue el mejor día, con un 8 % más de ventas que la media.")).collect(),
        _ => {
            let mut all = vec![
                gap(12, "export function pagar(carro: Carro) {"),
                row(0, 12, 12, "    const lineas = carro.lineas.filter(l => l.unidades > 0);"),
                row(0, 13, 13, "    // El IVA va al final, sobre la suma entera."),
                row(2, 14, 0, "    const neto = redondear(sumar(lineas));"),
                row(1, 0, 14, "    const neto = sumar(lineas);"),
                row(1, 0, 15, "    const total = redondear(neto * (1 + IVA)); // una sola vez: antes se perdía un céntimo con importes como 19,99 €"),
                row(0, 15, 16, "    if (total <= 0) throw new Error(\"Importe no válido\");"),
                row(0, 16, 17, "    return { total, moneda: \"EUR\" };"),
                row(0, 17, 18, "}"),
                gap(41, "export function resumen(carro: Carro) {"),
                row(0, 41, 42, "    return `${carro.lineas.length} artículos`;"),
            ];
            // The piece that changed in the pair of lines.
            all[3].mark = vec![17, 27];
            all[3].text = "    const neto = redondear(sumar(lineas));".into();
            if whole {
                all = (1..12).map(|n| row(0, n, n, if n == 1 { "import { sumar, IVA } from \"./total\";" } else { "" })).chain(all.into_iter().filter(|r| r.kind != 3)).collect();
            }
            all
        }
    };
    let longer = path == "noviembre.md";
    rows.truncate(400);
    Diff { rows, longer, note: String::new() }
}
/// A square that goes across, to see that a picture moves: a GIF written by hand, with nothing packed.
fn gif() -> Vec<u8> { drawn(240, 120, 8) }
/// The sizes of what is seen: a window, a phone, a strip, something small and a page.
const SIGHTS: [(u16, u16); 5] = [(880, 560), (390, 844), (900, 180), (120, 90), (600, 400)];
fn drawn(w: u16, h: u16, frames: u16) -> Vec<u8> {
    let mut out = b"GIF89a".to_vec();
    out.extend(w.to_le_bytes());
    out.extend(h.to_le_bytes());
    out.extend([0xF6, 0, 0]);
    let mut colours = [0u8; 128 * 3];
    colours[..9].copy_from_slice(&[0xF0, 0xF0, 0xF2, 0x13, 0x13, 0x16, 0x2C, 0x8A, 0x48]);
    out.extend(colours);
    out.extend(*b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x00\x00\x00");
    for frame in 0..frames {
        out.extend([0x21, 0xF9, 4, 0, 18, 0, 0, 0, 0x2C, 0, 0, 0, 0]);
        out.extend(w.to_le_bytes());
        out.extend(h.to_le_bytes());
        out.extend([0, 7]);
        let mut codes = Vec::new();
        for (n, (x, y)) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).enumerate() {
            // Cleared often, so that every code stays a byte wide.
            if n % 100 == 0 { codes.push(128); }
            let left = 12 + frame * 26 + if frames == 1 { w / 3 } else { 0 };
            codes.push(if (left..left + 34).contains(&x) && (h / 2 - 17..h / 2 + 17).contains(&y) { 1 } else if y > h - h / 5 { 2 } else { 0 });
        }
        codes.push(129);
        for block in codes.chunks(255) {
            out.push(block.len() as u8);
            out.extend(block);
        }
        out.push(0);
    }
    out.push(0x3B);
    out
}

/// What was run and read to answer, with its output, and a couple of files handed over.
fn work(talk: &str) -> Work {
    let step = |kind: &str, title: &str, detail: &str, output: &str| Step { kind: kind.into(), title: title.into(), detail: detail.into(), output: output.into(), ..Step::default() };
    let item = if talk == "tienda" { "t2" } else { "" };
    Work {
        item: item.into(),
        steps: vec![
            step("thinking", "Pensó", "Primero miro cómo se redondea el total.", ""),
            step("tool", "Leyó checkout.ts", "src/pago/checkout.ts", ""),
            step("command", "Buscó «redondear»", "rg -n \"redondear\" src", "src/pago/checkout.ts:41:  const total = redondear(subtotal) * 1.21\nsrc/pago/total.ts:8:export function redondear(n: number) {"),
            step("edit", "Editó total.ts", "- return redondear(subtotal) * 1.21\n+ return redondear(subtotal * 1.21)", ""),
            Step { failed: true, ..step("command", "Pasó las pruebas", "npm test -- --filter pago", "> tienda-web@2.1.0 test\n> vitest run --filter pago\n\n ✓ redondeo.test.ts (6)\n ✗ pago.test.ts (4)\n   total con 3 artículos\n   esperado 36.29, recibido 36.30\n\n Tests  1 failed | 9 passed") },
            Step { hidden: true, ..step("command", "Cargó las variables", "", "") },
            step("command", "Comprobó los cambios", "git diff --stat", " src/pago/total.ts    | 8 ++++----\n src/pago/checkout.ts | 3 ++-\n 2 files changed, 6 insertions(+), 5 deletions(-)"),
        ],
        more: 0,
        changed: if matches!(talk, "tienda" | "informe") { item.into() } else { String::new() },
        files: vec![Handed { item: "t2".into(), index: 0, name: "resumen-noviembre.md".into(), size: 78 }, Handed { item: "t2".into(), index: 1, name: "pagos-probados.csv".into(), size: 2_310 }],
    }
}

/// What happens in the turn of `BRUH_STEPS`: words, or a step with what it is doing meanwhile.
enum Beat { Said(&'static str), Done(&'static str, Stride) }
fn script() -> Vec<Beat> {
    let row = |doing: &'static str, kind: &str, name: &str, meta: &[(&str, &str)]| Beat::Done(doing, Stride {
        kind: kind.into(), name: name.into(), meta: meta.iter().map(|(text, tone)| Remark { text: (*text).into(), tone: (*tone).into() }).collect(), ..Stride::default()
    });
    let with = |beat: Beat, change: fn(&mut Stride)| match beat { Beat::Done(doing, mut s) => { change(&mut s); Beat::Done(doing, s) } said => said };
    vec![
        Beat::Said("Miro primero cómo está hecha la portada."),
        row("Leyendo archivos", "read", "portada.css", &[("286 líneas", "")]),
        row("Buscando en el proyecto", "search", "prefers-color-scheme", &[("3 archivos", "")]),
        row("Leyendo archivos", "read", "tema.ts", &[("94 líneas", "")]),
        row("Editando archivos", "edit", "portada.css", &[("+18", "good"), ("−6", "bad")]),
        with(row("Ejecutando comandos", "run", "npm run build -- --filter portada", &[("4 s", "")]), |s| s.typed = true),
        Beat::Said("El fondo ya cambia. Compruebo el contraste con lo que recomienda la norma."),
        with(row("Buscando en internet", "web", "contraste mínimo de texto WCAG", &[("4 resultados", "")]), |s| s.sites = ["w3.org", "developer.mozilla.org", "webaim.org", "web.dev"].map(String::from).to_vec()),
        with(row("Leyendo páginas", "pages", "2 páginas", &[("leídas", "")]), |s| s.sites = ["w3.org", "webaim.org"].map(String::from).to_vec()),
        with(row("Mirando imágenes", "look", "Miró la portada", &[("1440 × 900", "")]), |s| s.sights = vec!["0".into()]),
        with(row("Mirando imágenes", "look", "Miró la portada en el móvil", &[("390 × 844", "")]), |s| s.sights = vec!["1".into()]),
        with(row("Ejecutando pruebas", "run", "Pasa las pruebas", &[("1 falla", "bad")]), |s| s.failed = true),
        row("Editando archivos", "edit", "contraste.ts", &[("+4", "good"), ("−1", "bad")]),
        row("Ejecutando pruebas", "run", "Pasa las pruebas", &[("18 pasan", "")]),
    ]
}
/// Those beats as they are told; the last one is running while it is live.
fn played(beats: &[Beat], live: bool, since: u64) -> (Vec<Stretch>, Vec<Sight>) {
    let (mut parts, mut sights): (Vec<Stretch>, Vec<Sight>) = (vec![], vec![]);
    for (n, beat) in beats.iter().enumerate() {
        let last = live && n + 1 == beats.len();
        match beat {
            Beat::Said(words) => parts.push(Stretch { id: format!("t{n}"), words: (*words).into(), ..Stretch::default() }),
            Beat::Done(doing, stride) => {
                if parts.last().is_none_or(|p| !p.words.is_empty()) { parts.push(Stretch { id: format!("w{n}"), since, ..Stretch::default() }); }
                let part = parts.last_mut().unwrap();
                sights.extend(stride.sights.iter().map(|id| sight(id.parse().unwrap(), beats[..n].iter().filter(|b| matches!(b, Beat::Done(..))).count() as u32)));
                part.strides.push(Stride { id: n.to_string(), running: last, failed: stride.failed && !last, meta: if last { vec![Remark { text: "en curso".into(), ..Remark::default() }] } else { stride.meta.clone() }, ..stride.clone() });
                part.count += 1;
                part.told = (*doing).into();
            }
        }
    }
    let count = parts.len();
    for (n, part) in parts.iter_mut().enumerate().filter(|(_, p)| p.words.is_empty()) {
        if live && n + 1 == count { (part.live, part.whole) = (true, true); continue; }
        (part.told, part.took) = if n < 2 { ("Editó portada.css, ejecutó un comando y 3 pasos más".into(), 11) } else { ("Editó contraste.ts, pasó 18 pruebas y 4 pasos más".into(), 74) };
        (part.added, part.removed) = if n < 2 { (18, 6) } else { (4, 1) };
        if n > 2 { part.errors = "1 error".into(); }
    }
    (parts, sights)
}
fn sight(n: usize, step: u32) -> Sight {
    let (wide, high) = SIGHTS[n % SIGHTS.len()];
    Sight { id: n.to_string(), wide: wide.into(), high: high.into(), step }
}

impl Room {
    fn new() -> Self {
        let mut shop = talk("tienda", "Arreglar el pago con tarjeta", "tienda-web", Status::Needs, "Quiere ejecutar las pruebas", 20);
        shop.changes = Some(Changes { files: 3, added: 84, removed: 12 });
        let mut done = talk("informe", "Resumen de ventas de noviembre", "informes", Status::Ready, "Listo: 4 páginas y 2 gráficos", 60 * 14);
        done.changes = Some(Changes { files: 1, added: 210, removed: 0 });
        // Opened by an automation, as the newsletter below: they are what its filter leaves.
        done.auto = true;
        let ago = |mut one: Talk| { one.done = true; one };
        let mut state = State {
            theme: Some(sand()),
            github: Some(Github { repo: "acme/tienda".into(), at: now(),
                pulls: vec![Review { number: 42, title: "Redondear el total una sola vez".into(), asked: true }, Review { number: 39, title: "Portada en modo oscuro".into(), asked: false }],
                issues: vec![Review { number: 51, title: "El total cambia al aplicar el cupón".into(), asked: true }, Review { number: 48, title: "Buscar sin acentos".into(), asked: false }] }),
            runs: vec![AutomationRun { id: "ventas-1".into(), routine: "ventas".into(), talk: "agente:ana".into(), at: (now()-3600) as f64, working: false, failed: false }],
            // A song that has just begun, with its beat known.
            today: Some(Day { sent: 14, talks: 5, project: "tienda-web".into(), model: "Opus 5.6".into(), client: "claude".into(), seconds: 3373 }),
            tune: std::env::var_os("BRUH_MUSIC").map(|long| bruh_link::words::Tune { title: "Persiana Americana".into(), artist: "Soda Stereo".into(), playing: true, began: now() as f64 - 62.0, duration: long.to_str().and_then(|s| s.parse().ok()).unwrap_or(291.0), tempo: 130, colors: [0xE0435C, 0x4B6BD8], ..Default::default() }),
            // `BRUH_WORK=1` is three at work with one of them over; `BRUH_WORK=3`, all. `BRUH_END=20` ends them after so many seconds.
            round: std::env::var("BRUH_WORK").ok().and_then(|n| n.parse::<usize>().ok()).map(|done| bruh_link::words::Round {
                began: now() - 243, over: if done >= 3 { now() } else { 0 },
                jobs: [("web", "Pasar la portada a modo oscuro", "Claude · tienda-web", "claude", Some(0.62)), ("agente:rui", "Rui", "ChatGPT · tienda-web", "codex", Some(0.3)), ("viaje", "Ordenar las fotos del viaje", "Gemini 4 Neon High", "antigravity", None)].into_iter().enumerate()
                    .map(|(i, (id, title, place, client, share))| { let over = [0, 2, 1][i] < done; bruh_link::words::Job { id: id.into(), talk: id.into(), title: title.into(), place: place.into(), client: client.into(), status: if over { Status::Ready } else { Status::Working }, failed: false, share: share.filter(|_| !over) } }).collect(),
            }),
            version: "0.0.1".into(),
            auto: "claude".into(),
            talks: vec![
                shop,
                talk("web", "Pasar la portada a modo oscuro", "tienda-web", Status::Working, "Editando portada.css", 5),
                talk("viaje", "Ordenar las fotos del viaje", "", Status::Needs, "Pregunta cómo agruparlas", 90),
                done,
                // Said something since it was last looked at: the phone marks it.
                Talk { news: true, ..talk("ideas", "Nombres para el pódcast", "", Status::Idle, "Doce nombres, con el dominio libre", 60 * 60 * 5) },
                talk("paseo", "Plan para caminar el sábado", "", Status::Idle, "Tres líneas y listo", 60 * 12),
                // It stopped before the end: «Con error» when the list goes by how each one is.
                Talk { failed: true, ..talk("copia", "Copia de las fotos en el disco", "", Status::Ready, "Se llenó el disco a mitad de la copia", 60 * 60 * 30) },
                ago(Talk { auto: true, ..talk("boletin", "Boletín de diciembre", "informes", Status::Idle, "Enviado a la lista de prueba", 60 * 60 * 27) }),
                ago(talk("factura", "Factura del alojamiento", "", Status::Idle, "Guardada en la carpeta de gastos", 60 * 60 * 52)),
            ],
            automations: vec![
                Automation { id: "ventas".into(), name: "Resumen de ventas".into(), when: "De lunes a viernes a las 9:00".into(), agent: "Ana".into(), next: Some(now() + 60 * 60 * 14), on: true, ..Automation::default() },
                Automation { id: "correo".into(), name: "Boletín del mes".into(), when: "Cada 12 horas".into(), on: true, failed: true, ..Automation::default() },
                Automation { id: "precios".into(), name: "Vigilar los precios de la competencia".into(), when: "Fines de semana a las 10:30".into(), agent: "Rui".into(), cloud: true, ..Automation::default() },
            ],
            approvals: vec![
                Approval {
                    id: "pruebas".into(),
                    talk: "tienda".into(),
                    title: "Ejecutar las pruebas".into(),
                    who: "Opus 5.6".into(),
                    detail: "npm test -- --filter pago".into(),
                    delicate: false,
                    questions: vec![],
                    app: String::new(),
                    yes: String::new(),
                },
                Approval {
                    id: "subir".into(),
                    talk: "tienda".into(),
                    title: "Subir los cambios".into(),
                    who: "Opus 5.6".into(),
                    detail: "git push origin arreglo-pago".into(),
                    delicate: true,
                    questions: vec![],
                    app: String::new(),
                    yes: String::new(),
                },
                Approval {
                    id: "agente:ana/publicar".into(),
                    talk: "agente:ana".into(),
                    title: "Publicar la revisión".into(),
                    who: "@Ana".into(),
                    detail: "gh pr review 42 --approve".into(),
                    delicate: false,
                    questions: vec![],
                    app: "github".into(),
                    yes: "Publicar".into(),
                },
                Approval {
                    id: "fotos".into(),
                    talk: "viaje".into(),
                    title: "Una pregunta".into(),
                    who: "Opus 5.6".into(),
                    detail: String::new(),
                    delicate: false,
                    questions: vec![Question {
                        text: "¿Cómo agrupo las 412 fotos?".into(),
                        choices: [("Por ciudad", "Lisboa, Oporto y Sintra"), ("Por día", "Nueve carpetas"), ("Por persona", "Según quién sale")]
                            .map(|(label, detail)| Choice { label: label.into(), detail: detail.into() })
                            .to_vec(),
                        several: false,
                    }],
                    app: String::new(),
                    yes: String::new(),
                },
            ],
            usage: vec![
                usage("Claude", "5 horas", 0.42, 7800, "Max", 300),
                usage("Claude", "Semana", 0.61, 280_000, "Max", 10080),
                usage("Codex", "5 horas", 0.08, 15_000, "Plus", 300),
                usage("Antigravity", "5 horas", 0.24, 9_000, "", 300),
                usage("Antigravity", "Semana", 0.33, 400_000, "", 10080),
                usage("Antigravity", "5 horas · Otros", 0.7, 9_000, "", 300),
                usage("Antigravity", "Semana · Otros", 0.52, 400_000, "", 10080),
            ],
            // As the computer does: a project is asked for by its place in the list.
            projects: ["tienda-web", "informes"].iter().enumerate().map(|(place, name)| Project { id: place.to_string(), name: (*name).into() }).collect(),
            agents: vec![
                Agent { sound: "cristal".into(), spent: spending(23, &[21_400, 48_900, 33_100, 12_700, 64_200, 29_800, 41_500, 18_300, 52_600, 37_400, 9_800, 71_300, 44_100, 26_900, 31_200, 57_800]), ..agent("Ana", 1, ANA, "Revisa los cambios antes de subirlos", "Claude Opus 5.6", Status::Needs, "Publicar la revisión", 60 * 2) },
                Agent { changes: Some(Changes { files: 3, added: 46, removed: 12 }), spent: spending(3, &[15_200, 8_400, 26_100]), ..agent("Rui", 2, RUI, "Cuida el diseño de la tienda", "GPT-6.2 Sol", Status::Idle, "Dejé dos propuestas de portada", 60 * 47) },
            ],
            ..State::default()
        };
        // What waits for a yes goes before who works: with somebody at work nothing is asked.
        if state.round.is_some() { state.approvals.clear(); }
        // A demo started from the simulator, with the same clock as BRUH_END.
        if let Some(round) = state.round.as_mut().filter(|_| std::env::var_os("BRUH_RUN").is_some()) {
            state.agents[0].status = Status::Working;
            state.runs.insert(0, AutomationRun { id: "ventas-2".into(), routine: "ventas".into(), talk: "agente:ana".into(), at: now() as f64, working: true, failed: false });
            round.jobs.insert(0, bruh_link::words::Job { id: "agente:ana@auto:ventas".into(), talk: "agente:ana@auto:ventas".into(), title: "Ana".into(), client: "claude".into(), status: Status::Working, ..Default::default() });
        }
        let mut found = item("t2", false, "El importe se redondeaba **antes** de sumar el IVA. Ya se redondea una sola vez, al final, y he añadido una prueba con `19,99 €`.\n\nMe falta ejecutar las pruebas.");
        found.steps = ["Leyó checkout.ts", "Buscó «redondeo» en 14 archivos", "Editó checkout.ts y total.ts"].map(String::from).to_vec();
        found.sights = [(0, 0), (1, 1), (2, 1), (3, 2), (4, 2)].map(|(n, step)| sight(n, step)).to_vec();
        found.changes = Some(Changes { files: 3, added: 84, removed: 12 });
        found.pictures = vec!["redondeo.gif".into()];
        let mut asked = item("t3", true, "¿Y redondea igual con varios artículos?");
        asked.reply = Some(quote(&found, "Claude Opus 5.6"));
        asked.reactions = vec![felt("Claude", "👍")];
        let mut again = item("t4", false, "Sí: suma primero todos los artículos y redondea **una sola vez** el total.\n\n```ts\n// Una sola vez, al final.\nconst total = redondear(sumar(lineas) * 1.21);\nif (total <= 0) throw new Error(\"Importe no válido\");\n```");
        again.reply = Some(quote(&asked, "Tú"));
        found.reactions = vec![felt("", "🎉")];
        let mut review = item("a2", false, "Revisé el arreglo del pago. El redondeo está bien, pero `total.ts` todavía acepta importes negativos.\n\n¿Publico la revisión con esa nota?");
        (review.agent, review.model) = ("Ana".into(), "Claude Opus 5.6".into());
        review.steps = ["Leyó total.ts", "Comparó la rama con main"].map(String::from).to_vec();
        (review.parts, review.sights) = played(&script(), false, now());
        review.rest = Some(review.text.clone());
        let request = item("a1", true, "Ana, mira el arreglo del pago antes de que lo suba.");
        review.reply = Some(quote(&request, "Tú"));
        review.reactions = vec![felt("", "👀")];
        let mut praised = item("a0b", false, "La página de gracias carga bien. Solo falta el texto alternativo de la foto del equipo.");
        (praised.agent, praised.model) = ("Ana".into(), "Claude Opus 5.6".into());
        let earlier = (item("a0", true, "Repasa la página de gracias."), praised);
        let mut proposals = item("u2", false, "Dejé dos propuestas de portada en `diseno/portada`. La segunda respira mejor en el móvil.");
        (proposals.agent, proposals.model) = ("Rui".into(), "GPT-6.2 Sol".into());
        let mut report = item("i2", false, "El resumen está en `noviembre.pdf`. Las ventas subieron un 8 % y el sábado fue el mejor día.");
        report.changes = Some(Changes { files: 1, added: 210, removed: 0 });
        let page = |id: &str, items: Vec<Item>| Page { id: id.into(), items, ..Page::default() };
        let mut shop = page("tienda", vec![item("t1", true, "El pago con tarjeta falla cuando hay céntimos. ¿Lo miras?"), found, asked, again]);
        shop.todos = [("Encontrar el fallo", true, false), ("Corregir el redondeo", true, false), ("Pasar las pruebas", false, true), ("Subir los cambios", false, false)]
            .map(|(text, done, now)| Todo { text: text.into(), done, now })
            .to_vec();
        Self {
            state,
            pages: vec![
                shop,
                page("agente:ana", vec![earlier.0, earlier.1, request, review]),
                page("paseo", walk()),
                page("boletin", vec![item("b1", true, "Escribe el boletín de diciembre."), item("b2", false, "Listo y enviado a la lista de prueba.")]),
                page("factura", vec![item("f1", true, "Guarda la factura del alojamiento."), item("f2", false, "Guardada en la carpeta de gastos.")]),
                page("agente:rui", vec![item("u1", true, "Prueba otra portada, más limpia."), proposals]),
                page("web", vec![item("w1", true, "Pasa la portada a modo oscuro, sin tocar el logo.")]),
                page("viaje", vec![item("v1", true, "Ordena las fotos del viaje a Portugal.")]),
                page("informe", vec![item("i1", true, "Hazme un resumen de las ventas de noviembre."), report]),
                page("ideas", vec![item("n1", true, "Dame nombres para un pódcast de barrios."), item("n2", false, "1. La esquina\n2. Portal 12\n3. Dos calles más allá")]),
            ],
            writing: vec![],
            apart: vec![],
            looked: 0,
            away: vec![
                (Stored { id: "logo".into(), title: "Ideas para el logo".into(), project: "tienda-web".into(), client: "claude".into(), line: "La tercera es la que mejor se lee en pequeño".into(), at: now() - 60 * 60 * 24 * 3, messages: 14 }, page("logo", vec![item("l1", true, "Propón tres ideas para el logo."), item("l2", false, "La tercera es la que mejor se lee en pequeño.")])),
                (Stored { id: "receta".into(), title: "Pan de masa madre".into(), project: String::new(), client: "codex".into(), line: "Hornea 45 minutos, los 20 primeros con tapa".into(), at: now() - 60 * 60 * 24 * 9, messages: 6 }, page("receta", vec![item("r1", true, "¿Cuánto horneo el pan?"), item("r2", false, "Hornea 45 minutos, los 20 primeros con tapa.")])),
            ],
            count: 0,
            sheets: vec![
                Sheet {
                    id: format!("{AGENT}ana"), name: "Ana".into(), role: "Revisa los cambios antes de subirlos".into(),
                    soul: "Mira primero lo que puede romperse. Explica cada hallazgo en una línea y propone el arreglo.".into(),
                    client: "claude".into(), model: "opus".into(), effort: "high".into(), folder: "0".into(), folder_name: "tienda-web".into(),
                    can_edit: false, sound: "arpa".into(), apps: Some(vec!["Linear".into()]), tone: 1, colors: ANA.to_vec(), ..Sheet::default()
                },
                Sheet {
                    id: format!("{AGENT}rui"), name: "Rui".into(), role: "Cuida el diseño de la tienda".into(), client: "codex".into(), model: "sol".into(),
                    tone: 2, colors: RUI.to_vec(), ..Sheet::default()
                },
            ],
        }
        .showcase()
    }
    /// With `BRUH_SHOWCASE=1` there is one more conversation whose answer has every block, to look at them on a phone.
    /// «bloques» in a message there writes the same answer again, little by little.
    fn showcase(mut self) -> Self {
        // A computer with nothing on it yet, to see the empty screens.
        if std::env::var_os("BRUH_EMPTY").is_some() {
            self.state.talks.clear();
            self.state.approvals.clear();
            self.state.usage.clear();
            self.state.projects.clear();
            self.state.agents.clear();
            self.pages.clear();
            self.sheets.clear();
            self.away.clear();
            self.state.automations.clear();
        }
        if std::env::var_os("BRUH_SHOWCASE").is_none() {
            return self;
        }
        self.state.talks.push(talk("demo", "Cena y plan del sábado", "", Status::Idle, "Tres sitios, un plan y unas cifras", 30));
        // Another model takes over half way, to see the line between them.
        let mut other = item("d4", false, concat!(
            "Reserva a las 20:30: el paseo termina a las 20:10 y quedan veinte minutos. Este es el camino:\n\n```places\n",
            r#"{"title":"Del óvalo a la panadería","from":{"name":"Óvalo de Miraflores","lat":-12.1191,"lon":-77.0290},"by":"walk","places":[{"name":"Panadería del Puerto","lat":-12.1077587,"lon":-77.0179504,"address":"Jr. San Lorenzo 1230, Surquillo","category":"shop","phone":"+51 999 111 222","url":"https://example.com/pan","image":"https://upload.wikimedia.org/wikipedia/commons/3/33/Fresh_made_bread_05.jpg","utc":-5,"week":["08:00-19:00","08:00-19:00","08:00-19:00","08:00-19:00","08:00-19:00","08:00-13:00",""]}]}"#,
            "\n```"));
        (other.model, other.client) = ("GPT-6.2 Sol".into(), "codex".into());
        let items = vec![item("d1", true, "Busca dónde cenar en Barranco y arma el plan del sábado."), item("d2", false, SHOWCASE), item("d3", true, "¿A qué hora reservo?"), other];
        self.pages.push(Page { id: "demo".into(), items, ..Page::default() });
        self.state.talks.push(talk("gastos", "Gastos del año", "informes", Status::Idle, "Las suscripciones subieron todo el año", 60 * 3));
        let spent = concat!(
            "En suscripciones. Han ido subiendo todo el año.\n\n```chart\n",
            r#"{"kind":"stat","title":"Suscripciones","value":96,"unit":"S/","caption":"al mes, el doble que en enero","labels":["Ene","Feb","Mar","Abr","May","Jun","Jul","Ago","Sep","Oct","Nov","Dic"],"series":[{"name":"S/","values":[22,24,33,33,34,45,58,58,70,71,88,96]}]}"#,
            "\n```"
        );
        let items = vec![item("g1", true, "¿En qué se va todo?"), item("g2", false, spent)];
        self.pages.push(Page { id: "gastos".into(), items, ..Page::default() });
        for (id, title, project, ago) in [("guion", "Guion del video de lanzamiento", "", 60 * 60 * 26), ("maraton", "Plan para media maratón", "", 60 * 60 * 50), ("precios", "Texto de la página de precios", "tienda-web", 60 * 60 * 75)] {
            self.state.talks.push(talk(id, title, project, Status::Idle, "Terminado", ago));
            self.pages.push(Page { id: id.into(), items: vec![item("x1", true, title)], ..Page::default() });
        }
        self
    }
    fn id(&mut self, kind: &str) -> String {
        self.count += 1;
        format!("{kind}{}", self.count)
    }
    fn say(&mut self, talk: &str, text: &str, reply: &str) {
        self.answering(talk, text, "", reply);
    }
    fn answering(&mut self, talk: &str, text: &str, to: &str, reply: &str) {
        let id = self.id("m");
        if let Some(page) = self.pages.iter_mut().find(|page| page.id == talk) {
            let mut said = item(&id, true, text);
            said.reply = page.items.iter().find(|known| known.id == to).map(|known| quote(known, if known.mine { "Tú" } else if !known.agent.is_empty() { &known.agent } else { &known.model }));
            page.items.push(said);
        }
        self.write(talk, reply);
    }
    fn write(&mut self, talk: &str, reply: &str) {
        self.set(talk, Status::Working, "Pensando");
        self.writing.push((talk.into(), reply.into()));
    }
    fn set(&mut self, talk: &str, status: Status, line: &str) {
        if let Some(known) = self.state.talks.iter_mut().find(|known| known.id == talk) {
            // Anything that happens in it brings it back from the done ones.
            known.done &= status == Status::Idle;
            (known.status, known.line, known.at, known.news) = (status, line.into(), now(), status == Status::Ready);
        }
        if let Some(agent) = self.state.agents.iter_mut().find(|known| known.id == talk) {
            // An agent has nothing to review: when it ends it rests.
            (agent.status, agent.line, agent.at) = (if status == Status::Ready { Status::Idle } else { status }, line.into(), now());
        }
    }
    fn erase(&mut self, which: impl Fn(&Talk) -> bool) {
        let gone: Vec<String> = self.state.talks.iter().filter(|known| which(known)).map(|known| known.id.clone()).collect();
        self.state.talks.retain(|known| !gone.contains(&known.id));
        self.state.approvals.retain(|known| !gone.contains(&known.talk));
        self.pages.retain(|page| !gone.contains(&page.id));
    }
    fn act(&mut self, ask: &Value) -> Result<Value, String> {
        let text = |key: &str| ask[key].as_str().unwrap_or("").to_string();
        match text("op").as_str() {
            "state" => return Ok(json!(self.state)),
            "page" => return self.pages.iter().find(|page| page.id == text("talk")).map(|page| json!(page)).ok_or("Esa conversación ya no está.".into()),
            "seen" => {
                if self.state.talks.iter().any(|known| known.id == text("talk") && known.status == Status::Ready) {
                    let line = self.state.talks.iter().find(|known| known.id == text("talk")).map(|known| known.line.clone()).unwrap_or_default();
                    self.set(&text("talk"), Status::Idle, &line);
                }
            }
            "send" if text("talk") == "demo" && text("text").contains("bloques") => self.say("demo", &text("text"), SHOWCASE),
            // As the computer does: a question while it works is answered apart, and the task goes on.
            "send" if text("text").trim_end().ends_with('?') && self.state.talks.iter().any(|known| known.id == text("talk") && known.status == Status::Working) => {
                let id = self.id("q");
                if let Some(page) = self.pages.iter_mut().find(|page| page.id == text("talk")) {
                    page.quick.push(Quick { id: id.clone(), question: text("text"), model: "Claude Haiku 5.5".into(), client: "claude".into(), pending: true, ..Quick::default() });
                }
                self.apart.push((text("talk"), id, "Va por la mitad: ya cambió los colores y ahora repasa el pie de página.".into()));
            }
            "promote" => {
                let page = self.pages.iter_mut().find(|page| page.id == text("talk")).ok_or("Esa conversación ya no está.")?;
                let place = page.quick.iter().position(|known| known.id == text("id") && !known.pending).ok_or("Esa tarea ya terminó.")?;
                let quick = page.quick.remove(place);
                page.items.push(Item { waiting: true, quick: vec![Quick { id: quick.id.clone(), answer: "Enviado a la tarea en curso.".into(), ..Quick::default() }], ..item(&quick.id, true, &quick.question) });
            }
            "archived" => return Ok(json!(Archive { talks: self.away.iter().map(|(stored, _)| stored.clone()).collect(), more: 0 })),
            "archive" => {
                let known = self.state.talks.iter().find(|known| known.id == text("talk")).cloned().ok_or("Esa conversación ya no está.")?;
                if matches!(known.status, Status::Working | Status::Needs) { return Err("Espera a que termine o detén la tarea.".into()); }
                // As in «erase»: its copy has work that is nowhere else.
                if known.id == "informe" && ask["force"] != true { return Ok(json!({"kept": 1})); }
                let page = self.pages.iter().find(|page| page.id == known.id).cloned().unwrap_or_default();
                self.erase(|one| one.id == known.id);
                self.away.insert(0, (Stored { id: known.id, title: known.title, project: known.project, client: "claude".into(), line: known.line, at: now(), messages: page.items.len() as u32 }, page));
                return Ok(json!({"kept": 0}));
            }
            "restore" => {
                let place = self.away.iter().position(|(stored, _)| stored.id == text("id")).ok_or("Esa conversación ya no está.")?;
                let (stored, page) = self.away.remove(place);
                self.state.talks.insert(0, talk(&stored.id, &stored.title, &stored.project, Status::Idle, &stored.line, 0));
                self.pages.push(page);
                return Ok(json!({"talk": stored.id}));
            }
            "erase" if self.away.iter().any(|(stored, _)| stored.id == text("talk")) => {
                self.away.retain(|(stored, _)| stored.id != text("talk"));
                return Ok(json!({"kept": 0}));
            }
            "send" => self.answering(&text("talk"), &text("text"), &text("reply"), "Recibido desde el teléfono. Me pongo con ello y te aviso cuando esté."),
            "engine" => {
                let chosen = engine(&text("client"), &text("model"), &text("effort"));
                let name = setup().families.iter().flat_map(|family| family.models.clone()).find(|model| model.id == chosen.model).map_or("Claude".into(), |model| model.name);
                let talk = text("talk");
                if let Some(agent) = self.state.agents.iter_mut().find(|known| known.id == talk) {
                    (agent.engine, agent.client, agent.model) = (chosen, text("client"), name);
                } else {
                    let found = self.state.talks.iter_mut().find(|known| known.id == talk).ok_or("Esa conversación ya no está.")?;
                    (found.engine, found.model) = (chosen, name);
                }
            }
            "react" => {
                let found = self.pages.iter_mut().find(|page| page.id == text("talk")).and_then(|page| page.items.iter_mut().find(|known| known.id == text("item")));
                let found = found.ok_or("Ese mensaje ya no está.")?;
                found.reactions.retain(|known| !known.by.is_empty());
                if !text("emoji").is_empty() {
                    found.reactions.push(felt("", &text("emoji")));
                }
            }
            "new" => {
                let id = self.id("nueva");
                let title: String = text("text").chars().take(48).collect();
                let project = text("project").parse::<usize>().ok().and_then(|place| self.state.projects.get(place)).map(|project| project.name.clone()).unwrap_or_default();
                let mut opened = talk(&id, &title, &project, Status::Working, "Pensando", 0);
                if let Some(chosen) = setup().families.iter().find(|family| family.id == text("client")) {
                    opened.model = chosen.models.iter().find(|model| model.id == text("model")).map_or(chosen.name.clone(), |model| model.name.clone());
                    opened.engine = engine(&chosen.id, &text("model"), &text("effort"));
                } else if text("client") == "auto" {
                    opened.engine = Engine::default();
                }
                self.state.talks.insert(0, opened);
                self.pages.push(Page { id: id.clone(), ..Page::default() });
                self.say(&id, &text("text"), "Empiezo por mirar cómo está ahora y te cuento lo que encuentre.");
                return Ok(json!({"talk": id}));
            }
            "changes" => {
                let talk = text("talk");
                let files = match talk.as_str() {
                    "tienda" => changed(),
                    "informe" => vec![Changed { path: "noviembre.md".into(), added: 210, removed: 0, kind: "A".into() }],
                    _ => return Err("Esos cambios ya no están.".into()),
                };
                return Ok(json!(Files { files, more: 0, undone: false }));
            }
            "diff" => return Ok(json!(diff(&text("path"), ask["whole"] == true))),
            "work" => return Ok(json!(work(&text("talk")))),
            "file" => return Ok(json!({"data": STANDARD.encode("# Resumen de noviembre\n\nLas ventas subieron un 8 % frente a octubre.\n")})),
            "picture" => {
                if text("talk") != "tienda" || text("item") != "t2" { return Err("Esa imagen ya no está en el ordenador.".into()); }
                return Ok(json!({"data": STANDARD.encode(gif())}));
            }
            "sight" => {
                let (wide, high) = SIGHTS[text("id").parse::<usize>().unwrap_or(0) % SIGHTS.len()];
                return Ok(json!({"data": STANDARD.encode(drawn(wide, high, 1))}));
            }
            "site" => return Ok(json!({"data": if text("site") == "webaim.org" { "" } else { ICON }})),
            "setup" => return Ok(json!(setup())),
            "skills" => return Ok(json!({"skills": SKILLS.map(|(name, detail)| Skill { name: name.into(), detail: detail.into() })})),
            "files" => {
                let query = text("query").to_lowercase();
                let inside = !text("project").is_empty() || self.state.talks.iter().any(|known| known.id == text("talk") && !known.project.is_empty());
                return Ok(json!({"files": FILES.iter().filter(|file| inside && file.to_lowercase().contains(&query)).collect::<Vec<_>>()}));
            }
            "sheet" => return self.sheets.iter().find(|sheet| sheet.id == text("id")).map(|sheet| json!(sheet)).ok_or("Ese agente ya no está.".into()),
            "save" => return self.save(serde_json::from_value(ask["agent"].clone()).map_err(|_| "No entendí el agente.")?),
            "erase" => {
                let talk = text("talk");
                // Its copy has work that is nowhere else, to see how it is asked twice.
                if talk == "informe" && ask["force"] != true { return Ok(json!({"kept": 1})); }
                if !self.state.talks.iter().any(|known| known.id == talk) { return Err("Esa conversación ya no está.".into()); }
                self.erase(|known| known.id == talk);
                return Ok(json!({"kept": 0}));
            }
            "rename" => self.state.talks.iter_mut().find(|known| known.id == text("talk")).ok_or("Esa conversación ya no está.")?.title = text("title"),
            "close" => self.state.talks.iter_mut().find(|known| known.id == text("talk")).ok_or("Esa conversación ya no está.")?.done = ask["done"] == true,
            "unlink" => {
                let name = text("name");
                if ask["erase"] == true {
                    if self.state.talks.iter().any(|known| known.project == name && matches!(known.status, Status::Working | Status::Needs)) { return Err("Ese proyecto tiene tareas en marcha. Páralas o espera.".into()); }
                    if name == "informes" && ask["force"] != true { return Ok(json!({"kept": 1})); }
                    self.erase(|known| known.project == name);
                }
                self.state.projects.retain(|known| known.name != name);
                for (place, project) in self.state.projects.iter_mut().enumerate() { project.id = place.to_string(); }
                return Ok(json!({"kept": 0}));
            }
            "remove" => {
                let place = self.sheets.iter().position(|sheet| sheet.id == text("id")).ok_or("Ese agente ya no está.")?;
                let gone = self.sheets.remove(place).id;
                self.state.agents.retain(|known| known.id != gone);
                self.state.approvals.retain(|known| known.talk != gone);
                self.pages.retain(|page| page.id != gone);
            }
            "stop" => {
                self.writing.retain(|(talk, _)| *talk != text("talk"));
                self.set(&text("talk"), Status::Idle, "Parado desde el teléfono");
            }
            "answer" => {
                let place = self.state.approvals.iter().position(|known| known.id == text("approval")).ok_or("Eso ya no espera respuesta.")?;
                let answered = self.state.approvals.remove(place);
                let yes = ask["yes"] == true;
                if !answered.questions.is_empty() {
                    let choice = ask["choices"][0][0].as_str().unwrap_or("").to_string();
                    self.write(&answered.talk, &if yes { format!("De acuerdo: {}. Muevo las fotos y te enseño las carpetas.", choice.to_lowercase()) } else { "Lo dejo como está.".into() });
                } else if self.state.approvals.iter().any(|known| known.talk == answered.talk) {
                    self.set(&answered.talk, Status::Needs, "Pasó las 18 pruebas. Quiere subir los cambios");
                } else {
                    self.write(&answered.talk, if yes { "Las 18 pruebas pasan." } else { "No lo ejecuto." });
                }
            }
            _ => return Err("No sé hacer eso.".into()),
        }
        Ok(Value::Null)
    }
    fn save(&mut self, mut sheet: Sheet) -> Result<Value, String> {
        sheet.name = sheet.name.trim().replace(' ', "");
        if sheet.name.is_empty() {
            return Err("Ponle un nombre.".into());
        }
        if self.sheets.iter().any(|known| known.id != sheet.id && known.name.to_lowercase() == sheet.name.to_lowercase()) {
            return Err(format!("Ya hay un agente que se llama {}.", sheet.name));
        }
        let new = sheet.id.is_empty();
        if new {
            sheet.id = format!("{AGENT}{}", sheet.name.to_lowercase());
            (sheet.tone, sheet.colors) = (3, vec![0xe6dbff, 0x9f78fa, 0x8335f0, 0xc157ff, 0xf0a3ff, 0x5e4dd6, 0xf1ccff]);
        }
        let projects = &self.state.projects;
        sheet.folder_name = sheet.folder.parse::<usize>().ok().and_then(|place| projects.get(place)).map(|project| project.name.clone()).unwrap_or_default();
        let model = setup().families.iter().flat_map(|family| family.models.clone()).find(|model| model.id == sheet.model).map_or("Automático".into(), |model| model.name);
        let mut shown = agent(&sheet.name, sheet.tone, ANA, &sheet.role, &model, Status::Idle, "Sin conversación todavía", 0);
        (shown.id, shown.colors) = (sheet.id.clone(), sheet.colors.clone());
        match self.state.agents.iter_mut().find(|known| known.id == sheet.id) {
            Some(known) => (known.name, known.role, known.model) = (shown.name, shown.role, shown.model),
            None => {
                self.state.agents.push(shown);
                self.pages.push(Page { id: sheet.id.clone(), ..Page::default() });
            }
        }
        let id = sheet.id.clone();
        match self.sheets.iter_mut().find(|known| known.id == id) {
            Some(known) => *known = sheet,
            None => self.sheets.push(sheet),
        }
        Ok(json!({"agent": id}))
    }
    /// One that looks at a capture after another, says something and begins again: to see each one arrive, grow small and stay.
    fn look(&mut self) {
        const EACH: u32 = 32;
        self.looked += 1;
        let (turn, beat) = (self.looked / (EACH * 7), self.looked % (EACH * 7));
        let id = format!("vivo-mira{turn}");
        let Some(page) = self.pages.iter_mut().find(|page| page.id == "web") else { return };
        if beat == 1 { page.items.push(item(&id, false, "")); }
        let Some(live) = page.items.iter_mut().find(|known| known.id == id) else { return };
        if beat % EACH == 1 && beat / EACH < 5 {
            let n = (beat / EACH) as usize;
            live.steps.push(format!("Miró la portada {}", n + 1));
            live.sights.push(Sight { id: (turn as usize * 5 + n).to_string(), ..sight(n, n as u32) });
        }
        if beat == EACH * 5 + EACH / 2 {
            live.id = format!("mira{turn}");
            live.text = "La portada ya se lee bien en oscuro.".into();
        }
        let done = beat > EACH * 5 + EACH / 2;
        self.set("web", if done { Status::Ready } else { Status::Working }, if done { "Listo para revisar" } else { "Mirando la portada" });
    }
    /// With `BRUH_STEPS=1`, one that says something, works, says something else and begins again: to see its steps go up, what they
    /// see and where they look, and how each stretch folds.
    fn stride(&mut self) {
        const EACH: u32 = 14;
        self.looked += 1;
        let script = script();
        let long = script.len() as u32 * EACH + 90;
        let (turn, beat) = (self.looked / long, self.looked % long);
        let Some(page) = self.pages.iter_mut().find(|page| page.id == "web") else { return };
        let (at, id) = ((beat / EACH) as usize, format!("vivo-pasos{turn}"));
        if at < script.len() {
            if beat % EACH != 0 && !page.items.is_empty() { return; }
            let mut live = item(&id, false, "");
            live.at = now() - u64::from(beat) / 12;
            (live.parts, live.sights) = played(&script[..=at], true, live.at);
            live.steps = live.parts.iter().flat_map(|p| &p.strides).map(|s| s.name.clone()).collect();
            page.items.retain(|known| known.id != id);
            page.items.push(live);
            page.rest = Some(String::new());
            self.set("web", Status::Working, "Pensando");
        } else if let Some(live) = page.items.iter_mut().find(|known| known.id == id) {
            live.id = format!("pasos{turn}");
            (live.parts, live.sights) = played(&script, false, live.at);
            live.text = "La portada ya se lee bien en oscuro: el logo no cambia y el contraste del texto sube a **7,2 : 1**.".into();
            page.rest = None;
            self.set("web", Status::Ready, "Listo para revisar");
        }
    }
    /// A few more letters of each answer.
    fn step(&mut self) {
        if std::env::var_os("BRUH_SIGHTS").is_some() { self.look(); }
        if std::env::var_os("BRUH_STEPS").is_some() { self.stride(); }
        let end = std::env::var("BRUH_END").ok().and_then(|n| n.parse::<i64>().ok());
        if let (Some(end), Some(round)) = (end, self.state.round.as_mut().filter(|round| round.over <= 0)) {
            if now() as i64 >= round.began as i64 + 243 + end {
                round.over = now();
                for job in &mut round.jobs { (job.status, job.share) = (Status::Ready, None); }
                if let Some(run) = self.state.runs.first_mut().filter(|r| r.working) {
                    run.working = false;
                    run.at = now() as f64;
                    self.state.agents[0].status = Status::Idle;
                    self.state.agents[0].at = now();
                }
                self.set("web", Status::Ready, "Listo para revisar");
            }
        }
        for (talk, id, left) in std::mem::take(&mut self.apart) {
            let Some(quick) = self.pages.iter_mut().find(|page| page.id == talk).and_then(|page| page.quick.iter_mut().find(|known| known.id == id)) else { continue };
            let piece: String = left.chars().take(4).collect();
            quick.answer.push_str(&piece);
            let rest = left[piece.len()..].to_string();
            quick.pending = !rest.is_empty();
            if quick.pending { self.apart.push((talk, id, rest)); }
        }
        for (talk, left) in std::mem::take(&mut self.writing) {
            let piece: String = left.chars().take(if left.len() > 600 { 12 } else { 4 }).collect();
            let rest = left[piece.len()..].to_string();
            let id = self.id("r");
            if let Some(page) = self.pages.iter_mut().find(|page| page.id == talk) {
                page.draft.push_str(&piece);
                if rest.is_empty() {
                    let text = std::mem::take(&mut page.draft);
                    let mut said = item(&id, false, &text);
                    // What was asked apart meanwhile stays with the answer.
                    said.quick = std::mem::take(&mut page.quick).into_iter().filter(|known| !known.pending).collect();
                    if let Some(agent) = self.state.agents.iter().find(|known| known.id == talk) {
                        (said.agent, said.model) = (agent.name.clone(), agent.model.clone());
                    }
                    page.items.push(said);
                }
            }
            if rest.is_empty() {
                self.set(&talk, Status::Ready, "Listo para revisar");
            } else {
                self.set(&talk, Status::Working, "Escribiendo la respuesta");
                self.writing.push((talk, rest));
            }
        }
    }
}

impl Desk for Made {
    fn answer(&self, ask: Value) -> Result<Value, String> {
        let done = self.0.lock().unwrap().act(&ask);
        if !matches!(ask["op"].as_str(), Some("state" | "page")) {
            println!("{ask} → {done:?}");
        }
        done
    }
    fn devices(&self, devices: &[bruh_link::Device]) {
        println!("teléfonos: {:?}", devices.iter().map(|device| &device.name).collect::<Vec<_>>());
    }
}

fn draw(qr: &Qr) {
    let at = |x: isize, y: isize| x >= 0 && y >= 0 && (x as usize) < qr.side && (y as usize) < qr.side && qr.at(x as usize, y as usize);
    let side = qr.side as isize;
    for y in (-2..side + 2).step_by(2) {
        let row: String = (-2..side + 2).map(|x| match (at(x, y), at(x, y + 1)) { (true, true) => ' ', (true, false) => '▄', (false, true) => '▀', _ => '█' }).collect();
        println!("{row}");
    }
}

fn main() -> Result<(), String> {
    let desk = Arc::new(Made(Mutex::new(Room::new())));
    let port = std::env::var("BRUH_PORT").ok().and_then(|port| port.parse().ok()).unwrap_or(38427);
    let options = Options { name: "Mac de prueba".into(), port, address: Some("127.0.0.1".into()), relay: None };
    let host = Host::start(Identity::new()?, vec![], options, desk.clone())?;
    let mut paired = usize::MAX;
    let mut until = 0;
    loop {
        // Another code whenever the last one is used or runs out.
        if host.devices().len() != paired || until <= now() {
            paired = host.devices().len();
            // The user of this one lets every phone approve, which on the real computer takes a click.
            for phone in host.devices() {
                host.limit(&phone.id, |phone| phone.access = Access::All)?;
            }
            let invitation = host.invite()?;
            until = invitation.until;
            draw(&invitation.qr);
            println!("{}", invitation.code);
            if let Some(path) = std::env::args().nth(1) {
                std::fs::write(path, &invitation.code).map_err(|why| why.to_string())?;
            }
        }
        let (list, open) = host.watching();
        let mut room = desk.0.lock().unwrap();
        room.step();
        let state = room.state.clone();
        let pages: Vec<Page> = room.pages.iter().filter(|page| open.contains(&page.id)).cloned().collect();
        drop(room);
        if list {
            host.push(Update::State(state));
        }
        for page in pages {
            host.push(Update::Page(page));
        }
        std::thread::sleep(Duration::from_millis(80));
    }
}
