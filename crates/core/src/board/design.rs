//! What is asked of a model to draw a design, and how its answer becomes a page (`Design.swift`, word for word).
use super::{Kind, Piece, store::SCHEME};
use crate::process;
use regex::Regex;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format { Page, Tablet, Phone, Component }
impl Format {
    pub const ALL: [Format; 4] = [Format::Page, Format::Tablet, Format::Phone, Format::Component];
    pub fn name(self) -> &'static str { match self { Format::Page => t!("Página"), Format::Tablet => t!("Tableta"), Format::Phone => t!("Móvil"), Format::Component => t!("Componente") } }
    /// The first screen of its list, which is what a new one is drawn for.
    pub fn size(self) -> (f64, f64) { self.screens().first().map_or((480.0, 320.0), |s| (s.w, s.h)) }
    pub fn symbol(self) -> &'static str { match self { Format::Page => "macwindow", Format::Tablet => "ipad", Format::Phone => "iphone", Format::Component => "square.on.square.dashed" } }
    pub fn of(width: f64) -> Format { if (700.0..=1040.0).contains(&width) { Format::Tablet } else if width >= 600.0 { Format::Page } else if width > 340.0 && width < 460.0 { Format::Phone } else { Format::Component } }
    /// How a tool names it. What is not known is a page.
    pub fn told(word: &str) -> Format { match word { "phone" => Format::Phone, "tablet" => Format::Tablet, "component" => Format::Component, _ => Format::Page } }
    pub fn screens(self) -> &'static [Screen] { match self { Format::Page => &DESKS, Format::Tablet => &TABLETS, Format::Phone => &PHONES, Format::Component => &[] } }
}

