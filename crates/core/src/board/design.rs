//! What is asked of a model to draw a design, and how its answer becomes a page (`Design.swift`, word for word).
use super::{Kind, Piece, store::SCHEME};
use crate::process;
use regex::Regex;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Format { Page, Phone, Component }
impl Format {
    pub const ALL: [Format; 3] = [Format::Page, Format::Phone, Format::Component];
    pub fn name(self) -> &'static str { match self { Format::Page => t!("Página"), Format::Phone => t!("Móvil"), Format::Component => t!("Componente") } }
    pub fn size(self) -> (f64, f64) { match self { Format::Page => (1280.0, 800.0), Format::Phone => (390.0, 844.0), Format::Component => (480.0, 320.0) } }
    pub fn symbol(self) -> &'static str { match self { Format::Page => "macwindow", Format::Phone => "iphone", Format::Component => "square.on.square.dashed" } }
    pub fn of(width: f64) -> Format { if width >= 600.0 { Format::Page } else if width > 340.0 && width < 460.0 { Format::Phone } else { Format::Component } }
}

fn lower(text: &str) -> String { text.to_ascii_lowercase() }
/// What is inside a fence of code, when there is one. `close` is how it ends.
fn fenced<'a>(answer: &'a str, close: &str) -> &'a str {
    let open = Regex::new(r"```[a-zA-Z]*[ \t]*\n").unwrap();
    let Some(m) = open.find(answer) else { return answer };
    let rest = &answer[m.end()..];
    rest.rfind(close).map_or(rest, |end| &rest[..end])
}
/// The part of the answer that is the page, also while it is still being written.
pub fn page(answer: &str, whole: bool) -> Option<String> {
    let text = fenced(answer, "\n```");
    let low = lower(text);
    let start = low.find("<!doctype html").or_else(|| low.find("<html"))?;
    let (text, low) = (&text[start..], &low[start..]);
    if let Some(end) = low.rfind("</html>") { return Some(text[..end + 7].into()); }
    // Cut short: with its body begun it can already be shown, but it is not a finished design.
    (!whole && low.contains("<body")).then(|| text.into())
}
/// The first element of an answer that has only a piece of a page.
pub fn fragment(answer: &str) -> Option<String> {
    let trimmed = answer.trim();
    let open = Regex::new(r"```[a-zA-Z]*[ \t]*\n").unwrap();
    let text = if open.is_match(answer) { fenced(answer, "```") } else { trimmed };
    let (start, end) = (text.find('<')?, text.rfind('>')?);
    (start < end).then(|| text[start..=end].into())
}
/// Small changes come as pieces to replace. Nothing when one of them is not in the page, or is in it twice.
pub fn patched(html: &str, answer: &str) -> Option<String> {
    let patch = Regex::new(r"<{5,}[^\n]*\n([\s\S]*?)\n?={5,}[^\n]*\n([\s\S]*?)\n?>{5,}").unwrap();
    let mut page = html.to_owned();
    let mut any = false;
    for m in patch.captures_iter(answer) {
        let (old, new) = (&m[1], &m[2]);
        let at = page.find(old)?;
        // Again, even over itself, is twice.
        if old.is_empty() || page[at + old.chars().next()?.len_utf8()..].contains(old) { return None; }
        page.replace_range(at..at + old.len(), new);
        any = true;
    }
    any.then_some(page)
}
pub fn title(html: &str) -> Option<String> {
    let found = Regex::new(r"(?i)<title[^>]*>([^<]{1,80})").unwrap().captures(html)?;
    let text = found[1].replace("&amp;", "&");
    let text = text.trim();
    // A name for a label, without the slogan that usually follows it.
    let short = text.split(['|', '—', '–', '·']).find(|p| !p.is_empty()).map(str::trim).unwrap_or(text);
    (!short.is_empty()).then(|| short.chars().take(40).collect())
}

const RULES: &str = "- Sin red: nada de fuentes, imágenes, estilos ni scripts de fuera. Usa fuentes del sistema con su familia de repuesto (-apple-system, ui-rounded, ui-serif, ui-monospace, \"Avenir Next\", \"Helvetica Neue\", Georgia, Didot, Futura) y dibuja con SVG, CSS o canvas.
- Todo el CSS en un solo <style>, con los colores, tamaños y radios como variables en :root. JavaScript sólo si aporta algo, en un <script> al final y sin atributos onclick.
- Etiquetas semánticas y un id corto en cada sección. Textos alternativos, contraste suficiente, foco visible y prefers-reduced-motion.
- Contenido real y concreto, en el idioma del pedido. Nada de texto de relleno, ni clientes, cifras o testimonios inventados que parezcan reales.
- Diseña con criterio: una idea visual fuerte, jerarquía tipográfica clara, alineación exacta, espacio generoso. Evita lo de siempre: el degradado morado, las tarjetas iguales con un icono, los emojis como iconos y todo centrado.
- Que funcione de verdad: cada botón y enlace con sus estados de hover, pulsado, foco y desactivado, con transiciones de 120 a 240 ms. Los menús, pestañas, acordeones, diálogos, interruptores y campos responden al usarlos. Los iconos sin texto llevan un tooltip propio, hecho con CSS, que también sale con el foco.
- Una entrada breve y suave de los elementos principales al cargar, escalonada, que respete prefers-reduced-motion y deje todo visible al terminar.
- Si un botón lleva a otra pantalla, que su texto sea el nombre de esa pantalla: en el lienzo se enlazan así.";

