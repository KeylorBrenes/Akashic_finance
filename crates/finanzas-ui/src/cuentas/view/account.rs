use super::{CuentasView, Form};
use crate::{
    api::entities,
    cuentas::{
        account_form::AccountForm,
        state::{self, AccountField, Listing},
        texts,
    },
};
use finanzas_contract::Account;
use gpui_kit::*;

impl CuentasView {
    pub(super) fn open_account_form(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Listing::Loaded(book) = &self.state else {
            return;
        };
        if self.form.is_none() {
            let form = AccountForm::new(&book.entities, window, cx);
            form.focus(AccountField::Entity, window, cx);
            self.show(Form::Account(form), cx);
        }
    }

    pub(super) fn saved_account(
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
                self.close_saved(window, cx);
            }
            Err(field) => {
                if let Some(Form::Account(form)) = &self.form {
                    form.focus(field, window, cx);
                }
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use crate::cuentas::view::tests::{Stop, focused, open, press, rendered};
    use crate::{
        api::{
            entities::tests::Source,
            health::tests::{HEALTH, Reply, SESSION, serve},
        },
        cuentas::texts,
    };
    use akashic_ui::metrics::SPACING;
    use gpui_kit::{
        App, TestAppContext, VisualTestContext, Window, base::test_support, px, size,
        test::TestWindowExt,
    };
    use std::sync::Arc;

    const TWO: &str = r#"[{"id":"7","name":"Banco Uno","senders":["a@b.c"]},
{"id":"8","name":"Banco Dos","senders":["d@e.f","g@h.i"]}]"#;
    const CREATED: &str = r#"{"id":"1","entity_id":"8","alias":"Diaria","kind":"checking",
"currency":"USD","last4":"0042","mailbox":"yo@x.y"}"#;
    const SENT: &str = concat!(
        r#"{"entity_id":"8","alias":"Diaria","kind":"checking","#,
        r#""currency":"USD","last4":"0042","mailbox":"yo@x.y"}"#
    );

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
                ("shift-tab", "cerrar-dialogo"),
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
            let mut details = painted.iter().filter(|t| t.text() == "d@e.f, g@h.i");
            assert!(details.any(|t| t.path().starts_with(&option)));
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
                let form = w.find("dialogo");
                let line = |label: &str| {
                    let text = texts
                        .iter()
                        .find(|t| t.text() == label && t.path().starts_with(form.path()));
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
