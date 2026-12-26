use super::CuentasView;
use crate::cuentas::{state::Listing, texts};
use akashic_ui::{metrics::*, scroll::reveal_on_focus, theme::RosaDeTe as Tea};
use gpui_kit::{base::TestTextExt, prelude::*, *};

pub(super) fn page(content: Div, actions: Option<AnyElement>, notice: &Option<String>) -> Div {
    // The buttons go below the heading when both do not fit on one line.
    let head = div().flex().flex_wrap().justify_between().items_start();
    let head = head.gap(px(SPACING[3]));
    let head = head.child(heading()).children(actions);
    let message = notice.clone().unwrap_or_default();
    let aviso = div().id("entidades-aviso").test_support();
    let aviso = aviso.role(Role::Status).aria_label(message);
    let aviso = aviso.children(notice.as_ref().map(|message| text(message.clone())));
    // Grows with its content: the area around it is the one that scrolls.
    let root = div().w_full().min_h_full().flex().flex_col().bg(Tea::PAPER);
    let root = root.text_color(Tea::INK).text_size(px(BODY_SIZE));
    let root = root.p(px(SPACING[6])).gap(px(SPACING[4])).child(head);
    let root = root.child(div().w_full().border_t_1().border_color(Tea::LINE));
    let card = div().flex_auto().bg(Tea::CARD).border_1();
    let card = card.border_color(Tea::LINE).rounded(px(CARD_RADIUS));
    let card = card.p(px(SPACING[4])).child(content);
    root.child(aviso).child(card)
}

fn heading() -> Div {
    let title = texts::TITLE;
    let size = div()
        .text_size(px(SECTION_SIZE))
        .font_weight(FontWeight::SEMIBOLD);
    let title = size.child(title.test_text(title));
    let privacy = div().child(texts::PRIVACY.test_text(texts::PRIVACY));
    div()
        .flex()
        .flex_col()
        .flex_auto()
        .min_w(px(0.))
        .child(title)
        .child(privacy)
}

pub(super) fn status(state: &Listing, focus: &FocusHandle, cx: &mut Context<CuentasView>) -> Div {
    let mut panel = div().flex().flex_col().items_start().gap(px(SPACING[3]));
    if let Some(message) = texts::status(state) {
        let text = SharedString::from(message.clone());
        let block = div().id("entidades-estado").test_support();
        let block = block.role(Role::Status).aria_label(message);
        panel = panel.child(block.child(text.clone().test_text(text)));
    }
    if matches!(state, Listing::Failed(..) | Listing::Retrying) {
        let r = div().id("cuentas-retry").test_support();
        let r = r.track_focus(focus).role(Role::Button);
        let r = r.aria_label(texts::RETRY).cursor_pointer();
        let r = r.px(px(SPACING[3])).py(px(SPACING[1]));
        let r = r.rounded(px(BUTTON_RADIUS)).bg(Tea::SOFT);
        let r = r.border_2().border_color(Tea::LINE);
        let r = r.focus(|s| s.border_color(Tea::WINE));
        let r = r.hover(|s| s.bg(Tea::BLUSH));
        let r = r.on_click(cx.listener(CuentasView::retry));
        let r = r.child(texts::RETRY.test_text(texts::RETRY));
        panel = panel.child(reveal_on_focus(r, "cuentas-retry", focus));
    }
    panel
}

fn text(value: String) -> impl IntoElement {
    let shared = SharedString::from(value.clone());
    shared.test_text(value)
}
