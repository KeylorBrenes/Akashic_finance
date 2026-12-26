//! Scrolling with visible scrollbars, and what keeps the focus in sight.

use crate::{metrics::*, theme::RosaDeTe as Tea};
use gpui_kit::{
    App, Bounds, Div, ElementId, FocusHandle, InteractiveElement, IntoElement, Keystroke,
    ParentElement, Pixels, Point, ScrollHandle, Size, StatefulInteractiveElement, Styled, Window,
    base::{ElementExt, Scrollbar, ScrollbarHandle, ScrollbarMode, TestSupportExt},
    div, point, px, transparent_black,
};

/// `content` in an area that fills its parent and scrolls down when it does not fit.
/// `handle` holds the position; a focused control that asks to be revealed moves it.
pub fn scroll_area(
    id: impl Into<ElementId>,
    handle: &ScrollHandle,
    content: impl IntoElement,
) -> Div {
    let scrolled = scrolled(id, handle).size_full().child(content);
    with_bar(div().relative().size_full(), scrolled, handle)
}

/// The part of a scroll area that moves, still without a size.
fn scrolled(
    id: impl Into<ElementId>,
    handle: &ScrollHandle,
) -> impl IntoElement + Styled + ParentElement {
    let followed = handle.clone();
    let scrolled = div().on_children_prepainted(move |_, window, _| reveal(&followed, window));
    let scrolled = scrolled.id(id).test_support();
    let scrolled = scrolled.track_scroll(handle).overflow_y_scroll();
    // Without it, a sideways gesture would move the area up and down.
    scrolled.restrict_scroll_to_axis()
}

fn with_bar(area: Div, scrolled: impl IntoElement, handle: &ScrollHandle) -> Div {
    let bar = styled(Scrollbar::vertical(handle));
    area.child(scrolled).child(layer(bar))
}

/// Like `scroll_area`, but as tall as its content, up to the height its parent leaves it.
pub fn fitted_scroll_area(
    id: impl Into<ElementId>,
    handle: &ScrollHandle,
    content: impl IntoElement,
) -> Div {
    let scrolled = scrolled(id, handle).min_h(px(0.)).child(content);
    let area = div().relative().flex().flex_col().min_h(px(0.));
    with_bar(area, scrolled, handle)
}

/// The horizontal scrollbar of `handle`, to lay over what it scrolls: at the foot of the
/// part of it that shows inside `within`.
pub fn side_bar(id: impl Into<ElementId>, handle: &ScrollHandle, within: &ScrollHandle) -> Div {
    let shown = Shown {
        content: handle.clone(),
        within: within.clone(),
    };
    layer(styled(Scrollbar::horizontal(&shown)).id(id))
}

fn layer(bar: Scrollbar) -> Div {
    div().absolute().top_0().left_0().size_full().child(bar)
}

/// `content` as its scrollbar sees it from inside `within`. Read while drawing, so the bar
/// is never a frame behind.
#[derive(Clone)]
struct Shown {
    content: ScrollHandle,
    within: ScrollHandle,
}

impl ScrollbarHandle for Shown {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.content.bounds().intersect(&self.within.bounds())
    }

    fn offset(&self) -> Point<Pixels> {
        self.content.offset()
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.content.set_offset(offset);
    }

    fn content_size(&self) -> Size<Pixels> {
        ScrollbarHandle::content_size(&self.content)
    }
}

/// The look of every scrollbar: a thumb on the background, shown while something is left out.
fn styled(bar: Scrollbar) -> Scrollbar {
    bar.mode(ScrollbarMode::Always).styles(|styles| {
        let clear = transparent_black();
        let thumb = |t: gpui_kit::base::ScrollbarThumbStyle| {
            let t = t.bg(Tea::MUTED).width(px(SCROLLBAR_WIDTH));
            t.min_length(px(CONTROL_HEIGHT))
        };
        let track = |t: gpui_kit::base::ScrollbarTrackStyle| t.bg(clear).border_color(clear);
        let styles = styles.thumb(thumb).thumb_hover(thumb).thumb_active(thumb);
        styles.track(track).track_hover(track).track_active(track)
    })
}

/// Moves `handle` for the control that asked to be revealed in this frame, if any.
fn reveal(handle: &ScrollHandle, window: &mut Window) {
    let Some(target) = window.take_autoscroll() else {
        return;
    };
    let offset = handle.offset();
    let next = within_range(handle, reveal_offset(handle.bounds(), target, offset));
    if next != offset {
        handle.set_offset(next);
        // The content is already placed: draw it again where it now belongs.
        window.on_next_frame(|window, _| window.refresh());
    }
}

