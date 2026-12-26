use crate::{
    runner::{Runner, Step},
    window::HeadlessWindow,
};
use gpui_kit::{
    AnyElement, Context, Entity, FocusHandle, InteractiveElement, IntoElement, ParentElement,
    Render, Role, StatefulInteractiveElement, Styled, TestSupportExt, Window,
    base::{
        Select, TestTextExt,
        actions::{SelectDown, SelectUp},
    },
    div,
    prelude::FluentBuilder,
    px, size,
};

/// A minimal list to pick from, with the roles and ids the step relies on.
struct Picker {
    open: bool,
    cursor: usize,
    chosen: Option<usize>,
    focus: FocusHandle,
}

impl Picker {
    fn set_open(&mut self, open: bool) {
        self.open = open;
        self.cursor = self.chosen.unwrap_or(0);
    }

    fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        self.chosen = Some(index);
        self.open = false;
        cx.notify();
    }

    fn option(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let name = format!("Opción {index}");
        let detail = format!("a{index}@x.y, b{index}@x.y");
        let option = div().id(("option", index)).test_support();
        let option = option.role(Role::ListBoxOption).flex_none().h(px(50.));
        option
            .on_click(cx.listener(move |p, _, _, cx| p.pick(index, cx)))
            .child(name.clone().test_text(name))
            .child(detail.clone().test_text(detail))
            .into_any_element()
    }
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (this, confirm) = (cx.entity(), cx.entity());
        let options: Vec<_> = (0..30).map(|i| self.option(i, cx)).collect();
        let list = div().id("options").test_support().role(Role::ListBox);
        let list = list.overflow_y_scroll().max_h(px(120.)).flex().flex_col();
        let select = Select::new("lista")
            .open(self.open)
            .focus_handle(&self.focus)
            .on_open_change(move |open, _, cx| this.update(cx, |p, _| p.set_open(open)))
            .on_confirm(move |_, cx| confirm.update(cx, |p, cx| p.pick(p.cursor, cx)))
            .child(
                div()
                    .id("field")
                    .h(px(40.))
                    .on_click(cx.listener(|p, _, w, c| {
                        p.focus.focus(w, c);
                        p.set_open(!p.open);
                        c.notify();
                    })),
            )
            .when(self.open, |select| select.child(list.children(options)));
        let up = cx.listener(|p, _: &SelectUp, _, _| p.cursor = p.cursor.saturating_sub(1));
        let down = cx.listener(|p, _: &SelectDown, _, _| {
            p.cursor = if p.open { (p.cursor + 1).min(29) } else { 0 };
        });
        div()
            .size_full()
            .on_action(up)
            .on_action(down)
            .child(select)
    }
}

fn picker() -> (Runner, Entity<Picker>) {
    let mut picker = None;
    let window = HeadlessWindow::open(size(px(400.), px(800.)), |_, cx| {
        gpui_kit::init(cx);
        picker = Some(cx.entity());
        Picker {
            open: false,
            cursor: 0,
            chosen: None,
            focus: cx.focus_handle(),
        }
    });
    let mut runner = Runner::new(String::new(), 400, 100, None);
    runner.window = Some(window.unwrap());
    (runner, picker.unwrap())
}

fn chosen(runner: &mut Runner, picker: &Entity<Picker>) -> Option<usize> {
    let cx = runner.window.as_mut().unwrap();
    cx.update(|_, c| picker.read(c).chosen)
}

#[test]
fn elige_por_nombre_por_detalle_y_fuera_de_la_zona_visible() {
    let (mut runner, picker) = picker();
    for (text, index) in [
        ("Opción 2", 2),
        ("a4@x.y, b4@x.y", 4),
        ("Opción 27", 27),
        ("Opción 0", 0),
    ] {
        runner.run(Step::Select("lista", text)).unwrap();
        assert_eq!(chosen(&mut runner, &picker), Some(index));
        runner.run(Step::Absent("Opción 1")).unwrap();
    }
}

#[test]
fn un_control_o_una_opcion_ausentes_fallan_y_la_lista_queda_cerrada() {
    let (mut runner, picker) = picker();
    assert_eq!(
        runner.run(Step::Select("otra", "Opción 2")),
        Err("el control otra no está en la pantalla".into())
    );
    for text in ["Opción 99", "Opción"] {
        assert_eq!(
            runner.run(Step::Select("lista", text)),
            Err(format!("la opción «{text}» no está en la lista lista"))
        );
        runner.run(Step::Absent("Opción 1")).unwrap();
    }
    assert_eq!(chosen(&mut runner, &picker), None);
}

#[test]
fn las_flechas_recorren_la_lista_abierta() {
    let (mut runner, picker) = picker();
    runner.run(Step::Click("lista")).unwrap();
    for key in ["down", "down", "up", "enter"] {
        runner.run(Step::Press(key)).unwrap();
    }
    assert_eq!(chosen(&mut runner, &picker), Some(1));
}
