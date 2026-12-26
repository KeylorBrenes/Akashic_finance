//! A modal dialog drawn over the whole window.

use crate::{
    metrics::*,
    scroll::{fitted_scroll_area, page_key},
    theme::RosaDeTe as Tea,
};
use gpui_kit::{
    App, Div, FocusHandle, FontWeight, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Role, ScrollHandle, StatefulInteractiveElement, Styled, Window,
    base::{Dialog as Modal, DialogPopup, TestSupportExt, TestTextExt},
    div, point, px, svg,
};

const CLOSE_ICON: &[u8] = include_bytes!("../assets/x.svg");

/// What a dialog keeps between frames. The screen decides when it is open: it draws it
/// only then.
pub struct Dialog {
    focus: FocusHandle,
    close: FocusHandle,
    scroll: ScrollHandle,
}

impl Dialog {
    pub fn new(cx: &mut App) -> Self {
        Self {
            focus: cx.focus_handle(),
            close: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
        }
    }

    /// Leaves the content at its start, for when the screen changes what it shows.
    pub fn reset(&self) {
        self.scroll.set_offset(point(px(0.), px(0.)));
    }

    pub fn focus_close(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.close, cx);
    }

    /// The dialog over the window. `on_close` runs when the person asks to close it, with
    /// its X or with Escape; it stays open while the screen keeps drawing it.
    pub fn render(
        &self,
        title: &'static str,
        content: impl IntoElement,
        on_close: impl Fn(&mut Window, &mut App) + Clone + 'static,
        window: &Window,
        cx: &mut App,
    ) -> Div {
        let viewport = window.viewport_size();
        let room = |side| side - px(2. * DIALOG_MARGIN);
        let padded = div().p(px(DIALOG_PADDING)).pt(px(SPACING[3]));
        let body = fitted_scroll_area("dialogo", &self.scroll, padded.child(content));
        let card = div().id("caja-dialogo").test_support();
        let card = card.flex().flex_col().bg(Tea::CARD);
        let card = card.w(room(viewport.width).min(px(DIALOG_WIDTH)));
        let card = card.max_h(room(viewport.height));
        let card = card.text_color(Tea::INK).text_size(px(BODY_SIZE));
        let card = card.border_1().border_color(Tea::GOLD);
        let card = card.rounded(px(DIALOG_RADIUS));
        let card = card.child(self.header(title, on_close.clone())).child(body);
        // The popup keeps the presses on the card from the backdrop.
        let popup = DialogPopup::new().child(card);
        // It also covers what is behind from the pointer and the wheel.
        let shade = div().absolute().inset_0().bg(Tea::SHADE).occlude();
        let modal = Modal::new(cx)
            .focus_handle(self.focus.clone())
            .accessibility_label(title)
            .close_on_backdrop_press(false)
            .backdrop(shade)
            .popup(popup)
            // The base takes Enter for itself: passed on, it presses the focused button.
            .on_ok(|_, _, cx| {
                cx.propagate();
                false
            })
            .on_cancel(move |_, window, cx| {
                on_close(window, cx);
                false
            });
        let scroll = self.scroll.clone();
        // The page keys move the dialog and never what is behind it, even when it all fits.
        let keys = move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
            if let Some(movement) = page_key(&event.keystroke) {
                movement.apply(&scroll);
                window.refresh();
                cx.stop_propagation();
            }
        };
        // Out of flow, so it takes no room where the screen mounts it.
        div().absolute().on_key_down(keys).child(modal)
    }

    /// The title and the X, which stay in sight while the content scrolls.
    fn header(
        &self,
        title: &'static str,
        on_close: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Div {
        let heading = div().flex_1().min_w(px(0.));
        let heading = heading
            .text_size(px(SECTION_SIZE))
            .font_weight(FontWeight::SEMIBOLD);
        let header = div().flex().flex_none().items_center().gap(px(SPACING[2]));
        let header = header.mx(px(DIALOG_PADDING)).pt(px(DIALOG_PADDING));
        let header = header.pb(px(SPACING[2])).border_b_1();
        header
            .border_color(Tea::LINE)
            .child(heading.child(title.test_text(title)))
            .child(self.close_button(on_close))
    }

    fn close_button(&self, on_close: impl Fn(&mut Window, &mut App) + 'static) -> impl IntoElement {
        let button = div().id("cerrar-dialogo").test_support();
        let button = button.track_focus(&self.close).role(Role::Button);
        let button = button.aria_label("Cerrar").cursor_pointer();
        let button = button.flex().flex_none().items_center().justify_center();
        let button = button.size(px(CONTROL_HEIGHT)).rounded(px(BUTTON_RADIUS));
        // At rest the ring has the colour of the card, so focusing moves nothing.
        let button = button.border_2().border_color(Tea::CARD);
        let button = button.focus(|s| s.border_color(Tea::WINE));
        let button = button.hover(|s| s.bg(Tea::SOFT));
        let icon = svg().data(CLOSE_ICON).size(px(ICON_SIZE));
        button
            .on_click(move |_, window, cx| on_close(window, cx))
            .child(icon.text_color(Tea::INK))
    }
}

