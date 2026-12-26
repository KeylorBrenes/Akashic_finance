use crate::{cuentas::view::CuentasView, inicio::view::InicioView, token::TokenSource};
use akashic_ui::{
    metrics::*,
    scroll::{page_key, scroll_area},
    theme::RosaDeTe as Tea,
};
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
    /// The position of the screen: each one starts at its beginning.
    scroll: ScrollHandle,
    _keys: Subscription,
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
        // With nothing focused, keys are dispatched above the shell.
        let handle = window.window_handle();
        let keys = cx.observe_keystrokes(move |shell, event, window, cx| {
            if event.action.is_none()
                && window.window_handle() == handle
                && window.focused(cx).is_none()
            {
                shell.page(&event.keystroke, cx);
            }
        });
        Self {
            url,
            token,
            screen: Screen::Inicio(inicio),
            nav_inicio,
            nav_cuentas,
            scroll: ScrollHandle::new(),
            _keys: keys,
        }
    }

    fn page(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) {
        if let Some(movement) = page_key(keystroke) {
            movement.apply(&self.scroll);
            cx.notify();
        }
    }

    fn go(&mut self, destination: Destination, window: &mut Window, cx: &mut Context<Self>) {
        match destination {
            Destination::Inicio => {
                if !matches!(&self.screen, Screen::Inicio(_)) {
                    let (url, token) = (self.url.clone(), self.token.clone());
                    let view = cx.new(|cx| InicioView::new(url, token, window, cx));
                    self.screen = Screen::Inicio(view);
                    self.scroll.set_offset(Point::default());
                }
                window.focus(&self.nav_inicio, cx);
            }
            Destination::Cuentas => {
                if !matches!(&self.screen, Screen::Cuentas(_)) {
                    let (url, token) = (self.url.clone(), self.token.clone());
                    let return_focus = self.nav_cuentas.clone();
                    let scroll = self.scroll.clone();
                    let view =
                        cx.new(|cx| CuentasView::new(url, token, return_focus, scroll, window, cx));
                    self.screen = Screen::Cuentas(view);
                    self.scroll.set_offset(Point::default());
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
        let screen: AnyView = match &self.screen {
            Screen::Inicio(view) => view.clone().into(),
            Screen::Cuentas(view) => view.clone().into(),
        };
        let main = area.child(scroll_area("contenido", &self.scroll, screen));
        let root = div().size_full().flex().bg(Tea::PAPER);
        let root = root.on_key_down(
            cx.listener(|shell, event: &KeyDownEvent, _, cx| shell.page(&event.keystroke, cx)),
        );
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
    use akashic_ui::{metrics::SCROLLBAR_WIDTH, theme::RosaDeTe as Tea};
    use gpui_kit::{
        App, Background, Pixels, ScrollDelta, TestAppContext, VisualTestContext, Window,
        base::test_support, point, px, size, test::TestWindowExt,
    };
    use std::sync::Arc;

    type Stop = Box<dyn FnOnce() -> Vec<crate::api::health::tests::Seen>>;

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

    /// Two frames: the second one draws what the first one revealed.
    fn framed(window: &mut Window, cx: &mut App) -> Vec<String> {
        rendered(window, cx);
        rendered(window, cx)
    }

    fn press(window: &mut Window, cx: &mut App, key: &str) {
        window.press(key, cx);
        framed(window, cx);
    }

    fn top_of(window: &Window, expected: &str) -> Pixels {
        let painted = test_support::texts(window);
        let text = painted.iter().find(|text| text.text() == expected);
        text.unwrap().bounds().top()
    }

    fn on_screen(window: &Window, id: &'static str) -> bool {
        inside(window, "contenido", id)
    }

    /// Whether the control shows whole inside the dialog's content.
    fn entire(window: &Window, id: &'static str) -> bool {
        inside(window, "dialogo", id)
    }

    fn inside(window: &Window, area: &'static str, id: &'static str) -> bool {
        let (area, control) = (window.find(area).bounds(), window.find(id));
        let bounds = control.bounds();
        control.visible() && bounds.top() >= area.top() && bounds.bottom() <= area.bottom()
    }

    fn banks(count: usize) -> &'static str {
        let bank = |n: usize| {
            format!(r#"{{"id":"{n}","name":"Banco {n}","senders":["a{n}@b.c","d{n}@e.f"]}}"#)
        };
        let all: Vec<_> = (1..=count).map(bank).collect();
        format!("[{}]", all.join(",")).leak()
    }

    fn accounts_screen(
        cx: &mut TestAppContext,
        height: f32,
        entities: usize,
        replies: Vec<Reply>,
    ) -> (VisualTestContext, Stop) {
        let mut all = vec![
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
            Reply::new("GET", "entities", 200, banks(entities)),
            Reply::new("GET", "accounts", 200, "[]"),
        ];
        all.extend(replies);
        let (url, stop) = serve(all);
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| root(url, token, w, cx));
        cx.simulate_resize(size(px(1280.), px(height)));
        cx.run_until_parked();
        cx.update(|w, cx| {
            framed(w, cx);
            w.click("nav-cuentas", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            framed(w, cx);
        });
        (cx.clone(), Box::new(stop))
    }

    #[gpui_kit::test]
    fn las_teclas_de_pagina_recorren_el_listado_y_el_menu_no_se_mueve(cx: &mut TestAppContext) {
        let again = vec![
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
            Reply::new("GET", "entities", 200, banks(16)),
            Reply::new("GET", "accounts", 200, "[]"),
        ];
        let (mut cx, stop) = accounts_screen(cx, 800., 16, again);
        let start = cx.update(|w, cx| {
            let nav = w.find("nav-inicio").bounds();
            let start = top_of(w, "Banco 1");
            for focused_nothing in [false, true] {
                if focused_nothing {
                    w.blur(cx);
                }
                assert!(!framed(w, cx).iter().any(|text| text == "Banco 16"));
                press(w, cx, "end");
                assert!(framed(w, cx).iter().any(|text| text == "Banco 16"));
                assert_eq!(w.find("nav-inicio").bounds(), nav);
                press(w, cx, "home");
                assert_eq!(top_of(w, "Banco 1"), start);
                press(w, cx, "pagedown");
                let middle = top_of(w, "Banco 1");
                assert!(middle < start);
                for held in ["ctrl", "alt", "shift"] {
                    for key in ["pageup", "pagedown", "home", "end"] {
                        press(w, cx, &format!("{held}-{key}"));
                        assert_eq!(top_of(w, "Banco 1"), middle, "{held}-{key}");
                    }
                }
                press(w, cx, "pageup");
                assert_eq!(top_of(w, "Banco 1"), start);
            }
            press(w, cx, "end");
            assert!(top_of(w, "Banco 1") < start);
            start
        });
        // Another screen starts at its beginning. The window is low so that the
        // short screens in between scroll too and do not clamp the position away.
        cx.simulate_resize(size(px(1280.), px(100.)));
        // The menu is out of sight at this height: it is reached from the keyboard.
        for destination in ["nav-inicio", "nav-cuentas"] {
            cx.update(|w, cx| {
                press(w, cx, "tab");
                assert!(focused(w, destination));
                press(w, cx, "enter");
            });
            cx.run_until_parked();
            if destination == "nav-inicio" {
                cx.update(|w, cx| {
                    framed(w, cx);
                    let arrived = top_of(w, "Akashic · Finanzas");
                    press(w, cx, "home");
                    assert_eq!(top_of(w, "Akashic · Finanzas"), arrived);
                    press(w, cx, "end");
                    assert!(top_of(w, "Akashic · Finanzas") < arrived);
                });
            }
        }
        cx.simulate_resize(size(px(1280.), px(800.)));
        cx.update(|w, cx| {
            let shown = framed(w, cx);
            assert_eq!(top_of(w, "Banco 1"), start);
            assert!(!shown.iter().any(|text| text == "Banco 16"));
        });
        assert_eq!(stop().len(), 8);
    }

    #[gpui_kit::test]
    fn alcanza_el_reintento_de_inicio_en_una_ventana_baja(cx: &mut TestAppContext) {
        let (url, stop) = serve(vec![Reply::new("GET", HEALTH.0, 500, "")]);
        let token = Arc::new(Source::new(Some("abc")));
        let (_, cx) = cx.add_window_view(|w, cx| root(url, token, w, cx));
        cx.simulate_resize(size(px(360.), px(200.)));
        cx.run_until_parked();
        cx.update(|w, cx| {
            framed(w, cx);
            // The window shrank after the focus arrived: the page keys reach it.
            assert!(focused(w, "retry") && !on_screen(w, "retry"));
            press(w, cx, "end");
            assert!(on_screen(w, "retry"));
            press(w, cx, "home");
            assert!(!on_screen(w, "retry"));
        });
        assert_eq!(stop().len(), 1);
    }

    const FORM: [&str; 8] = [
        "cuenta-entidad",
        "cuenta-alias",
        "cuenta-tipo",
        "cuenta-moneda",
        "cuenta-ultimos4",
        "cuenta-buzon",
        "guardar-cuenta",
        "cancelar-cuenta",
    ];

    #[gpui_kit::test]
    fn en_una_ventana_baja_el_foco_del_formulario_queda_a_la_vista(cx: &mut TestAppContext) {
        let invalid = r#"{"type":"x/invalid-account","title":"t","status":422,
"detail":"Escribí un alias.","field":"alias"}"#;
        let refused = || Reply::new("POST", "accounts", 422, invalid);
        let (mut cx, stop) = accounts_screen(cx, 300., 1, vec![refused(), refused()]);
        let wheel = |w: &mut Window, cx: &mut App, y: f32| {
            w.scroll("dialogo", ScrollDelta::Pixels(point(px(0.), px(y))), cx);
            framed(w, cx);
        };
        cx.update(|w, cx| {
            w.click("agregar-cuenta", cx);
            framed(w, cx);
            for (index, id) in FORM.into_iter().enumerate() {
                if index > 0 {
                    press(w, cx, "tab");
                }
                assert!(focused(w, id) && entire(w, id), "Tab hacia {id}");
            }
            // Back from the last one, which has the focus.
            for &id in FORM[..FORM.len() - 1].iter().rev() {
                press(w, cx, "shift-tab");
                assert!(focused(w, id) && entire(w, id), "Shift+Tab hacia {id}");
            }
            // The wheel leaves the focused control behind, and a redraw does not go back.
            wheel(w, cx, -5000.);
            framed(w, cx);
            assert!(!entire(w, "cuenta-entidad"));
            press(w, cx, "tab");
            assert!(entire(w, "cuenta-alias"));
            wheel(w, cx, -5000.);
            press(w, cx, "shift-tab");
            assert!(entire(w, "cuenta-entidad"));
            press(w, cx, "tab");
            // Inside a text field, the page keys belong to the field.
            w.input("ab", cx);
            framed(w, cx);
            wheel(w, cx, -20.);
            let top = w.find("cuenta-alias").bounds().top();
            for key in ["end", "home", "pagedown", "pageup"] {
                press(w, cx, key);
                assert_eq!(w.find("cuenta-alias").bounds().top(), top, "{key}");
            }
            press(w, cx, "home");
            w.input("x", cx);
            // On a button they move the screen.
            for _ in 0..5 {
                press(w, cx, "tab");
            }
            assert!(focused(w, "guardar-cuenta"));
            let top = w.find("guardar-cuenta").bounds().top();
            press(w, cx, "pageup");
            assert!(w.find("guardar-cuenta").bounds().top() > top);
            press(w, cx, "end");
            press(w, cx, "enter");
        });
        for again in [false, true] {
            cx.run_until_parked();
            cx.update(|w, cx| {
                framed(w, cx);
                assert!(focused(w, "cuenta-alias") && entire(w, "cuenta-alias"));
                if !again {
                    wheel(w, cx, -5000.);
                    assert!(!entire(w, "cuenta-alias"));
                    w.click("guardar-cuenta", cx);
                }
            });
        }
        let seen = stop();
        assert_eq!(seen.len(), 6);
        assert!(
            seen[4].body.contains(r#""alias":"xab""#),
            "{}",
            seen[4].body
        );
    }

    #[gpui_kit::test]
    fn en_una_ventana_baja_av_pag_desde_la_x_mueve_el_dialogo_y_nunca_lo_de_atras(
        cx: &mut TestAppContext,
    ) {
        let (mut cx, stop) = accounts_screen(cx, 300., 16, vec![]);
        cx.update(|w, cx| {
            w.click("agregar-cuenta", cx);
            framed(w, cx);
            press(w, cx, "shift-tab");
            assert!(focused(w, "cerrar-dialogo"));
            let behind = top_of(w, "Banco 1");
            let alias = |w: &Window| w.find("cuenta-alias").bounds().top();
            let content = alias(w);
            press(w, cx, "pagedown");
            assert!(alias(w) < content);
            for key in ["end", "pagedown", "pagedown", "home", "pageup", "pageup"] {
                press(w, cx, key);
                assert_eq!(top_of(w, "Banco 1"), behind, "{key}");
            }
            assert_eq!(alias(w), content);
        });
        assert_eq!(stop().len(), 4);
    }

    #[gpui_kit::test]
    fn con_la_pantalla_desplazada_abrir_y_cancelar_no_la_mueven(cx: &mut TestAppContext) {
        let (mut cx, stop) = accounts_screen(cx, 800., 16, vec![]);
        cx.update(|w, cx| {
            let delta = ScrollDelta::Pixels(point(px(0.), px(-20.)));
            w.scroll("contenido", delta, cx);
            framed(w, cx);
            let scrolled = top_of(w, "Banco 1");
            for [open, cancel] in [
                ["agregar-entidad", "cancelar-entidad"],
                ["agregar-cuenta", "cancelar-cuenta"],
            ] {
                w.click(open, cx);
                framed(w, cx);
                assert_eq!(top_of(w, "Banco 1"), scrolled, "{open}");
                w.click(cancel, cx);
                framed(w, cx);
                assert!(focused(w, open));
                assert_eq!(top_of(w, "Banco 1"), scrolled, "{cancel}");
            }
        });
        assert_eq!(stop().len(), 4);
    }

    #[gpui_kit::test]
    fn la_barra_sigue_al_alto_del_contenido(cx: &mut TestAppContext) {
        let (mut cx, stop) = accounts_screen(cx, 500., 1, vec![]);
        let bars = |w: &Window| {
            let wide = SCROLLBAR_WIDTH * w.scale_factor();
            let muted = Background::from(Tea::MUTED);
            let quads = w.painted_quads().into_iter();
            quads
                .filter(|q| q.background == muted && q.bounds.size.width.0 == wide)
                .count()
        };
        cx.update(|w, cx| {
            assert_eq!(bars(w), 0);
            w.click("agregar-cuenta", cx);
            framed(w, cx);
            assert_eq!(bars(w), 1);
            press(w, cx, "shift-tab");
            press(w, cx, "end");
            for _ in 0..20 {
                if focused(w, "cancelar-cuenta") {
                    break;
                }
                press(w, cx, "tab");
            }
            press(w, cx, "enter");
            assert!(w.try_find("cancelar-cuenta").is_none());
            assert_eq!(bars(w), 0);
        });
        assert_eq!(stop().len(), 4);
    }
}
