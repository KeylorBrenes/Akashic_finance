//! Closing a form without saving it.

use super::{Asking, CuentasView, Form};
use crate::cuentas::{
    form::{self, Emphasis},
    state::Submission,
    texts,
};
use akashic_ui::{metrics::*, theme::RosaDeTe as Tea};
use gpui_kit::{base::TestTextExt, prelude::*, *};

impl CuentasView {
    /// Answers Cancel, the X and Escape. A submission in flight keeps the form open, and
    /// what was written is only discarded after asking.
    pub(super) fn ask_to_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.submission, Submission::Saving) {
            return;
        }
        if self.asking.is_some() {
            return self.keep_editing(window, cx);
        }
        let untouched = match &self.form {
            Some(Form::Entity(form)) => form.is_untouched(cx),
            Some(Form::Account(form)) => form.is_untouched(cx),
            None => return,
        };
        if untouched {
            return self.discard(window, cx);
        }
        let back = window.focused(cx);
        self.asking = Some(Asking { back });
        self.dialog.reset();
        self.dialog.focus_close(window, cx);
        cx.notify();
    }

    /// Back to the form, which keeps everything, with the focus where it was.
    fn keep_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(back) = self.asking.take().and_then(|asking| asking.back) {
            window.focus(&back, cx);
        }
        cx.notify();
    }

    fn discard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.asking = None;
        self.submission = Submission::Idle;
        self.close_form(window, cx);
    }

    /// The title and the content that ask before discarding what `form` has.
    pub(super) fn question(&self, form: &Form, cx: &mut Context<Self>) -> (&'static str, Div) {
        let title = match form {
            Form::Entity(_) => texts::DISCARD_ENTITY,
            Form::Account(_) => texts::DISCARD_ACCOUNT,
        };
        let warning = texts::DISCARD_WARNING;
        let warning = div().child(warning.test_text(warning));
        let line = div().w_full().border_t_1().border_color(Tea::LINE);
        let discard = cx.listener(|view, _: &ClickEvent, window, cx| view.discard(window, cx));
        let button = form::button(
            "descartar-cambios",
            texts::DISCARD,
            Emphasis::Primary,
            &self.discard,
            discard,
        );
        let content = div().flex().flex_col().items_start().gap(px(SPACING[3]));
        (title, content.child(warning).child(line).child(button))
    }
}

#[cfg(test)]
mod tests {
    use crate::api::{
        entities::tests::Source,
        health::tests::{Reply, serve},
    };
    use crate::cuentas::view::tests::{Stop, focused, press, rendered};
    use crate::cuentas::view::{CuentasView, Form};
    use crate::cuentas::{state::Submission, texts};
    use gpui_kit::{
        App, AppContext, Entity, ScrollDelta, ScrollHandle, TestAppContext, VisualTestContext,
        Window,
        base::{Root, test_support},
        point, px, size,
        test::TestWindowExt,
    };
    use proptest::{prelude::*, test_runner::TestRunner};
    use std::{cell::Cell, sync::Arc};

