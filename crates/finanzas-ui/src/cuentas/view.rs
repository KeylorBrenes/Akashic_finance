mod account;
mod discard;
mod entity;
mod page;

use super::{
    account_form::AccountForm,
    form::{self, Emphasis, EntityForm},
    state::{self, Listing, Submission},
    table, texts,
};
use crate::{
    api::{accounts, entities},
    token::TokenSource,
};
use akashic_ui::{dialog::Dialog, metrics::*};
use gpui_kit::{prelude::*, *};
use page::{page, status};
use std::sync::Arc;

/// The form open over the listing: one at a time.
enum Form {
    Entity(EntityForm),
    Account(AccountForm),
}

/// The question shown in place of the form, before discarding what it has.
struct Asking {
    /// The control that had the focus.
    back: Option<FocusHandle>,
}

pub(crate) struct CuentasView {
    url: String,
    token: Arc<dyn TokenSource>,
    state: Listing,
    queries: u64,
    retry: FocusHandle,
    add: FocusHandle,
    add_account: FocusHandle,
    return_focus: FocusHandle,
    scroll: ScrollHandle,
    /// The sideways position of the accounts table.
    table_scroll: ScrollHandle,
    table_focus: FocusHandle,
    form: Option<Form>,
    dialog: Dialog,
    /// The button that discards, in the question.
    discard: FocusHandle,
    asking: Option<Asking>,
    submission: Submission,
    notice: Option<String>,
}

impl CuentasView {
    pub(crate) fn new(
        url: String,
        token: Arc<dyn TokenSource>,
        return_focus: FocusHandle,
        scroll: ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self {
            url,
            token,
            state: Listing::Loading,
            queries: 0,
            retry: cx.focus_handle().tab_stop(true),
            add: cx.focus_handle().tab_stop(true),
            add_account: cx.focus_handle().tab_stop(true),
            return_focus,
            scroll,
            table_scroll: ScrollHandle::new(),
            table_focus: cx.focus_handle().tab_stop(true),
            form: None,
            dialog: Dialog::new(cx),
            discard: cx.focus_handle().tab_stop(true),
            asking: None,
            submission: Submission::Idle,
            notice: None,
        };
        view.query(window, cx);
        view
    }

