//! The canvas of a conversation: turned on from its field, it goes beside the chat and is where the model works.
use super::*;
use crate::model::Canvas;

/// The first call is asked for at once: a model that plans the whole page before leaves the canvas empty from 15 to 50 seconds.
/// Told whole at the beginning, when it is turned on and when the session forgot it.
const HINT: &str = "Modo Canvas. El usuario abrió el lienzo de esta conversación y te ve trabajar en él en directo, como en una mesa de diseño. Eres quien dirige el diseño: decides y ejecutas de principio a fin, y el listón es que a la primera parezca hecho por un buen estudio. El resultado va al lienzo con sus herramientas (read_canvas, add_design, edit_design, look_design, make_art, add_media, arrange_canvas), no a archivos del proyecto, salvo que lo pida.
1. Las referencias mandan. Si el mensaje trae imágenes, un enlace o piezas del lienzo que puso el usuario, míralas antes de dibujar y saca de ellas, sin adornarlo: los colores exactos (en hex, con cuánto ocupa cada uno), la letra (forma, grosor, tamaños y espacio entre letras), la composición y las proporciones, el aire, los radios y los bordes, los materiales (degradado, grano, vidrio, sombra, trama, ilustración, foto) y el gesto que la hace reconocible. Todo eso va a :root y a la portada desde la primera llamada, y manda sobre las normas de abajo y sobre tu gusto. Toma su lenguaje, no sus marcas ni sus textos. Si dice que lo copies tal cual y es suyo, tal cual.
2. Sin referencias, elige una dirección con nombre y cúmplela entera (por ejemplo: editorial de papel y tinta; instrumento técnico con retícula y números; noche con luz de color y grano; objeto de producto en primer plano; cartel suizo; cuaderno ilustrado). Una sola idea visual que se recuerde, y que salga de lo que hace el producto y no de una plantilla.
3. Dibuja enseguida: el usuario mira un lienzo vacío hasta tu primera llamada. Es add_design con el armazón, unas 1800 letras: la paleta, la letra, los espacios y las sombras en :root, la cabecera y la portada ya con su composición y su titular, y las demás secciones con su id, casi vacías. No escribas antes el plan ni los textos: cada sección se piensa justo antes de dibujarla.
4. Dibuja a la vista, un grupo visual por llamada: edit_design de unos 3000 caracteres de html como mucho, con las operations por parejas, el html de un bloque y justo después su css; con todo el css delante no se ve nada mientras lo escribes. Nunca la página entera en una llamada. En un retoque, ve directo a edit_design y no toques lo demás.
5. Dale materia. make_art dibuja al momento, sin gastar cuota y nítido a cualquier tamaño: mallas de color, auroras, grano, tramas, curvas de nivel, semitonos, formas y tus propios vectores (kind vector con tu svg). Te devuelve el background listo para el css. Úsalo en la portada y en dos o tres sitios más con los colores de la paleta, y no dejes cajas grises ni degradados de relleno donde va una imagen. Lo que tiene que ser foto o ilustración rica se pide con add_media y make true, y se pone ya con la dirección que devuelve: se rellena sola. Un vídeo solo si lo pide. Enseña el producto con su interfaz dibujada de verdad (html y svg con datos creíbles), no con un hueco.
6. En cada llamada di en by qué oficio la hace: design, images, video, motion, writing, identity, notes o research. El usuario ve un cursor con ese nombre ir a la parte que cambias. Un trabajo con varias partes repártelo con run_agents por oficios y a la vez: a cada uno el id del diseño, sus secciones, su by y la dirección visual con sus variables. Dos no cambian la misma sección.
7. No lo des por hecho sin mirarlo. look_design a su ancho y a 390: la primera vez te enseña al lado las referencias. Júzgalo como si fuera de otro, escribe para ti las tres diferencias o fallos más grandes (jerarquía, aire, alineación, color, texto cortado, partes vacías, algo que parece de plantilla) y arréglalos, junto con lo que diga la revisión medida que viene con la foto; vuelve a mirar. Termina cuando no queda ninguno que verías a primera vista.
Al acabar, dos o tres frases: qué dirección seguiste y qué falta. Cada turno deja sola una versión del lienzo, a la que el usuario puede volver. No hables de ramas, commits ni pull requests.";
/// And in the messages between.
const STILL: &str = "Sigue el modo Canvas: el resultado va al lienzo, por partes y con by en cada llamada; materiales y vectores con make_art, imágenes con add_media y make true. Respeta la dirección y las referencias que ya hay, y míralo con look_design antes de darlo por hecho. Sin ramas ni commits.";

