#[path = "form.rs"]
mod form;

use super::{
    state::{Field, Listing, Submission},
    texts,
};
use crate::{api::entities, token::TokenSource};
use akashic_ui::{metrics::*, theme::RosaDeTe as Tea};
use finanzas_contract::Entity;
use form::EntityForm;
use gpui_kit::{base::TestTextExt, prelude::*, *};
use std::sync::Arc;

pub(crate) struct CuentasView {
    url: String,
    token: Arc<dyn TokenSource>,
    state: Listing,
    retry: FocusHandle,
    add: FocusHandle,
    return_focus: FocusHandle,
    form: Option<EntityForm>,
    submission: Submission,
    notice: Option<String>,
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
            retry: cx.focus_handle().tab_stop(true),
            add: cx.focus_handle().tab_stop(true),
            return_focus,
            form: None,
            submission: Submission::Idle,
            notice: None,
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
                let retrying = matches!(view.state, Listing::Retrying);
                view.state = Listing::from_result(result);
                if view.form.is_some() {
                    cx.notify();
                    return;
                }
                if matches!(view.state, Listing::Failed(_)) {
                    window.focus(&view.retry, cx);
                } else if retrying {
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

    fn open_form(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.form.is_none() {
            let form = EntityForm::new(window, cx);
            form.focus(Field::Name, window, cx);
            self.form = Some(form);
            self.submission = Submission::Idle;
            self.notice = None;
            cx.notify();
        }
    }

    fn close_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.form = None;
        let failed = matches!(self.state, Listing::Failed(_));
        window.focus(if failed { &self.retry } else { &self.add }, cx);
        cx.notify();
    }

    fn cancel(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.form.is_some() && !matches!(self.submission, Submission::Saving) {
            self.submission = Submission::Idle;
            self.close_form(window, cx);
        }
    }

    fn submit(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.form else { return };
        if !self.submission.start() {
            return;
        }
        let (url, token, entity) = (self.url.clone(), self.token.clone(), form.entity(cx));
        let request =
            cx.background_spawn(async move { entities::create(&url, token.as_ref(), &entity) });
        cx.spawn_in(window, async move |view, cx| {
            let result = request.await;
            view.update_in(cx, |view, window, cx| view.saved(result, window, cx))
        })
        .detach_and_log_err(cx);
        cx.notify();
    }

    fn saved(
        &mut self,
        result: Result<Entity, entities::EntityError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.submission.finish(result) {
            Ok(entity) => {
                self.notice = Some(texts::saved(&entity.name));
                self.close_form(window, cx);
                if !self.state.add(entity) {
                    self.state = Listing::Loading;
                    self.query(window, cx);
                }
            }
            Err(field) => {
                if let Some(form) = &self.form {
                    form.focus(field, window, cx);
                }
            }
        }
        cx.notify();
    }
}

impl Render for CuentasView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(form) = &self.form {
            let status = texts::form_status(&self.submission);
            let (save, cancel) = (cx.listener(Self::submit), cx.listener(Self::cancel));
            let content = form.render(status, cx, save, cancel);
            return page(div().child(content), None, &self.notice);
        }
        let content = match &self.state {
            Listing::Loaded(entities) if !entities.is_empty() => table(entities),
            _ => status(&self.state, &self.retry, cx),
        };
        let listed = !matches!(self.state, Listing::Failed(_) | Listing::Retrying);
        let open = cx.listener(Self::open_form);
        let add = form::button("agregar-entidad", texts::ADD, &self.add, open);
        let add = listed.then(|| add.into_any_element());
        page(content, add, &self.notice)
    }
}

fn page(content: Div, add: Option<AnyElement>, notice: &Option<String>) -> Div {
    let head = div().flex().justify_between().items_start();
    let head = head.child(heading()).children(add);
    let message = notice.clone().unwrap_or_default();
    let aviso = div().id("entidades-aviso").test_support();
    let aviso = aviso.role(Role::Status).aria_label(message);
    let aviso = aviso.children(notice.as_ref().map(|message| text(message.clone())));
    let root = div().size_full().flex().flex_col().bg(Tea::PAPER);
    let root = root.text_color(Tea::INK).text_size(px(17.));
    let root = root.p(px(SPACING[6])).gap(px(SPACING[4])).child(head);
    let root = root.child(div().w_full().border_t_1().border_color(Tea::LINE));
    let card = div().flex_1().bg(Tea::CARD).border_1();
    let card = card.border_color(Tea::LINE).rounded(px(CARD_RADIUS));
    let card = card.p(px(SPACING[4])).child(content);
    root.child(aviso).child(card)
}

