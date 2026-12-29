//! The bar of the settings: back to the chat, the search field and the pages, or what the search finds.
use super::{kit, *};
use crate::feel::{RowLight, row, rows};
use gpui_component::input::Input;

impl Room {
    pub(super) fn settings_bar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let field = self.parts.sides.nav.search.clone();
        let query = field.as_ref().map(|f| f.read(cx).value().trim().to_string()).unwrap_or_default();
        let light = self.parts.sides.light("settings-bar", cx);
        // Its own light: a shared one would be painted from the corner of each list.
        let above = self.parts.sides.light("settings-back", cx);
        let back = entry(&above, "back", false, false).child(div().flex().items_center().gap(px(8.0))
                .child(div().w(px(20.0)).flex().justify_center().child(glyph("chevron-left", 16.0, l.soft))).child(div().text_size(px(13.0)).child(t!("Volver al chat"))))
            .on_click(cx.listener(|room, _, window, cx| room.leave_settings(window, cx)));
        let search = field.map(|field| div().h(px(32.0)).flex().items_center().gap(px(8.0)).px(px(12.0)).rounded(px(8.0)).bg(l.ink.opacity(0.06))
            .child(glyph("search", 16.0, l.soft)).child(div().flex_1().min_w_0().text_size(px(13.0)).child(Input::new(&field).appearance(false).bordered(false).px_0().h(px(22.0)).text_size(px(13.0))))
            .when(query.is_empty(), |d| d.child(kit::caps(if cfg!(windows) { "Ctrl F" } else { "⌘ F" }, cx)))
            .when(!query.is_empty(), |d| d.child(crate::feel::stir("no-search", div().id("no-search").cursor_pointer().child(glyph("circle-x", 16.0, l.soft)).on_click(cx.listener(|room, _, window, cx| { if let Some(f) = &room.parts.sides.nav.search { f.update(cx, |f, cx| f.set_value("", window, cx)); } cx.notify(); }))))));
        let body = if query.is_empty() { self.page_list(&light, cx) } else { self.found(&query, &light, cx) };
        div().size_full().relative().flex().flex_col().bg(l.ink.opacity(0.028)).border_r_1().border_color(l.ink.opacity(0.08)).children(crate::scenery::haze(cx))
            // The buttons of the window are here.
            .child(div().h(px(crate::sides::geometry::HEAD)).flex_none().window_control_area(WindowControlArea::Drag))
            .child(rows(&above, l.ink.opacity(0.055)).px(px(8.0)).child(back))
            .children(search.map(|s| div().px(px(12.0)).py(px(8.0)).child(s)))
            .child(div().id("pages").flex_1().min_h_0().overflow_y_scroll().px(px(8.0)).py(px(4.0)).child(body))
            .into_any_element()
    }
    fn page_list(&mut self, light: &Entity<RowLight>, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let owner = crate::owner::name();
        let account = entry(light, "p-accounts", self.page == Page::Accounts, true).child(div().flex().items_center().gap(px(8.0))
                .child(kit::owner(32.0, cx))
                .child(div().min_w_0().flex().flex_col().gap(px(1.0)).child(div().truncate().text_size(px(13.0)).line_height(px(16.0)).child(owner)).child(div().text_size(px(11.0)).line_height(px(14.0)).text_color(l.soft).child(t!("Cuentas")))))
            .on_click(cx.listener(|room, _, _, cx| room.open_page(Page::Accounts, cx)));
        rows(light, l.ink.opacity(0.055)).gap(px(12.0)).child(account).children(GROUPS.map(|group| div().flex().flex_col().gap(px(2.0)).children(group.iter().map(|&page| {
            crate::feel::stir(page.title(), entry(light, page.title(), self.page == page, false).child(div().flex().items_center().gap(px(8.0)).child(kit::tile(page.symbol(), cx)).child(div().truncate().text_size(px(13.0)).child(page.title())))
                .on_click(cx.listener(move |room, _, _, cx| room.open_page(page, cx))))
        }).collect::<Vec<_>>()))).into_any_element()
    }
    fn found(&mut self, query: &str, light: &Entity<RowLight>, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let found = search(query);
        if found.is_empty() {
            return div().pt(px(28.0)).flex().flex_col().items_center().gap(px(4.0)).child(div().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).child(t!("Sin coincidencias"))).child(div().text_size(px(11.0)).text_color(l.soft).child(t!("Prueba con otra palabra"))).into_any_element();
        }
        let picked = self.parts.sides.nav.picked.min(found.len() - 1);
        rows(light, l.ink.opacity(0.055)).gap(px(1.0)).children(found.into_iter().enumerate().map(|(i, (name, page))| {
            entry(light, name, i == picked, true).child(div().flex().items_center().gap(px(8.0)).child(kit::tile(page.symbol(), cx))
                    .child(div().min_w_0().flex().flex_col().gap(px(1.0)).child(div().truncate().text_size(px(13.0)).child(bruh_lang::tr(name))).child(div().text_size(px(11.0)).text_color(l.soft).child(page.title()))))
                .on_click(cx.listener(move |room, _, _, cx| { room.parts.sides.nav.picked = i; room.find_setting(name, page, cx) }))
        }).collect::<Vec<_>>()).into_any_element()
    }
}
/// A row of the bar: lit by the pointer, and darker when it is the one in front.
fn entry(light: &Entity<RowLight>, id: &'static str, on: bool, tall: bool) -> Stateful<Div> {
    row(light, id).w_full().flex().items_center().px(px(8.0)).h(px(if tall { 44.0 } else { 32.0 })).rounded(px(8.0)).cursor_pointer()
        .focusable().tab_stop(true).aria_selected(on).focus_visible(|s| s.bg(hsla(0.0, 0.0, 0.5, 0.26)))
        .when(on, |d| d.bg(hsla(0.0, 0.0, 0.5, 0.16)))
}
