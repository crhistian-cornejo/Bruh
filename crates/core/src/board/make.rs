//! Pictures and clips: who can make them, what a model is asked to write out of a few words, and the order for the one that makes it.
use super::{Board, Kind, Piece, Role};
use crate::model::Client;
use regex::Regex;

/// Who makes pictures, and who makes video. The maker is the tool inside each program, not the model that talks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Maker { By(Client), /// Its own page, through the connector of the user.
    Flow }
pub const PAINTERS: [Maker; 4] = [Maker::By(Client::Codex), Maker::By(Client::Antigravity), Maker::By(Client::Grok), Maker::Flow];
pub const FILMERS: [Maker; 2] = [Maker::By(Client::Grok), Maker::Flow];
/// How a piece made by Flow says it, where the others have their client.
pub const FLOW: &str = "flow";
impl Maker {
    pub fn name(self) -> &'static str { match self { Maker::By(client) => maker(client), Maker::Flow => "Google Flow" } }
    pub fn most(self, kind: Kind) -> usize { match self { Maker::By(client) => most(client, kind), Maker::Flow => 3 } }
}
pub fn makers(kind: Kind) -> &'static [Maker] { if kind == Kind::Video { &FILMERS } else { &PAINTERS } }
/// The program chooses the version by itself and does not tell it, so none is claimed.
pub fn maker(client: Client) -> &'static str { match client { Client::Codex => "GPT Image", Client::Antigravity => "Nano Banana", Client::Grok => "Grok Imagine", _ => "" } }
/// How many pictures it can look at in one request.
pub fn most(client: Client, kind: Kind) -> usize { match (client, kind) { (Client::Antigravity, _) => 3, (Client::Grok, Kind::Video) => 14, _ => 5 } }

/// Something connected that a picture or a clip is made with.
#[derive(Clone, PartialEq, Debug)]
pub struct Cast { pub piece: String, pub name: String, pub kind: Kind, pub role: Role, /// Its picture, in the folder of the canvas; of a clip, the clip.
    pub file: String,
    /// Of a clip, what it was asked to be, so the one that goes on from it keeps its look.
    pub told: String }
/// The name as it is written after an «@»: short, without what would end it, and different from the others.
fn tag(name: &str, taken: &[Cast]) -> String {
    let base = name.trim().trim_matches(|c: char| c.is_ascii_punctuation()).trim();
    let base = if base.is_empty() { "imagen" } else { base };
    let mut out = base.to_owned();
    let mut n = 2;
    while taken.iter().any(|c| c.name.eq_ignore_ascii_case(&out)) { out = format!("{base} {n}"); n += 1; }
    out
}
/// Who takes part, in the order they were connected, with what each one is for.
pub fn cast(board: &Board, id: &str) -> Vec<Cast> {
    let video = board.piece(id).is_some_and(|p| p.kind == Kind::Video);
    let mut all: Vec<Cast> = vec![];
    for w in board.links.iter().filter(|w| w.to == id) {
        let Some(p) = board.piece(&w.from).filter(|p| matches!(p.kind, Kind::Image | Kind::Character | Kind::Video)) else { continue };
        let name = tag(&p.name, &all);
        all.push(Cast { piece: p.id.clone(), name, kind: p.kind, role: if video { w.role } else { Role::Look }, file: p.file.clone().unwrap_or_default(),
            told: if p.kind == Kind::Video { if p.detail.trim().is_empty() { p.prompt.trim().into() } else { p.detail.trim().into() } } else { String::new() } });
    }
    if !video { return all; }
    // What the user said comes first; the rest fills what is left. With characters, a picture is where it happens.
    let people = all.iter().any(|c| c.kind == Kind::Character);
    for role in [Role::First, Role::Last] {
        let mut seen = false;
        for c in all.iter_mut().filter(|c| c.role == role) { if seen { c.role = Role::Auto; } seen = true; }
    }
    for i in 0..all.len() {
        if all[i].role != Role::Auto { continue; }
        let free = |role| !all.iter().any(|c| c.role == role);
        all[i].role = match all[i].kind {
            Kind::Character => Role::Look,
            Kind::Image if people => Role::Look,
            _ if free(Role::First) && !(all[i].kind == Kind::Image && all.iter().any(|c| c.kind == Kind::Video)) => Role::First,
            _ if free(Role::Last) => Role::Last,
            _ => Role::Look,
        };
    }
    all
}
/// What a clip begins with and who is in it, in a line.
pub fn start(cast: &[Cast]) -> String {
    let of = |role| cast.iter().find(|c| c.role == role).map(|c| c.name.as_str());
    let looks: Vec<&str> = cast.iter().filter(|c| c.role == Role::Look).map(|c| c.name.as_str()).collect();
    let with = match looks.as_slice() { [] => String::new(), [a] => tf!("Con «{a}»", a = a), [a, b] => tf!("Con «{a}» y «{b}»", a = a, b = b), all => tf!("Con «{a}» y {n} más", a = all[0], n = all.len() - 1) };
    let way = match (of(Role::First), of(Role::Last)) {
        (Some(a), Some(b)) => tf!("De «{a}» a «{b}»", a = a, b = b),
        (Some(a), None) if cast.iter().any(|c| c.role == Role::First && c.kind == Kind::Video) => tf!("Sigue a «{name}»", name = a),
        (Some(a), None) => tf!("Empieza en «{name}»", name = a),
        (None, Some(b)) => tf!("Termina en «{name}»", name = b),
        (None, None) => String::new(),
    };
    match (with.is_empty(), way.is_empty()) { (true, true) => t!("Vídeo nuevo").into(), (true, false) => way, (false, true) => with, _ => format!("{with} · {way}") }
}

