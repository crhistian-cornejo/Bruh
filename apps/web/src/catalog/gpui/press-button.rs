use bruh_lang::t;
use bruh_ui::{
    components::{Button, Frame, Tone},
    theme::Look,
};
use gpui::{prelude::*, *};

struct Draft {
    saved: bool,
}

impl Render for Draft {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let (label, tone) = if self.saved { (t!("Deshacer"), Tone::Soft) } else { (t!("Guardar"), Tone::Main) };
        let frame = Frame { tall: 44.0, pad: 19.0, words: 16.0, corner: Some(20.0), ..Frame::REGULAR };
        let button = Button::new("save", label).frame(frame).tone(tone).reached(cx).on_click(cx.listener(|draft, _, _, cx| {
            draft.saved = !draft.saved;
            cx.notify();
        }));

        div().size_full().flex().items_center().justify_center().bg(look.paper).text_color(look.ink).child(button)
    }
}

fn main() {
    gpui_platform::application().run(|cx| {
        bruh_lang::set(bruh_lang::system());
        let dark = matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
        cx.set_global(Look::new(dark));
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Draft { saved: false })).detach();
        cx.activate(true);
    });
}
