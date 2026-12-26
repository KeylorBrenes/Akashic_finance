//! Closing a form without saving it.

use super::CuentasView;
use crate::cuentas::state::Submission;
use gpui_kit::*;

impl CuentasView {
    /// Answers Cancel, the X and Escape. A submission in flight keeps the form open.
    pub(super) fn ask_to_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.form.is_some() && !matches!(self.submission, Submission::Saving) {
            self.discard(window, cx);
        }
    }

    fn discard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.submission = Submission::Idle;
        self.close_form(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use crate::api::{
        entities::tests::Source,
        health::tests::{Reply, serve},
    };
    use crate::cuentas::view::CuentasView;
    use crate::cuentas::view::tests::{Stop, focused, press, rendered};
    use gpui_kit::{
        AppContext, Entity, ScrollHandle, TestAppContext, VisualTestContext, base::Root,
        test::TestWindowExt,
    };
    use std::sync::Arc;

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
}
