//! The canvas of a conversation: turned on from its field, it goes beside the chat and is where the model works.
use super::*;
use crate::model::Canvas;

/// The first call is asked for at once: a model that plans the whole page before leaves the canvas empty from 15 to 50 seconds.
/// Told whole at the beginning, when it is turned on and when the session forgot it.
const HINT: &str = "Modo Canvas. El usuario abrió el lienzo de esta conversación y te ve trabajar en él en directo, como en una mesa de diseño. Tienes el control: decides y ejecutas de principio a fin. El resultado va al lienzo con sus herramientas (read_canvas, add_design, edit_design, look_design, arrange_canvas, add_media), no a archivos del proyecto, salvo que lo pida.
1. Dibuja primero y piensa después: el usuario mira un lienzo vacío hasta tu primera llamada. En un encargo nuevo, tu primera acción es inmediata: add_design con el armazón, unas 1500 letras, con la paleta y la tipografía que te pida el cuerpo en :root, la cabecera y el título de la portada ya puestos y las demás secciones con su id, casi vacías. No planees antes la página, ni los textos, ni las ilustraciones: cada sección se piensa justo antes de dibujarla, y la paleta y todo lo demás se corrige luego con edit_design. Solo si el encargo depende del proyecto, de un adjunto o de una referencia, míralo antes, lo justo.
2. Dibuja a la vista, un grupo visual por llamada. Tras el armazón, una nota corta (add_media con kind text, by research): para quién es, tono, paleta y tipografía. Después, un edit_design por grupo (la portada, una fila de tarjetas…), de unos 3000 caracteres de html como mucho. Sus operations van por parejas: el html de un bloque y justo después su css; con todo el css delante no se ve nada mientras lo escribes. Nunca escribas la página entera en una llamada: el usuario miraría un hueco vacío durante minutos. En un retoque, ve directo a edit_design.
3. En cada llamada di en by qué oficio la hace: design, images, video, motion, writing, identity, notes o research. El usuario ve un cursor con ese nombre ir a la parte que cambias.
4. Las imágenes y los vídeos se hacen en el mismo lienzo. Si el diseño los necesita, pídelos con add_media y make true, y pon ya en la página la dirección que te devuelve: se rellena sola cuando acaban, no esperes. Haz las imágenes que el diseño necesite y no más; un vídeo tarda y gasta cuota: solo si lo pide o la pieza va de eso.
5. Un trabajo con varias partes repártelo con run_agents por oficios y a la vez (imágenes, textos, animación…): a cada uno el id del diseño, sus secciones y su by. Dos no cambian la misma sección.
6. Míralo con look_design a su ancho y a 390 antes de darlo por hecho, y corrige lo que veas mal.
Cada turno deja sola una versión del lienzo, a la que el usuario puede volver. No hables de ramas, commits ni pull requests.";
/// And in the messages between.
const STILL: &str = "Sigue el modo Canvas: el resultado va al lienzo, por partes y con by en cada llamada; imágenes con add_media y make true. Sin ramas ni commits.";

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
}