/// The screen of a real machine, in the points a page is laid out with. Each list begins with the one everything starts from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Screen { pub name: &'static str, pub w: f64, pub h: f64 }
const fn screen(name: &'static str, w: f64, h: f64) -> Screen { Screen { name, w, h } }
// No two are as wide in the same list: the width alone tells which one a design is drawn for, and nothing else has to be kept.
const DESKS: [Screen; 6] = [screen("MacBook Air 13″", 1280.0, 832.0), screen("MacBook Air 15″", 1440.0, 932.0), screen("MacBook Pro 14″", 1512.0, 982.0), screen("MacBook Pro 16″", 1728.0, 1117.0), screen("Monitor Full HD", 1920.0, 1080.0), screen("iMac 24″", 2240.0, 1260.0)];
const TABLETS: [Screen; 4] = [screen("iPad Air 11″", 820.0, 1180.0), screen("iPad mini", 744.0, 1133.0), screen("iPad Pro 11″", 834.0, 1210.0), screen("iPad Pro 13″", 1032.0, 1376.0)];
const PHONES: [Screen; 6] = [screen("iPhone 16e", 390.0, 844.0), screen("iPhone 17", 402.0, 874.0), screen("iPhone Air", 420.0, 912.0), screen("iPhone 17 Pro Max", 440.0, 956.0), screen("iPhone SE", 375.0, 667.0), screen("Android", 412.0, 917.0)];
/// The machine that is as wide as that.
pub fn screen_of(width: f64) -> Option<Screen> { Format::of(width).screens().iter().find(|s| (s.w - width).abs() < 1.0).copied() }
/// What is seen of a page that wide without scrolling: the least height of its design.
pub fn fold(width: f64) -> f64 {
    match Format::of(width) { Format::Component => 40.0, f => screen_of(width).map_or(f.size().1, |s| s.h) }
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
pub fn title(html: &str) -> Option<String> {
    let found = Regex::new(r"(?i)<title[^>]*>([^<]{1,80})").unwrap().captures(html)?;
    let text = found[1].replace("&amp;", "&");
    let text = text.trim();
    // A name for a label, without the slogan that usually follows it.
    let short = text.split(['|', '—', '–', '·']).find(|p| !p.is_empty()).map(str::trim).unwrap_or(text);
    (!short.is_empty()).then(|| short.chars().take(40).collect())
}

/// What makes a design good here, told with the canvas.
pub const RULES: &str = "- Sin red: nada de fuentes, imágenes, estilos ni scripts de fuera; las imágenes y los dibujos, con su dirección del lienzo. Fuentes del sistema con su repuesto, elegidas por carácter y no por costumbre: \"Avenir Next\", \"Helvetica Neue\", Futura, Optima, \"Gill Sans\", Didot, \"Bodoni 72\", \"Hoefler Text\", \"Iowan Old Style\", Charter, Georgia, \"American Typewriter\", ui-rounded, ui-monospace, -apple-system.
- Todo el CSS en un solo <style>. En :root, una escala corta y con nombre: tinta, papel, un acento y sus matices, 6 tamaños de letra, espacios de 4 en 4, 3 radios, 3 sombras y las curvas de movimiento. JavaScript sólo si aporta algo, en un <script> al final y sin atributos onclick.
- Letra: contraste de verdad entre el titular y el texto (4 a 1 o más en una portada), titulares con interlineado de 0,95 a 1,1 y letras algo juntas, texto de 16 a 19 px a 1,5 con líneas de 45 a 75 caracteres, cifras tabulares en datos, text-wrap: balance en títulos y pretty en párrafos.
- Color: neutros teñidos hacia el acento, nunca gris puro ni negro puro por defecto; el acento en menos del 10 % de la página. Los degradados, entre colores cercanos o con un tono de paso (in oklch), con grano encima si son grandes para que no hagan bandas.
- Profundidad con oficio: sombras de dos o tres capas del color del fondo, bordes de un pixel con opacidad, luces interiores finas. El vidrio (backdrop-filter) solo sobre algo que se vea detrás.
- Composición: una retícula clara y al menos una ruptura con intención (algo a sangre, un solape, una escala enorme, una columna vacía). Alterna el ritmo de las secciones: no repitas dos veces seguidas la misma distribución.
- Dibujos e iconos en SVG propio, de un mismo trazo y una misma retícula, con currentColor; paths con curvas de verdad y degradados o máscaras donde den volumen.
- Contenido real y concreto, en el idioma del pedido. Nada de texto de relleno, ni clientes, cifras o testimonios inventados que parezcan reales.
- Fuera lo de siempre: el degradado morado, las tres tarjetas iguales con un icono, los emojis como iconos, las etiquetas en mayúsculas sobre cada título, las píldoras de «novedad», todo centrado, un brillo detrás de todo.
- Que funcione de verdad: cada botón y enlace con sus estados de hover, pulsado, foco y desactivado, con transiciones de 120 a 240 ms. Los menús, pestañas, acordeones, diálogos, interruptores y campos responden al usarlos. Los iconos sin texto llevan un tooltip propio, hecho con CSS, que también sale con el foco.
- Una entrada breve y escalonada de los elementos principales al cargar, que respete prefers-reduced-motion y deje todo visible al terminar.
- Etiquetas semánticas, un id corto en cada sección, textos alternativos, contraste suficiente y foco visible. Bien a 390 y a 1440, sin nada que se salga.
- Si un botón lleva a otra pantalla, que su texto sea el nombre de esa pantalla: en el lienzo se enlazan así.";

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
    }
    #[test]
    fn names_and_prompts() {
        assert_eq!((identifier("página de café 2"), identifier("2x"), identifier("")), ("PaginaDeCafe2".into(), "Diseno2x".into(), "Diseno".into()));
        assert_eq!(links("mira https://ejemplo.com/a, y http://x.es."), ["https://ejemplo.com/a", "http://x.es"]);
        assert_eq!(linked("![a](file:///tmp/a%20b.png) y (/tmp/c.png)"), ["/tmp/a b.png", "/tmp/c.png"]);
        assert_eq!(swift_code("```swift\nimport SwiftUI\nstruct A {}\n```").as_deref(), Some("import SwiftUI\nstruct A {}\n"));
        assert_eq!(swift_code("```swift\nimport SwiftUI"), None);
    }
}
