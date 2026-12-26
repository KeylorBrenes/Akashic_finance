use crate::{metrics::*, scroll::reveal_on_focus, theme::RosaDeTe as Tea};
use gpui_kit::{
    AnyElement, App, Context, Deferred, Div, FocusHandle, InteractiveElement, IntoElement,
    MouseDownEvent, ParentElement, Render, Role, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window,
    base::{
        Select, TestSupportExt, TestTextExt,
        actions::{SelectDown, SelectUp},
    },
    deferred, div,
    prelude::FluentBuilder,
    px, relative,
};

/// A dialog is drawn deferred with priority 10: an open list inside it goes above.
const LIST_PRIORITY: usize = 20;

/// One option of a `Selector`.
pub struct Choice {
    pub value: String,
    pub label: String,
    pub detail: Option<String>,
}

/// A labelled field that picks one option of a list. The focus never leaves the field.
pub struct Selector {
    id: SharedString,
    label: SharedString,
    placeholder: SharedString,
    choices: Vec<Choice>,
    chosen: Option<usize>,
    cursor: usize,
    open: bool,
    focus: FocusHandle,
    field: ScrollHandle,
    list: ScrollHandle,
}

impl Selector {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        placeholder: impl Into<SharedString>,
        choices: Vec<Choice>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            placeholder: placeholder.into(),
            choices,
            chosen: None,
            cursor: 0,
            open: false,
            focus: cx.focus_handle().tab_stop(true),
            field: ScrollHandle::new(),
            list: ScrollHandle::new(),
        }
    }

    pub fn value(&self) -> Option<&str> {
        self.chosen.map(|index| self.choices[index].value.as_str())
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }

    fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.open = open;
        if open {
            self.move_to(self.chosen.unwrap_or(0), cx);
        }
        cx.notify();
    }

    fn move_to(&mut self, index: usize, cx: &mut Context<Self>) {
        self.cursor = index.min(self.choices.len().saturating_sub(1));
        self.list.scroll_to_item(self.cursor);
        cx.notify();
    }

    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.choices.len() {
            self.chosen = Some(index);
        }
        self.set_open(false, cx);
    }

    fn shown(&self) -> SharedString {
        let chosen = self.chosen.map(|index| &self.choices[index]);
        chosen.map_or_else(|| self.placeholder.clone(), |c| c.label.clone().into())
    }

    fn trigger(&self, focused: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        // The thicker ring takes its pixel from the padding, so nothing around it moves.
        let (ring, edge, padding) = if focused {
            (px(2.), Tea::WINE, SPACING[1] - 1.)
        } else {
            (px(1.), Tea::LINE, SPACING[1])
        };
        let ink = if self.chosen.is_some() {
            Tea::INK
        } else {
            Tea::MUTED
        };
        let shown = self.shown();
        let trigger = div().id("field").track_scroll(&self.field).cursor_pointer();
        let trigger = trigger.flex().items_center().min_h(px(CONTROL_HEIGHT));
        let trigger = trigger.w_full().p(px(padding)).bg(Tea::CARD);
        let trigger = trigger.border(ring).border_color(edge);
        let trigger = trigger.rounded(px(BUTTON_RADIUS)).text_color(ink);
        let trigger = trigger
            .on_click(cx.listener(|this, _, window, cx| {
                this.focus(window, cx);
                this.set_open(!this.open, cx);
            }))
            .child(div().min_w(px(0.)).child(shown.clone().test_text(shown)));
        reveal_on_focus(trigger, "reveal", &self.focus)
    }

    fn option(&self, index: usize, choice: &Choice, cx: &mut Context<Self>) -> AnyElement {
        let label = SharedString::from(choice.label.clone());
        let option = div().id(("option", index)).test_support();
        let option = option.role(Role::ListBoxOption).aria_label(label.clone());
        let option = option.aria_selected(self.chosen == Some(index));
        let option = option.flex_none().flex().flex_col().cursor_pointer();
        let option = option.px(px(SPACING[1])).py(px(SPACING[0]));
        let option = option.when(self.cursor == index, |o| {
            o.aria_active_descendant().bg(Tea::BLUSH)
        });
        let detail = choice.detail.clone().map(SharedString::from);
        // The description tells apart two options with the same label.
        let option = option.when_some(detail.clone(), |o, d| o.aria_description(d));
        let detail = detail.map(|detail| {
            let line = div().text_size(px(CONTROL_SIZE)).text_color(Tea::MUTED);
            line.child(detail.clone().test_text(detail))
        });
        option
            .on_click(cx.listener(move |this, _, window, cx| {
                this.focus(window, cx);
                this.choose(index, cx);
            }))
            .child(label.clone().test_text(label))
            .children(detail)
            .into_any_element()
    }

    /// The open list, drawn over what follows the field.
    fn list(&self, cx: &mut Context<Self>) -> Deferred {
        let options = self.choices.iter().enumerate();
        let options: Vec<_> = options.map(|(i, c)| self.option(i, c, cx)).collect();
        let list = div().id("options").test_support().role(Role::ListBox);
        let list = list.track_scroll(&self.list).overflow_y_scroll().occlude();
        let list = list.absolute().top(relative(1.)).left_0().w_full();
        let list = list.flex().flex_col().max_h(px(SELECTOR_LIST_HEIGHT));
        let list = list.bg(Tea::CARD).border_1().border_color(Tea::LINE);
        let list = list.rounded(px(BUTTON_RADIUS));
        // A click on the field is left to the field, which closes the list itself.
        let outside = cx.listener(|this, event: &MouseDownEvent, _, cx| {
            if !this.field.bounds().contains(&event.position) {
                this.set_open(false, cx);
            }
        });
        deferred(list.on_mouse_down_out(outside).children(options)).with_priority(LIST_PRIORITY)
    }
}

