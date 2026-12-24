use super::{
    account_form::AccountForm,
    form::{self, Emphasis, EntityForm},
    state::{self, AccountField, Field, Listing, Submission},
    table, texts,
};
use crate::{
    api::{accounts, entities},
    token::TokenSource,
};
use akashic_ui::{metrics::*, theme::RosaDeTe as Tea};
use finanzas_contract::{Account, Entity};
use gpui_kit::{base::TestTextExt, prelude::*, *};
use std::sync::Arc;

/// The form that replaces the listing: one at a time.
enum Form {
    Entity(EntityForm),
    Account(AccountForm),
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
    form: Option<Form>,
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
        let mut view = Self {
            url,
            token,
            state: Listing::Loading,
            queries: 0,
            retry: cx.focus_handle().tab_stop(true),
            add: cx.focus_handle().tab_stop(true),
            add_account: cx.focus_handle().tab_stop(true),
            return_focus,
            form: None,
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

    fn open_form(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.form.is_none() {
            let form = EntityForm::new(window, cx);
            form.focus(Field::Name, window, cx);
            self.show(Form::Entity(form), cx);
        }
    }

    fn open_account_form(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Listing::Loaded(book) = &self.state else {
            return;
        };
        if self.form.is_none() {
            let form = AccountForm::new(&book.entities, window, cx);
            form.focus(AccountField::Entity, window, cx);
            self.show(Form::Account(form), cx);
        }
    }

    fn show(&mut self, form: Form, cx: &mut Context<Self>) {
        self.form = Some(form);
        self.notice = None;
        cx.notify();
    }

    /// Back to the listing, with the focus on the button that opened the form.
    fn close_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let opener = match self.form.take() {
            Some(Form::Account(_)) => &self.add_account,
            _ => &self.add,
        };
        let failed = matches!(self.state, Listing::Failed(..));
        window.focus(if failed { &self.retry } else { opener }, cx);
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

    fn saved(
        &mut self,
        result: Result<Entity, entities::ApiError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self
            .submission
            .finish(result.map_err(state::entity_failure))
        {
            Ok(entity) => {
                self.notice = Some(texts::saved(&entity.name));
                if !self.state.add(entity) {
                    self.state = Listing::Loading;
                    self.query(window, cx);
                }
                self.close_form(window, cx);
            }
            Err(field) => {
                if let Some(Form::Entity(form)) = &self.form {
                    form.focus(field, window, cx);
                }
            }
        }
        cx.notify();
    }

    fn saved_account(
        &mut self,
        result: Result<Account, entities::ApiError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self
            .submission
            .finish(result.map_err(state::account_failure))
        {
            Ok(account) => {
                self.notice = Some(texts::account_saved(&account.alias));
                // The account form only opens on a loaded listing, and nothing reloads it.
                if let Listing::Loaded(book) = &mut self.state {
                    book.add_account(account);
                }
                self.close_form(window, cx);
            }
            Err(field) => {
                if let Some(Form::Account(form)) = &self.form {
                    form.focus(field, window, cx);
                }
            }
        }
        cx.notify();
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

impl Render for CuentasView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(form) = &self.form {
            let status = texts::form_status(&self.submission);
            let (save, cancel) = (cx.listener(Self::submit), cx.listener(Self::cancel));
            let content = match form {
                Form::Entity(form) => form.render(status, cx, save, cancel),
                Form::Account(form) => form.render(status, cx, save, cancel),
            };
            return page(div().child(content), None, &self.notice);
        }
        let content = match &self.state {
            Listing::Loaded(book) if !book.entities.is_empty() => table::table(state::rows(book)),
            _ => status(&self.state, &self.retry, cx),
        };
        page(content, self.actions(cx), &self.notice)
    }
}

fn page(content: Div, actions: Option<AnyElement>, notice: &Option<String>) -> Div {
    // The buttons go below the heading when both do not fit on one line.
    let head = div().flex().flex_wrap().justify_between().items_start();
    let head = head.gap(px(SPACING[3]));
    let head = head.child(heading()).children(actions);
    let message = notice.clone().unwrap_or_default();
    let aviso = div().id("entidades-aviso").test_support();
    let aviso = aviso.role(Role::Status).aria_label(message);
    let aviso = aviso.children(notice.as_ref().map(|message| text(message.clone())));
    let root = div().size_full().flex().flex_col().bg(Tea::PAPER);
    let root = root.text_color(Tea::INK).text_size(px(BODY_SIZE));
    let root = root.p(px(SPACING[6])).gap(px(SPACING[4])).child(head);
    let root = root.child(div().w_full().border_t_1().border_color(Tea::LINE));
    let card = div().flex_1().bg(Tea::CARD).border_1();
    let card = card.border_color(Tea::LINE).rounded(px(CARD_RADIUS));
    let card = card.p(px(SPACING[4])).child(content);
    root.child(aviso).child(card)
}

fn heading() -> Div {
    let title = texts::TITLE;
    let size = div()
        .text_size(px(SECTION_SIZE))
        .font_weight(FontWeight::SEMIBOLD);
    let title = size.child(title.test_text(title));
    let privacy = div().child(texts::PRIVACY.test_text(texts::PRIVACY));
    div()
        .flex()
        .flex_col()
        .flex_auto()
        .min_w(px(0.))
        .child(title)
        .child(privacy)
}

fn status(state: &Listing, focus: &FocusHandle, cx: &mut Context<CuentasView>) -> Div {
    let mut panel = div().flex().flex_col().items_start().gap(px(SPACING[3]));
    if let Some(message) = texts::status(state) {
        let text = SharedString::from(message.clone());
        let block = div().id("entidades-estado").test_support();
        let block = block.role(Role::Status).aria_label(message);
        panel = panel.child(block.child(text.clone().test_text(text)));
    }
    if matches!(state, Listing::Failed(..) | Listing::Retrying) {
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

fn text(value: String) -> impl IntoElement {
    let shared = SharedString::from(value.clone());
    shared.test_text(value)
}

#[cfg(test)]
mod tests {
    use super::{CuentasView, Form, Listing};
    use crate::api::{accounts::Source as Query, entities::ApiError, health::tests::Seen};
    use crate::{
        api::{
            entities::tests::Source,
            health::tests::{HEALTH, Reply, SESSION, serve},
        },
        cuentas::texts,
    };
    use akashic_ui::metrics::SPACING;
    use finanzas_contract::Entity as Saved;
    use gpui_kit::{
        App, Entity, ScrollDelta, TestAppContext, VisualTestContext, Window, base::test_support,
        point, px, size, test::TestWindowExt,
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
        let (_, cx) =
            cx.add_window_view(|w, cx| CuentasView::new(url, token, cx.focus_handle(), w, cx));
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
            seen[2].body,
            r#"{"name":"Banco Dos","senders":["a@x.y","b@x.y"]}"#
        );
    }

    #[gpui_kit::test]
    fn conserva_lo_escrito_y_enfoca_el_campo_segun_el_error(cx: &mut TestAppContext) {
        let duplicated = r#"{"type":"x/invalid-entity","title":"t","status":422,
"field":"senders","detail":"La dirección a@x.y está repetida."}"#;
        let conflict = r#"{"type":"x/sender-conflict","title":"t","status":409,
"detail":"La dirección a@x.y ya pertenece a otra entidad."}"#;
        let name = r#"{"type":"x/invalid-entity","title":"t","status":422,
"field":"name","detail":"Escribí el nombre de la entidad."}"#;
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
            ("La dirección a@x.y está repetida.", "entidad-remitentes"),
            (
                "La dirección a@x.y ya pertenece a otra entidad.",
                "entidad-remitentes",
            ),
            ("Escribí el nombre de la entidad.", "entidad-nombre"),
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
                let Some(Form::Entity(form)) = &view.read(cx).form else {
                    panic!("el formulario de entidad sigue abierto");
                };
                let kept = form.entity(cx);
                assert_eq!(kept.name, "Banco Dos");
                assert_eq!(kept.senders, ["a@x.y", "A@x.y"]);
            });
        }
        submit(&mut cx);
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert!(!shown.iter().any(|text| text == texts::CANCEL));
        });
        let seen = stop();
        assert_eq!(seen.len(), 8);
        for post in &seen[2..] {
            let sent = r#"{"name":"Banco Dos","senders":["a@x.y","A@x.y"]}"#;
            assert_eq!(post.body, sent);
        }
    }

    #[gpui_kit::test]
    fn al_guardar_con_el_listado_fallido_vuelve_a_cargar_y_enfoca_agregar(cx: &mut TestAppContext) {
        let relisted = r#"[{"id":"8","name":"Banco Dos","senders":["a@x.y"]}]"#;
        let replies = vec![
            Reply::new("GET", "entities", 200, relisted),
            Reply::new("GET", "accounts", 200, "[]"),
        ];
        let (view, mut cx, stop) = open(cx, replies);
        cx.update(|w, cx| {
            view.update(cx, |view, cx| {
                view.state = Listing::Failed(Query::Entities, ApiError::Network);
                view.submission.start();
                let entity = Saved {
                    id: "8".into(),
                    name: "Banco Dos".into(),
                    senders: vec![],
                };
                view.saved(Ok(entity), w, cx);
                assert_eq!(view.state, Listing::Loading);
            });
            rendered(w, cx);
            assert!(focused(w, "agregar-entidad"));
            assert!(w.try_find("cuentas-retry").is_none());
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            assert!(rendered(w, cx).iter().any(|text| text == "a@x.y"));
        });
        assert_eq!(stop().len(), 4);
    }

    fn fits(cx: &mut VisualTestContext, id: &'static str) {
        for width in [330., 424.] {
            cx.simulate_resize(size(px(width), px(768.)));
            cx.update(|w, cx| {
                rendered(w, cx);
                assert!(w.find(id).bounds().right() <= px(width), "{id} a {width}");
            });
        }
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
        assert_eq!(stop().len(), 3);
    }

    #[gpui_kit::test]
    fn recorre_con_tab_los_campos_y_los_botones(cx: &mut TestAppContext) {
        use crate::api::health::tests::{HEALTH, SESSION};
        let created = r#"{"id":"8","name":"Banco Dos","senders":["a@x.y","b@x.y"]}"#;
        let (url, stop) = serve(vec![
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
            Reply::new("GET", "entities", 200, LISTED),
            Reply::new("GET", "accounts", 200, "[]"),
            Reply::new("POST", "entities", 201, created),
        ]);
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| crate::shell::root(url, token, w, cx));
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            w.click("nav-cuentas", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            w.click("agregar-entidad", cx);
            rendered(w, cx);
            assert!(focused(w, "entidad-nombre"));
            w.input("Banco Dos", cx);
            w.press("tab", cx);
            rendered(w, cx);
            assert!(focused(w, "entidad-remitentes"));
            w.input("a@x.y", cx);
            w.press("enter", cx);
            w.input("b@x.y", cx);
            for (key, id) in [
                ("tab", "guardar-entidad"),
                ("tab", "cancelar-entidad"),
                ("shift-tab", "guardar-entidad"),
                ("shift-tab", "entidad-remitentes"),
                ("shift-tab", "entidad-nombre"),
                ("shift-tab", "nav-cuentas"),
                ("tab", "entidad-nombre"),
                ("tab", "entidad-remitentes"),
                ("tab", "guardar-entidad"),
            ] {
                w.press(key, cx);
                rendered(w, cx);
                assert!(focused(w, id), "{key} hacia {id}");
            }
            w.press("enter", cx);
        });
        cx.run_until_parked();
        let seen = stop();
        assert_eq!(seen.len(), 5);
        assert_eq!(
            seen[4].body,
            r#"{"name":"Banco Dos","senders":["a@x.y","b@x.y"]}"#
        );
    }

    const TWO: &str = r#"[{"id":"7","name":"Banco Uno","senders":["a@b.c"]},
{"id":"8","name":"Banco Dos","senders":["d@e.f","g@h.i"]}]"#;
    const CREATED: &str = r#"{"id":"1","entity_id":"8","alias":"Diaria","kind":"checking",
