mod keyring;
use finanzas_ui::{config::api_url_from, inicio::view::InicioView};
use gpui_kit::{AppContext, TaskExt, WindowBounds, WindowOptions, application, px, size};
use std::sync::Arc;

fn main() {
    let url = api_url_from(|k| std::env::var(k).ok());
    application().run(move |cx| {
        let bounds = WindowBounds::centered(None, size(px(1280.), px(800.)), cx);
        let options = WindowOptions {
            window_bounds: Some(bounds),
            ..Default::default()
        };
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.open_window(options, move |window, cx| {
            let token = Arc::new(keyring::KeyringToken {
                entry: keyring::entry(),
            });
            cx.new(|cx| InicioView::new(url, token, window, cx))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
