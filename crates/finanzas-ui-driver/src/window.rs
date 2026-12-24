use gpui_kit::{
    platform::{current_headless_renderer, current_platform},
    *,
};
use std::{cell::RefCell, rc::Rc, sync::Arc, time::Duration};

/// A window drawn without a screen, on a simulated clock.
pub(crate) struct HeadlessWindow {
    cx: HeadlessAppContext,
    handle: AnyWindowHandle,
    undrawable: Option<String>,
}

impl HeadlessWindow {
    pub(crate) fn open<V: Render>(
        size: Size<Pixels>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) -> Result<Self, String> {
        let cause = Rc::new(RefCell::new(None));
        let reported = cause.clone();
        // An error here would keep the window from opening, and only the image needs a renderer.
        let renderer = move || {
            let (renderer, cause) = match current_headless_renderer() {
                Ok(Some(renderer)) => (Some(renderer), None),
                Ok(None) => (
                    None,
                    Some("esta plataforma no dibuja sin una ventana".into()),
                ),
                Err(e) => (None, Some(e.to_string())),
            };
            *reported.borrow_mut() = cause;
            Ok(renderer)
        };
        let text_system = current_platform(true).text_system();
        let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(()), renderer);
        let handle = cx
            .open_window(size, |w, c| c.new(|c| build(w, c)))
            .map_err(|e| format!("no se pudo abrir la ventana: {e}"))?
            .into();
        cx.simulate_window_scale_factor_change(handle, 1.);
        let undrawable = cause.take();
        Ok(Self {
            cx,
            handle,
            undrawable,
        })
    }

    pub(crate) fn update<R>(&mut self, f: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        self.cx
            .update_window(self.handle, |_, w, c| f(w, c))
            .expect("the window stays open as long as its context")
    }

    /// Draws the last frame with `Window::render_to_image`. The image is generic because its
    /// type belongs to a crate the driver does not declare.
    pub(crate) fn capture<T>(&mut self, draw: fn(&Window) -> Result<T>) -> Result<T, String> {
        let image = match &self.undrawable {
            Some(cause) => Err(cause.clone()),
            None => self.update(|w, _| draw(w)).map_err(|e| e.to_string()),
        };
        image.map_err(|cause| format!("no se pudo dibujar la ventana: {cause}"))
    }

    pub(crate) fn run_until_parked(&self) {
        self.cx.run_until_parked();
    }

    pub(crate) fn advance_clock(&self, duration: Duration) {
        self.cx.advance_clock(duration);
    }
}

#[cfg(test)]
mod tests {
    use super::HeadlessWindow;
    use gpui_kit::{Context, IntoElement, Render, Styled, Window, div, px, rgb, size};

    struct Plain;
    impl Render for Plain {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().bg(rgb(0x336699))
        }
    }

    #[test]
    fn la_imagen_mide_lo_pedido_y_tiene_el_color_de_la_vista() {
        let mut window = HeadlessWindow::open(size(px(120.), px(80.)), |_, _| Plain).unwrap();
        let image = window.capture(Window::render_to_image).unwrap();
        assert_eq!(image.dimensions(), (120, 80));
        assert_eq!(image.get_pixel(60, 40).0, [0x33, 0x66, 0x99, 0xff]);
    }

    #[test]
    fn un_ancho_imposible_de_dibujar_dice_la_causa() {
        let window = HeadlessWindow::open(size(px(1_000_000.), px(80.)), |_, _| Plain);
        let error = window.unwrap().capture(Window::render_to_image);
        let error = error.err().unwrap();
        assert!(
            error.starts_with("no se pudo dibujar la ventana: "),
            "{error}"
        );
    }
}