"currency":"USD","last4":"0042","mailbox":"yo@x.y"}"#;
    const SENT: &str = concat!(
        r#"{"entity_id":"8","alias":"Diaria","kind":"checking","#,
        r#""currency":"USD","last4":"0042","mailbox":"yo@x.y"}"#
    );

    fn press(w: &mut Window, cx: &mut App, keys: &[&str]) {
        for key in keys {
            w.press(key, cx);
            rendered(w, cx);
        }
    }

    /// Fills the open account form from the keyboard, leaving the focus on the mailbox.
    fn fill_account(w: &mut Window, cx: &mut App) {
        rendered(w, cx);
        assert!(focused(w, "cuenta-entidad"));
        assert_eq!(w.find("cuenta-entidad").expanded(), Some(false));
        press(w, cx, &["enter", "down", "enter", "tab"]);
        assert!(focused(w, "cuenta-alias"));
        w.input("Diaria", cx);
        press(w, cx, &["tab"]);
        assert!(focused(w, "cuenta-tipo"));
        press(w, cx, &["enter", "down", "enter", "tab"]);
        assert!(focused(w, "cuenta-moneda"));
        press(w, cx, &["enter", "down", "enter", "tab"]);
        assert!(focused(w, "cuenta-ultimos4"));
        w.input("0042", cx);
        press(w, cx, &["tab"]);
        assert!(focused(w, "cuenta-buzon"));
        w.input("yo@x.y", cx);
    }

    #[gpui_kit::test]
    fn registra_una_cuenta_solo_con_teclado(cx: &mut TestAppContext) {
        let (url, stop) = serve(vec![
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
            Reply::new("GET", "entities", 200, TWO),
            Reply::new("GET", "accounts", 200, "[]"),
            Reply::new("POST", "accounts", 201, CREATED),
        ]);
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| crate::shell::root(url, token, w, cx));
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            w.click("nav-cuentas", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            press(w, cx, &["tab"]);
            assert!(focused(w, "agregar-cuenta"));
            press(w, cx, &["tab"]);
            assert!(focused(w, "agregar-entidad"));
            press(w, cx, &["shift-tab", "enter"]);
            assert!(w.try_find("cuenta-estado").is_some());
            fill_account(w, cx);
            for (key, id) in [
                ("tab", "guardar-cuenta"),
                ("tab", "cancelar-cuenta"),
                ("shift-tab", "guardar-cuenta"),
                ("shift-tab", "cuenta-buzon"),
                ("shift-tab", "cuenta-ultimos4"),
                ("shift-tab", "cuenta-moneda"),
                ("shift-tab", "cuenta-tipo"),
                ("shift-tab", "cuenta-alias"),
                ("shift-tab", "cuenta-entidad"),
                ("shift-tab", "nav-cuentas"),
                ("tab", "cuenta-entidad"),
            ] {
                press(w, cx, &[key]);
                assert!(focused(w, id), "{key} hacia {id}");
            }
            press(w, cx, &["tab", "tab", "tab", "tab", "tab", "tab"]);
            press(w, cx, &["enter"]);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            for expected in ["Cuenta registrada: Diaria", "Diaria", "0042", "yo@x.y"] {
                assert!(shown.iter().any(|text| text == expected), "{expected}");
            }
            assert!(!shown.iter().any(|text| text == texts::CANCEL));
            assert!(focused(w, "agregar-cuenta"));
        });
        let seen = stop();
        assert_eq!(seen.len(), 5, "la fila aparece sin volver a consultar");
        assert_eq!(seen[4].body, SENT);
    }

    /// The account form of two entities, open in the whole window at 1280 by 800.
    fn new_account(cx: &mut TestAppContext, replies: Vec<Reply>) -> (VisualTestContext, Stop) {
        let mut all = vec![
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
            Reply::new("GET", "entities", 200, TWO),
            Reply::new("GET", "accounts", 200, "[]"),
        ];
        all.extend(replies);
        let (url, stop) = serve(all);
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
            w.click("agregar-cuenta", cx);
            rendered(w, cx);
        });
        (cx.clone(), Box::new(stop))
    }

    #[gpui_kit::test]
    fn los_campos_cortos_miden_igual_y_cada_entidad_muestra_sus_remitentes(
        cx: &mut TestAppContext,
    ) {
        let (mut cx, stop) = new_account(cx, vec![]);
        cx.update(|w, cx| {
            let height = |id: &'static str| {
                assert!(!focused(w, id), "{id}");
                w.find(id).bounds().size.height
            };
            let text = height("cuenta-ultimos4");
            // The editor rounds its line to a whole pixel; a list keeps the half.
            for list in ["cuenta-tipo", "cuenta-moneda"] {
                assert!((height(list) - text).abs() <= px(0.5), "{list}");
            }
            press(w, cx, &["enter"]);
            let option = w.within("cuenta-entidad").find(("option", 1_usize));
            let option = option.path().to_vec();
            let painted = test_support::texts(w);
            let detail = painted.iter().find(|t| t.text() == "d@e.f, g@h.i");
            assert!(detail.is_some_and(|t| t.path().starts_with(&option)));
        });
        assert_eq!(stop().len(), 4);
    }

    #[gpui_kit::test]
    fn sin_elegir_las_listas_se_mandan_vacias(cx: &mut TestAppContext) {
        let invalid = r#"{"type":"x/invalid-account","title":"t","status":422,
"detail":"Elegí la entidad.","field":"entity_id"}"#;
        let (mut cx, stop) = new_account(cx, vec![Reply::new("POST", "accounts", 422, invalid)]);
        cx.update(|w, cx| {
            press(w, cx, &["tab"]);
            w.input("  Diaria  ", cx);
            w.click("guardar-cuenta", cx);
        });
        cx.run_until_parked();
        let sent = concat!(
            r#"{"entity_id":"","alias":"  Diaria  ","kind":"","#,
            r#""currency":"","last4":"","mailbox":""}"#
        );
        assert_eq!(stop()[4].body, sent);
    }

    #[gpui_kit::test]
    fn el_tipo_elegido_no_se_sale_del_campo_en_anchos_estrechos(cx: &mut TestAppContext) {
        let (mut cx, stop) = new_account(cx, vec![]);
        cx.update(|w, cx| {
            w.click("cuenta-tipo", cx);
            rendered(w, cx);
            press(w, cx, &["down", "down", "down", "down", "enter"]);
        });
        for width in [400., 360.] {
            cx.simulate_resize(size(px(width), px(800.)));
            cx.update(|w, cx| {
                rendered(w, cx);
                let field = w.find("cuenta-tipo");
                let texts = test_support::texts(w);
                let shown = texts.iter().find(|t| {
                    t.text() == "Billetera digital" && t.path().starts_with(field.path())
                });
                let (text, field) = (shown.unwrap().bounds(), field.bounds());
                assert!(
                    text.left() >= field.left() && text.right() <= field.right(),
                    "{width}: {text:?} en {field:?}"
                );
                assert!(
                    text.top() >= field.top() && text.bottom() <= field.bottom(),
                    "{width}: {text:?} en {field:?}"
                );
                assert!(field.right() <= w.find("cuenta-moneda").bounds().left());
                let [currency, last4] =
                    ["cuenta-moneda", "cuenta-ultimos4"].map(|id| w.find(id).bounds());
                // The test draws every letter wider than the screen does, so here the narrowest
                // width is held to the ones measured on screen (Noto Sans, `BODY_SIZE`).
                if width == 360. {
                    let around = px(2. * (SPACING[1] + 1.));
                    assert!(last4.size.width >= px(75.8), "Últimos 4: {last4:?}");
                    assert!(
                        field.size.width - around >= px(65.8),
                        "Billetera: {field:?}"
                    );
                    return;
                }
                let line = |label: &str| {
                    let text = texts.iter().find(|t| t.text() == label);
                    text.unwrap().bounds().size.height
                };
                for label in ["Tipo", "Moneda", "Últimos 4"] {
                    assert_eq!(line(label), line("Alias"), "{width}: {label}");
                }
                assert_eq!([currency.top(), last4.top()], [field.top(); 2], "{width}");
            });
        }
        assert_eq!(stop().len(), 4);
    }

    #[gpui_kit::test]
    fn un_error_conserva_los_seis_datos_y_enfoca_donde_corresponde(cx: &mut TestAppContext) {
        let invalid = r#"{"type":"x/invalid-account","title":"t","status":422,
"detail":"Escribí solo los últimos 4 dígitos.","field":"last4"}"#;
        let conflict = r#"{"type":"x/alias-conflict","title":"t","status":409,
