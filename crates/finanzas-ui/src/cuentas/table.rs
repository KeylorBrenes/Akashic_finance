use super::{state::Row, texts};
use akashic_ui::{
    metrics::*,
    scroll::{reveal_on_focus, side_bar},
    theme::RosaDeTe as Tea,
};
use gpui_kit::{
    base::{ElementExt, TestTextExt},
    prelude::*,
    *,
};

/// Share of the table width that each column takes; they add up to one.
const SHARES: [f32; 7] = [0.13, 0.14, 0.10, 0.08, 0.09, 0.23, 0.23];
/// Arrow presses that cross the visible width of the table.
const PRESSES_PER_WIDTH: f32 = 4.;

/// `scroll` holds the sideways position and `page` is the area around the table. While it
/// does not fit, `focus` is a Tab stop; once it fits again, the focus goes to `fallback`.
pub(super) fn table(
    rows: Vec<Row>,
    scroll: &ScrollHandle,
    page: &ScrollHandle,
    focus: &FocusHandle,
    fallback: &FocusHandle,
) -> Div {
    let head = line(texts::COLUMNS.map(String::from));
    let head = head.text_color(Tea::MUTED).text_size(px(CONTROL_SIZE));
    let body = div().flex().flex_col().w_full();
    let body = body.min_w(px(ACCOUNTS_TABLE_WIDTH)).child(head);
    let body = body.children(rows.into_iter().map(line));
    let area = div().id("cuentas-tabla").test_support();
    let area = area.w_full().overflow_x_scroll().track_scroll(scroll);
    // Without it, the vertical wheel over the table would move it sideways.
    let area = area.restrict_scroll_to_axis();
    // The ring and its gap are always there, so nothing moves when it shows.
    let area = area.p(px(SPACING[1])).rounded(px(BUTTON_RADIUS));
    let area = area
        .border(px(FOCUS_RING))
        .border_color(transparent_black());
    let drawn = overflows(scroll);
    let area = area.when(drawn, |area| tab_stop(area, scroll, focus));
    // Outside the space of the table, so that the ring takes no width from the columns.
    let outside = -(FOCUS_RING + SPACING[1]);
    let area = area.child(body).child(reach());
    let frame = div().relative().m(px(outside)).child(area);
    let frame = frame.child(side_bar("cuentas-barra", scroll, page));
    let frame = frame.on_prepaint(follow_fit(drawn, scroll, focus, fallback));
    reveal_on_focus(frame, "cuentas-tabla-reveal", focus)
}

/// GPUI's sideways range falls short by the two borders of the area: this mark, as wide as
/// them past the columns, adds it, so that the gap also shows after the last one.
fn reach() -> Div {
    let past = SPACING[1] + ACCOUNTS_TABLE_WIDTH;
    div()
        .absolute()
        .left(px(past))
        .w(px(FOCUS_RING + FOCUS_RING))
}

/// As measured the last time the table was drawn.
fn overflows(scroll: &ScrollHandle) -> bool {
    scroll.max_offset().x > px(0.)
}

fn tab_stop<E: StatefulInteractiveElement>(
    area: E,
    scroll: &ScrollHandle,
    focus: &FocusHandle,
) -> E {
    let scroll = scroll.clone();
    let area = area.track_focus(focus).role(Role::Group);
    let area = area.aria_label(texts::TABLE);
    let area = area.focus(|s| s.border_color(Tea::WINE));
    area.on_key_down(move |event, window, cx| sideways(&event.keystroke, &scroll, window, cx))
}

/// The left and right arrows move the table; every other key goes on to the screen.
fn sideways(keystroke: &Keystroke, scroll: &ScrollHandle, window: &mut Window, cx: &mut App) {
    let step = scroll.bounds().size.width / PRESSES_PER_WIDTH;
    let delta = match keystroke.key.as_str() {
        _ if keystroke.modifiers.modified() => return,
        "left" => step,
        "right" => -step,
        _ => return,
    };
    cx.stop_propagation();
    let offset = scroll.offset();
    let x = (offset.x + delta).clamp(-scroll.max_offset().x, px(0.));
    scroll.set_offset(point(x, offset.y));
    window.refresh();
}