/// The words of the user, with those of the notes connected.
pub fn said(piece: &Piece, notes: &[String]) -> String { std::iter::once(&piece.prompt).chain(notes).map(|t| t.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n") }
fn is(kind: Kind, role: Role) -> &'static str {
    match (role, kind) {
        (Role::First, Kind::Video) => "el vídeo empieza donde este termina", (Role::Last, Kind::Video) => "el vídeo termina donde este empieza",
        (Role::First, _) => "primer fotograma exacto", (Role::Last, _) => "último fotograma exacto",
        (_, Kind::Character) => "personaje", _ => "referencia de lugar, objeto o estilo",
    }
}
/// What is asked of the model that writes: the whole prompt, out of the few words of the user and of what is connected.
pub fn brief(piece: &Piece, notes: &[String], cast: &[Cast]) -> String {
    let what = match piece.kind { Kind::Video => format!("un vídeo de {} segundos", piece.seconds), Kind::Character => "una hoja de personaje".into(), _ => "una imagen".into() };
    let mut text = format!("Eres director de arte. A partir de un pedido corto, escribe el prompt detallado con el que otro modelo creará {what} en proporción {}.\n\nPedido:\n", piece.ratio);
    let want = said(piece, notes);
    text += if want.is_empty() { "El usuario no escribió nada: elige tú una escena breve que tenga sentido con lo conectado." } else { &want };
    if !cast.is_empty() {
        text += "\n\nConectado, y adjunto en este orden cuando es una imagen:";
        for (i, c) in cast.iter().enumerate() { text += &format!("\n{}. @{}: {}", i + 1, c.name, is(c.kind, c.role)); }
    }
    text += "\n\nReglas:\n- Responde solo con el prompt, en el idioma del pedido, sin título, comillas ni explicaciones.\n- Respeta todo lo que dijo el usuario. Completa solo lo que falta y no añadas marcas, textos ni personas que no pidió.";
    if !cast.is_empty() { text += "\n- Nombra a cada uno siempre con su @nombre exacto. No describas su cara ni su ropa: salen de su imagen."; }
    for c in cast.iter().filter(|c| c.kind == Kind::Video && c.role != Role::Look) {
        let after = c.role == Role::First;
        text += &format!("\n- Es {} de @{}, no otra escena: mantén el mismo estilo visual, paleta, luz, lugar, hora, personajes con su aspecto, tipo de cámara y tono de sonido. {}", if after { "la continuación" } else { "lo que pasa justo antes" }, c.name,
            if after { "La primera toma sigue sin corte la acción donde quedó, y no repite lo que ya se vio." } else { "La última toma llega sin corte a donde aquel empieza." });
        if !c.told.is_empty() { text += &format!(" Así se pidió aquel vídeo, solo como referencia:\n«{}»", c.told.chars().take(1500).collect::<String>()); }
    }
    let people = cast.iter().filter(|c| c.kind == Kind::Character).count();
    if people > 1 { text += &format!("\n- Son exactamente {people} personajes, cada uno una sola vez. Di quién está a la izquierda y quién a la derecha, y su altura relativa, para que no se mezclen."); }
    text += match piece.kind {
        Kind::Video => "\n- Divide el tiempo en una a tres tomas con sus segundos, que sumen la duración. Una acción clara por toma, con plano, movimiento de cámara, luz y sonido ambiente.\n- Diálogo solo si se pidió: la frase entre comillas y quién la dice.\n- De 80 a 160 palabras.",
        Kind::Character => "\n- Concreta edad, complexión, rostro, pelo, ropa, colores y estilo de dibujo. Lo de las vistas ya se le dice aparte.\n- De 50 a 110 palabras.",
        _ => "\n- Concreta sujeto, composición, plano, luz, color, materiales, fondo y estilo.\n- De 50 a 120 palabras.",
    };
    text
}
/// What tells one request from another: while it is the same, the prompt already written for it is good.
pub fn key(piece: &Piece, notes: &[String], cast: &[Cast]) -> String {
    // FNV, which stays the same from one version of the app to the next.
    format!("{:016x}", brief(piece, notes, cast).bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)))
}
/// The prompt alone, without what some models put around it.
pub fn clean(answer: &str) -> String {
    let fence = Regex::new(r"(?s)^```[a-zA-Z]*\s*\n(.*?)\n?```$").unwrap();
    let text = answer.trim();
    let text = fence.captures(text).map_or(text.to_owned(), |c| c[1].trim().to_owned());
    let text = Regex::new(r"(?i)^\**prompt\**\s*:\s*\**\s*").unwrap().replace(&text, "").into_owned();
    let pairs = [('"', '"'), ('«', '»'), ('“', '”')];
    let text = pairs.iter().find_map(|(a, b)| text.strip_prefix(*a)?.strip_suffix(*b).filter(|t| !t.contains(*a))).unwrap_or(&text);
    text.trim().chars().take(4000).collect()
}
/// Each «@name» with the picture it stands for beside it. The longest first, so one name inside another is not taken for it.
fn mentioned(text: &str, cast: &[Cast], of: impl Fn(usize) -> Option<String>) -> String {
    let mut order: Vec<usize> = (0..cast.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(cast[*i].name.chars().count()));
    let mut text = text.to_owned();
    for i in &order { if of(*i).is_some() { text = Regex::new(&format!("(?i)@{}", regex::escape(&cast[*i].name))).unwrap().replace_all(&text, format!("\u{1}{i}\u{2}")).into_owned(); } }
    for i in order { if let Some(mark) = of(i) { text = text.replace(&format!("\u{1}{i}\u{2}"), &format!("{} ({mark})", cast[i].name)); } }
    text
}
/// The file of each picture, ready to be handed over, beside who it is. `extra` are the ones attached in the box.
pub struct Hands<'a> { pub cast: &'a [(Cast, String)], pub extra: &'a [String] }

