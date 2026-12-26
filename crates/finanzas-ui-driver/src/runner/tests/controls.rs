use super::on_accounts;
use crate::{runner::Step, window::HeadlessWindow};
use gpui_kit::{
    Context, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, base::TestTextExt, div, px, size,
};

#[test]
fn pulsa_las_teclas_admitidas_y_rechaza_otras() {
    let (mut runner, server, _file) = on_accounts(800);
    assert_eq!(
        runner.run(Step::Press("ctrl-")),
        Err("control o tecla no disponible".into())
    );
    for key in ["tab", "space", "escape", "shift-tab", "enter"] {
        runner.run(Step::Press(key)).unwrap();
    }
    runner.run(Step::Expect("Banco Uno")).unwrap();
    server.join().unwrap();
}

#[test]
fn acepta_las_teclas_de_pagina_y_de_los_lados() {
    let (mut runner, server, _file) = on_accounts(800);
    runner.run(Step::Goto("cuentas")).unwrap();
    for key in ["pageup", "pagedown", "home", "end", "left", "right"] {
        assert_eq!(runner.run(Step::Press(key)), Ok(String::new()), "{key}");
    }
    runner.run(Step::Expect("Banco Uno")).unwrap();
    server.join().unwrap();
}

#[test]
fn vuelve_a_inicio_por_id_y_por_texto() {
    for control in ["nav-inicio", "Inicio"] {
        let (mut runner, server, _file) = on_accounts(800);
        runner.run(Step::Goto("cuentas")).unwrap();
        runner.run(Step::Expect("Banco Uno")).unwrap();
        server.join().unwrap();
        runner.run(Step::Click(control)).unwrap();
        runner.run(Step::Expect("Akashic · Finanzas")).unwrap();
    }
}

#[test]
fn un_control_ausente_o_fuera_de_vista_falla_de_inmediato() {
    let (mut runner, server, _file) = on_accounts(800);
    let missing = runner.run(Step::Click("agregar-entidad"));
    assert_eq!(
        missing,
        Err("el control agregar-entidad no está en la pantalla".into())
    );
    runner.run(Step::Goto("cuentas")).unwrap();
    runner.run(Step::Expect("Banco Uno")).unwrap();
    server.join().unwrap();

    struct HiddenControl(FocusHandle);
    impl Render for HiddenControl {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().overflow_hidden().child(
                div()
                    .id("agregar-entidad")
                    .test_support()
                    .track_focus(&self.0)
                    .absolute()
                    .left(px(200.))
                    .size(px(40.)),
            )
        }
    }
    let window = HeadlessWindow::open(size(px(100.), px(100.)), |_, cx| {
        HiddenControl(cx.focus_handle())
    });
    runner.window = Some(window.unwrap());
    let hidden = runner.run(Step::Click("agregar-entidad"));
    assert_eq!(
        hidden,
        Err("el control agregar-entidad no está visible".into())
    );
}

#[test]
fn por_texto_pulsa_el_control_mas_interno_y_el_primero_de_dos_separados() {
    /// A focusable box with a button inside, then two separate buttons with one text.
    struct Nested {
        focus: [FocusHandle; 4],
        pressed: &'static str,
    }
    impl Render for Nested {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let control = |id: &'static str, n: usize| {
                let div = div().id(id).test_support();
                div.track_focus(&self.focus[n])
            };
            let button = |id: &'static str, n: usize, text: &'static str| {
                let press = cx.listener(move |view: &mut Self, _, _, cx| {
                    view.pressed = id;
                    cx.notify();
                });
                let button = control(id, n).h(px(40.)).on_click(press);
                button.child(text.test_text(text))
            };
            let inner = button("boton", 1, "Guardar");
            let twins = [button("uno", 2, "Igual"), button("dos", 3, "Igual")];
            let outer = control("caja", 0).h(px(200.)).child(inner);
            let pressed = self.pressed.test_text(self.pressed);
            div()
                .size_full()
                .child(outer)
                .children(twins)
                .child(pressed)
        }
    }
    let (mut runner, server, _file) = on_accounts(800);
    runner.run(Step::Goto("cuentas")).unwrap();
    runner.run(Step::Expect("Banco Uno")).unwrap();
    server.join().unwrap();
    let window = HeadlessWindow::open(size(px(300.), px(400.)), |_, cx| Nested {
        focus: [0; 4].map(|_| cx.focus_handle()),
        pressed: "ninguno",
    });
    runner.window = Some(window.unwrap());
    for (text, id) in [("Guardar", "boton"), ("Igual", "uno")] {
        runner.run(Step::Click(text)).unwrap();
        runner.run(Step::Expect(id)).unwrap();
    }
}
