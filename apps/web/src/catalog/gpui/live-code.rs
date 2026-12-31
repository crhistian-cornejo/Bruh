use bruh_ui::{
    components::{Hands, LiveCode, Page, Piece, Scene, Sheet, Told},
    theme::Look,
};
use gpui::{prelude::*, *};
use std::{cell::RefCell, rc::Rc, sync::Arc};

const FILE: &str = "main.rs";
const BEFORE: &str = "    let limit = 8;";
const AFTER: &str = "    let limit = 16;";

struct Edit {
    scene: Rc<RefCell<Scene>>,
}

impl Edit {
    fn new(cx: &App) -> Self {
        let source = format!("fn main() {{\n{BEFORE}\n    run(limit);\n}}");
        let edit = Told {
            id: "limit",
            path: FILE,
            hands: Hands::Edits,
            pieces: vec![Piece { old: BEFORE, new: AFTER, known: true }],
            over: true,
            failed: false,
            sheet: Sheet::Here(Arc::new(Page::read(FILE, &source))),
        };
        let mut scene = Scene::default();
        scene.tell(&[edit], false, cx.reduce_motion());
        Self { scene: Rc::new(RefCell::new(scene)) }
    }
}

impl Render for Edit {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let code = div()
            .w(px(420.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .id("live-code")
            .aria_label(format!("{FILE}  − {BEFORE}  + {AFTER}"))
            .child(div().text_size(px(13.0)).child(FILE))
            .child(LiveCode::new(&self.scene));

        div().size_full().flex().items_center().justify_center().bg(look.paper).text_color(look.ink).child(code)
    }
}

fn main() {
    gpui_platform::application().run(|cx| {
        bruh_lang::set(bruh_lang::system());
        let dark = matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
        cx.set_global(Look::new(dark));
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.open_window(WindowOptions::default(), |_, cx| cx.new(|cx| Edit::new(cx))).detach();
        cx.activate(true);
    });
}