fn listed(head: &str, lines: impl Iterator<Item = String>) -> String {
    let all: Vec<String> = lines.collect();
    if all.is_empty() { String::new() } else { format!("\n{head}\n{}\n", all.join("\n")) }
}
fn noted(notes: &[String]) -> String { listed("Notas conectadas en el lienzo:", notes.iter().map(|n| format!("- {n}"))) }
fn pictured(head: &str, pictures: &[(String, String)]) -> String { listed(head, pictures.iter().map(|(name, at)| format!("- {name}: {at}"))) }

pub fn create(want: &str, width: f64, height: f64, notes: &[String], pictures: &[(String, String)]) -> String {
    let size = format!("{} px de ancho", width as i64);
    let what = match Format::of(width) {
        Format::Page => format!("una página web de escritorio de {size}"),
        Format::Phone => format!("una pantalla de app para móvil de {size} por {} de alto, sin dibujar el teléfono alrededor", height as i64),
        Format::Component => format!("un componente de interfaz de unos {size}, suelto sobre un fondo liso, con sus variantes o estados si ayudan a entenderlo"),
    };
    format!("Eres un diseñador de producto que también programa. Diseña {what}.\n\nLo que pide el usuario:\n{want}\n{}{}\nReglas:\n- Responde sólo con un documento HTML completo entre ```html y ```, sin explicaciones antes ni después.\n- En <title>, un nombre corto para el diseño, de dos a cuatro palabras.\n{RULES}",
        noted(notes), pictured("Usa estas imágenes del lienzo, con su dirección exacta en src:", pictures))
}
pub fn change(want: &str, html: &str, notes: &[String], pictures: &[(String, String)]) -> String {
    format!("Este es un diseño en HTML. El usuario pide un cambio:\n{want}\n{}{}\nCambia sólo lo que hace falta y deja igual todo lo demás. Responde de una de estas dos formas, sin explicaciones:\n1. Si el cambio toca pocas partes, con un bloque por cada una, copiando el texto original letra por letra y lo bastante largo para que no se repita en el documento:\n<<<<<<< ANTES\ntexto original\n=======\ntexto nuevo\n>>>>>>> DESPUÉS\n2. Si el cambio es grande, con el documento completo entre ```html y ```.\n{RULES}\n\nEl diseño:\n```html\n{html}\n```",
        noted(notes), pictured("Imágenes del lienzo que puedes usar, con su dirección exacta en src:", pictures))
}
pub fn element(want: &str, html: &str, part: &str) -> String {
    format!("En este diseño en HTML el usuario eligió un elemento y pide un cambio sólo en él:\n{want}\n\nEl elemento:\n```html\n{part}\n```\nResponde sólo con el elemento cambiado entre ```html y ```, sin explicaciones. Si necesita estilos nuevos, añade al final un <style> con ellos y con clases que no existan ya. No repitas el resto del documento.\n{RULES}\n\nEl documento completo, como contexto:\n```html\n{html}\n```")
}
pub fn swift(html: &str, name: &str, errors: Option<(&str, &str)>) -> String {
    if let Some((errors, last)) = errors {
        return format!("Este código SwiftUI no compila. Corrige los errores sin cambiar el diseño y responde sólo con el archivo completo entre ```swift y ```.\n\nErrores:\n{errors}\n\n```swift\n{last}\n```");
    }
    format!("Convierte este diseño HTML en SwiftUI nativo, fiel en colores, tamaños, espacios y textos.\n- Responde sólo con un archivo entre ```swift y ```, sin explicaciones.\n- import SwiftUI y nada más. Que compile igual en iOS 18 y en macOS 15: sin UIKit, AppKit ni modificadores de una sola plataforma.\n- Una View por sección, con la principal llamada {name}. Los colores y medidas comunes, en un enum.\n- Cada repetición, con un modelo y ForEach. Los botones, con Button. Los estados que tenía el JavaScript, con @State.\n- Termina con un PreviewProvider. No uses #Preview.\n- Las imágenes con dirección {SCHEME}:// van como Image(\"nombre\") con un comentario que diga qué archivo añadir.\n\n```html\n{html}\n```")
}
pub fn swift_code(answer: &str) -> Option<String> {
    let open = Regex::new(r"```(?:swift)?[ \t]*\n").unwrap();
    let Some(m) = open.find(answer) else { return answer.contains("import SwiftUI").then(|| format!("{}\n", answer.trim())) };
    let text = &answer[m.end()..];
    let end = text.rfind("\n```");
    let code = end.map_or(text, |e| &text[..e]);
    (code.contains("import SwiftUI") && end.is_some()).then(|| format!("{code}\n"))
}
/// The errors of the compiler, none, or `None` when this machine has no compiler. It only reads the code, it never runs it.
pub fn compiles(code: &str) -> Option<String> {
    if !cfg!(target_os = "macos") { return None; }
    let folder = std::env::temp_dir();
    // Without this check macOS would ask to install the developer tools.
    process::run("/usr/bin/xcode-select", &["-p"], &folder, 10).ok().filter(|r| r.ok)?;
    let file = folder.join(format!("bruh-{}.swift", crate::model::id()));
    std::fs::write(&file, code).ok()?;
    let (path, target) = (file.to_string_lossy().into_owned(), format!("{}-apple-macosx15.0", if cfg!(target_arch = "aarch64") { "arm64" } else { "x86_64" }));
    let made = process::run("/usr/bin/xcrun", &["swiftc", "-typecheck", "-parse-as-library", "-target", &target, &path], &folder, 60);
    let _ = std::fs::remove_file(&file);
    let made = made.ok()?;
    if made.ok { return Some(String::new()); }
    let told = made.err.lines().filter(|l| l.contains(&path) && l.contains("error:")).take(20).collect::<Vec<_>>().join("\n").replace(&path, "archivo");
    // It failed for something that is not in the code: nothing is known of it.
    (!told.is_empty()).then_some(told)
}
/// A letter without its accent, for the names of files and types.
fn plain(c: char) -> char {
    match c { 'á' | 'à' | 'ä' | 'â' | 'ã' => 'a', 'é' | 'è' | 'ë' | 'ê' => 'e', 'í' | 'ì' | 'ï' | 'î' => 'i', 'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o', 'ú' | 'ù' | 'ü' | 'û' => 'u', 'ñ' => 'n', 'ç' => 'c',
        'Á' | 'À' | 'Ä' | 'Â' | 'Ã' => 'A', 'É' | 'È' | 'Ë' | 'Ê' => 'E', 'Í' | 'Ì' | 'Ï' | 'Î' => 'I', 'Ó' | 'Ò' | 'Ö' | 'Ô' | 'Õ' => 'O', 'Ú' | 'Ù' | 'Ü' | 'Û' => 'U', 'Ñ' => 'N', 'Ç' => 'C', c => c }
}
/// The name of a type or of a file, from the name of a piece.
pub fn identifier(name: &str) -> String {
    let plain: String = name.chars().map(plain).collect();
    let words: String = plain.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w[..1].to_ascii_uppercase() + &w[1..]).collect();
    if words.starts_with(|c: char| c.is_ascii_alphabetic()) { words.chars().take(40).collect() } else { format!("Diseno{}", words.chars().take(30).collect::<String>()) }
}