impl Render for Selector {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        self.open &= focused;
        let (open, this) = (self.open, cx.entity());
        let confirm = this.clone();
        let select = Select::new(self.id.clone())
            .open(open)
            .focus_handle(&self.focus)
            .accessibility_label(self.label.clone())
            .accessibility_value(self.shown())
            .on_open_change(move |open, _, cx| this.update(cx, |s, cx| s.set_open(open, cx)))
            .on_confirm(move |_, cx| confirm.update(cx, |s, cx| s.choose(s.cursor, cx)))
            .child(self.trigger(focused, cx))
            .when(open, |select| select.child(self.list(cx)));
        // `open` is what was drawn: a closed list is only opened by the arrows, not moved.
        let up = cx.listener(move |s, _: &SelectUp, _, cx| {
            if open {
                s.move_to(s.cursor.saturating_sub(1), cx);
            }
        });
        let down = cx.listener(move |s, _: &SelectDown, _, cx| {
            if open {
                s.move_to(s.cursor + 1, cx);
            }
        });
        let title = self.label.clone();
        let title = div()
            .text_color(Tea::MUTED)
            .child(title.clone().test_text(title));
        let column = div().flex().flex_col().gap(px(SPACING[0]));
        column
            .child(title)
            .child(div().on_action(up).on_action(down).child(select))
    }
}

#[cfg(test)]
mod tests {
    use super::{Choice, Selector};
    use crate::{metrics::SPACING, scroll::scroll_area};
    use gpui_kit::{
        App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Role, Styled,
        TestAppContext, VisualTestContext, Window, base::Root, base::test_support, div, px,
        test::TestWindowExt,
    };
    use gpui_kit::{Bounds, Modifiers, Pixels, ScrollHandle, point, size};

    struct Pair {
        first: Entity<Selector>,
        second: Entity<Selector>,
    }