const SHEET: &str = "\nHoja de personaje: el mismo personaje de cuerpo entero de frente, de perfil y de espaldas, y un primer plano del rostro, con la misma ropa, proporciones y colores en todas las vistas. Fondo liso y luz pareja, sin texto.";
/// The same for Flow, which takes each thing in its place instead of an order in words. It takes frames or references, not both,
/// and nothing is left out without saying it.
pub fn scene(piece: &Piece, text: &str, with: &Hands) -> crate::Done<crate::flow::Scene> {
    let video = piece.kind == Kind::Video;
    let cast: Vec<Cast> = with.cast.iter().map(|c| c.0.clone()).collect();
    let at = |role| with.cast.iter().find(|c| video && c.0.role == role).map(|c| c.1.clone());
    let (first, last) = (at(Role::First), at(Role::Last));
    let looks: Vec<usize> = (0..cast.len()).filter(|i| !video || cast[*i].role == Role::Look).collect();
    let files: Vec<String> = looks.iter().map(|i| with.cast[*i].1.clone()).chain(with.extra.iter().cloned()).collect();
    if first.is_none() && last.is_some() { return Err(t!("Flow necesita también el primer fotograma. Conéctalo o quita el último.").into()); }
    if first.is_some() && !files.is_empty() { return Err(t!("Flow usa fotogramas o referencias, no las dos cosas. Desconecta unas u otras.").into()); }
    let mut prompt = mentioned(text, &cast, |i| looks.iter().position(|l| *l == i).map(|n| format!("imagen {}", n + 1)));
    if piece.kind == Kind::Character { prompt += SHEET; }
    Ok(crate::flow::Scene { video, prompt, ratio: piece.ratio.clone(), seconds: piece.seconds as u32, quality: piece.quality.clone(), first, last, looks: files })
}
/// The order for the one that makes it. `text` is the whole prompt.
pub fn order(client: Client, piece: &Piece, text: &str, with: &Hands) -> String {
    let cast: Vec<Cast> = with.cast.iter().map(|c| c.0.clone()).collect();
    if piece.kind == Kind::Video { return clip(piece, text, &cast, with); }
    let mut text = mentioned(text, &cast, |i| Some(format!("imagen {}", i + 1)));
    if piece.kind == Kind::Character { text += SHEET; }
    let files: Vec<&String> = with.cast.iter().map(|c| &c.1).chain(with.extra).collect();
    let mut head = format!("Genera una sola imagen con tu herramienta de imágenes, en proporción {}, y enlázala en tu respuesta con su ruta absoluta entre paréntesis. No escribas código ni hagas nada más.", piece.ratio);
    if !files.is_empty() {
        head += "\nPásale a la herramienta estas imágenes de referencia, en este orden, y mantén sus rostros, ropa, productos y colores:";
        for (i, f) in files.iter().enumerate() { head += &format!("\n{}. {f}", i + 1); }
        if client == Client::Grok { head += "\nUsa image_edit."; }
    }
    // Its pictures are made by a helper that works on its own: ending the turn before it is losing the picture.
    if client == Client::Antigravity { head += "\nSi la crea un subagente, espera a que termine. No acabes tu turno ni respondas hasta que el archivo exista. Compruébalo cada 10 segundos: ningún temporizador más largo."; }
    format!("{head}\n\nPrompt, tal cual:\n{text}")
}
fn clip(piece: &Piece, text: &str, cast: &[Cast], with: &Hands) -> String {
    let at = |role| with.cast.iter().find(|c| c.0.role == role).map(|c| c.1.as_str());
    let (first, last) = (at(Role::First), at(Role::Last));
    let looks: Vec<usize> = (0..cast.len()).filter(|i| cast[*i].role == Role::Look).collect();
    let files: Vec<&str> = looks.iter().map(|i| with.cast[*i].1.as_str()).chain(with.extra.iter().map(String::as_str)).collect();
    // With nothing to start from, it draws its own first frame.
    let alone = first.is_none() && last.is_none() && files.is_empty();
    // The tool counts the first frame before the references.
    let shift = usize::from(first.is_some());
    let text = mentioned(text, cast, |i| looks.iter().position(|l| *l == i).map(|n| format!("<IMAGE_{}>", n + shift)));
    let size = if matches!(piece.quality.as_deref(), Some("360p" | "480p")) { "480p" } else { "720p" };
    let mut head = "Crea un solo vídeo con tu herramienta reference_to_video y enlázalo en tu respuesta con su ruta absoluta entre paréntesis. No escribas código, no crees más de un vídeo ni hagas nada más.".to_owned();
    if alone { head += &format!("\nPrimero crea con image_gen el primer fotograma, en proporción {}, y pásalo como first_frame.", piece.ratio); }
    head += &format!("\naspect_ratio: {}\nduration: {}\nresolution_name: {size}", piece.ratio, piece.seconds);
    if let Some(f) = first { head += &format!("\nfirst_frame: {f}"); }
    if let Some(f) = last { head += &format!("\nlast_frame: {f}"); }
    if !files.is_empty() { head += "\nimages, en este orden:"; for f in files { head += &format!("\n- {f}"); } }
    format!("{head}\n\nprompt, tal cual:\n{text}")
}

