pub const CARD_RADIUS: f32 = 16.;
pub const BUTTON_RADIUS: f32 = 10.;
pub const SPACING: [f32; 8] = [4., 8., 12., 16., 18., 24., 32., 40.];

pub const SIDEBAR_WIDTH: f32 = 216.;
pub const NARROW_WINDOW: f32 = 760.;
pub const SECTION_SIZE: f32 = 27.;
pub const SUBHEADING_SIZE: f32 = 22.;
pub const BODY_SIZE: f32 = 17.;
pub const CONTROL_SIZE: f32 = 14.;
pub const BRAND_SIZE: f32 = 24.;
pub const CONTROL_HEIGHT: f32 = 40.;
pub const SCROLLBAR_WIDTH: f32 = 6.;
/// The width of the border that shows which control has the focus.
pub const FOCUS_RING: f32 = 2.;
pub const FORM_WIDTH: f32 = 480.;
/// The share of a form's row taken by each short field.
pub const SHORT_FIELD_SHARE: f32 = 0.26;
/// A wider short field, so its label takes one line.
pub const LAST4_FIELD_SHARE: f32 = 0.31;
/// Narrower than this, the accounts table scrolls sideways.
pub const ACCOUNTS_TABLE_WIDTH: f32 = 900.;
/// A longer list of choices scrolls.
pub const SELECTOR_LIST_HEIGHT: f32 = 240.;
pub const DIALOG_WIDTH: f32 = 490.;
pub const DIALOG_RADIUS: f32 = 13.;
pub const DIALOG_PADDING: f32 = 26.;
/// The least room left between a dialog and the edge of the window.
pub const DIALOG_MARGIN: f32 = 16.;
pub const ICON_SIZE: f32 = 18.;

#[cfg(test)]
#[test]
fn las_medidas_coinciden_con_los_tokens() {
    let tokens: serde_json::Value = serde_json::from_str(include_str!(
        "../../../docs/design/tokens/akashic-tokens.json"
    ))
    .unwrap();
    let desktop = &tokens["desktop"];
    let typography = &tokens["typography"];
    for (measure, token) in [
        (SIDEBAR_WIDTH, &desktop["sidebar"]),
        (
            NARROW_WINDOW,
            desktop["breakpoints"].as_array().unwrap().last().unwrap(),
        ),
        (SECTION_SIZE, &typography["section"][1]),
        (SUBHEADING_SIZE, &typography["subheading"][1]),
        (BODY_SIZE, &typography["body"][1]),
        (CONTROL_SIZE, &typography["control"][1]),
    ] {
        assert_eq!(Some(f64::from(measure)), token.as_f64());
    }
}