    const TWO: &str = r#"[{"id":"7","name":"Banco Uno","senders":["a@b.c"]},
{"id":"8","name":"Banco Dos","senders":["d@e.f"]}]"#;
    /// Each form: the button that opens it, its first control and its Cancel.
    const FORMS: [[&str; 3]; 2] = [
        ["agregar-entidad", "entidad-nombre", "cancelar-entidad"],
        ["agregar-cuenta", "cuenta-entidad", "cancelar-cuenta"],
    ];
    const WAYS: [&str; 3] = ["escape", "x", "cancelar"];

    /// The screen inside a `Root`, which keeps the focus in the dialog, not yet loaded.
    fn screen(
        cx: &mut TestAppContext,
        replies: Vec<Reply>,
    ) -> (Entity<CuentasView>, VisualTestContext, Stop) {
        let mut all = vec![
            Reply::new("GET", "entities", 200, TWO),
            Reply::new("GET", "accounts", 200, "[]"),
        ];
        all.extend(replies);
        let (url, stop) = serve(all);
        let token = Arc::new(Source::new(Some("abc")));
        cx.update(crate::setup::init_once);
        let mut view = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let scroll = ScrollHandle::new();
            let new = cx.new(|cx| CuentasView::new(url, token, cx.focus_handle(), scroll, w, cx));
            view = Some(new.clone());
            Root::new(new, w, cx)
        });
        (view.unwrap(), cx.clone(), Box::new(stop))
    }

    fn click(cx: &mut VisualTestContext, id: &'static str) {
        cx.update(|w, cx| {
            rendered(w, cx);
            w.click(id, cx);
            rendered(w, cx);
        });
    }

    /// Asks to close the open form in one of the three ways.
    fn close(cx: &mut VisualTestContext, way: &str, cancel: &'static str) {
        match way {
            "x" => click(cx, "cerrar-dialogo"),
            "cancelar" => click(cx, cancel),
            key => cx.update(|w, cx| press(w, cx, &[key])),
        }
    }

    #[gpui_kit::test]
    fn un_formulario_intacto_se_cierra_de_tres_formas_y_devuelve_el_foco(cx: &mut TestAppContext) {
        let (view, mut cx, stop) = screen(cx, vec![]);
        cx.run_until_parked();
        for [opener, first, cancel] in FORMS {
            for way in WAYS {
                click(&mut cx, opener);
                cx.update(|w, cx| {
                    let shown = rendered(w, cx);
                    assert!(shown.iter().any(|text| text == "Banco Uno"), "tabla detrás");
                    assert!(focused(w, first), "{way}");
                });
                close(&mut cx, way, cancel);
                cx.update(|w, cx| {
                    rendered(w, cx);
                    assert!(view.read(cx).form.is_none(), "{way} en {opener}");
                    assert!(w.try_find("cerrar-dialogo").is_none());
                    assert!(focused(w, opener), "{way}");
                });
            }
        }
        assert_eq!(stop().len(), 2);
    }

    #[gpui_kit::test]
    fn una_consulta_que_termina_con_el_dialogo_abierto_no_quita_el_foco(cx: &mut TestAppContext) {
        let (_, mut cx, stop) = screen(cx, vec![]);
        click(&mut cx, "agregar-entidad");
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == "Banco Uno"));
            assert!(focused(w, "entidad-nombre"));
        });
        assert_eq!(stop().len(), 2);
    }

    fn shows(w: &mut Window, cx: &mut App, expected: &str) -> bool {
        rendered(w, cx).iter().any(|text| text == expected)
    }

    /// Whether the text painted last shows whole inside the dialog's content.
    fn entire(w: &Window, expected: &str) -> bool {
        let area = w.find("dialogo").bounds();
        test_support::texts(w).iter().any(|text| {
            let bounds = text.bounds();
            text.text() == expected
                && bounds.top() >= area.top()
                && bounds.bottom() <= area.bottom()
        })
    }

    /// Writes `text` over whatever the field `id` has.
    fn write(cx: &mut VisualTestContext, id: &'static str, text: &str) {
        click(cx, id);
        cx.update(|w, cx| {
            press(w, cx, &["ctrl-a", "backspace"]);
            w.input(text, cx);
            rendered(w, cx);
        });
    }

    #[gpui_kit::test]
    fn con_algo_escrito_pregunta_volver_no_pierde_nada_y_descartar_vacia(cx: &mut TestAppContext) {
        let (view, mut cx, stop) = screen(cx, vec![]);
        cx.run_until_parked();
        let cases = [
            (FORMS[0], "entidad-nombre", texts::DISCARD_ENTITY),
            (FORMS[1], "cuenta-alias", texts::DISCARD_ACCOUNT),
        ];
        for ([opener, first, cancel], field, question) in cases {
            for way in WAYS {
                click(&mut cx, opener);
                write(&mut cx, field, " ");
                close(&mut cx, way, cancel);
                cx.update(|w, cx| {
                    for text in [question, texts::DISCARD_WARNING, texts::DISCARD] {
                        assert!(shows(w, cx, text), "{way}: {text}");
                    }
                    assert!(focused(w, "cerrar-dialogo"), "{way}");
                    press(w, cx, &["tab"]);
                    assert!(focused(w, "descartar-cambios"), "{way}");
                });
                // Back to the control that had the focus when it asked.
                let had = match way {
                    "x" => "cerrar-dialogo",
                    "cancelar" => cancel,
                    _ => field,
                };
                for back in ["escape", "x"] {
                    close(&mut cx, back, cancel);
                    cx.update(|w, cx| {
                        assert!(!shows(w, cx, question), "{way}, {back}");
                        assert!(focused(w, had), "{way}, {back}");
                    });
                    close(&mut cx, way, cancel);
                }
                click(&mut cx, "descartar-cambios");
                cx.update(|w, cx| {
                    assert!(focused(w, opener), "{way}");
                    assert!(view.read(cx).form.is_none());
                });
                click(&mut cx, opener);
                cx.update(|w, _| assert!(focused(w, first)));
                close(&mut cx, "escape", cancel);
                cx.update(|_, cx| assert!(view.read(cx).form.is_none(), "vacío otra vez"));
            }
        }
        assert_eq!(stop().len(), 2);
    }

    #[gpui_kit::test]
    fn borrar_todo_queda_intacto_y_una_opcion_elegida_no(cx: &mut TestAppContext) {
        let (view, mut cx, stop) = screen(cx, vec![]);
        cx.run_until_parked();
        let [opener, _, cancel] = FORMS[1];
        click(&mut cx, opener);
        write(&mut cx, "cuenta-alias", "a");
        write(&mut cx, "cuenta-alias", "");
        close(&mut cx, "escape", cancel);
        cx.update(|_, cx| assert!(view.read(cx).form.is_none()));
        click(&mut cx, opener);
        cx.update(|w, cx| press(w, cx, &["enter", "down", "enter"]));
        write(&mut cx, "cuenta-alias", "a");
        write(&mut cx, "cuenta-alias", "");
        // In a very low window, with the form scrolled to its end.
        cx.simulate_resize(size(px(424.), px(240.)));
        cx.update(|w, cx| {
            rendered(w, cx);
            let end = ScrollDelta::Pixels(point(px(0.), px(-5000.)));
            w.scroll("dialogo", end, cx);
            rendered(w, cx);
        });
        close(&mut cx, "escape", cancel);
        cx.update(|w, cx| {
            assert!(shows(w, cx, texts::DISCARD_ACCOUNT));
            assert!(entire(w, texts::DISCARD_WARNING), "desde el comienzo");
        });
        assert_eq!(stop().len(), 2);
    }

    #[gpui_kit::test]
    fn volver_conserva_los_seis_datos_y_el_error_y_se_guarda_una_vez(cx: &mut TestAppContext) {
        let invalid = r#"{"type":"x/invalid-account","title":"t","status":422,
"detail":"Escribí solo los últimos 4 dígitos.","field":"last4"}"#;
        let created = r#"{"id":"1","entity_id":"7","alias":"Diaria","kind":"savings",