#[cfg(test)]
mod tests {
    use super::Dialog;
    use crate::{
        metrics::*,
        scroll::{page_key, reveal_on_focus, scroll_area},
        selector::{Choice, Selector},
        theme::RosaDeTe as Tea,
    };
    use gpui_kit::{
        App, AppContext, Background, Bounds, Context, Entity, FocusHandle, InteractiveElement,
        IntoElement, KeyDownEvent, Modifiers, ParentElement, Pixels, Render, Role, ScrollDelta,
        ScrollEvent, ScrollHandle, StatefulInteractiveElement, Styled, TestAppContext,
        VisualTestContext, Window,
        base::{Input, Root, TestSupportExt, input::InputState, test_support},
        div, point, px, size,
        test::TestWindowExt,
    };

    const TITLE: &str = "Prueba";
    /// Every control of the dialog, in the order Tab visits them.
    const INSIDE: [&str; 5] = [CLOSE, "input-state", "lista", "uno", "dos"];
    const CLOSE: &str = "cerrar-dialogo";

    struct Screen {
        dialog: Dialog,
        input: Entity<InputState>,
        selector: Entity<Selector>,
        inside: [FocusHandle; 2],
        behind: [FocusHandle; 2],
        behind_scroll: ScrollHandle,
        closed: usize,
        clicked: Vec<&'static str>,
    }

    impl Screen {
        fn button(
            &self,
            id: &'static str,
            focus: &FocusHandle,
            cx: &mut Context<Self>,
        ) -> impl IntoElement {
            let button = div().id(id).test_support().track_focus(focus);
            let button = button.h(px(CONTROL_HEIGHT)).flex_none();
            let button = button.on_click(cx.listener(move |s, _, _, _| s.clicked.push(id)));
            reveal_on_focus(button, id, focus)
        }
    }

