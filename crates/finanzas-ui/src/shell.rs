use crate::{cuentas::view::CuentasView, inicio::view::InicioView, token::TokenSource};
use akashic_ui::{metrics::*, theme::RosaDeTe as Tea};
use gpui_kit::{
    base::{Root, TestTextExt},
    prelude::*,
    *,
};
use std::sync::Arc;

const BRAND: &str = "AKASHIC";
const HOME: &str = "Inicio";
const ACCOUNTS: &str = "Cuentas";

#[derive(Clone, Copy)]
enum Destination {
    Inicio,
    Cuentas,
}

enum Screen {
    Inicio(Entity<InicioView>),
    Cuentas(Entity<CuentasView>),
}

pub struct Shell {
    url: String,
    token: Arc<dyn TokenSource>,
    screen: Screen,
    nav_inicio: FocusHandle,
    nav_cuentas: FocusHandle,
}

pub fn root(
    url: String,
    token: Arc<dyn TokenSource>,
    window: &mut Window,
    cx: &mut Context<Root>,
) -> Root {
    let shell = cx.new(|cx| Shell::new(url, token, window, cx));
    Root::new(shell, window, cx)
}

impl Shell {
    pub fn new(
        url: String,
        token: Arc<dyn TokenSource>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        crate::setup::init_once(cx);
        let inicio = cx.new(|cx| InicioView::new(url.clone(), token.clone(), window, cx));
        let (nav_inicio, nav_cuentas) = (
            cx.focus_handle().tab_stop(true),
            cx.focus_handle().tab_stop(true),
        );
        Self {
            url,
            token,
            screen: Screen::Inicio(inicio),
            nav_inicio,
            nav_cuentas,
        }
    }

    fn go(&mut self, destination: Destination, window: &mut Window, cx: &mut Context<Self>) {
        match destination {
            Destination::Inicio => {
                if !matches!(&self.screen, Screen::Inicio(_)) {
                    let (url, token) = (self.url.clone(), self.token.clone());
                    let view = cx.new(|cx| InicioView::new(url, token, window, cx));
                    self.screen = Screen::Inicio(view);
                }
                window.focus(&self.nav_inicio, cx);
            }
            Destination::Cuentas => {
                if !matches!(&self.screen, Screen::Cuentas(_)) {
                    let (url, token) = (self.url.clone(), self.token.clone());
                    let return_focus = self.nav_cuentas.clone();
                    let view = cx.new(|cx| CuentasView::new(url, token, return_focus, window, cx));
                    self.screen = Screen::Cuentas(view);
                }
                window.focus(&self.nav_cuentas, cx);
            }
        }
        cx.notify();
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let narrow = window.viewport_size().width <= px(NARROW_WINDOW);
        let home_on = matches!(&self.screen, Screen::Inicio(_));
        let accounts_on = matches!(&self.screen, Screen::Cuentas(_));
        let home_bg = if home_on { Tea::BLUSH } else { Tea::SIDE };
        let home_ink = if home_on { Tea::WINE } else { Tea::INK };
        let home = div().id("nav-inicio").test_support();
        let home = home.track_focus(&self.nav_inicio).role(Role::Button);
        let home = home.aria_label(HOME).px(px(SPACING[3])).py(px(SPACING[1]));
        let home = home.rounded(px(BUTTON_RADIUS)).bg(home_bg);
        let home = home.text_color(home_ink);
        let home = home.border_2().border_color(Tea::LINE);
        let home = home.focus(|s| s.border_color(Tea::WINE));
        let home = home.on_click(cx.listener(|s, _, w, c| s.go(Destination::Inicio, w, c)));
        let home = home.child(HOME.test_text(HOME));
        let acc_bg = if accounts_on { Tea::BLUSH } else { Tea::SIDE };
        let acc_ink = if accounts_on { Tea::WINE } else { Tea::INK };
        let acc = div().id("nav-cuentas").test_support();
        let acc = acc.track_focus(&self.nav_cuentas).role(Role::Button);
        let acc = acc
            .aria_label(ACCOUNTS)
            .px(px(SPACING[3]))
            .py(px(SPACING[1]));
        let acc = acc.rounded(px(BUTTON_RADIUS)).bg(acc_bg);
        let acc = acc.text_color(acc_ink);
        let acc = acc.border_2().border_color(Tea::LINE);
        let acc = acc.focus(|s| s.border_color(Tea::WINE));
        let acc = acc.on_click(cx.listener(|s, _, w, c| s.go(Destination::Cuentas, w, c)));
        let acc = acc.child(ACCOUNTS.test_text(ACCOUNTS));
        let nav = div().flex().gap(px(SPACING[1])).child(home).child(acc);
        let panel = div().flex().bg(Tea::SIDE).border_color(Tea::LINE);
        let panel = if narrow {
            panel
                .w_full()
                .flex_none()
                .p(px(SPACING[0]))
                .border_b_1()
                .child(nav)
        } else {
            let brand = div()
                .text_size(px(BRAND_SIZE))
                .font_weight(FontWeight::SEMIBOLD);
            let brand = brand.text_color(Tea::WINE).px(px(SPACING[5]));
            let brand = brand.py(px(SPACING[4])).child(BRAND.test_text(BRAND));
            panel
                .w(px(SIDEBAR_WIDTH))
                .h_full()
                .flex_col()
                .border_r_1()
                .child(brand)
                .child(nav.flex_col().px(px(SPACING[2])))
        };
        let area = div().flex_1().min_w(px(0.));
        let area = if narrow {
            area.w_full().min_h(px(0.))
        } else {
            area.h_full()
        };
        let main = match &self.screen {
            Screen::Inicio(view) => area.child(view.clone()),
            Screen::Cuentas(view) => area.child(view.clone()),
        };
        let root = div().size_full().flex().bg(Tea::PAPER);
        root.when(narrow, |root| root.flex_col())
            .child(panel)
            .child(main)
    }
}

