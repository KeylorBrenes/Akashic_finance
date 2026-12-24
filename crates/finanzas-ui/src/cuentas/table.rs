use super::{state::Row, texts};
use akashic_ui::{metrics::*, theme::RosaDeTe as Tea};
use gpui_kit::{base::TestTextExt, prelude::*, *};

/// Share of the table width that each column takes; they add up to one.
const SHARES: [f32; 7] = [0.13, 0.14, 0.10, 0.08, 0.09, 0.23, 0.23];

pub(super) fn table(rows: Vec<Row>) -> Div {
    let head = line(texts::COLUMNS.map(String::from));
    let head = head.text_color(Tea::MUTED).text_size(px(CONTROL_SIZE));
    let body = div().flex().flex_col().w_full();
    let body = body.min_w(px(ACCOUNTS_TABLE_WIDTH)).child(head);
    let body = body.children(rows.into_iter().map(line));
    let scroll = div().id("cuentas-tabla").test_support();
    div().child(scroll.w_full().overflow_x_scroll().child(body))
}

fn line(cells: Row) -> Div {
    let line = div().flex().gap(px(SPACING[3])).py(px(SPACING[2]));
    let line = line.border_b_1().border_color(Tea::LINE);
    line.children(cells.into_iter().zip(SHARES).map(cell))
}

fn cell((value, share): (String, f32)) -> Div {
    let shared = SharedString::from(value.clone());
    let cell = div().w(relative(share)).min_w(px(0.));
    cell.child(shared.test_text(value))
}

#[cfg(test)]
#[core::prelude::v1::test]
fn las_columnas_llenan_el_ancho_de_la_tabla() {
    assert!((SHARES.iter().sum::<f32>() - 1.).abs() < 1e-6);
}
