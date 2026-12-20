use super::{state::Listing, texts};
use crate::{api::entities, token::TokenSource};
use akashic_ui::{metrics::*, theme::RosaDeTe as Tea};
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
        let (url, token) = (self.url.clone(), self.token.clone());
        let request = cx.background_spawn(async move { entities::list(&url, token.as_ref()) });
        cx.spawn_in(window, async move |view, cx| {
            let result = request.await;
            view.update_in(cx, |view, window, cx| {
                let failed = result.is_err();
                view.state = Listing::from_result(result);
                let focus = [&view.return_focus, &view.retry][usize::from(failed)];
                window.focus(focus, cx);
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
        let content = match &self.state {
            Listing::Loaded(entities) if !entities.is_empty() => table(entities),
            _ => status(&self.state, &self.retry, cx),
        };
        let root = div().size_full().flex().flex_col().bg(Tea::PAPER);
        let root = root.text_color(Tea::INK).p(px(SPACING[6]));
        let root = root.gap(px(SPACING[4])).child(heading(&self.add));
        let root = root.child(div().h(px(1.)).w_full().bg(Tea::LINE));
        let card = div().flex_1().bg(Tea::CARD).border_1();
        let card = card.border_color(Tea::LINE).rounded(px(CARD_RADIUS));
        let card = card.p(px(SPACING[4])).child(content);
        root.child(card)
    }
}

fn heading(add_focus: &FocusHandle) -> Div {
    let title = texts::TITLE;
    let title = div().text_size(px(38.)).child(title.test_text(title));
    let privacy = div().child(texts::PRIVACY.test_text(texts::PRIVACY));
    let labels = div().flex().flex_col().child(title).child(privacy);
    let row = div().flex().items_end().justify_between().child(labels);
    let a = div().id("agregar-entidad").test_support();
    let a = a.track_focus(add_focus).role(Role::Button);
    let a = a.aria_label(texts::ADD).px(px(SPACING[3]));
    let a = a
        .py(px(SPACING[1]))
        .rounded(px(BUTTON_RADIUS))
        .bg(Tea::WINE);
    let a = a.text_color(Tea::CARD);
    let a = a.focus(|s| s.border_2().border_color(Tea::WINE));
    let a = a.child(texts::ADD.test_text(texts::ADD));
    row.child(a)
}

fn status(state: &Listing, focus: &FocusHandle, cx: &mut Context<CuentasView>) -> Div {
    let mut panel = div().flex().flex_col().items_start().gap(px(SPACING[3]));
    if let Some(message) = texts::status(state) {
        let text = SharedString::from(message.clone());
        let block = div().id("entidades-estado").test_support();
        let block = block.role(Role::Status).aria_label(message);
        panel = panel.child(block.child(text.clone().test_text(text)));
    }
    if matches!(state, Listing::Failed(_) | Listing::Retrying) {
        let r = div().id("cuentas-retry").test_support();
        let r = r.track_focus(focus).role(Role::Button);
        let r = r.aria_label(texts::RETRY).px(px(SPACING[3]));
        let r = r.py(px(SPACING[1])).rounded(px(BUTTON_RADIUS));
        let r = r.bg(Tea::SOFT);
        let r = r.on_click(cx.listener(CuentasView::retry));
        panel = panel.child(r.child(texts::RETRY.test_text(texts::RETRY)));
    }
    panel
}

fn table(entities: &[Entity]) -> Div {
    let rows = entities.iter().map(|entity| {
        let name = div().w(px(220.)).child(text(entity.name.clone()));
        let senders = div().child(text(entity.senders.join(", ")));
        let row = div().flex().gap(px(SPACING[5])).py(px(SPACING[2]));
        row.child(name).child(senders)
    });
    div().flex().flex_col().w_full().children(rows)
}

fn text(value: String) -> impl IntoElement {
    let shared = SharedString::from(value.clone());
    shared.test_text(value)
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
            for expected in [texts::TITLE, texts::PRIVACY, texts::ADD, "Banco Uno"] {
                assert!(shown.iter().any(|text| text == expected), "{expected}");
            }
            assert!(shown.iter().any(|text| text.contains("a@b.c")));
            assert!(shown.iter().any(|text| text.contains("d@e.f")));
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