/// A message with pictures, while the canvas is on: they are what it has to look like, and not one more file.
pub(super) fn shown(files: &[String]) -> Option<String> {
    let all = files.iter().filter(|f| { let low = f.to_ascii_lowercase(); [".png", ".jpg", ".jpeg", ".webp", ".gif", ".heic"].iter().any(|e| low.ends_with(e)) }).count();
    (all > 0).then(|| format!("Este mensaje trae {} de referencia para el lienzo. Míralas de verdad antes de tu primera llamada: el diseño tiene que reconocerse en ellas (colores exactos, letra, composición, materiales y detalle), salvo que el usuario diga que son para otra cosa. Si son un fallo o una captura de lo que hay, arregla justo eso.", if all == 1 { "una imagen".to_owned() } else { format!("{all} imágenes") }))
}
pub(super) fn hint(canvas: &Canvas, before: Option<f64>, kept: bool) -> String {
    // Turned on in the middle of a conversation, its session has not heard of it.
    if kept && before.is_some_and(|b| b >= canvas.since) { STILL.into() } else { format!("{HINT}\n\nCómo se diseña aquí:\n{}", crate::board::design::RULES) }
}

impl Desk {
    /// The canvas a conversation has, turned on or not.
    pub fn canvas_of(&self, chat: &str) -> Option<Canvas> { self.read(|s| s.chat(chat).and_then(|c| c.canvas.clone())) }
    /// The conversation a canvas is of.
    pub fn chat_of_board(&self, board: &str) -> Option<String> { self.read(|s| s.chats.iter().find(|c| c.canvas.as_ref().is_some_and(|k| k.board == board)).map(|c| c.id.clone())) }
    /// Turns the canvas of a conversation on or off. It keeps the one it has; with none, it takes `board`.
    pub fn turn_canvas(&self, chat: &str, on: bool, board: impl FnOnce() -> String) {
        let Some(now) = self.read(|s| s.chat(chat).map(|c| c.canvas.clone())) else { return };
        if now.as_ref().map_or(!on, |k| k.on == on) { return; }
        let next = match now { Some(k) => Canvas { on, since: if on { crate::model::now() } else { k.since }, ..k }, None => Canvas::new(board(), true) };
        self.edit(chat, |c| c.canvas = Some(next.clone()));
    }
    /// A canvas for what a conversation draws without having turned it on: it is its own, and nothing opens.
    pub fn lend_canvas(&self, chat: &str) -> Option<String> {
        if let Some(k) = self.canvas_of(chat) { return Some(k.board); }
        self.read(|s| s.chat(chat).is_some()).then_some(())?;
        let made = Canvas { on: false, ..Canvas::new(crate::model::id(), false) };
        self.edit(chat, |c| c.canvas = Some(made.clone()));
        Some(made.board)
    }
    /// The canvas is gone.
    pub fn forget_canvas(&self, board: &str) { if let Some(chat) = self.chat_of_board(board) { self.edit(&chat, |c| c.canvas = None); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_session_hears_it_whole_once_and_then_in_a_line() {
        let k = Canvas { board: "b".into(), since: 100.0, on: true };
        assert!(hint(&k, None, false).starts_with(HINT));
        assert!(hint(&k, Some(50.0), true).starts_with(HINT));
        assert_eq!(hint(&k, Some(150.0), true), STILL);
        assert!(hint(&k, Some(150.0), false).starts_with(HINT));
    }
    #[test]
    fn the_pictures_of_a_message_are_told_as_what_it_has_to_look_like() {
        assert!(shown(&["/a/plano.pdf".into()]).is_none() && shown(&[]).is_none());
        assert!(shown(&["/a/b.PNG".into()]).unwrap().contains("una imagen de referencia"));
        assert!(shown(&["/a/b.png".into(), "/a/c.webp".into(), "x.txt".into()]).unwrap().contains("2 imágenes de referencia"));
    }
}