"currency":"CRC","last4":"0042","mailbox":"yo@x.y"}"#;
        let (view, mut cx, stop) = screen(
            cx,
            vec![
                Reply::new("POST", "accounts", 422, invalid),
                Reply::new("POST", "accounts", 201, created),
            ],
        );
        cx.run_until_parked();
        let [opener, _, cancel] = FORMS[1];
        click(&mut cx, opener);
        for list in ["cuenta-entidad", "cuenta-tipo", "cuenta-moneda"] {
            click(&mut cx, list);
            cx.update(|w, cx| press(w, cx, &["down", "enter"]));
        }
        write(&mut cx, "cuenta-alias", "Diaria");
        write(&mut cx, "cuenta-ultimos4", "0042");
        write(&mut cx, "cuenta-buzon", "yo@x.y");
        click(&mut cx, "guardar-cuenta");
        cx.run_until_parked();
        let account = |cx: &App| {
            let Some(Form::Account(form)) = &view.read(cx).form else {
                panic!("el formulario de cuenta sigue abierto");
            };
            let a = form.account(cx);
            let chosen = [a.entity_id, a.kind, a.currency, a.alias];
            (chosen, a.last4, a.mailbox)
        };
        let written = cx.update(|_, cx| account(cx));
        // Escape five times in a row: question, form, question, form, question.
        for asked in [true, false, true, false, true, false] {
            close(&mut cx, "escape", cancel);
            cx.update(|w, cx| {
                assert_eq!(shows(w, cx, texts::DISCARD_ACCOUNT), asked);
                assert_eq!(account(cx), written);
            });
        }
        cx.update(|w, cx| {
            assert!(shows(w, cx, "Escribí solo los últimos 4 dígitos."));
            assert!(focused(w, "cuenta-ultimos4"));
        });
        click(&mut cx, "guardar-cuenta");
        cx.run_until_parked();
        cx.update(|_, cx| assert!(view.read(cx).form.is_none()));
        let seen = stop();
        assert_eq!(seen.len(), 4);
        assert_eq!(seen[3].body, seen[2].body);
    }

    #[gpui_kit::test]
    fn los_dos_remitentes_vuelven_en_sus_lineas_y_se_guardan(cx: &mut TestAppContext) {
        let created = r#"{"id":"9","name":"B","senders":["a@x.y","b@x.y"]}"#;
        let replies = vec![Reply::new("POST", "entities", 201, created)];
        let (_, mut cx, stop) = screen(cx, replies);
        cx.run_until_parked();
        let [opener, _, cancel] = FORMS[0];
        click(&mut cx, opener);
        write(&mut cx, "entidad-nombre", "B");
        write(&mut cx, "entidad-remitentes", "a@x.y");
        cx.update(|w, cx| {
            press(w, cx, &["enter"]);
            w.input("b@x.y", cx);
        });
        close(&mut cx, "cancelar", cancel);
        close(&mut cx, "x", cancel);
        click(&mut cx, "guardar-entidad");
        cx.run_until_parked();
        let sent = r#"{"name":"B","senders":["a@x.y","b@x.y"]}"#;
        assert_eq!(stop()[2].body, sent);
    }

    #[gpui_kit::test]
    fn mientras_guarda_no_pregunta_ni_cierra_y_despues_no_queda_nada_aplazado(
        cx: &mut TestAppContext,
    ) {
        let created = r#"{"id":"9","name":"B","senders":[]}"#;
        let replies = vec![
            Reply::new("POST", "entities", 503, ""),
            Reply::new("POST", "entities", 201, created),
        ];
        let (view, mut cx, stop) = screen(cx, replies);
        cx.run_until_parked();
        let [opener, _, cancel] = FORMS[0];
        click(&mut cx, opener);
        write(&mut cx, "entidad-nombre", "B");
        for failed in [true, false] {
            // The submission stays in flight until the executor runs.
            click(&mut cx, "guardar-entidad");
            for way in ["escape", "escape", "escape", "x", "cancelar"] {
                close(&mut cx, way, cancel);
            }
            cx.update(|w, cx| {
                // A press and release on the shade, outside the dialog.
                let outside = point(px(5.), px(5.));
                w.drag(outside, outside, cx);
                assert!(shows(w, cx, texts::SAVING));
                assert!(!shows(w, cx, texts::DISCARD_ENTITY));
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                assert!(!shows(w, cx, texts::DISCARD_ENTITY));
                assert_eq!(view.read(cx).form.is_some(), failed);
                assert_eq!(shows(w, cx, texts::SAVE_FAILED), failed);
            });
        }
        assert_eq!(stop().len(), 4);
    }

    #[gpui_kit::test]
    fn tras_descartar_un_error_el_siguiente_se_abre_sin_mensaje(cx: &mut TestAppContext) {
        let replies = vec![Reply::new("POST", "entities", 503, "")];
        let (view, mut cx, stop) = screen(cx, replies);
        cx.run_until_parked();
        let [opener, _, cancel] = FORMS[0];
        click(&mut cx, opener);
        write(&mut cx, "entidad-nombre", "B");
        click(&mut cx, "guardar-entidad");
        cx.run_until_parked();
        close(&mut cx, "cancelar", cancel);
        click(&mut cx, "descartar-cambios");
        click(&mut cx, opener);
        cx.update(|w, cx| {
            assert_eq!(view.read(cx).submission, Submission::Idle);
            assert!(!shows(w, cx, texts::SAVE_FAILED));
            assert!(!shows(w, cx, "B"));
        });
        assert_eq!(stop().len(), 3);
    }

    #[derive(Debug, Clone, Copy)]
    enum Order {
        Open,
        Write,
        Erase,
        Close(&'static str),
        Discard,
        Back(&'static str),
        Save,
    }

    /// What the screen should be: the text written in the open form, and whether it asks.
    #[derive(Debug, Default)]
    struct Model {
        written: Option<String>,
        asking: bool,
    }

    #[gpui_kit::test]
    fn cualquier_orden_de_acciones_coincide_con_el_modelo(cx: &mut TestAppContext) {
        const CASES: u32 = 48;
        const STEPS: usize = 12;
        let created = r#"{"id":"9","name":"a","senders":[]}"#;
        // One answer for each save the sequences can ask for.
        let replies = (0..CASES as usize * STEPS)
            .map(|_| Reply::new("POST", "entities", 201, created))
            .collect();
        let (view, cx, stop) = screen(cx, replies);
        cx.run_until_parked();
        let [opener, first, cancel] = FORMS[0];
        let orders = prop_oneof![
            Just(Order::Open),
            Just(Order::Write),
            Just(Order::Erase),
            proptest::sample::select(&WAYS[..]).prop_map(Order::Close),
            Just(Order::Discard),
            proptest::sample::select(&WAYS[..2]).prop_map(Order::Back),
            Just(Order::Save),
        ];
        let mut runner = TestRunner::new(ProptestConfig {
            cases: CASES,
            failure_persistence: None,
            ..ProptestConfig::default()
        });
        let sequences = proptest::collection::vec(orders, 1..STEPS);
        let saves = Cell::new(0);
        let result = runner.run(&sequences, |orders| {
            let mut cx = cx.clone();
            cx.update(|w, cx| view.update(cx, |view, cx| view.discard(w, cx)));
            let mut model = Model::default();
            for order in orders {
                let form = model.written.is_some() && !model.asking;
                match order {
                    Order::Open if model.written.is_none() => {
                        click(&mut cx, opener);
                        model.written = Some(String::new());
                    }
                    Order::Write if form => {
                        let text = model.written.get_or_insert_default();
                        text.push('a');
                        write(&mut cx, first, text);
                    }
                    Order::Erase if form => {
                        write(&mut cx, first, "");
                        model.written = Some(String::new());
                    }
                    Order::Close(way) if form => {
                        close(&mut cx, way, cancel);
                        if model.written.as_deref() == Some("") {
                            model.written = None;
                        } else {
                            model.asking = true;
                        }
                    }
                    Order::Discard if model.asking => {
                        click(&mut cx, "descartar-cambios");
                        model = Model::default();
                    }
                    Order::Back(way) if model.asking => {
                        close(&mut cx, way, cancel);
                        model.asking = false;
                    }
                    Order::Save if form => {
                        click(&mut cx, "guardar-entidad");
                        cx.run_until_parked();
                        model = Model::default();
                        saves.set(saves.get() + 1);
                    }
                    _ => {}
                }
                let (written, asking, inside) = cx.update(|w, cx| {
                    rendered(w, cx);
                    let view = view.read(cx);
                    let written = view.form.as_ref().map(|form| match form {
                        Form::Entity(form) => form.entity(cx).name,
                        Form::Account(form) => form.account(cx).alias,
                    });
                    let controls = [
                        "cerrar-dialogo",
                        "descartar-cambios",
                        first,
                        "entidad-remitentes",
                        "guardar-entidad",
                        cancel,
                    ];
                    let inside = controls.into_iter().any(|id| focused(w, id));
                    (written, view.asking.is_some(), inside)
                });
                prop_assert_eq!(inside, model.written.is_some(), "{:?}", order);
                prop_assert_eq!(&written, &model.written, "{:?}", order);
                prop_assert_eq!(asking, model.asking, "{:?}", order);
            }
            Ok(())
        });
        assert!(result.is_ok(), "{result:?}");
        assert!(saves.get() > 0);
        assert_eq!(stop().len(), 2 + saves.get());
    }
}