fn heading() -> Div {
    let title = texts::TITLE;
    let size = div().text_size(px(27.)).font_weight(FontWeight::SEMIBOLD);
    let title = size.child(title.test_text(title));
    let privacy = div().child(texts::PRIVACY.test_text(texts::PRIVACY));
    div().flex().flex_col().child(title).child(privacy)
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
        let r = r.aria_label(texts::RETRY).cursor_pointer();
        let r = r.px(px(SPACING[3])).py(px(SPACING[1]));
        let r = r.rounded(px(BUTTON_RADIUS)).bg(Tea::SOFT);
        let r = r.border_2().border_color(Tea::LINE);
        let r = r.focus(|s| s.border_color(Tea::WINE));
        let r = r.hover(|s| s.bg(Tea::BLUSH));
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
    use crate::api::health::tests::Seen;
    use crate::{
        api::{
            entities::tests::Source,
            health::tests::{Reply, serve},
        },
        cuentas::texts,
    };
    use gpui_kit::{
        App, Entity, TestAppContext, VisualTestContext, Window, base::test_support,
        test::TestWindowExt,
    };
    use std::sync::Arc;

    type Stop = Box<dyn FnOnce() -> Vec<Seen>>;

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
            for expected in [texts::TITLE, texts::PRIVACY, "Banco Uno"] {
                assert!(shown.iter().any(|text| text == expected), "{expected}");
            }
            assert!(shown.iter().any(|text| text == texts::ADD));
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
            assert!(!shown.iter().any(|text| text == texts::ADD));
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

    const LISTED: &str = r#"[{"id":"7","name":"Banco Uno","senders":["a@b.c"]}]"#;

    fn open(
        cx: &mut TestAppContext,
        replies: Vec<Reply>,
    ) -> (Entity<CuentasView>, VisualTestContext, Stop) {
        let mut all = vec![Reply::new("GET", "entities", 200, LISTED)];
        all.extend(replies);
        let (url, stop) = serve(all);
        let (view, cx) = cx.add_window_view(|w, cx| {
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
            w.click("agregar-entidad", cx);
            assert!(focused(w, "entidad-nombre"));
            assert!(w.try_find("entidad-estado").is_some());
        });
        (view, cx.clone(), Box::new(stop))
    }

    fn type_into(cx: &mut VisualTestContext, id: &'static str, lines: &[&str]) {
        cx.update(|w, cx| {
            w.click(id, cx);
            for (index, line) in lines.iter().enumerate() {
                if index > 0 {
                    w.press("enter", cx);
                }
                w.input(line, cx);
            }
        });
    }

    fn submit(cx: &mut VisualTestContext) {
        cx.update(|w, cx| w.click("guardar-entidad", cx));
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn envia_varios_remitentes_en_lineas_y_vuelve_al_listado(cx: &mut TestAppContext) {
        let created = r#"{"id":"8","name":"Banco Dos","senders":["a@x.y","b@x.y"]}"#;
        let (_, mut cx, stop) = open(cx, vec![Reply::new("POST", "entities", 201, created)]);
        type_into(&mut cx, "entidad-nombre", &["Banco Dos"]);
        type_into(&mut cx, "entidad-remitentes", &["a@x.y", "", "b@x.y"]);
        cx.update(|w, cx| {
            w.click("guardar-entidad", cx);
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == texts::SAVING));
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == "Banco Dos"));
            assert!(
                shown
                    .iter()
                    .any(|text| text == "Entidad registrada: Banco Dos")
            );
            assert!(shown.iter().any(|text| text == "Banco Uno"));
            assert!(!shown.iter().any(|text| text == texts::CANCEL));
            assert!(focused(w, "agregar-entidad"));
        });
        let seen = stop();
        assert_eq!(
            seen[1].body,
            r#"{"name":"Banco Dos","senders":["a@x.y","b@x.y"]}"#
        );
    }

    #[gpui_kit::test]
    fn conserva_lo_escrito_y_enfoca_el_campo_segun_el_error(cx: &mut TestAppContext) {
        let duplicated = r#"{"type":"x/invalid-entity","title":"t","status":422,
"detail":"Revisá esta dirección: a@x.y"}"#;
        let conflict = r#"{"type":"x/sender-conflict","title":"t","status":409,