pub const RATIOS: [&str; 6] = ["1:1", "4:5", "3:4", "9:16", "4:3", "16:9"];
pub const CLIPS: [&str; 2] = ["16:9", "9:16"];
pub const FILMS: [&str; 4] = ["16:9", "9:16", "1:1", "4:5"];
pub const SECONDS: [u32; 7] = [3, 4, 6, 8, 10, 12, 15];
pub fn named(ratio: &str) -> &'static str { match ratio { "1:1" => t!("Cuadrado"), "4:5" => t!("Retrato"), "3:4" => t!("Vertical"), "9:16" => t!("Historia"), "4:3" => t!("Clásico"), "16:9" => t!("Panorámico"), _ => "" } }
/// What the user gave to follow: pictures attached, and pages Bruh looked at.
pub fn look(pictures: usize, pages: &[String]) -> String {
    if pictures == 0 && pages.is_empty() { return String::new(); }
    let mut text = "\n\nReferencias que el usuario quiere que sigas. Míralas con atención antes de diseñar:".to_owned();
    if pictures > 0 {
        let what = if pictures == 1 { "La imagen adjunta es una captura o un diseño".to_owned() } else { format!("Las {pictures} imágenes adjuntas son capturas o diseños") };
        text += &format!("\n- {what} de referencia. Replica su estructura, composición, tipografía, colores, espaciado, radios, sombras y el estilo de sus componentes, adaptados a lo que se pide.");
    }
    for page in pages { text += &format!("\n- Una página web que se investigó para ti. Su captura va adjunta y esto es lo que se leyó en ella. Replica su estilo y su estructura:\n{page}"); }
    text + "\nUsa el contenido y la marca del usuario, no los logotipos ni las marcas de las referencias."
}
/// What is asked for, with what the notes connected to it say.
pub fn picture(piece: &Piece, notes: &[String], references: usize) -> String {
    let mut text = std::iter::once(&piece.prompt).chain(notes).map(|t| t.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n");
    if piece.kind == Kind::Character { text += "\nHoja de personaje: el mismo personaje de cuerpo entero de frente, de perfil y de espaldas, y un primer plano del rostro, con la misma ropa, proporciones y colores en todas las vistas. Fondo liso claro, sin texto."; }
    if references > 0 { text += &format!("\nMantén el aspecto de {} de referencia: los mismos rostros, ropa, productos y colores.", if references == 1 { "la imagen" } else { "las imágenes" }); }
    text
}
/// The file a finished answer links to.
pub fn linked(answer: &str) -> Vec<String> { Regex::new(r"\((?:file://)?((?:/|[A-Za-z]:[\\/])[^)\n]+)\)").unwrap().captures_iter(answer).map(|c| c[1].replace("%20", " ")).collect() }
/// The addresses of web pages in what was written.
pub fn links(text: &str) -> Vec<String> {
    Regex::new(r#"https?://[^\s<>"'«»]+"#).unwrap().find_iter(text).map(|m| m.as_str().trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']']).to_owned()).filter(|a| a.len() > 10).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swift_is_compiled_where_there_is_a_compiler() {
        let good = "import SwiftUI\nstruct Hola: View { var body: some View { Text(\"Hola\") } }\n";
        let Some(errors) = compiles(good) else { return };
        assert_eq!(errors, "");
        let errors = compiles(&good.replace("Text(", "Texto(")).unwrap();
        assert!(errors.starts_with("archivo:2:") && errors.contains("Texto"), "{errors}");
    }
    #[test]
    fn a_page_is_taken_out_of_its_fence() {
        let said = "Claro:\n```html\n<!DOCTYPE html>\n<html><head><title>Café Sol &amp; Luna | desde 1990</title></head><body>a</body></html>\n```\nListo.";
        let html = page(said, true).unwrap();
        assert!(html.starts_with("<!DOCTYPE") && html.ends_with("</html>"));
        assert_eq!(title(&html).as_deref(), Some("Café Sol & Luna"));
        assert_eq!(page("```html\n<html><body>a medias", true), None);
        assert_eq!(page("```html\n<html><body>a medias", false).as_deref(), Some("<html><body>a medias"));
        assert_eq!(page("no hay página", false), None);
        assert_eq!(fragment("```html\n<p class=\"x\">Hola</p>\n```").as_deref(), Some("<p class=\"x\">Hola</p>"));
    }
    #[test]
    fn a_change_replaces_only_what_is_there_once() {
        let patch = |old: &str, new: &str| format!("<<<<<<< ANTES\n{old}\n=======\n{new}\n>>>>>>> DESPUÉS");
        assert_eq!(patched("<a>uno</a><b>dos</b>", &patch("uno", "1")).as_deref(), Some("<a>1</a><b>dos</b>"));
        assert_eq!(patched("aaa", &patch("aa", "b")), None);
        assert_eq!(patched("x", &patch("y", "z")), None);
        assert_eq!(patched("x", "nada"), None);
    }
    #[test]
    fn names_and_prompts() {
        assert_eq!((identifier("página de café 2"), identifier("2x"), identifier("")), ("PaginaDeCafe2".into(), "Diseno2x".into(), "Diseno".into()));
        let asked = create("una carta", 390.0, 844.0, &["en verde".into()], &[]);
        assert!(asked.starts_with("Eres un diseñador de producto que también programa. Diseña una pantalla de app para móvil de 390 px de ancho por 844 de alto, sin dibujar el teléfono alrededor.\n\nLo que pide el usuario:\nuna carta\n\nNotas conectadas en el lienzo:\n- en verde\n\nReglas:"));
        assert_eq!(links("mira https://ejemplo.com/a, y http://x.es."), ["https://ejemplo.com/a", "http://x.es"]);
        assert_eq!(linked("![a](file:///tmp/a%20b.png) y (/tmp/c.png)"), ["/tmp/a b.png", "/tmp/c.png"]);
        assert_eq!(swift_code("```swift\nimport SwiftUI\nstruct A {}\n```").as_deref(), Some("import SwiftUI\nstruct A {}\n"));
        assert_eq!(swift_code("```swift\nimport SwiftUI"), None);
    }
}