    fn query(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.queries += 1;
        let ticket = self.queries;
        let (url, token) = (self.url.clone(), self.token.clone());
        let request = cx.background_spawn(async move { accounts::load(&url, token.as_ref()) });
        cx.spawn_in(window, async move |view, cx| {
            let result = request.await;
            view.update_in(cx, move |view, window, cx| {
                if view.queries != ticket {
                    return;
                }
                let retrying = matches!(view.state, Listing::Retrying);
                view.state = Listing::from_result(result);
                if view.form.is_some() {
                    cx.notify();
                    return;
                }
                if matches!(view.state, Listing::Failed(..)) {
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

    fn show(&mut self, form: Form, cx: &mut Context<Self>) {
        self.form = Some(form);
        self.notice = None;
        self.dialog.reset();
        cx.notify();
    }

    /// Closes the dialog, with the focus on the button that opened it.
    fn close_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let opener = match self.form.take() {
            Some(Form::Account(_)) => &self.add_account,
            _ => &self.add,
        };
        let failed = matches!(self.state, Listing::Failed(..));
        window.focus(if failed { &self.retry } else { opener }, cx);
        cx.notify();
    }

    /// Closes after saving, showing the start of the listing: the notice is there.
    fn close_saved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_form(window, cx);
        self.scroll.set_offset(Point::default());
        self.table_scroll.set_offset(Point::default());
    }

    fn submit(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.form else { return };
        if !self.submission.start() {
            return;
        }
        let (url, token) = (self.url.clone(), self.token.clone());
        match form {
            Form::Entity(form) => {
                let entity = form.entity(cx);
                let request = move || entities::create(&url, token.as_ref(), &entity);
                Self::send(request, Self::saved, window, cx);
            }
            Form::Account(form) => {
                let account = form.account(cx);
                let request = move || accounts::create(&url, token.as_ref(), &account);
                Self::send(request, Self::saved_account, window, cx);
            }
        }
        cx.notify();
    }

    /// Runs `request` in the background and hands its result to `done`.
    fn send<T: Send + 'static>(
        request: impl FnOnce() -> T + Send + 'static,
        done: fn(&mut Self, T, &mut Window, &mut Context<Self>),
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let request = cx.background_spawn(async move { request() });
        cx.spawn_in(window, async move |view, cx| {
            let result = request.await;
            view.update_in(cx, |view, window, cx| done(view, result, window, cx))
        })
        .detach_and_log_err(cx);
    }

    /// The buttons of the listing: an account needs an entity to belong to.
    fn actions(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if matches!(self.state, Listing::Failed(..) | Listing::Retrying) {
            return None;
        }
        let has_entities =
            matches!(&self.state, Listing::Loaded(book) if !book.entities.is_empty());
        let account = has_entities.then(|| {
            let open = cx.listener(Self::open_account_form);
            let primary = Emphasis::Primary;
            form::button(
                "agregar-cuenta",
                texts::ADD_ACCOUNT,
                primary,
                &self.add_account,
                open,
            )
        });
        let emphasis = if has_entities {
            Emphasis::Secondary
        } else {
            Emphasis::Primary
        };
        let open = cx.listener(Self::open_form);
        let entity = form::button("agregar-entidad", texts::ADD, emphasis, &self.add, open);
        let row = div().flex().flex_wrap().gap(px(SPACING[2]));
        Some(row.children(account).child(entity).into_any_element())
    }
}

impl CuentasView {
    fn form_dialog(&self, form: &Form, window: &Window, cx: &mut Context<Self>) -> Div {
        let status = texts::form_status(&self.submission);
        let save = cx.listener(Self::submit);
        let cancel = cx.listener(|view, _: &ClickEvent, window, cx| view.ask_to_close(window, cx));
        let (title, content) = match form {
            form if self.asking.is_some() => self.question(form, cx),
            Form::Entity(form) => (texts::FORM_TITLE, form.render(status, cx, save, cancel)),
            Form::Account(form) => (
                texts::ACCOUNT_FORM_TITLE,
                form.render(status, cx, save, cancel),
            ),
        };
        let view = cx.entity();
        let close = move |window: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| view.ask_to_close(window, cx));
        };
        self.dialog.render(title, content, close, window, cx)
    }
}

impl Render for CuentasView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.state {
            Listing::Loaded(book) if !book.entities.is_empty() => table::table(
                state::rows(book),
                &self.table_scroll,
                &self.scroll,
                &self.table_focus,
                &self.add,
            ),
            _ => status(&self.state, &self.retry, cx),
        };
        let listing = page(content, self.actions(cx), &self.notice);
        match &self.form {
            Some(form) => listing.child(self.form_dialog(form, window, cx)),
            None => listing,
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::CuentasView;
    use crate::api::health::tests::Seen;
    use crate::{
        api::{
            entities::tests::Source,
            health::tests::{HEALTH, Reply, SESSION, serve},
        },
        cuentas::texts,
    };
    use gpui_kit::{
        App, Entity, ScrollDelta, ScrollHandle, TestAppContext, VisualTestContext, Window,
        base::test_support, point, px, size, test::TestWindowExt,
    };
    use std::sync::Arc;

    pub(super) type Stop = Box<dyn FnOnce() -> Vec<Seen>>;

    pub(in crate::cuentas) fn rendered(window: &mut Window, cx: &mut App) -> Vec<String> {
        test_support::begin_frame(window);
        window.render_frame(cx);
        test_support::texts(window)
            .iter()
            .filter(|text| text.visible())
            .map(|text| text.text().to_string())
            .collect()
    }

    pub(in crate::cuentas) fn focused(window: &Window, id: &'static str) -> bool {
        window
            .try_find(id)
            .is_some_and(|element| element.focused() == Some(true))
    }

    pub(super) const LISTED: &str = r#"[{"id":"7","name":"Banco Uno","senders":["a@b.c"]}]"#;

    pub(super) fn open(
        cx: &mut TestAppContext,
        replies: Vec<Reply>,
    ) -> (Entity<CuentasView>, VisualTestContext, Stop) {
        let mut all = vec![
            Reply::new("GET", "entities", 200, LISTED),
            Reply::new("GET", "accounts", 200, "[]"),
        ];
        all.extend(replies);
        let (url, stop) = serve(all);
        let (view, cx) = cx.add_window_view(|w, cx| {
            CuentasView::new(
                url,
                Arc::new(Source::new(Some("abc"))),
                cx.focus_handle(),
                ScrollHandle::new(),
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

    pub(super) fn fits(cx: &mut VisualTestContext, id: &'static str) {
        for width in [330., 424.] {
            cx.simulate_resize(size(px(width), px(768.)));
            cx.update(|w, cx| {
                rendered(w, cx);
                assert!(w.find(id).bounds().right() <= px(width), "{id} a {width}");
            });
        }
    }

    pub(in crate::cuentas) fn press(w: &mut Window, cx: &mut App, keys: &[&str]) {
        for key in keys {
            w.press(key, cx);
            rendered(w, cx);
        }
    }

    #[gpui_kit::test]
    fn muestra_nombre_y_remitente_dentro_de_una_ventana_de_360_px(cx: &mut TestAppContext) {
        let (url, stop) = serve(vec![
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
            Reply::new(
                "GET",
                "entities",
                200,
                concat!(
                    r#"[{"id":"7","name":"BancoNacionalDeComercioInternacional","#,
                    r#""senders":["notificaciones-de-tarjetas@alertas.banco-nacional.example"]},"#,
                    r#"{"id":"8","name":"Banco","senders":["a@b.c"]}]"#
                ),
            ),
            Reply::new("GET", "accounts", 200, "[]"),
        ]);
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| crate::shell::root(url, token, w, cx));
        let viewport = size(px(360.), px(900.));
        cx.simulate_resize(viewport);
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            w.click("nav-cuentas", cx);
        });
        cx.run_until_parked();
        let name = "BancoNacionalDeComercioInternacional";
        let sender = "notificaciones-de-tarjetas@alertas.banco-nacional.example";
        let inside = |w: &mut Window, expected: &str| {
            let shown = test_support::texts(w);
            let element = shown.iter().find(|text| text.text() == expected).unwrap();
            let text = element.bounds();
            assert!(element.visible(), "{expected}: {text:?}");
            assert!(
                text.origin.x >= px(0.) && text.right() <= viewport.width,
                "{expected}: {text:?}"
            );
            assert!(
                text.origin.y >= px(0.) && text.bottom() <= viewport.height,
                "{expected}: {text:?}"
            );
            text
        };
        cx.update(|w, cx| {
            rendered(w, cx);
            inside(w, texts::TITLE);
            inside(w, texts::PRIVACY);
            inside(w, texts::ADD_ACCOUNT);
            inside(w, texts::ADD);
            let single_line = inside(w, "Banco").size.height;
            assert!(inside(w, name).size.height > single_line);
            let page = w.find("entidades-aviso").bounds();
            w.scroll(
                "cuentas-tabla",
                ScrollDelta::Pixels(point(px(-2000.), px(0.))),
                cx,
            );
            rendered(w, cx);
            assert!(inside(w, sender).size.height > single_line);
            assert_eq!(w.find("entidades-aviso").bounds(), page);
        });
        assert_eq!(stop().len(), 4);
    }

    #[gpui_kit::test]
    fn muestra_las_siete_columnas_y_una_cuenta_a_1280_px(cx: &mut TestAppContext) {
        let (url, stop) = serve(vec![
            Reply::new("GET", "entities", 200, LISTED),
            Reply::new(
                "GET",
                "accounts",
                200,
                concat!(
                    r#"[{"id":"1","entity_id":"7","alias":"Compras","kind":"credit_card","#,
                    r#""currency":"USD","last4":"0382","mailbox":"yo@ejemplo.cr"}]"#
                ),
            ),
        ]);
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| {
            CuentasView::new(url, token, cx.focus_handle(), ScrollHandle::new(), w, cx)
        });
        cx.simulate_resize(size(px(1280. - 216.), px(800.)));
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            let expected = [
                "Entidad",
                "Alias",
                "Tipo",
                "Moneda",
                "Últimos 4",
                "Buzón",
                "Remitentes",
                "Banco Uno",
                "Compras",
                "Crédito",
                "USD",
                "0382",
                "yo@ejemplo.cr",
                "a@b.c",
            ];
            assert!(shown.ends_with(&expected.map(String::from)), "{shown:?}");
            let table = w.find("cuentas-tabla").bounds();
            let last = test_support::texts(w);
            assert!(last.last().unwrap().bounds().right() <= table.right());
        });
        assert_eq!(stop().len(), 2);
    }

    #[gpui_kit::test]
    fn caben_cinco_cuentas_largas_en_una_ventana_de_1280_por_800(cx: &mut TestAppContext) {
        macro_rules! account {
            ($n:literal) => {
                concat!(
                    r#"{"id":""#,
                    $n,
                    r#"","entity_id":"7","kind":"digital_wallet","#,
                    r#""alias":"Cuenta de gastos de la casa "#,
                    $n,
                    r#"","currency":"CRC","#,
                    r#""last4":"4821","mailbox":"avisos-de-la-casa-"#,
                    $n,
                    r#"@ejemplo.cr"}"#
                )
            };
        }
        const FIVE: &str = concat!(
            "[",
            account!("1"),
            ",",
            account!("2"),
            ",",
            account!("3"),
            ",",
            account!("4"),
            ",",
            account!("5"),
            "]"
        );
        let (url, stop) = serve(vec![
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
            Reply::new("GET", "entities", 200, LISTED),
            Reply::new("GET", "accounts", 200, FIVE),
        ]);
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| crate::shell::root(url, token, w, cx));
        cx.simulate_resize(size(px(1280.), px(800.)));
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            w.click("nav-cuentas", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert_eq!(shown.last().map(String::as_str), Some("a@b.c"));
            let painted = test_support::texts(w);
            assert!(painted.iter().all(|text| text.visible()), "{shown:?}");
            let right = w.find("cuentas-tabla").bounds().right();
            assert!(painted.last().unwrap().bounds().right() <= right);
            assert!(shown.iter().any(|t| t == "avisos-de-la-casa-5@ejemplo.cr"));
        });
        assert_eq!(stop().len(), 4);
    }

    #[gpui_kit::test]
    fn una_palabra_de_entidad_y_los_encabezados_no_se_parten_a_1280_px(cx: &mut TestAppContext) {
        let (url, stop) = serve(vec![
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
            Reply::new(
                "GET",
                "entities",
                200,
                r#"[{"id":"7","name":"Cooperativa","senders":["a@b.c"]}]"#,
            ),
            Reply::new(
                "GET",
                "accounts",
                200,
                concat!(
                    r#"[{"id":"1","entity_id":"7","alias":"Compras","kind":"credit_card","#,
                    r#""currency":"USD","last4":"0382","mailbox":"yo@ejemplo.cr"}]"#
                ),
            ),
        ]);
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| crate::shell::root(url, token, w, cx));
        cx.simulate_resize(size(px(1280.), px(800.)));
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            w.click("nav-cuentas", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            let table = w.find("cuentas-tabla").path().to_vec();
            let painted = test_support::texts(w);
            let height = |expected: &str| {
                let cell = painted
                    .iter()
                    .find(|text| text.text() == expected && text.path().starts_with(&table));
                cell.unwrap().bounds().size.height
            };
            assert_eq!(height("Cooperativa"), height("USD"));
            let heading = height("Tipo");
            for column in texts::COLUMNS {
                assert_eq!(height(column), heading, "{column}");
            }
        });
        assert_eq!(stop().len(), 4);
    }

    #[gpui_kit::test]
    fn muestra_entidades(cx: &mut TestAppContext) {
        let (url, stop) = serve(vec![
            Reply::new(
                "GET",
                "entities",
                200,
                r#"[{"id":"7","name":"Banco Uno","senders":["a@b.c","d@e.f"]}]"#,
            ),
            Reply::new("GET", "accounts", 200, "[]"),
        ]);
        let (_, cx) = cx.add_window_view(|w, cx| {
            CuentasView::new(
                url,
                Arc::new(Source::new(Some("abc"))),
                cx.focus_handle(),
                ScrollHandle::new(),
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
                "Banco Uno",
                texts::ENTITY,
                texts::SENDERS,
            ] {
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
                ScrollHandle::new(),
                w,
                cx,
            )
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == texts::EMPTY));
            assert!(w.try_find("entidades-estado").is_some());
            assert!(w.try_find("agregar-cuenta").is_none());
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
                ScrollHandle::new(),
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

    #[gpui_kit::test]
    fn las_acciones_caben_en_anchos_estrechos(cx: &mut TestAppContext) {
        let (_, mut cx, stop) = open(cx, vec![]);
        fits(&mut cx, "guardar-entidad");
        fits(&mut cx, "cancelar-entidad");
        cx.update(|w, cx| w.click("cancelar-entidad", cx));
        fits(&mut cx, "agregar-cuenta");
        fits(&mut cx, "agregar-entidad");
        assert_eq!(stop().len(), 2);
    }
}