"detail":"La dirección a@x.y ya pertenece a otra entidad."}"#;
        let name = r#"{"type":"x/invalid-entity","title":"t","status":422,
"detail":"Escribí el nombre de la entidad."}"#;
        let created = r#"{"id":"8","name":"Banco Dos","senders":["a@x.y","A@x.y"]}"#;
        let replies = vec![
            Reply::new("POST", "entities", 422, duplicated),
            Reply::new("POST", "entities", 409, conflict),
            Reply::new("POST", "entities", 422, name),
            Reply::new("POST", "entities", 503, ""),
            Reply::new("POST", "entities", 201, "texto"),
            Reply::new("POST", "entities", 201, created),
        ];
        let (view, mut cx, stop) = open(cx, replies);
        type_into(&mut cx, "entidad-nombre", &["Banco Dos"]);
        type_into(&mut cx, "entidad-remitentes", &["a@x.y", "A@x.y"]);
        for (message, field) in [
            ("Revisá esta dirección: a@x.y", "entidad-remitentes"),
            (
                "La dirección a@x.y ya pertenece a otra entidad.",
                "entidad-remitentes",
            ),
            (texts::NAME_REQUIRED, "entidad-nombre"),
            (
                "No pude guardar la entidad. Intentá de nuevo.",
                "guardar-entidad",
            ),
            (
                "No pude guardar la entidad. Intentá de nuevo.",
                "guardar-entidad",
            ),
        ] {
            submit(&mut cx);
            cx.update(|w, cx| {
                let shown = rendered(w, cx);
                assert!(shown.iter().any(|text| text == message), "{message}");
                assert!(focused(w, field), "{message}");
                assert_eq!(w.find("entidad-estado").label(), Some(message));
                let kept = view.read(cx).form.as_ref().unwrap().entity(cx);
                assert_eq!(kept.name, "Banco Dos");
                assert_eq!(kept.senders, ["a@x.y", "A@x.y"]);
            });
        }
        submit(&mut cx);
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert!(!shown.iter().any(|text| text == texts::CANCEL));
        });
        assert_eq!(stop().len(), 7);
    }

    #[gpui_kit::test]
    fn cancelar_vuelve_al_listado_y_no_cancela_mientras_guarda(cx: &mut TestAppContext) {
        let created = r#"{"id":"8","name":"Banco Dos","senders":["a@x.y"]}"#;
        let (_, mut cx, stop) = open(cx, vec![Reply::new("POST", "entities", 201, created)]);
        type_into(&mut cx, "entidad-nombre", &["Banco Dos"]);
        type_into(&mut cx, "entidad-remitentes", &["a@x.y"]);
        cx.update(|w, cx| {
            w.click("guardar-entidad", cx);
            w.click("guardar-entidad", cx);
            w.click("cancelar-entidad", cx);
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == texts::CANCEL));
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.click("agregar-entidad", cx);
            w.click("cancelar-entidad", cx);
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == texts::ADD));
            assert!(!shown.iter().any(|text| text == texts::CANCEL));
            assert!(focused(w, "agregar-entidad"));
        });
        assert_eq!(stop().len(), 2);
    }

    #[gpui_kit::test]
    fn recorre_con_tab_los_campos_y_los_botones(cx: &mut TestAppContext) {
        let (_, mut cx, stop) = open(cx, vec![]);
        cx.update(|w, cx| {
            for id in ["entidad-remitentes", "guardar-entidad", "cancelar-entidad"] {
                w.focus_next(cx);
                rendered(w, cx);
                assert!(focused(w, id), "Tab hacia {id}");
            }
        });
        assert_eq!(stop().len(), 1);
    }
}