/// Grok refuses to make video while its private mode is on.
pub fn private(answer: &str) -> bool { let a = answer.to_lowercase(); a.contains("zero data retention") || a.contains("(zdr)") }
/// The files a finished answer speaks of, linked or only written, the last one last. Some folders have a «%2F» of their own, so
/// each is given as it came and as an address would be read.
pub fn found(answer: &str, video: bool) -> Vec<String> {
    let ends = if video { "mp4|mov|webm|m4v" } else { "png|jpe?g|webp|gif" };
    let path = Regex::new(&format!(r#"(?i)(?:/|[A-Za-z]:[\\/])[^\n`"'<>()\[\]|]*?\.(?:{ends})\b"#)).unwrap();
    // Without the scheme: the «e:/» of «file:/» is not a disk. In Windows the address has one more bar before the letter.
    let bare = Regex::new(r"(?i)file:/{2}(?:/([a-z]:))?").unwrap().replace_all(answer, "$1").into_owned();
    path.find_iter(&bare).flat_map(|m| {
        let raw = m.as_str().to_owned();
        let read = raw.replace("%20", " ");
        if read == raw { vec![raw] } else { vec![raw, read] }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::{super::Wire, *};
    fn scene(kinds: &[(Kind, &str)]) -> (Board, String) {
        let mut b = Board::default();
        for (i, (kind, name)) in kinds.iter().enumerate() { let mut p = Piece::new(*kind, name, 0.0, 0.0, 10.0, 10.0); (p.id, p.file) = (i.to_string(), Some(format!("{i}.png"))); b.pieces.push(p); }
        let mut v = Piece::new(Kind::Video, "Vídeo", 0.0, 0.0, 10.0, 10.0);
        (v.id, v.ratio, v.prompt) = ("v".into(), "16:9".into(), "se encuentran".into());
        b.pieces.push(v);
        for i in 0..kinds.len() { b.links.push(Wire::of(&i.to_string(), "v")); }
        (b, "v".into())
    }
    fn hands(cast: &[Cast]) -> Vec<(Cast, String)> { cast.iter().map(|c| (c.clone(), format!("/c/{}", c.file))).collect() }
    #[test]
    fn two_characters_share_a_clip_and_a_picture_with_them_is_the_place() {
        let (b, v) = scene(&[(Kind::Character, "Kai,"), (Kind::Character, "Kai"), (Kind::Image, "Azotea")]);
        let cast = cast(&b, &v);
        assert_eq!(cast.iter().map(|c| (c.name.as_str(), c.role)).collect::<Vec<_>>(), [("Kai", Role::Look), ("Kai 2", Role::Look), ("Azotea", Role::Look)]);
        assert_eq!(start(&cast), "Con «Kai» y 2 más");
        let ask = brief(b.piece(&v).unwrap(), &[], &cast);
        assert!(ask.contains("se encuentran") && ask.contains("1. @Kai: personaje") && ask.contains("exactamente 2 personajes") && ask.contains("6 segundos"), "{ask}");
        let given = hands(&cast);
        let said = order(Client::Grok, b.piece(&v).unwrap(), "@Kai mira a @Kai 2 en @Azotea", &Hands { cast: &given, extra: &[] });
        let flow = super::scene(b.piece(&v).unwrap(), "@Kai mira a @Kai 2", &Hands { cast: &given, extra: &[] }).unwrap();
        assert_eq!((flow.prompt.as_str(), flow.looks.len(), flow.first), ("Kai (imagen 1) mira a Kai 2 (imagen 2)", 3, None));
        assert!(said.ends_with("Kai (<IMAGE_0>) mira a Kai 2 (<IMAGE_1>) en Azotea (<IMAGE_2>)") && said.contains("- /c/0.png\n- /c/1.png\n- /c/2.png") && !said.contains("first_frame"), "{said}");
    }
    #[test]
    fn pictures_alone_are_the_first_and_the_last_and_the_user_can_say_otherwise() {
        let (mut b, v) = scene(&[(Kind::Image, "A"), (Kind::Image, "B"), (Kind::Image, "C")]);
        assert_eq!(cast(&b, &v).iter().map(|c| c.role).collect::<Vec<_>>(), [Role::First, Role::Last, Role::Look]);
        b.links[2].role = Role::First;
        assert_eq!(cast(&b, &v).iter().map(|c| c.role).collect::<Vec<_>>(), [Role::Last, Role::Look, Role::First]);
        assert_eq!(start(&cast(&b, &v)), "Con «B» · De «C» a «A»");
        let given = hands(&cast(&b, &v));
        let said = order(Client::Grok, b.piece(&v).unwrap(), "como @B", &Hands { cast: &given, extra: &[] });
        // The first frame takes the number zero.
        assert!(said.ends_with("como B (<IMAGE_1>)") && said.contains("first_frame: /c/2.png\nlast_frame: /c/0.png"), "{said}");
        // Flow takes frames or references, and says so before anything is spent.
        assert!(super::scene(b.piece(&v).unwrap(), "x", &Hands { cast: &given, extra: &[] }).unwrap_err().contains("no las dos"));
        let (b, v) = scene(&[(Kind::Image, "Fin"), (Kind::Video, "Clip")]);
        assert_eq!((start(&cast(&b, &v)), start(&[])), ("De «Clip» a «Fin»".into(), "Vídeo nuevo".into()));
        let said = order(Client::Grok, b.piece(&v).unwrap(), "un faro", &Hands { cast: &[], extra: &[] });
        assert!(said.contains("Primero crea con image_gen") && said.contains("resolution_name: 720p"));
    }
    #[test]
    fn the_prompt_and_the_file_are_taken_out_of_what_was_answered() {
        assert_eq!((clean("```text\nUn faro.\n```"), clean("**Prompt:** Un faro."), clean("«Un faro.»"), clean("Un «faro» y «mar»")), ("Un faro.".into(), "Un faro.".into(), "Un faro.".into(), "Un «faro» y «mar»".into()));
        assert_eq!(found("Listo: [a](file:///U/x/a%20b.jpg)", false), ["/U/x/a%20b.jpg", "/U/x/a b.jpg"]);
        assert_eq!(found("- `/U/.grok/%2Fprivate%2Fp/images/z.jpg`\nNo /U/v.mp4", false), ["/U/.grok/%2Fprivate%2Fp/images/z.jpg"]);
        assert_eq!(found(r"en C:\Users\Ana Paz\v.mp4.", true), [r"C:\Users\Ana Paz\v.mp4"]);
        assert_eq!(found("[v](file:///C:/a/v.mp4)", true), ["C:/a/v.mp4"]);
        assert!(found("no pude", true).is_empty());
    }
}
