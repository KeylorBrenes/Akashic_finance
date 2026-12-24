use gpui_kit::{platform::current_platform, *};
use std::time::Duration;

/// A window drawn without a screen, on a simulated clock.
pub(crate) struct HeadlessWindow {
    cx: HeadlessAppContext,
    handle: AnyWindowHandle,
}

impl HeadlessWindow {
    pub(crate) fn open<V: Render>(
        size: Size<Pixels>,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) -> Result<Self, String> {
        let mut cx = HeadlessAppContext::new(current_platform(true).text_system());
        let handle = cx
            .open_window(size, |w, c| c.new(|c| build(w, c)))
            .map_err(|e| format!("no se pudo abrir la ventana: {e}"))?
            .into();
        Ok(Self { cx, handle })
    }

    pub(crate) fn update<R>(&mut self, f: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        self.cx
            .update_window(self.handle, |_, w, c| f(w, c))
            .expect("the window stays open as long as its context")
    }

    pub(crate) fn run_until_parked(&self) {
        self.cx.run_until_parked();
    }

    pub(crate) fn advance_clock(&self, duration: Duration) {
        self.cx.advance_clock(duration);
    }
}
