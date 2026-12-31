use bruh_lang::t;
use bruh_ui::{
    components::{
        chosen,
        menu::{self, Entry},
    },
    icons,
    theme::Look,
};
use gpui::{prelude::*, *};
use std::borrow::Cow;

struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(icons::load(path))
    }

    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

struct Files {
    order: usize,
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let names = [t!("Recientes"), t!("Tamaño"), t!("Nombre")];
        let order = self.order;
        let face = chosen("order-face", names[order], None, cx);
        let files = cx.weak_entity();
        let entries = move |_: &mut Window, _: &mut App| {
            names
                .into_iter()
                .enumerate()
                .map(|(i, name)| {
                    let files = files.clone();
                    Entry::row(name, move |_, cx| {
                        let _ = files.update(cx, |files, cx| {
                            files.order = i;
                            cx.notify();
                        });
                    })
                    .on(i == order)
                })
                .collect()
        };
        let order = menu::trigger("order", true, entries, face).aria_label(names[order]).focusable().tab_stop(true);

        div().size_full().relative().flex().items_center().justify_center().bg(look.paper).text_color(look.ink).child(order).children(menu::layer(cx))
    }
}

fn main() {
    gpui_platform::application().with_assets(Icons).run(|cx| {
        bruh_lang::set(bruh_lang::system());
        // The menu measures its rows with the global font from gpui-component.
        gpui_component::init(cx);
        let dark = matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
        cx.set_global(Look::new(dark));
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Files { order: 0 })).detach();
        cx.activate(true);
    });
}
