use super::{state::Listing, texts};
use crate::{api::entities, token::TokenSource};
use akashic_ui::{
    metrics::{BUTTON_RADIUS, CARD_RADIUS, SPACING},
    theme::RosaDeTe as Tea,
};
use finanzas_contract::Entity;
use gpui_kit::{base::TestTextExt, prelude::*, *};
use std::sync::Arc;

pub struct CuentasView {
    url: String,
    token: Arc<dyn TokenSource>,
    state: Listing,
    retry: FocusHandle,
    return_focus: FocusHandle,
    add: FocusHandle,
}

impl CuentasView {
    pub(crate) fn new(
        url: String,
        token: Arc<dyn TokenSource>,
        return_focus: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let view = Self {
            url,
            token,
            state: Listing::Loading,
            retry: cx.focus_handle(),
            return_focus,
            add: cx.focus_handle(),
        };
        view.query(window, cx);
        view
    }

    fn query(&self, window: &Window, cx: &mut Context<Self>) {
        let url = self.url.clone();
        let token = self.token.clone();
        let request = cx.background_spawn(async move { entities::list(&url, token.as_ref()) });
        cx.spawn_in(window, async move |view, cx| {
            let result = request.await;
            view.update_in(cx, |view, window, cx| {
                view.state = Listing::from_result(result);
                if view.state.is_error() {
                    window.focus(&view.retry, cx);
                } else {
                    window.focus(&view.return_focus, cx);
                }
                cx.notify();
            })
        })
        .detach_and_log_err(cx);
    }

    fn retry(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.retry() {
            cx.notify();
            self.query(window, cx);
        }
    }
}

impl Render for CuentasView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = texts::status(&self.state);
        let add = div()
            .id("agregar-entidad")
            .test_support()
            .track_focus(&self.add)
            .role(Role::Button)
            .aria_label(texts::ADD)
            .cursor_pointer()
            .px(px(SPACING[3]))
            .py(px(SPACING[1]))
            .rounded(px(BUTTON_RADIUS))
            .bg(Tea::WINE)
            .text_color(Tea::CARD)
            .text_size(px(14.))
            .focus(|style| style.border_2().border_color(Tea::GOLD))
            .child(texts::ADD.test_text(texts::ADD));
        let header = div()
            .flex()
            .items_end()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(SPACING[0]))
                    .child(
                        div()
                            .text_size(px(38.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(Tea::INK)
                            .child(texts::TITLE.test_text(texts::TITLE)),
                    )
                    .child(
                        div()
                            .text_size(px(16.))
                            .text_color(Tea::MUTED)
                            .child(texts::PRIVACY.test_text(texts::PRIVACY)),
                    ),
            )
            .child(add);
        let content = match &self.state {
            Listing::Loaded(entities) if !entities.is_empty() => table(entities),
            _ => {
                let mut panel = div().flex().flex_col().items_start().gap(px(SPACING[3]));
                if let Some(message) = status {
                    let text = SharedString::from(message.clone());
                    panel = panel.child(
                        div()
                            .id("entidades-estado")
                            .test_support()
                            .role(Role::Status)
                            .aria_label(message)
                            .child(text.clone().test_text(text)),
                    );
                }
                if self.state.shows_retry() {
                    panel = panel.child(
                        div()
                            .id("cuentas-retry")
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
                            .child(texts::RETRY.test_text(texts::RETRY)),
                    );
                }
                panel
            }
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(SPACING[4]))
            .px(px(SPACING[7]))
            .py(px(SPACING[6]))
            .bg(Tea::PAPER)
            .text_color(Tea::INK)
            .child(header)
            .child(div().h(px(1.)).w_full().bg(Tea::LINE))
            .child(
                div()
                    .flex_1()
                    .bg(Tea::CARD)
                    .border_1()
                    .border_color(Tea::LINE)
                    .rounded(px(CARD_RADIUS))
                    .p(px(SPACING[4]))
                    .child(content),
            )
    }
}

