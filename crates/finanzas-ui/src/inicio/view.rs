use super::check::check;
use super::{state::Connection, texts};
use crate::token::TokenSource;
use akashic_ui::{metrics::*, scroll::reveal_on_focus, theme::RosaDeTe as Tea};
use gpui_kit::{base::TestTextExt, prelude::*, *};
use std::sync::Arc;

pub struct InicioView {
    url: String,
    token: Arc<dyn TokenSource>,
    state: Connection,
    retry: FocusHandle,
}

impl InicioView {
    pub fn new(
        url: String,
        token: Arc<dyn TokenSource>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let view = Self {
            url,
            token,
            state: Connection::Checking,
            retry: cx.focus_handle().tab_stop(true),
        };
        view.query(window, cx);
        view
    }

    fn query(&self, window: &Window, cx: &mut Context<Self>) {
        let url = self.url.clone();
        let token = self.token.clone();
        let request = cx.background_spawn(async move { check(&url, token.as_ref()) });
        cx.spawn_in(window, async move |view, cx| {
            let result = request.await;
            view.update_in(cx, |view, window, cx| {
                view.state = result;
                if view.state.is_error() {
                    window.focus(&view.retry, cx);
                }
                cx.notify();
            })
        })
        .detach_and_log_err(cx);
    }

    fn retry(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.is_error() {
            self.state = Connection::Checking;
            window.blur(cx);
            cx.notify();
            self.query(window, cx);
        }
    }
}

impl Render for InicioView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = SharedString::from(texts::status(&self.state));
        let card = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(SPACING[3]))
            .p(px(SPACING[6]))
            .bg(Tea::CARD)
            .border_1()
            .border_color(Tea::LINE)
            .rounded(px(CARD_RADIUS))
            .text_color(Tea::INK)
            .text_size(px(BODY_SIZE))
            .child(
                div()
                    .id("app-title")
                    .test_support()
                    .text_size(px(SECTION_SIZE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(texts::TITLE.test_text(texts::TITLE)),
            )
            .child(
                div()
                    .id("api-status")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(status.clone())
                    .child(status.clone().test_text(status)),
            )
            .when(self.state.is_error(), |card| {
                let retry = div()
                    .id("retry")
                    .test_support()
                    .track_focus(&self.retry)
                    .role(Role::Button)
                    .aria_label(texts::RETRY)
                    .cursor_pointer()
                    .px(px(SPACING[3]))
                    .py(px(SPACING[1]))
                    .rounded(px(BUTTON_RADIUS))
                    .bg(Tea::SOFT)
                    .border_2()
                    .border_color(Tea::LINE)
                    .focus(|style| style.border_color(Tea::WINE))
                    .hover(|style| style.bg(Tea::BLUSH))
                    .on_click(cx.listener(Self::retry))
                    .child(texts::RETRY.test_text(texts::RETRY));
                card.child(reveal_on_focus(retry, "retry", &self.retry))
            });
        div()
            .w_full()
            .min_h_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(Tea::PAPER)
            .child(card)
    }
}

#[cfg(test)]
mod tests {
    use super::{App, InicioView, Window};
    use crate::{
        api::health::tests::{HEALTH, SESSION, server},
        inicio::check::tests::Source,
    };
    use gpui_kit::{TestAppContext, base::test_support, test::TestWindowExt};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    fn check(window: &mut Window, cx: &mut App, status: &str, retry: bool) {
        test_support::begin_frame(window);
        window.render_frame(cx);
        assert!(window.find("app-title").visible());
        let target = window.find("api-status");
        assert!(test_support::texts(window).iter().any(|text| text.visible()
            && text.path().starts_with(target.path())
            && text.text() == status));
        assert_eq!(
            window.try_find("retry").map(|button| button.focused()),
            retry.then_some(Some(true))
        );
    }

    #[gpui_kit::test]
    fn sin_reintento_automatico(cx: &mut TestAppContext) {
        let (url, count) = server(vec![("health", 500, "")]);
        let status = format!("No pude conectar con la API en {url}");
        let (_, cx) =
            cx.add_window_view(|w, cx| InicioView::new(url, Arc::new(Source::default()), w, cx));
        cx.update(|w, cx| check(w, cx, &status, true));
        cx.executor().advance_clock(Duration::from_secs(60));
        cx.run_until_parked();
        cx.update(|w, cx| check(w, cx, &status, true));
        assert_eq!(count(), [None]);
    }

    #[gpui_kit::test]
    fn reintenta_con_clic_enter_y_espacio(cx: &mut TestAppContext) {
        let (url, count) = server(vec![
            ("health", 500, ""),
            ("health", 500, ""),
            ("health", 500, ""),
            HEALTH,
            SESSION,
        ]);
        let status = format!("No pude conectar con la API en {url}");
        let token = Arc::new(Source(Mutex::new(Some("abc"))));
        let (_, cx) = cx.add_window_view(|w, cx| InicioView::new(url, token, w, cx));
        for key in ["click", "enter", "space"] {
            cx.update(|w, cx| {
                check(w, cx, &status, true);
                if key == "click" {
                    w.click("retry", cx);
                } else {
                    w.press(key, cx);
                }
                check(w, cx, "Conectando con la API…", false);
            });
            cx.run_until_parked();
        }
        cx.update(|w, cx| check(w, cx, "Conectado a la API · versión 2.0.1", false));
        assert_eq!(count(), [None, None, None, None, Some("Bearer abc".into())]);
    }

    #[gpui_kit::test]
    fn relee_el_token_al_reintentar(cx: &mut TestAppContext) {
        let (url, stop) = server(vec![
            HEALTH,
            HEALTH,
            HEALTH,
            ("session", 401, ""),
            HEALTH,
            SESSION,
        ]);
        let token = Arc::new(Source::default());
        let (_, cx) = cx.add_window_view(|w, cx| InicioView::new(url, token.clone(), w, cx));
        for (message, next) in [
            ("No pude leer el llavero del sistema", ""),
            (
                "Falta el token de este cliente. Guárdalo con: akashic-desktop guardar-token",
                "abc",
            ),
            ("La API rechazó el token de este cliente", "xyz"),
        ] {
            cx.update(|w, cx| {
                check(w, cx, message, true);
                *token.0.lock().unwrap() = Some(next);
                w.click("retry", cx);
                check(w, cx, "Conectando con la API…", false);
            });
            cx.run_until_parked();
        }
        cx.update(|w, cx| check(w, cx, "Conectado a la API · versión 2.0.1", false));
        assert_eq!(
            stop(),
            [
                None,
                None,
                None,
                Some("Bearer abc".into()),
                None,
                Some("Bearer xyz".into())
            ]
        );
    }
}