/// Offsets run from zero, at the start, down to minus what is left out.
fn within_range(handle: &ScrollHandle, offset: Point<Pixels>) -> Point<Pixels> {
    let y = offset.y.clamp(-handle.max_offset().y, px(0.));
    point(offset.x, y)
}

/// The smallest change of `offset` that leaves `target` inside `viewport`, both in window
/// coordinates. A target taller than the viewport shows its start. Only `y` changes.
pub fn reveal_offset(
    viewport: Bounds<Pixels>,
    target: Bounds<Pixels>,
    offset: Point<Pixels>,
) -> Point<Pixels> {
    let above = viewport.top() - target.top();
    let below = target.bottom() - viewport.bottom();
    let delta = if above > px(0.) || target.size.height > viewport.size.height {
        above
    } else {
        -below.max(px(0.))
    };
    point(offset.x, offset.y + delta)
}

/// Asks the scroll area around `control` to show it when it gains the focus.
pub fn reveal_on_focus<E: ParentElement>(
    control: E,
    id: impl Into<ElementId>,
    focus: &FocusHandle,
) -> E {
    let (id, focus) = (id.into(), focus.clone());
    control.on_prepaint(move |bounds, window, cx| request_reveal(id, &focus, bounds, window, cx))
}

fn request_reveal(
    id: ElementId,
    focus: &FocusHandle,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let focused = focus.is_focused(window);
    let before = window.use_keyed_state(id, cx, |_, _| false);
    if *before.read(cx) == focused {
        return;
    }
    before.update(cx, |before, _| *before = focused);
    // With room for the focus ring around the control.
    let target = bounds.dilate(px(SPACING[1]));
    // A press focuses before it releases: moving now would take the control from under it.
    let pressed = !window.last_input_was_keyboard() && target.contains(&window.mouse_position());
    if focused && !pressed {
        window.request_autoscroll(target);
    }
}

/// A movement of the whole area, asked from the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageMove {
    Up,
    Down,
    Top,
    Bottom,
}

/// The movement a key asks for. With Ctrl, Alt, Shift or the platform key, none.
pub fn page_key(keystroke: &Keystroke) -> Option<PageMove> {
    let held = keystroke.modifiers;
    if held.control || held.alt || held.shift || held.platform {
        return None;
    }
    match keystroke.key.as_str() {
        "pageup" => Some(PageMove::Up),
        "pagedown" => Some(PageMove::Down),
        "home" => Some(PageMove::Top),
        "end" => Some(PageMove::Bottom),
        _ => None,
    }
}

