use gpui_kit::{App, Global};

struct InputsReady;
impl Global for InputsReady {}

pub(crate) fn init_once(cx: &mut App) {
    if !cx.has_global::<InputsReady>() {
        gpui_kit::init(cx);
        cx.set_global(InputsReady);
    }
}