fn table(entities: &[Entity]) -> Div {
    let header = div()
        .flex()
        .gap(px(SPACING[4]))
        .pb(px(SPACING[2]))
        .border_b_1()
        .border_color(Tea::LINE)
        .text_color(Tea::MUTED)
        .text_size(px(13.))
        .child(
            div()
                .w(px(220.))
                .child(texts::ENTITY.test_text(texts::ENTITY)),
        )
        .child(div().child(texts::SENDERS.test_text(texts::SENDERS)));
    let rows = entities.iter().map(|entity| {
        let name = SharedString::from(entity.name.clone());
        let senders = entity.senders.iter().map(|sender| {
            let text = SharedString::from(sender.clone());
            div().child(text.clone().test_text(text)).into_any_element()
        });
        div()
            .flex()
            .gap(px(SPACING[4]))
            .py(px(SPACING[2]))
            .border_b_1()
            .border_color(Tea::LINE)
            .child(
                div()
                    .w(px(220.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name.clone().test_text(name)),
            )
            .child(div().flex().flex_col().children(senders))
    });
    div()
        .flex()
        .flex_col()
        .w_full()
        .child(header)
        .children(rows)
}

#[cfg(test)]
mod tests {
    use super::CuentasView;
    use crate::{
        api::{
            entities::tests::Source,
            health::tests::{Reply, serve},
        },
        cuentas::texts,
    };
    use gpui_kit::{App, TestAppContext, Window, base::test_support, test::TestWindowExt};
    use std::sync::Arc;

    fn rendered(window: &mut Window, cx: &mut App) -> Vec<String> {
        test_support::begin_frame(window);
        window.render_frame(cx);
        test_support::texts(window)
            .iter()
            .filter(|text| text.visible())
            .map(|text| text.text().to_string())
            .collect()
    }

    fn focused(window: &Window, id: &'static str) -> bool {
        window
            .try_find(id)
            .is_some_and(|element| element.focused() == Some(true))
    }

    #[gpui_kit::test]
    fn muestra_entidades(cx: &mut TestAppContext) {
        let (url, stop) = serve(vec![Reply::new(
            "GET",
            "entities",
            200,
            r#"[{"id":"7","name":"Banco Uno","senders":["a@b.c","d@e.f"]}]"#,
        )]);
        let (_, cx) = cx.add_window_view(|w, cx| {
            CuentasView::new(
                url,
                Arc::new(Source::new(Some("abc"))),
                cx.focus_handle(),
                w,
                cx,
            )
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            for expected in [
                texts::TITLE,
                texts::PRIVACY,
                texts::ADD,
                texts::ENTITY,
                "Banco Uno",
                "a@b.c",
                "d@e.f",
            ] {
                assert!(shown.iter().any(|text| text == expected), "{expected}");
            }
            assert!(!shown.iter().any(|text| text == texts::LOADING));
        });
        assert_eq!(stop()[0].auth.as_deref(), Some("Bearer abc"));
    }

    #[gpui_kit::test]
    fn muestra_estado_vacio(cx: &mut TestAppContext) {
        let (url, stop) = serve(vec![Reply::new("GET", "entities", 200, "[]")]);
        let (_, cx) = cx.add_window_view(|w, cx| {
            CuentasView::new(
                url,
                Arc::new(Source::new(Some("abc"))),
                cx.focus_handle(),
                w,
                cx,
            )
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == texts::EMPTY));
            assert!(w.try_find("entidades-estado").is_some());
        });
        assert_eq!(stop().len(), 1);
    }

    #[gpui_kit::test]
    fn muestra_error_y_reintenta_con_teclado_y_clic(cx: &mut TestAppContext) {
        let (url, stop) = serve(vec![
            Reply::new("GET", "entities", 401, ""),
            Reply::new("GET", "entities", 500, ""),
            Reply::new("GET", "entities", 500, ""),
            Reply::new("GET", "entities", 200, "[]"),
        ]);
        let (_, cx) = cx.add_window_view(|w, cx| {
            CuentasView::new(
                url,
                Arc::new(Source::new(Some("abc"))),
                cx.focus_handle(),
                w,
                cx,
            )
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            let rejected = "La API rechazó el token de este cliente";
            assert!(shown.iter().any(|text| text == rejected));
            assert!(focused(w, "cuentas-retry"));
        });
        for key in ["click", "enter"] {
            cx.update(|w, cx| {
                if key == "click" {
                    w.click("cuentas-retry", cx);
                } else {
                    w.press(key, cx);
                }
                let shown = rendered(w, cx);
                assert!(shown.iter().any(|text| text == texts::LOADING));
                assert!(focused(w, "cuentas-retry"));
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                let shown = rendered(w, cx);
                let failed = "No pude cargar las entidades. Intentá de nuevo.";
                assert!(shown.iter().any(|text| text == failed));
                assert!(focused(w, "cuentas-retry"));
            });
        }
        cx.update(|w, cx| {
            w.press("space", cx);
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == texts::LOADING));
            assert!(focused(w, "cuentas-retry"));
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == texts::EMPTY));
            assert!(w.try_find("cuentas-retry").is_none());
        });
        assert_eq!(stop().len(), 4);
    }
}
