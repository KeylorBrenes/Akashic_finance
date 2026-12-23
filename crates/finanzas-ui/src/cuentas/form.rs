use crate::cuentas::{state::Field, texts};
use akashic_ui::{metrics::*, theme::RosaDeTe as Tea};
use finanzas_contract::NewEntity;
use gpui_kit::base::input::{InputAccessibility, InputEditorStyle, InputState, TextareaState};
use gpui_kit::base::{Input, TestTextExt, Textarea};
use gpui_kit::{prelude::*, *};

actions!(entity_form, [NextField, PreviousField]);

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", NextField, Some("EntityForm > Input")),
        KeyBinding::new("shift-tab", PreviousField, Some("EntityForm > Input")),
    ]);
}

pub(crate) struct EntityForm {
    name: Entity<InputState>,
    senders: Entity<TextareaState>,
    save: FocusHandle,
    cancel: FocusHandle,
}

pub(crate) fn senders_of(text: &str) -> Vec<String> {
    let lines = text.lines().filter(|line| !line.trim().is_empty());
    lines.map(str::to_owned).collect()
}

fn ink() -> InputEditorStyle {
    InputEditorStyle {
        foreground: Tea::INK.into(),
        caret: Tea::WINE.into(),
        ..Default::default()
    }
}

fn accessibility(role: Role, id: &'static str, label: &'static str) -> InputAccessibility {
    let named = InputAccessibility::new(Some(role)).with_label(Some(label.into()));
    named.with_accessibility_id(Some(id.into()))
}

#[derive(Clone, Copy)]
pub(crate) enum Emphasis {
    Primary,
    Secondary,
}

pub(crate) fn button(
    id: &'static str,
    label: &'static str,
    emphasis: Emphasis,
    focus: &FocusHandle,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let (fill, ink, edge, hover, ring) = match emphasis {
        Emphasis::Primary => (Tea::WINE, Tea::PAPER, Tea::WINE, Tea::INK, Tea::INK),
        Emphasis::Secondary => (Tea::SOFT, Tea::INK, Tea::LINE, Tea::BLUSH, Tea::WINE),
    };
    let button = div().id(id).test_support();
    let button = button.track_focus(focus).role(Role::Button);
    let button = button.aria_label(label).cursor_pointer();
    let button = button
        .flex()
        .flex_none()
        .items_center()
        .min_h(px(CONTROL_HEIGHT));
    let button = button.px(px(SPACING[3])).py(px(SPACING[1]));
    let button = button
        .text_size(px(CONTROL_SIZE))
        .font_weight(FontWeight::MEDIUM);
    let button = button.text_color(ink).rounded(px(BUTTON_RADIUS)).bg(fill);
    let button = button.border_2().border_color(edge);
    let button = button.focus(move |s| s.border_color(ring));
    let button = button.hover(move |s| s.bg(hover)).on_click(on_click);
    button.child(label.test_text(label))
}

fn field(
    id: &'static str,
    label: &'static str,
    focus: FocusHandle,
    input: impl IntoElement,
) -> Div {
    let label = div().child(label.test_text(label)).text_color(Tea::MUTED);
    // The frame and editor share a focus handle, and track_focus copies tab_stop from
    // the shared record. Register the frame with its stop off, then restore the editor's
    // value immediately. A second stop for the same handle would trap Shift+Tab.
    let editor_stop = focus.tab_stop;
    let focus = focus.tab_stop(false);
    let frame = div().id(id).test_support().track_focus(&focus);
    focus.tab_stop(editor_stop);
    let frame = frame.w_full().p(px(SPACING[1])).bg(Tea::CARD);
    let frame = frame.border_1().border_color(Tea::LINE);
    let frame = frame.rounded(px(BUTTON_RADIUS));
    let frame = frame.focus(|s| s.border_color(Tea::WINE).border_2());
    let column = div().flex().flex_col().gap(px(SPACING[0]));
    column.child(label).child(frame.child(input))
}