"detail":"Esa entidad ya tiene una cuenta con ese alias.","field":"alias"}"#;
        let gone = r#"{"type":"x/invalid-account","title":"t","status":422,
"detail":"Esa entidad ya no existe. Elegí otra.","field":"entity_id"}"#;
        let kind = r#"{"type":"x/invalid-account","title":"t","status":422,
"detail":"Elegí el tipo de la cuenta.","field":"kind"}"#;
        let currency = r#"{"type":"x/invalid-account","title":"t","status":422,
"detail":"Elegí la moneda de la cuenta.","field":"currency"}"#;
        let mailbox = r#"{"type":"x/invalid-account","title":"t","status":422,
"detail":"Escribí un correo válido.","field":"mailbox"}"#;
        let replies = vec![
            Reply::new("POST", "accounts", 422, invalid),
            Reply::new("POST", "accounts", 409, conflict),
            Reply::new("POST", "accounts", 422, gone),
            Reply::new("POST", "accounts", 422, kind),
            Reply::new("POST", "accounts", 422, currency),
            Reply::new("POST", "accounts", 422, mailbox),
            Reply::new("POST", "accounts", 503, ""),
        ];
        let (mut cx, stop) = new_account(cx, replies);
        cx.update(fill_account);
        for (message, field) in [
            ("Escribí solo los últimos 4 dígitos.", "cuenta-ultimos4"),
            (
                "Esa entidad ya tiene una cuenta con ese alias.",
                "cuenta-alias",
            ),
            ("Esa entidad ya no existe. Elegí otra.", "cuenta-entidad"),
            ("Elegí el tipo de la cuenta.", "cuenta-tipo"),
            ("Elegí la moneda de la cuenta.", "cuenta-moneda"),
            ("Escribí un correo válido.", "cuenta-buzon"),
            (
                "No pude guardar la cuenta. Intentá de nuevo.",
                "guardar-cuenta",
            ),
        ] {
            cx.update(|w, cx| w.click("guardar-cuenta", cx));
            cx.run_until_parked();
            cx.update(|w, cx| {
                let shown = rendered(w, cx);
                for expected in [message, "Banco Dos", "Corriente", "USD"] {
                    assert!(shown.iter().any(|text| text == expected), "{expected}");
                }
                assert!(focused(w, field), "{message}");
                assert_eq!(w.find("cuenta-estado").label(), Some(message));
                assert!(w.find("guardar-cuenta").bounds().bottom() <= px(800.));
            });
        }
        let seen = stop();
        assert_eq!(seen.len(), 11);
        for post in &seen[4..] {
            assert_eq!(post.body, SENT);
        }
    }

    #[gpui_kit::test]
    fn mientras_guarda_una_cuenta_no_hay_segundo_envio_ni_cancelacion(cx: &mut TestAppContext) {
        let replies = vec![Reply::new("POST", "accounts", 201, CREATED)];
        let (view, mut cx, stop) = open(cx, replies);
        cx.update(|w, cx| {
            w.click("cancelar-entidad", cx);
            rendered(w, cx);
            w.click("agregar-cuenta", cx);
            rendered(w, cx);
            w.click("guardar-cuenta", cx);
            w.click("guardar-cuenta", cx);
            w.click("cancelar-cuenta", cx);
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == texts::SAVING));
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            w.click("agregar-cuenta", cx);
            rendered(w, cx);
            w.click("cancelar-cuenta", cx);
            let shown = rendered(w, cx);
            assert!(
                !shown
                    .iter()
                    .any(|text| text.starts_with("Cuenta registrada"))
            );
            assert!(focused(w, "agregar-cuenta"));
            assert!(view.read(cx).form.is_none());
        });
        assert_eq!(stop().len(), 3);
    }
}