    impl Render for Screen {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let behind = div().flex().flex_col();
            let behind = behind
                .child(self.button("atras-uno", &self.behind[0], cx))
                .child(self.button("atras-dos", &self.behind[1], cx))
                .child(div().h(px(2000.)).flex_none());
            let editor = gpui_kit::Focusable::focus_handle(self.input.read(cx), cx);
            let field = div().id("campo").test_support().h(px(CONTROL_HEIGHT));
            let field = field.flex_none().child(Input::new(&self.input));
            let content = div()
                .flex()
                .flex_col()
                .gap(px(SPACING[3]))
                .child(reveal_on_focus(field, "campo", &editor))
                .child(self.selector.clone())
                .child(self.button("uno", &self.inside[0], cx))
                .child(self.button("dos", &self.inside[1], cx));
            let this = cx.entity();
            let close = move |_: &mut Window, cx: &mut App| this.update(cx, |s, _| s.closed += 1);
            let dialog = self.dialog.render(TITLE, content, close, window, cx);
            let area = scroll_area("atras", &self.behind_scroll, behind);
            // Like the shell, it scrolls with the page keys that reach it.
            let root = div().size_full().on_key_down(cx.listener(|s, event, _, _| {
                let KeyDownEvent { keystroke, .. } = event;
                if let Some(movement) = page_key(keystroke) {
                    movement.apply(&s.behind_scroll);
                }
            }));
            root.child(area).child(dialog)
        }
    }

    fn open(cx: &mut TestAppContext) -> (Entity<Screen>, &mut VisualTestContext) {
        cx.update(gpui_kit::init);
        let mut screen = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let choice = |n: usize| Choice {
                value: format!("v{n}"),
                label: format!("Opción {n}"),
                detail: None,
            };
            let choices = (0..3).map(choice).collect();
            let view = cx.new(|cx| Screen {
                dialog: Dialog::new(cx),
                input: cx.new(|cx| InputState::new(window, cx)),
                selector: cx.new(|cx| Selector::new("lista", "Lista", "Elegí", choices, cx)),
                inside: [0, 1].map(|_| cx.focus_handle().tab_stop(true)),
                behind: [0, 1].map(|_| cx.focus_handle().tab_stop(true)),
                behind_scroll: ScrollHandle::new(),
                closed: 0,
                clicked: Vec::new(),
            });
            screen = Some(view.clone());
            Root::new(view, window, cx)
        });
        let screen = screen.unwrap();
        resize(cx, 800., 700.);
        cx.update(|w, cx| {
            screen.update(cx, |screen, cx| screen.dialog.focus_close(w, cx));
            frame(w, cx);
        });
        (screen, cx)
    }

    fn resize(cx: &mut VisualTestContext, width: f32, height: f32) {
        cx.simulate_resize(size(px(width), px(height)));
        cx.update(frame);
    }

    /// Two frames: the second one draws what the first one revealed.
    fn frame(window: &mut Window, cx: &mut App) {
        for _ in 0..2 {
            test_support::begin_frame(window);
            window.render_frame(cx);
        }
    }

    fn keys(window: &mut Window, cx: &mut App, keys: &[&str]) {
        for key in keys {
            window.press(key, cx);
            frame(window, cx);
        }
    }

    fn focused(window: &Window) -> Vec<&'static str> {
        let all = INSIDE.into_iter().chain(["atras-uno", "atras-dos"]);
        let is = |id: &&'static str| window.find(*id).focused() == Some(true);
        all.filter(is).collect()
    }

    fn popup(window: &Window) -> Bounds<Pixels> {
        window.find("caja-dialogo").bounds()
    }

    /// The thumbs painted inside the dialog, in window pixels: (left, right).
    fn thumbs(window: &Window) -> Vec<(f32, f32)> {
        let scale = window.scale_factor();
        let muted = Background::from(Tea::MUTED);
        let inside = popup(window);
        let quads = window.painted_quads().into_iter();
        quads
            .filter(|q| q.background == muted)
            .filter(|q| q.bounds.size.width.0 == SCROLLBAR_WIDTH * scale)
            .map(|q| {
                let left = q.bounds.origin.x.0 / scale;
                (left, left + SCROLLBAR_WIDTH)
            })
            .filter(|(left, _)| px(*left) >= inside.left() && px(*left) < inside.right())
            .collect()
    }

    fn wheel(cx: &mut VisualTestContext, x: f32, y: f32) {
        cx.simulate_event(ScrollEvent {
            position: point(px(x), px(y)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-200.))),
            ..Default::default()
        });
        cx.update(frame);
    }

    #[gpui_kit::test]
    fn es_un_dialogo_con_el_nombre_del_titulo_y_una_x_llamada_cerrar(cx: &mut TestAppContext) {
        let (_, cx) = open(cx);
        cx.update(|w, _| {
            let dialog = test_support::snapshots(w)
                .into_iter()
                .find(|element| element.role() == Some(Role::Dialog))
                .unwrap();
            assert_eq!(dialog.label(), Some(TITLE));
            let close = w.find(CLOSE);
            assert_eq!(close.role(), Some(Role::Button));
            assert_eq!(close.label(), Some("Cerrar"));
            assert_eq!(close.bounds().size, size(px(40.), px(40.)));
            assert_eq!(focused(w), [CLOSE]);
            let shade = Background::from(Tea::SHADE);
            let whole = 800. * 700. * w.scale_factor() * w.scale_factor();
            assert!(w.painted_quads().into_iter().any(|q| {
                q.background == shade && q.bounds.size.width.0 * q.bounds.size.height.0 == whole
            }));
        });
    }

    #[gpui_kit::test]
    fn tab_y_mayus_tab_dan_la_vuelta_sin_salir(cx: &mut TestAppContext) {
        let (_, cx) = open(cx);
        cx.update(|w, cx| {
            let once = INSIDE[1..].iter().chain(&INSIDE[..1]);
            for &expected in once.clone().chain(once) {
                keys(w, cx, &["tab"]);
                assert_eq!(focused(w), [expected]);
            }
            for expected in INSIDE.into_iter().rev().chain(["dos"]) {
                keys(w, cx, &["shift-tab"]);
                assert_eq!(focused(w), [expected]);
            }
        });
    }

    #[gpui_kit::test]
    fn enter_y_espacio_activan_una_sola_vez(cx: &mut TestAppContext) {
        let (screen, cx) = open(cx);
        cx.update(|w, cx| {
            for (count, key) in [(1, "enter"), (2, "space")] {
                keys(w, cx, &[key]);
                assert_eq!(screen.read(cx).closed, count, "{key}");
            }
            keys(w, cx, &["tab", "tab", "tab"]);
            for (count, key) in [(1, "enter"), (2, "space")] {
                keys(w, cx, &[key]);
                assert_eq!(screen.read(cx).clicked, vec!["uno"; count], "{key}");
            }
            w.click(CLOSE, cx);
            frame(w, cx);
            assert_eq!(screen.read(cx).closed, 3);
        });
    }

    #[gpui_kit::test]
    fn escape_cierra_la_lista_y_despues_pide_cerrar_una_vez(cx: &mut TestAppContext) {
        let (screen, cx) = open(cx);
        cx.update(|w, cx| {
            keys(w, cx, &["escape"]);
            assert_eq!(screen.read(cx).closed, 1);
            keys(w, cx, &["tab", "escape"]);
            assert_eq!(screen.read(cx).closed, 2, "desde un campo de texto");
            keys(w, cx, &["tab", "down"]);
            assert_eq!(w.find("lista").expanded(), Some(true));
            keys(w, cx, &["escape"]);
            assert_eq!(w.find("lista").expanded(), Some(false));
            assert_eq!(screen.read(cx).closed, 2);
            assert_eq!(focused(w), ["lista"]);
            keys(w, cx, &["escape"]);
            assert_eq!(screen.read(cx).closed, 3);
        });
    }

    #[gpui_kit::test]
    fn ni_el_clic_ni_la_rueda_llegan_atras(cx: &mut TestAppContext) {
        let (screen, cx) = open(cx);
        cx.update(|w, cx| keys(w, cx, &["tab", "tab", "tab"]));
        let behind = cx.update(|w, _| w.find("atras-uno").bounds());
        for at in [behind.center(), point(px(5.), px(600.))] {
            cx.simulate_click(at, Modifiers::none());
            cx.update(|w, cx| {
                frame(w, cx);
                let screen = screen.read(cx);
                assert_eq!((screen.closed, screen.clicked.len()), (0, 0));
                assert_eq!(focused(w), ["uno"]);
            });
        }
        wheel(cx, 5., 600.);
        cx.update(|_, cx| assert_eq!(screen.read(cx).behind_scroll.offset().y, px(0.)));
    }

    #[gpui_kit::test]
    fn la_lista_desplegada_se_elige_con_un_clic(cx: &mut TestAppContext) {
        let (screen, cx) = open(cx);
        cx.update(|w, cx| {
            w.click("lista", cx);
            frame(w, cx);
            // Painted after the card, so it is seen over it: a click would reach it anyway.
            let scale = w.scale_factor();
            let quads = w.painted_quads();
            let at = |found: Bounds<Pixels>| {
                let width = f32::from(found.size.width) * scale;
                let top = f32::from(found.top()) * scale;
                quads
                    .iter()
                    .position(|q| q.bounds.size.width.0 == width && q.bounds.origin.y.0 == top)
                    .unwrap()
            };
            assert!(at(w.within("lista").find("options").bounds()) > at(popup(w)));
            // The third option falls over the buttons below the field.
            w.within("lista").click(("option", 2_usize), cx);
            frame(w, cx);
            let screen = screen.read(cx);
            assert_eq!(screen.selector.read(cx).value(), Some("v2"));
            assert!(screen.clicked.is_empty());
        });
    }

    #[gpui_kit::test]
    fn en_una_ventana_baja_se_mueve_el_contenido_y_la_x_no(cx: &mut TestAppContext) {
        let (screen, cx) = open(cx);
        resize(cx, 800., 300.);
        cx.update(|w, cx| {
            let y = |cx: &App| screen.read(cx).dialog.scroll.offset().y;
            let close = w.find(CLOSE).bounds();
            assert_eq!(popup(w).size.height, px(300. - 2. * DIALOG_MARGIN));
            keys(w, cx, &["pagedown"]);
            assert!(y(cx) < px(0.));
            keys(w, cx, &["end"]);
            let end = -screen.read(cx).dialog.scroll.max_offset().y;
            assert_eq!(y(cx), end);
            keys(w, cx, &["pageup"]);
            assert!(y(cx) > end);
            keys(w, cx, &["home"]);
            assert_eq!(y(cx), px(0.));
            assert_eq!(screen.read(cx).behind_scroll.offset().y, px(0.));
            assert_eq!(w.find(CLOSE).bounds(), close);
            let back = ["shift-tab"; 5];
            for key in ["tab"; 5].into_iter().chain(back) {
                keys(w, cx, &[key]);
                let id = focused(w)[0];
                if id == CLOSE {
                    continue;
                }
                let (area, found) = (w.find("dialogo").bounds(), w.find(id).bounds());
                assert!(found.top() >= area.top(), "{id}");
                assert!(found.bottom() <= area.bottom(), "{id}");
            }
            keys(w, cx, &["end"]);
            screen.read(cx).dialog.reset();
            assert_eq!(y(cx), px(0.));
        });
    }

    #[gpui_kit::test]
    fn las_teclas_de_pagina_no_llegan_atras_aunque_todo_quepa(cx: &mut TestAppContext) {
        let (screen, cx) = open(cx);
        cx.update(|w, cx| {
            keys(w, cx, &["pagedown", "end"]);
            assert_eq!(screen.read(cx).behind_scroll.offset().y, px(0.));
        });
    }

    #[gpui_kit::test]
    fn la_barra_aparece_solo_si_no_cabe_y_no_cruza_los_campos(cx: &mut TestAppContext) {
        let (screen, cx) = open(cx);
        cx.update(|w, _| {
            assert!(thumbs(w).is_empty());
            let (area, last) = (w.find("dialogo").bounds(), w.find("dos").bounds());
            assert_eq!(area.bottom() - last.bottom(), px(DIALOG_PADDING));
            assert_eq!(popup(w).bottom() - area.bottom(), px(1.));
        });
        resize(cx, 800., 300.);
        cx.update(|w, _| {
            let bars = thumbs(w);
            assert_eq!(bars.len(), 1);
            for id in &INSIDE[1..] {
                assert!(w.find(*id).bounds().right() <= px(bars[0].0), "{id}");
            }
        });
        cx.update(|w, cx| keys(w, cx, &["end"]));
        resize(cx, 800., 700.);
        cx.update(|w, cx| {
            assert!(thumbs(w).is_empty());
            assert_eq!(screen.read(cx).dialog.scroll.offset().y, px(0.));
        });
    }

    #[gpui_kit::test]
    fn queda_centrado_con_el_ancho_pedido(cx: &mut TestAppContext) {
        let (_, cx) = open(cx);
        for (width, expected) in [(360., 360. - 2. * DIALOG_MARGIN), (1280., DIALOG_WIDTH)] {
            resize(cx, width, 700.);
            cx.update(|w, _| {
                let found = popup(w);
                assert_eq!(found.size.width, px(expected));
                let off = found.center() - point(px(width / 2.), px(350.));
                assert!(off.x.abs() < px(1.) && off.y.abs() < px(1.), "{off:?}");
                assert!(found.top() >= px(DIALOG_MARGIN));
            });
        }
    }
}
