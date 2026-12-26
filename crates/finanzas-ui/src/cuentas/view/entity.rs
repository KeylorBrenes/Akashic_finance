use super::{CuentasView, Form};
use crate::{
    api::entities,
    cuentas::{
        form::EntityForm,
        state::{self, Field, Listing},
        texts,
    },
};
use finanzas_contract::Entity;
use gpui_kit::*;

impl CuentasView {
    pub(super) fn open_form(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.form.is_none() {
            let form = EntityForm::new(window, cx);
            form.focus(Field::Name, window, cx);
            self.show(Form::Entity(form), cx);
        }
    }

    pub(super) fn saved(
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
                self.close_saved(window, cx);
            }
            Err(field) => {
                if let Some(Form::Entity(form)) = &self.form {
                    form.focus(field, window, cx);
                }
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use crate::api::{accounts::Source as Query, entities::ApiError};
    use crate::cuentas::view::tests::{LISTED, focused, open, rendered};
    use crate::cuentas::view::{CuentasView, Form, Listing};
    use crate::{
        api::{
            entities::tests::Source,
            health::tests::{Reply, serve},
        },
        cuentas::texts,
    };
    use finanzas_contract::Entity as Saved;
    use gpui_kit::{
        ClickEvent, Point, ScrollHandle, TestAppContext, VisualTestContext, point, px,
        test::TestWindowExt,
    };
    use std::sync::Arc;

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

    #[gpui_kit::test]
    fn abrir_o_cancelar_no_mueve_la_pantalla_y_guardar_la_lleva_al_comienzo(
        cx: &mut TestAppContext,
    ) {
        let (url, stop) = serve(vec![Reply::new("GET", "entities", 200, "[]")]);
        let token = Arc::new(Source::new(Some("abc")));
        let scroll = ScrollHandle::new();
        let handle = scroll.clone();
        let (view, cx) = cx.add_window_view(|w, cx| {
            CuentasView::new(url, token, cx.focus_handle(), handle, w, cx)
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            let (down, aside) = (point(px(0.), px(-90.)), point(px(-40.), px(0.)));
            scroll.set_offset(down);
            let table = view.read(cx).table_scroll.clone();
            table.set_offset(aside);
            view.update(cx, |view, cx| {
                view.open_form(&ClickEvent::default(), w, cx);
                view.ask_to_close(w, cx);
                assert!(view.form.is_none());
            });
            assert_eq!((scroll.offset(), table.offset()), (down, aside));
            view.update(cx, |view, cx| {
                view.open_form(&ClickEvent::default(), w, cx);
                view.submission.start();
                let entity = Saved {
                    id: "8".into(),
                    name: "Banco Dos".into(),
                    senders: vec![],
                };
                view.saved(Ok(entity), w, cx);
            });
            assert_eq!(scroll.offset(), Point::default());
            assert_eq!(table.offset(), Point::default());
        });
        cx.run_until_parked();
        // Saving on a listing that had no entities yet adds to it without asking again.
        assert_eq!(stop().len(), 1);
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
                ("shift-tab", "cerrar-dialogo"),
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
}
