use crate::{cuentas::view::CuentasView, inicio::view::InicioView, token::TokenSource};
use akashic_ui::{
    metrics::{BUTTON_RADIUS, SPACING},
    theme::RosaDeTe as Tea,
};
use gpui_kit::{base::TestTextExt, prelude::*, *};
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
    Inicio,
    Cuentas(Entity<CuentasView>),
}

pub struct Shell {
    url: String,
    token: Arc<dyn TokenSource>,
    inicio: Entity<InicioView>,
    screen: Screen,
    nav_inicio: FocusHandle,
    nav_cuentas: FocusHandle,
}

impl Shell {
    pub fn new(
        url: String,
        token: Arc<dyn TokenSource>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let inicio_url = url.clone();
        let inicio_token = token.clone();
        let inicio = cx.new(|cx| InicioView::new(inicio_url, inicio_token, window, cx));
        Self {
            url,
            token,
            inicio,
            screen: Screen::Inicio,
            nav_inicio: cx.focus_handle(),
            nav_cuentas: cx.focus_handle(),
        }
    }

    fn navigate(&mut self, destination: Destination, window: &mut Window, cx: &mut Context<Self>) {
        match destination {
            Destination::Inicio => {
                self.screen = Screen::Inicio;
                window.focus(&self.nav_inicio, cx);
            }
            Destination::Cuentas => {
                let url = self.url.clone();
                let token = self.token.clone();
                let return_focus = self.nav_cuentas.clone();
                let view = cx.new(|cx| CuentasView::new(url, token, return_focus, window, cx));
                self.screen = Screen::Cuentas(view);
                window.focus(&self.nav_cuentas, cx);
            }
        }
        cx.notify();
    }

    fn open_inicio(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.navigate(Destination::Inicio, window, cx);
    }

    fn open_cuentas(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.navigate(Destination::Cuentas, window, cx);
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let home_selected = matches!(self.screen, Screen::Inicio);
        let accounts_selected = matches!(self.screen, Screen::Cuentas(_));
        let home = div()
            .id("nav-inicio")
            .test_support()
            .track_focus(&self.nav_inicio)
            .role(Role::Button)
            .aria_label(HOME)
            .cursor_pointer()
            .px(px(SPACING[3]))
            .py(px(SPACING[1]))
            .rounded(px(BUTTON_RADIUS))
            .text_size(px(14.))
            .text_color(if home_selected { Tea::WINE } else { Tea::INK })
            .when(home_selected, |item| item.bg(Tea::BLUSH))
            .hover(|style| style.bg(Tea::BLUSH))
            .focus(|style| style.border_2().border_color(Tea::WINE))
            .on_click(cx.listener(Self::open_inicio))
            .child(HOME.test_text(HOME));
        let accounts = div()
            .id("nav-cuentas")
            .test_support()
            .track_focus(&self.nav_cuentas)
            .role(Role::Button)
            .aria_label(ACCOUNTS)
            .cursor_pointer()
            .px(px(SPACING[3]))
            .py(px(SPACING[1]))
            .rounded(px(BUTTON_RADIUS))
            .text_size(px(14.))
            .text_color(if accounts_selected {
                Tea::WINE
            } else {
                Tea::INK
            })
            .when(accounts_selected, |item| item.bg(Tea::BLUSH))
            .hover(|style| style.bg(Tea::BLUSH))
            .focus(|style| style.border_2().border_color(Tea::WINE))
            .on_click(cx.listener(Self::open_cuentas))
            .child(ACCOUNTS.test_text(ACCOUNTS));
        let sidebar = div()
            .w(px(216.))
            .h_full()
            .flex()
            .flex_col()
            .bg(Tea::SIDE)
            .border_r_1()
            .border_color(Tea::LINE)
            .child(
                div()
                    .px(px(SPACING[5]))
                    .pt(px(SPACING[5]))
                    .pb(px(SPACING[4]))
                    .text_size(px(24.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(Tea::WINE)
                    .child(BRAND.test_text(BRAND)),
            )
            .child(div().h(px(1.)).mx(px(SPACING[4])).bg(Tea::LINE))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(SPACING[1]))
                    .px(px(SPACING[2]))
                    .pt(px(SPACING[4]))
                    .child(home)
                    .child(accounts),
            );
        let area = div().flex_1().h_full().min_w(px(0.));
        let main = match &self.screen {
            Screen::Inicio => area.child(self.inicio.clone()),
            Screen::Cuentas(view) => area.child(view.clone()),
        };
        div()
            .size_full()
            .flex()
            .bg(Tea::PAPER)
            .child(sidebar)
            .child(main)
    }
}

#[cfg(test)]
mod tests {
    use super::Shell;
    use crate::api::{
        entities::tests::Source,
        health::tests::{HEALTH, Reply, SESSION, serve},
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

    fn initial_replies(entities: Reply) -> Vec<Reply> {
        vec![
            Reply::new("GET", HEALTH.0, HEALTH.1, HEALTH.2),
            Reply::new("GET", SESSION.0, SESSION.1, SESSION.2),
            entities,
        ]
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
        let (_, cx) = cx.add_window_view(|w, cx| Shell::new(url, token, w, cx));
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
            w.click("nav-inicio", cx);
            let shown = rendered(w, cx);
            assert!(focused(w, "nav-inicio"));
            assert!(shown.iter().any(|text| text == "Akashic · Finanzas"));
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
        assert_eq!(stop().len(), 4);
    }
}