impl EntityForm {
    pub(crate) fn new<V: 'static>(window: &mut Window, cx: &mut Context<V>) -> Self {
        crate::setup::init_once(cx);
        let name = cx.new(|cx| InputState::new(window, cx));
        name.update(cx, |input, _| {
            input.set_editor_style(ink());
            let line = Role::TextInput;
            input.set_accessibility(accessibility(line, "entidad-nombre", texts::NAME));
        });
        let senders = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(4)
                .placeholder(texts::SENDERS_HINT)
        });
        senders.update(cx, |input, _| {
            input.set_editor_style(ink());
            let area = Role::MultilineTextInput;
            input.set_accessibility(accessibility(area, "entidad-remitentes", texts::SENDERS));
        });
        let save = cx.focus_handle().tab_stop(true);
        let cancel = cx.focus_handle().tab_stop(true);
        Self {
            name,
            senders,
            save,
            cancel,
        }
    }

    pub(crate) fn entity(&self, cx: &App) -> NewEntity {
        NewEntity {
            name: self.name.read(cx).value().to_string(),
            senders: senders_of(&self.senders.read(cx).value()),
        }
    }

    pub(crate) fn focus(&self, field: Field, window: &mut Window, cx: &mut App) {
        match field {
            Field::Name => self.name.update(cx, |input, cx| input.focus(window, cx)),
            Field::Senders => self.senders.update(cx, |input, cx| input.focus(window, cx)),
            Field::Save => window.focus(&self.save, cx),
        }
    }

    pub(crate) fn render(
        &self,
        status: Option<String>,
        cx: &App,
        save: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        cancel: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Div {
        let name = (self.name.read(cx).focus_handle(cx), Input::new(&self.name));
        let senders = self.senders.read(cx).focus_handle(cx);
        let area = Textarea::new(&self.senders);
        let message = status.clone().unwrap_or_default();
        let region = div()
            .id("entidad-estado")
            .test_support()
            .text_color(Tea::WINE);
        let region = region.role(Role::Status).aria_label(message);
        let region =
            region.children(status.map(|text| SharedString::from(text.clone()).test_text(text)));
        let title = div()
            .text_size(px(SUBHEADING_SIZE))
            .font_weight(FontWeight::SEMIBOLD);
        let title = title.child(texts::FORM_TITLE.test_text(texts::FORM_TITLE));
        let buttons = div().flex().flex_wrap().gap(px(SPACING[2]));
        let (primary, secondary) = (Emphasis::Primary, Emphasis::Secondary);
        let buttons = buttons.child(button(
            "guardar-entidad",
            texts::SAVE,
            primary,
            &self.save,
            save,
        ));
        let buttons = buttons.child(button(
            "cancelar-entidad",
            texts::CANCEL,
            secondary,
            &self.cancel,
            cancel,
        ));
        let form = div()
            .flex()
            .flex_col()
            .gap(px(SPACING[3]))
            .max_w(px(FORM_WIDTH));
        let form = form
            .key_context("EntityForm")
            .on_action(|_: &NextField, window, cx| window.focus_next(cx))
            .on_action(|_: &PreviousField, window, cx| window.focus_prev(cx))
            .child(title);
        let form = form.child(field("entidad-nombre", texts::NAME, name.0, name.1));
        let form = form.child(field("entidad-remitentes", texts::SENDERS, senders, area));
        form.child(region).child(buttons)
    }
}

#[cfg(test)]
mod tests {
    use super::senders_of;
    use proptest::prelude::*;

    #[test]
    fn descarta_lineas_vacias_y_conserva_el_texto_de_cada_direccion() {
        assert_eq!(
            senders_of("a@b.c\n\n  D@E.F  \r\n   \ng@h.i"),
            ["a@b.c", "  D@E.F  ", "g@h.i"]
        );
        assert!(senders_of(" \n\t\n").is_empty());
    }

    proptest! {
        #[test]
        fn solo_quedan_las_lineas_con_contenido(lines in proptest::collection::vec("[ a-z@.]{0,8}", 0..8)) {
            let expected: Vec<_> = lines.iter().filter(|l| !l.trim().is_empty()).cloned().collect();
            prop_assert_eq!(senders_of(&lines.join("\n")), expected);
        }
    }
}