/// Whether the table fits is only known once drawn: when that changes, draw it again.
fn follow_fit(
    drawn: bool,
    scroll: &ScrollHandle,
    focus: &FocusHandle,
    fallback: &FocusHandle,
) -> impl FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static {
    let (scroll, focus, fallback) = (scroll.clone(), focus.clone(), fallback.clone());
    move |_, window, _| {
        if overflows(&scroll) == drawn {
            return;
        }
        window.on_next_frame(move |window, cx| {
            if drawn && focus.is_focused(window) {
                window.focus(&fallback, cx);
            }
            window.refresh();
        });
    }
}

fn line(cells: Row) -> Div {
    let line = div().flex().gap(px(SPACING[3])).py(px(SPACING[2]));
    let line = line.border_b_1().border_color(Tea::LINE);
    line.children(cells.into_iter().zip(SHARES).map(cell))
}

fn cell((value, share): (String, f32)) -> Div {
    let shared = SharedString::from(value.clone());
    let cell = div().w(relative(share)).min_w(px(0.));
    cell.child(shared.test_text(value))
}

#[cfg(test)]
#[core::prelude::v1::test]
fn las_columnas_llenan_el_ancho_de_la_tabla() {
    assert!((SHARES.iter().sum::<f32>() - 1.).abs() < 1e-6);
}

#[cfg(test)]
mod tests {
    use crate::api::{
        entities::tests::Source,
        health::tests::{HEALTH, Reply, SESSION, serve},
    };
    use crate::cuentas::texts;
    use crate::cuentas::view::tests::{focused, press, rendered};
    use akashic_ui::{metrics::*, theme::RosaDeTe as Tea};
    use gpui_kit::{
        App, Background, Pixels, ScrollDelta, TestAppContext, VisualTestContext, Window,
        base::test_support, point, px, size, test::TestWindowExt,
    };
    use std::sync::Arc;