impl PageMove {
    pub fn apply(self, handle: &ScrollHandle) {
        let offset = handle.offset();
        // One control less than the area, so the line being read stays in sight.
        let page = (handle.bounds().size.height - px(CONTROL_HEIGHT)).max(px(CONTROL_HEIGHT));
        let y = match self {
            Self::Up => offset.y + page,
            Self::Down => offset.y - page,
            Self::Top => px(0.),
            Self::Bottom => -handle.max_offset().y,
        };
        handle.set_offset(within_range(handle, point(offset.x, y)));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{
        PageMove, fitted_scroll_area, page_key, reveal_offset, reveal_on_focus, scroll_area,
    };
    use crate::{metrics::*, theme::RosaDeTe as Tea};
    use gpui_kit::{
        App, Background, Bounds, Context, FocusHandle, InteractiveElement, IntoElement, Keystroke,
        ParentElement, Pixels, Render, ScrollDelta, ScrollHandle, StatefulInteractiveElement,
        Styled, TestAppContext, VisualTestContext, Window,
        base::{TestSupportExt, test_support},
        div, point, px, size,
        test::TestWindowExt,
    };

    fn rect(top: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(0.), px(top)), size(px(10.), px(height)))
    }

    #[test]
    fn mueve_lo_minimo_por_encima_por_debajo_y_alinea_el_comienzo_de_lo_alto() {
        let view = rect(100., 200.);
        let y = |target| reveal_offset(view, target, point(px(3.), px(-50.))).y;
        assert_eq!(y(rect(60., 40.)), px(-10.));
        assert_eq!(y(rect(320., 40.)), px(-110.));
        assert_eq!(y(rect(250., 300.)), px(-200.));
        assert_eq!(y(rect(120., 40.)), px(-50.));
        let moved = reveal_offset(view, rect(320., 40.), point(px(3.), px(0.)));
        assert_eq!(moved.x, px(3.));
    }

    #[test]
    fn sobre_una_cuadricula_deja_el_rectangulo_a_la_vista() {
        let view = rect(100., 200.);
        for top in (-300..=600).step_by(20) {
            for height in (20..=400).step_by(20) {
                let (top, height) = (top as f32, height as f32);
                let delta = reveal_offset(view, rect(top, height), point(px(0.), px(0.))).y;
                let moved = rect(top + f32::from(delta), height);
                if height > 200. {
                    assert_eq!(moved.top(), view.top(), "{top} {height}");
                    continue;
                }
                let inside = moved.top() >= view.top() && moved.bottom() <= view.bottom();
                assert!(inside, "{top} {height}");
                if top >= 100. && top + height <= 300. {
                    assert_eq!(delta, px(0.), "{top} {height}");
                }
            }
        }
    }

    #[test]
    fn solo_las_cuatro_teclas_sin_modificadores_mueven() {
        fn parsed(key: &'static str) -> Option<PageMove> {
            page_key(&Keystroke::parse(key).unwrap())
        }
        for (key, movement) in [
            ("pageup", PageMove::Up),
            ("pagedown", PageMove::Down),
            ("home", PageMove::Top),
            ("end", PageMove::Bottom),
        ] {
            assert_eq!(parsed(key), Some(movement));
            for held in ["ctrl", "alt", "shift"] {
                assert_eq!(parsed(format!("{held}-{key}").leak()), None, "{held}-{key}");
            }
        }
        for key in ["up", "down", "tab", "a"] {
            assert_eq!(parsed(key), None, "{key}");
        }
    }

    struct Rows {
        handle: ScrollHandle,
        focus: Vec<FocusHandle>,
        shown: usize,
        clicked: Vec<usize>,
    }

    impl Render for Rows {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let rows = (0..self.shown).map(|n| {
                let row = div().id(("row", n)).test_support().h(px(CONTROL_HEIGHT));
                let row = row.flex_none().track_focus(&self.focus[n]);
                let row = row.on_click(cx.listener(move |s, _, _, _| s.clicked.push(n)));
                reveal_on_focus(row, ("reveal", n), &self.focus[n])
            });
            let column = div().flex().flex_col().children(rows);
            scroll_area("area", &self.handle, column)
        }
    }

    /// Rows of 40 px in a window 200 px tall.
    fn rows(cx: &mut TestAppContext, shown: usize) -> (gpui_kit::Entity<Rows>, VisualTestContext) {
        cx.update(gpui_kit::init);
        let (view, cx) = cx.add_window_view(|_, cx| Rows {
            handle: ScrollHandle::new(),
            focus: (0..20).map(|_| cx.focus_handle().tab_stop(true)).collect(),
            shown,
            clicked: Vec::new(),
        });
        cx.simulate_resize(size(px(300.), px(200.)));
        cx.update(frame);
        (view, cx.clone())
    }

    /// Two frames: the second one draws what the first one revealed.
    pub(crate) fn frame(window: &mut Window, cx: &mut App) {
        for _ in 0..2 {
            test_support::begin_frame(window);
            window.render_frame(cx);
        }
    }

    /// The thumbs painted in the window, in window pixels: (left, right).
    pub(crate) fn thumbs(window: &Window) -> Vec<(f32, f32)> {
        let scale = window.scale_factor();
        let muted = Background::from(Tea::MUTED);
        let quads = window.painted_quads().into_iter();
        quads
            .filter(|q| q.background == muted)
            .filter(|q| q.bounds.size.width.0 == SCROLLBAR_WIDTH * scale)
            .map(|q| {
                let left = q.bounds.origin.x.0 / scale;
                (left, left + SCROLLBAR_WIDTH)
            })
            .collect()
    }

    #[gpui_kit::test]
    fn la_barra_esta_solo_mientras_algo_no_cabe(cx: &mut TestAppContext) {
        let (view, mut cx) = rows(cx, 3);
        cx.update(|w, _| assert_eq!(thumbs(w).len(), 0));
        for (shown, bars) in [(20, 1), (3, 0), (6, 1)] {
            view.update(&mut cx, |view, cx| {
                view.shown = shown;
                cx.notify();
            });
            cx.update(|w, cx| {
                frame(w, cx);
                assert_eq!(thumbs(w).len(), bars, "{shown} filas");
            });
        }
        // Growing until everything fits goes back to the start.
        view.update(&mut cx, |view, _| PageMove::Bottom.apply(&view.handle));
        for (height, offset, bars) in [(400., 0., 0), (230., 0., 1)] {
            cx.simulate_resize(size(px(300.), px(height)));
            cx.update(|w, cx| {
                frame(w, cx);
                assert_eq!(view.read(cx).handle.offset().y, px(offset));
                assert_eq!(thumbs(w).len(), bars, "{height}");
            });
        }
    }

    #[gpui_kit::test]
    fn la_rueda_y_las_teclas_no_pasan_de_los_extremos(cx: &mut TestAppContext) {
        let (view, mut cx) = rows(cx, 20);
        cx.update(|w, cx| {
            let y = |cx: &App| view.read(cx).handle.offset().y;
            for (delta, expected) in [(-90., -90.), (-5000., -600.), (5000., 0.)] {
                let delta = ScrollDelta::Pixels(point(px(0.), px(delta)));
                w.scroll("area", delta, cx);
                assert_eq!(y(cx), px(expected));
            }
            let handle = view.read(cx).handle.clone();
            for (movement, expected) in [
                (PageMove::Up, 0.),
                (PageMove::Down, -160.),
                (PageMove::Bottom, -600.),
                (PageMove::Down, -600.),
                (PageMove::Up, -440.),
                (PageMove::Top, 0.),
            ] {
                movement.apply(&handle);
                assert_eq!(y(cx), px(expected), "{movement:?}");
            }
        });
    }

    #[gpui_kit::test]
    fn muestra_el_control_al_recibir_el_foco_y_no_vuelve_solo(cx: &mut TestAppContext) {
        let (view, mut cx) = rows(cx, 20);
        cx.update(|w, cx| {
            let focus = view.read(cx).focus.clone();
            let y = |cx: &App| view.read(cx).handle.offset().y;
            w.focus(&focus[10], cx);
            frame(w, cx);
            let shown = w.find(("row", 10_usize));
            assert!(shown.visible());
            assert_eq!(shown.bounds().bottom(), px(200. - SPACING[1]));
            let wheel = ScrollDelta::Pixels(point(px(0.), px(5000.)));
            w.scroll("area", wheel, cx);
            frame(w, cx);
            assert_eq!(y(cx), px(0.));
            w.focus(&focus[11], cx);
            frame(w, cx);
            assert_eq!(y(cx), px(-288.));
            w.focus(&focus[0], cx);
            frame(w, cx);
            assert_eq!(y(cx), px(0.));
        });
    }

    #[gpui_kit::test]
    fn un_clic_en_un_control_a_medio_ver_lo_activa_sin_moverlo(cx: &mut TestAppContext) {
        let (view, mut cx) = rows(cx, 20);
        cx.update(|w, cx| {
            let wheel = ScrollDelta::Pixels(point(px(0.), px(-30.)));
            w.scroll("area", wheel, cx);
            w.click_at(("row", 5_usize), point(px(10.), px(5.)), cx);
            frame(w, cx);
            assert_eq!(view.read(cx).clicked, [5]);
            assert_eq!(view.read(cx).handle.offset().y, px(-30.));
        });
    }

    /// A column 500 px tall at most, holding only the area.
    struct Fitted {
        handle: ScrollHandle,
        rows: usize,
    }

    impl Render for Fitted {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let row = |n| div().id(("row", n)).test_support().h(px(CONTROL_HEIGHT));
            let rows = (0..self.rows).map(row);
            let column = div().flex().flex_col().children(rows);
            let area = fitted_scroll_area("area", &self.handle, column);
            let holder = div().flex().flex_col().items_start().max_h(px(500.));
            holder.w(px(300.)).child(area.w_full())
        }
    }

    #[gpui_kit::test]
    fn la_zona_ajustada_mide_lo_que_su_contenido_hasta_el_alto_que_le_dejan(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_kit::init);
        let (view, cx) = cx.add_window_view(|_, _| Fitted {
            handle: ScrollHandle::new(),
            rows: 3,
        });
        cx.simulate_resize(size(px(600.), px(800.)));
        for (rows, height, bars) in [(3, 120., 0), (20, 500., 1), (2, 80., 0)] {
            view.update(cx, |view, cx| {
                view.rows = rows;
                cx.notify();
            });
            cx.update(|w, cx| {
                frame(w, cx);
                assert_eq!(w.find("area").bounds().size.height, px(height), "{rows}");
                assert_eq!(thumbs(w).len(), bars, "{rows} filas");
            });
        }
    }
}