#[cfg(test)]
mod tests {
    use super::{Destination, SPACING, Shell, root};
    use crate::api::{
        entities::tests::Source,
        health::tests::{HEALTH, Reply, SESSION, serve},
    };
    use gpui_kit::{
        App, TestAppContext, Window, base::test_support, px, size, test::TestWindowExt,
    };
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

    fn initial_replies(entities: Reply) -> Vec<Reply> {
        vec![
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
            entities,
            Reply::new("GET", "accounts", 200, "[]"),
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
        ]
    }

    #[gpui_kit::test]
    fn adapta_la_navegacion_a_760_px_y_conserva_el_recorrido_de_tab(cx: &mut TestAppContext) {
        let (url, stop) = serve(vec![
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
            Reply::new("GET", "entities", 200, "[]"),
        ]);
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| root(url, token, w, cx));
        cx.simulate_resize(size(px(1024.), px(768.)));
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            w.click("nav-cuentas", cx);
        });
        cx.run_until_parked();
        for width in [1024., 360., 1024., 760., 761.] {
            cx.simulate_resize(size(px(width), px(768.)));
            cx.update(|w, cx| {
                let shown = rendered(w, cx);
                assert!(focused(w, "nav-cuentas"), "foco a {width} px");
                let home = w.find("nav-inicio").bounds();
                let accounts = w.find("nav-cuentas").bounds();
                let content = w.find("entidades-aviso").bounds();
                let narrow = width <= 760.;
                assert_eq!(shown.iter().any(|text| text == "AKASHIC"), !narrow);
                assert_eq!(home.origin.y == accounts.origin.y, narrow);
                let sidebar = if narrow { 0. } else { 216. };
                assert_eq!(content.origin.x, px(sidebar + SPACING[6]));
                for id in ["agregar-entidad", "nav-inicio", "nav-cuentas"] {
                    w.press("tab", cx);
                    rendered(w, cx);
                    assert!(focused(w, id), "Tab hacia {id} a {width} px");
                }
            });
        }
        assert_eq!(stop().len(), 3);
    }

    #[gpui_kit::test]
    fn navega_entre_inicio_y_cuentas(cx: &mut TestAppContext) {
        let (url, stop) = serve(initial_replies(Reply::new(
            "GET",
            "entities",
            200,
            r#"[{"id":"7","name":"Banco Uno","senders":["avisos@banco.example"]}]"#,
        )));
        let token = Arc::new(Source::new(Some("abc")));
        let (shell, cx) = cx.add_window_view(|w, cx| Shell::new(url, token, w, cx));
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == "Akashic · Finanzas"));
            assert!(
                shown
                    .iter()
                    .any(|text| text == "Conectado a la API · versión 2.0.1")
            );
            w.click("nav-cuentas", cx);
            let shown = rendered(w, cx);
            assert!(focused(w, "nav-cuentas"));
            assert!(shown.iter().any(|text| text == "Cargando…"));
            assert!(w.try_find("cuentas-retry").is_none());
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == "Banco Uno"));
            assert!(shown.iter().any(|text| text == "avisos@banco.example"));
            assert!(focused(w, "nav-cuentas"));
            w.focus_prev(cx);
            rendered(w, cx);
            assert!(focused(w, "nav-inicio"));
            shell.update(cx, |shell, cx| shell.go(Destination::Cuentas, w, cx));
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == "Banco Uno"));
            assert!(!shown.iter().any(|text| text == "Cargando…"));
            assert!(focused(w, "nav-cuentas"));
            w.click("nav-inicio", cx);
            let shown = rendered(w, cx);
            assert!(focused(w, "nav-inicio"));
            assert!(shown.iter().any(|text| text == "Akashic · Finanzas"));
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert!(
                shown
                    .iter()
                    .any(|text| text == "Conectado a la API · versión 2.0.1")
            );
            assert!(focused(w, "nav-inicio"));
        });
        assert_eq!(stop().len(), 6);
    }

    #[gpui_kit::test]
    fn conserva_el_foco_en_una_consulta_correcta(cx: &mut TestAppContext) {
        let (url, stop) = serve(initial_replies(Reply::new(
            "GET",
            "entities",
            200,
            r#"[{"id":"7","name":"Banco Uno","senders":["avisos@banco.example"]}]"#,
        )));
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| Shell::new(url, token, w, cx));
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            w.click("nav-cuentas", cx);
            rendered(w, cx);
            w.focus_prev(cx);
            rendered(w, cx);
            assert!(focused(w, "nav-inicio"));
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == "Banco Uno"));
            assert!(focused(w, "nav-inicio"));
        });
        assert_eq!(stop().len(), 4);
    }

    #[gpui_kit::test]
    fn activa_la_navegacion_con_enter_y_espacio(cx: &mut TestAppContext) {
        let (url, stop) = serve(initial_replies(Reply::new(
            "GET",
            "entities",
            200,
            r#"[{"id":"7","name":"Banco Uno","senders":["avisos@banco.example"]}]"#,
        )));
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| Shell::new(url, token, w, cx));
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            w.click("nav-inicio", cx);
            assert!(focused(w, "nav-inicio"));
            w.focus_next(cx);
            rendered(w, cx);
            assert!(focused(w, "nav-cuentas"));
            w.press("enter", cx);
            let shown = rendered(w, cx);
            assert!(focused(w, "nav-cuentas"));
            assert!(shown.iter().any(|text| text == "Cargando…"));
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            w.focus_prev(cx);
            rendered(w, cx);
            assert!(focused(w, "nav-inicio"));
            w.press("space", cx);
            let shown = rendered(w, cx);
            assert!(focused(w, "nav-inicio"));
            assert!(shown.iter().any(|text| text == "Akashic · Finanzas"));
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert!(
                shown
                    .iter()
                    .any(|text| text == "Conectado a la API · versión 2.0.1")
            );
            assert!(focused(w, "nav-inicio"));
        });
        assert_eq!(stop().len(), 6);
    }

    #[gpui_kit::test]
    fn la_consulta_de_inicio_no_roba_el_foco_en_cuentas(cx: &mut TestAppContext) {
        let (url, stop) = serve(vec![
            Reply::new("GET", HEALTH.0, 500, ""),
            Reply::new("GET", HEALTH.0, 500, ""),
        ]);
        // The retry and the account listing requests can arrive in either order.
        let (accounts_url, stop_accounts) = serve(vec![
            Reply::new(
                "GET",
                "entities",
                200,
                r#"[{"id":"7","name":"Banco Uno","senders":["avisos@banco.example"]}]"#,
            ),
            Reply::new("GET", "accounts", 200, "[]"),
        ]);
        let token = Arc::new(Source::new(Some("abc")));
        let (shell, cx) = cx.add_window_view(|w, cx| Shell::new(url, token, w, cx));
        cx.update(|w, cx| {
            rendered(w, cx);
            assert!(focused(w, "retry"));
            w.click("retry", cx);
            rendered(w, cx);
            shell.update(cx, |shell, _| shell.url = accounts_url);
            w.click("nav-cuentas", cx);
            rendered(w, cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == "Banco Uno"));
            assert!(w.try_find("retry").is_none());
            assert!(focused(w, "nav-cuentas"));
        });
        assert_eq!(stop().len(), 2);
        assert_eq!(stop_accounts().len(), 2);
    }

    #[gpui_kit::test]
    fn recorre_con_tab_el_reintento_de_inicio_en_error(cx: &mut TestAppContext) {
        let (url, stop) = serve(vec![Reply::new("GET", HEALTH.0, 500, "")]);
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| root(url, token, w, cx));
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            assert!(focused(w, "retry"));
            for id in ["nav-inicio", "nav-cuentas", "retry"] {
                w.press("tab", cx);
                rendered(w, cx);
                assert!(focused(w, id), "Tab hacia {id}");
            }
            for id in ["nav-cuentas", "nav-inicio", "retry"] {
                w.press("shift-tab", cx);
                rendered(w, cx);
                assert!(focused(w, id), "Shift+Tab hacia {id}");
            }
        });
        assert_eq!(stop().len(), 1);
    }

    #[gpui_kit::test]
    fn recorre_con_tab_la_navegacion_y_el_reintento_en_error(cx: &mut TestAppContext) {
        let (url, stop) = serve(vec![
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
            Reply::new("GET", "entities", 500, ""),
        ]);
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| root(url, token, w, cx));
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.click("nav-cuentas", cx);
            rendered(w, cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            assert!(focused(w, "cuentas-retry"));
            for id in ["nav-inicio", "nav-cuentas", "cuentas-retry"] {
                w.press("tab", cx);
                rendered(w, cx);
                assert!(focused(w, id), "Tab hacia {id}");
            }
            for id in ["nav-cuentas", "nav-inicio", "cuentas-retry"] {
                w.press("shift-tab", cx);
                rendered(w, cx);
                assert!(focused(w, id), "Shift+Tab hacia {id}");
            }
        });
        assert_eq!(stop().len(), 3);
    }

    #[gpui_kit::test]
    fn recorre_con_tab_inicio_sin_foco_y_el_listado_de_cuentas(cx: &mut TestAppContext) {
        let (url, stop) = serve(vec![
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
            Reply::new("GET", "entities", 200, "[]"),
        ]);
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| root(url, token, w, cx));
        cx.run_until_parked();
        cx.update(|w, cx| {
            for (key, id) in [("tab", "nav-inicio"), ("shift-tab", "nav-cuentas")] {
                w.blur(cx);
                rendered(w, cx);
                assert!(w.focused(cx).is_none());
                w.press(key, cx);
                rendered(w, cx);
                assert!(focused(w, id), "{key} hacia {id}");
            }
            w.click("nav-cuentas", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            rendered(w, cx);
            for (key, id) in [
                ("tab", "agregar-entidad"),
                ("tab", "nav-inicio"),
                ("tab", "nav-cuentas"),
                ("shift-tab", "nav-inicio"),
                ("shift-tab", "agregar-entidad"),
                ("shift-tab", "nav-cuentas"),
            ] {
                w.press(key, cx);
                rendered(w, cx);
                assert!(focused(w, id), "{key} hacia {id}");
            }
        });
        assert_eq!(stop().len(), 3);
    }

    #[gpui_kit::test]
    fn el_reintento_mantiene_y_devuelve_el_foco(cx: &mut TestAppContext) {
        let (url, stop) = serve(vec![
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
            Reply::new("GET", "entities", 500, ""),
            Reply::new(
                "GET",
                "entities",
                200,
                r#"[{"id":"7","name":"Banco Uno","senders":["avisos@banco.example"]}]"#,
            ),
            Reply::new("GET", "accounts", 200, "[]"),
        ]);
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| Shell::new(url, token, w, cx));
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.click("nav-cuentas", cx);
            rendered(w, cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert!(
                shown
                    .iter()
                    .any(|text| text == "No pude cargar las entidades. Intentá de nuevo.")
            );
            assert!(focused(w, "cuentas-retry"));
            w.click("cuentas-retry", cx);
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == "Cargando…"));
            assert!(focused(w, "cuentas-retry"));
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            let shown = rendered(w, cx);
            assert!(shown.iter().any(|text| text == "Banco Uno"));
            assert!(w.try_find("cuentas-retry").is_none());
            assert!(focused(w, "nav-cuentas"));
        });
        assert_eq!(stop().len(), 5);
    }
}