    /// The accounts screen with eight entities, taller and wider than a small window.
    fn open(cx: &mut TestAppContext, width: f32, height: f32) -> VisualTestContext {
        let entities: Vec<String> = (0..8)
            .map(|n| format!(r#"{{"id":"{n}","name":"Banco {n}","senders":["a{n}@b.c"]}}"#))
            .collect();
        let entities: &'static str = format!("[{}]", entities.join(",")).leak();
        let (url, _) = serve(vec![
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
            Reply::new("GET", "entities", 200, entities),
            Reply::new("GET", "accounts", 200, "[]"),
        ]);
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| crate::shell::root(url, token, w, cx));
        cx.simulate_resize(size(px(width), px(height)));
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            w.click("nav-cuentas", cx);
        });
        cx.run_until_parked();
        cx.update(settle);
        cx.clone()
    }

    fn settle(window: &mut Window, cx: &mut App) {
        for _ in 0..3 {
            rendered(window, cx);
            window.simulate_next_frame(cx);
        }
    }

    fn resize(cx: &mut VisualTestContext, width: f32, height: f32) {
        cx.simulate_resize(size(px(width), px(height)));
        cx.update(settle);
    }

    fn at(window: &Window, text: &str) -> gpui_kit::Point<Pixels> {
        let texts = test_support::texts(window);
        texts
            .iter()
            .find(|t| t.text() == text)
            .unwrap()
            .bounds()
            .origin
    }

    /// Where each horizontal thumb ends, from the top of the window.
    fn bars(window: &Window) -> Vec<f32> {
        let scale = window.scale_factor();
        let muted = Background::from(Tea::MUTED);
        let quads = window.painted_quads().into_iter();
        let thin = quads
            .filter(|q| q.background == muted && q.bounds.size.height.0 == SCROLLBAR_WIDTH * scale);
        thin.map(|q| (q.bounds.origin.y.0 + q.bounds.size.height.0) / scale)
            .collect()
    }

    #[gpui_kit::test]
    fn las_flechas_recorren_la_tabla_angosta_sin_pasar_de_los_extremos(cx: &mut TestAppContext) {
        let mut cx = open(cx, 360., 500.);
        cx.update(|w, cx| {
            press(w, cx, &["tab", "tab", "tab"]);
            assert!(focused(w, "cuentas-tabla"));
            let start = at(w, "Entidad");
            let width = w.find("cuentas-tabla").bounds().size.width;
            press(w, cx, &["right"]);
            assert!((start.x - at(w, "Entidad").x - width / 4.).abs() < px(1.));
            let one = at(w, "Entidad");
            press(
                w,
                cx,
                &["ctrl-right", "shift-right", "alt-left", "up", "down"],
            );
            assert_eq!(at(w, "Entidad"), one);
            press(w, cx, &["right"; 40]);
            let end = at(w, "Entidad");
            assert!(rendered(w, cx).iter().any(|t| t == "a0@b.c"));
            press(w, cx, &["right"]);
            assert_eq!(at(w, "Entidad"), end);
            for (key, moves_down) in [("pagedown", true), ("end", true), ("home", false)] {
                press(w, cx, &[key]);
                settle(w, cx);
                assert_eq!(at(w, "Entidad").x, end.x, "{key}");
                assert_eq!(at(w, "Entidad").y < start.y, moves_down, "{key}");
            }
            press(w, cx, &["end", "pageup"]);
            assert_eq!(at(w, "Entidad").x, end.x);
            press(w, cx, &["home"]);
            press(w, cx, &["left"; 40]);
            assert_eq!(at(w, "Entidad").x, start.x);
        });
    }

    #[gpui_kit::test]
    fn la_tabla_que_cabe_no_tiene_barra_ni_parada_de_tab(cx: &mut TestAppContext) {
        let mut cx = open(cx, 1280., 800.);
        cx.update(|w, cx| {
            assert_eq!(bars(w), Vec::<f32>::new());
            press(w, cx, &["tab", "tab"]);
            assert!(focused(w, "agregar-entidad"));
            press(w, cx, &["tab"]);
            assert!(focused(w, "nav-inicio"));
        });
    }

    #[gpui_kit::test]
    fn la_rueda_vertical_baja_la_pantalla_y_la_barra_sigue_a_la_vista(cx: &mut TestAppContext) {
        let mut cx = open(cx, 360., 700.);
        cx.update(|w, cx| {
            let start = at(w, "Entidad");
            let before = bars(w);
            assert_eq!(before.len(), 1);
            assert!(before[0] > 668. && before[0] <= 700., "{before:?}");
            let down = ScrollDelta::Pixels(point(px(0.), px(-2000.)));
            w.scroll("cuentas-tabla", down, cx);
            rendered(w, cx);
            assert!(at(w, "Entidad").y < start.y);
            assert_eq!(at(w, "Entidad").x, start.x);
            let foot = f32::from(w.find("cuentas-tabla").bounds().bottom());
            let after = bars(w);
            assert_eq!(after.len(), 1);
            assert!(
                after[0] > foot - 16. && after[0] <= foot,
                "{after:?} {foot}"
            );
        });
    }

    #[gpui_kit::test]
    fn el_gesto_horizontal_no_mueve_la_pantalla(cx: &mut TestAppContext) {
        let mut cx = open(cx, 360., 700.);
        cx.update(|w, cx| {
            let start = at(w, "Entidad");
            let sideways = ScrollDelta::Pixels(point(px(-100.), px(0.)));
            w.scroll("cuentas-tabla", sideways, cx);
            rendered(w, cx);
            assert_eq!(at(w, "Entidad"), point(start.x - px(100.), start.y));
            w.scroll("agregar-entidad", sideways, cx);
            rendered(w, cx);
            assert_eq!(at(w, "Entidad").y, start.y);
        });
    }

    #[gpui_kit::test]
    fn al_caber_la_tabla_enfocada_el_foco_pasa_a_agregar_entidad(cx: &mut TestAppContext) {
        let mut cx = open(cx, 360., 500.);
        cx.update(|w, cx| press(w, cx, &["tab", "tab", "tab"]));
        resize(&mut cx, 360., 700.);
        cx.update(|w, _| {
            assert!(focused(w, "cuentas-tabla"));
            assert_eq!(bars(w).len(), 1);
        });
        resize(&mut cx, 1280., 700.);
        cx.update(|w, _| {
            assert!(focused(w, "agregar-entidad"));
            assert_eq!(bars(w), Vec::<f32>::new());
        });
        resize(&mut cx, 360., 700.);
        cx.update(|w, cx| press(w, cx, &["shift-tab"]));
        resize(&mut cx, 1280., 700.);
        cx.update(|w, _| assert!(focused(w, "agregar-cuenta")));
    }

    #[gpui_kit::test]
    fn el_anillo_deja_aire_alrededor_sin_mover_las_columnas(cx: &mut TestAppContext) {
        let mut cx = open(cx, 360., 1400.);
        cx.update(|w, cx| {
            let start = at(w, "Entidad");
            assert_eq!(start.x - at(w, texts::PRIVACY).x, px(1. + SPACING[4]));
            press(w, cx, &["tab", "tab", "tab"]);
            assert_eq!(at(w, "Entidad"), start);
            let scale = w.scale_factor();
            let wine = gpui_kit::Hsla::from(Tea::WINE);
            let mut quads = w.painted_quads().into_iter();
            // The other wine border is the primary button, much narrower than the table.
            let ring = quads
                .find(|q| q.border_color == wine && q.bounds.size.width.0 > 200. * scale)
                .unwrap();
            assert_eq!(ring.corner_radii.top_left.0, BUTTON_RADIUS * scale);
            let ring = ring.bounds;
            let gap = FOCUS_RING + SPACING[1];
            let left = f32::from(start.x) - gap;
            assert_eq!(ring.origin.x.0 / scale, left);
            let top = f32::from(start.y) - SPACING[2] - gap;
            assert_eq!(ring.origin.y.0 / scale, top);
            // The bar stays in the gap, under the line that closes the last row.
            let foot = (ring.origin.y.0 + ring.size.height.0) / scale;
            let line = f32::from(at(w, "a7@b.c").y) - SPACING[2];
            let line = line + f32::from(at(w, "a7@b.c").y - at(w, "a6@b.c").y);
            assert_eq!(foot, line + gap);
            let bar = bars(w)[0];
            assert!(bar - SCROLLBAR_WIDTH >= line && bar <= foot, "{bar} {line}");
            press(w, cx, &["right"; 40]);
            let end = f32::from(at(w, "Entidad").x) + ACCOUNTS_TABLE_WIDTH + gap;
            assert_eq!((ring.origin.x.0 + ring.size.width.0) / scale, end);
        });
    }

    #[gpui_kit::test]
    fn cancelar_un_formulario_deja_la_tabla_donde_estaba(cx: &mut TestAppContext) {
        let mut cx = open(cx, 360., 700.);
        let aside = cx.update(|w, cx| {
            let start = at(w, "Entidad");
            press(w, cx, &["tab", "tab", "tab"]);
            press(w, cx, &["right"; 40]);
            let aside = at(w, "Entidad");
            assert!(aside.x < start.x);
            w.click("agregar-entidad", cx);
            settle(w, cx);
            w.click("cancelar-entidad", cx);
            aside
        });
        cx.update(|w, cx| {
            settle(w, cx);
            assert_eq!(at(w, "Entidad"), aside);
        });
    }
}