    impl Render for Pair {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let column = div().flex().flex_col().w(px(300.)).gap(px(8.));
            column.child(self.first.clone()).child(self.second.clone())
        }
    }

    struct Below {
        handle: ScrollHandle,
        selector: Entity<Selector>,
    }

    impl Render for Below {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let above = div().h(px(400.)).flex_none();
            let column = div().flex().flex_col().child(above);
            scroll_area("area", &self.handle, column.child(self.selector.clone()))
        }
    }

    #[gpui_kit::test]
    fn al_recibir_el_foco_fuera_de_la_vista_se_muestra(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (view, cx) = cx.add_window_view(|_, cx| Below {
            handle: ScrollHandle::new(),
            selector: cx.new(|cx| Selector::new("uno", "Uno", "Elegí", choices(2), cx)),
        });
        cx.simulate_resize(size(px(300.), px(200.)));
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(view.read(cx).handle.offset().y, px(0.));
            let selector = view.read(cx).selector.clone();
            selector.update(cx, |selector, cx| selector.focus(w, cx));
            w.render_frame(cx);
            w.render_frame(cx);
            let field = view.read(cx).handle.offset().y;
            assert!(field < px(-200.), "{field:?}");
        });
    }

    fn choices(count: usize) -> Vec<Choice> {
        let choice = |n: usize| Choice {
            value: format!("v{n}"),
            label: format!("Opción {n}"),
            detail: (n == 1).then(|| "detalle".to_string()),
        };
        (0..count).map(choice).collect()
    }

    fn pair(
        cx: &mut TestAppContext,
        count: usize,
    ) -> (Entity<Selector>, Entity<Selector>, &mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let selectors = cx.update(|cx| {
            let first = cx.new(|cx| Selector::new("uno", "Uno", "Elegí", choices(count), cx));
            let second = cx.new(|cx| Selector::new("dos", "Dos", "Elegí", choices(2), cx));
            (first, second)
        });
        let (first, second) = selectors;
        let view = (first.clone(), second.clone());
        let (_, cx) = cx.add_window_view(move |window, cx| {
            let pair = cx.new(|_| Pair {
                first: view.0,
                second: view.1,
            });
            Root::new(pair, window, cx)
        });
        cx.update(|w, cx| {
            first.update(cx, |first, cx| first.focus(w, cx));
            draw(w, cx);
        });
        (first, second, cx)
    }

    fn draw(window: &mut Window, cx: &mut App) {
        test_support::begin_frame(window);
        window.render_frame(cx);
    }

    fn texts(window: &mut Window, cx: &mut App) -> Vec<String> {
        draw(window, cx);
        test_support::texts(window)
            .iter()
            .filter(|text| text.visible())
            .map(|text| text.text().to_string())
            .collect()
    }

    fn keys(window: &mut Window, cx: &mut App, keys: &[&str]) {
        for key in keys {
            window.press(key, cx);
            draw(window, cx);
        }
    }

    fn open(window: &Window, id: &'static str) -> bool {
        window.find(id).expanded() == Some(true)
    }

    fn focused(window: &Window, id: &'static str) -> bool {
        window.find(id).focused() == Some(true)
    }

    /// The labels of the options the open list offers, with a mark on the selected one.
    fn options(window: &Window) -> Vec<(String, bool)> {
        let mut found: Vec<_> = test_support::snapshots(window)
            .into_iter()
            .filter(|element| element.role() == Some(Role::ListBoxOption))
            .collect();
        found.sort_by_key(|element| element.bounds().origin.y);
        let named = |e: &test_support::ElementSnapshot| {
            (e.label().unwrap().to_string(), e.selected() == Some(true))
        };
        found.iter().map(named).collect()
    }

    fn value(selector: &Entity<Selector>, cx: &App) -> Option<String> {
        selector.read(cx).value().map(str::to_string)
    }

    /// The bounds of a field and of the text it shows.
    fn measures(window: &mut Window, cx: &mut App, id: &'static str) -> [Bounds<Pixels>; 2] {
        draw(window, cx);
        let field = window.find(id);
        let texts = test_support::texts(window);
        let shown = texts
            .iter()
            .find(|text| text.text() == "Elegí" && text.path().starts_with(field.path()));
        [field.bounds(), shown.unwrap().bounds()]
    }

    #[gpui_kit::test]
    fn el_campo_mide_como_uno_de_texto_con_y_sin_foco(cx: &mut TestAppContext) {
        let (_, _, cx) = pair(cx, 3);
        cx.update(|w, cx| {
            let [field, text] = measures(w, cx, "dos");
            let around = 2. * (SPACING[1] + 1.);
            assert_eq!(field.size.height, text.size.height + px(around));
            keys(w, cx, &["tab"]);
            assert!(focused(w, "dos"));
            assert_eq!(measures(w, cx, "dos"), [field, text]);
        });
    }

    #[gpui_kit::test]
    fn al_llegar_es_un_combo_con_etiqueta_y_valor(cx: &mut TestAppContext) {
        let (first, _, cx) = pair(cx, 3);
        cx.update(|w, cx| {
            let below = w.find("dos").bounds();
            keys(w, cx, &["tab"]);
            assert!(focused(w, "dos"));
            assert_eq!(w.find("dos").bounds(), below, "el anillo no mueve nada");
            keys(w, cx, &["shift-tab"]);
            assert!(focused(w, "uno"));
            let field = w.find("uno");
            assert_eq!(field.role(), Some(Role::ComboBox));
            assert_eq!(field.label(), Some("Uno"));
            assert_eq!(field.value(), Some("Elegí"));
            assert!(!open(w, "uno"));
            let shown = texts(w, cx);
            for expected in ["Uno", "Dos", "Elegí"] {
                assert!(shown.iter().any(|text| text == expected), "{expected}");
            }
            assert_eq!(value(&first, cx), None);
        });
    }

    #[gpui_kit::test]
    fn cada_forma_de_abrir_pone_el_cursor_en_la_primera(cx: &mut TestAppContext) {
        let (first, _, cx) = pair(cx, 3);
        cx.update(|w, cx| {
            for key in ["space", "enter", "down", "up", "click"] {
                if key == "click" {
                    w.click("uno", cx);
                    draw(w, cx);
                } else {
                    keys(w, cx, &[key]);
                }
                assert!(open(w, "uno"), "{key}");
                assert!(focused(w, "uno"), "{key}");
                assert_eq!(options(w).len(), 3);
                keys(w, cx, &["enter"]);
                assert_eq!(value(&first, cx).as_deref(), Some("v0"), "{key}");
                first.update(cx, |first, _| first.chosen = None);
            }
        });
    }

    #[gpui_kit::test]
    fn las_flechas_mueven_el_cursor_y_se_detienen_en_los_extremos(cx: &mut TestAppContext) {
        let (first, _, cx) = pair(cx, 3);
        cx.update(|w, cx| {
            keys(w, cx, &["down", "down", "down", "down", "down", "enter"]);
            assert_eq!(value(&first, cx).as_deref(), Some("v2"));
            keys(w, cx, &["down", "up", "up", "up", "up", "enter"]);
            assert_eq!(value(&first, cx).as_deref(), Some("v0"));
        });
    }

    #[gpui_kit::test]
    fn elegir_con_enter_espacio_o_clic_cierra_y_deja_el_foco(cx: &mut TestAppContext) {
        let (first, second, cx) = pair(cx, 3);
        cx.update(|w, cx| {
            for (confirm, expected) in [("enter", "v1"), ("space", "v2")] {
                keys(w, cx, &["down", "down", confirm]);
                assert_eq!(value(&first, cx).as_deref(), Some(expected));
                assert!(!open(w, "uno") && focused(w, "uno"));
                assert!(options(w).is_empty());
            }
            keys(w, cx, &["enter"]);
            assert_eq!(options(w)[2], ("Opción 2".to_string(), true));
            let detailed = w.within("uno").find(("option", 1_usize));
            assert_eq!(detailed.description(), Some("detalle"));
            let plain = w.within("uno").find(("option", 2_usize));
            assert_eq!(plain.description(), None);
            assert!(texts(w, cx).iter().any(|text| text == "detalle"));
            // The driver finds an option under the field, and its texts under the option.
            let field = w.find("uno").path().to_vec();
            let option = w.within("uno").find(("option", 1_usize)).path().to_vec();
            assert!(option.starts_with(&field));
            let painted = test_support::texts(w);
            for expected in ["Opción 1", "detalle"] {
                let text = painted.iter().find(|text| text.text() == expected);
                assert!(text.unwrap().path().starts_with(&option), "{expected}");
            }
            w.within("uno").click(("option", 0_usize), cx);
            draw(w, cx);
            assert_eq!(value(&first, cx).as_deref(), Some("v0"));
            assert!(!open(w, "uno") && focused(w, "uno"));
            assert_eq!(w.find("uno").value(), Some("Opción 0"));
            assert_eq!(value(&second, cx), None);
        });
    }

    #[gpui_kit::test]
    fn escape_tab_y_el_clic_afuera_cierran_sin_cambiar_la_eleccion(cx: &mut TestAppContext) {
        let (first, _, cx) = pair(cx, 3);
        cx.update(|w, cx| {
            keys(w, cx, &["down", "down", "enter"]);
            keys(w, cx, &["down", "down", "escape"]);
            assert!(!open(w, "uno") && focused(w, "uno"));
            keys(w, cx, &["down", "down", "tab"]);
            assert!(!open(w, "uno") && focused(w, "dos"));
            keys(w, cx, &["shift-tab"]);
            assert!(!open(w, "uno") && focused(w, "uno"));
            keys(w, cx, &["down", "down", "shift-tab"]);
            assert!(!open(w, "uno") && focused(w, "dos"));
            keys(w, cx, &["shift-tab", "down"]);
            w.click("uno", cx);
            draw(w, cx);
            assert!(!open(w, "uno"), "un clic en el campo abierto lo cierra");
            keys(w, cx, &["down"]);
        });
        cx.simulate_click(point(px(600.), px(500.)), Modifiers::none());
        cx.update(|w, cx| {
            draw(w, cx);
            assert!(!open(w, "uno"), "un clic afuera la cierra");
            assert_eq!(value(&first, cx).as_deref(), Some("v1"));
        });
    }

    #[gpui_kit::test]
    fn sin_opciones_se_abre_vacia_y_no_elige(cx: &mut TestAppContext) {
        let (first, _, cx) = pair(cx, 0);
        cx.update(|w, cx| {
            keys(w, cx, &["enter"]);
            assert!(open(w, "uno"));
            assert!(options(w).is_empty());
            keys(w, cx, &["down", "up", "enter"]);
            assert!(focused(w, "uno"));
            assert_eq!(value(&first, cx), None);
        });
    }

    #[gpui_kit::test]
    fn en_una_lista_larga_el_cursor_queda_a_la_vista(cx: &mut TestAppContext) {
        let (first, _, cx) = pair(cx, 30);
        cx.update(|w, cx| {
            keys(w, cx, &["down"]);
            keys(w, cx, &["down"; 27]);
            assert!(texts(w, cx).iter().any(|text| text == "Opción 27"));
            keys(w, cx, &["enter"]);
            assert_eq!(value(&first, cx).as_deref(), Some("v27"));
            keys(w, cx, &["enter"]);
            assert!(
                texts(w, cx)
                    .iter()
                    .filter(|text| *text == "Opción 27")
                    .count()
                    == 2
            );
        });
    }
}
