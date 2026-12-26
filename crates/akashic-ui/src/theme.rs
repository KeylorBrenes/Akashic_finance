use gpui_kit::Rgba;

const fn color(hex: u32) -> Rgba {
    let [_, r, g, b] = hex.to_be_bytes();
    Rgba {
        r: r as f32 / 255.,
        g: g as f32 / 255.,
        b: b as f32 / 255.,
        a: 1.,
    }
}

pub struct RosaDeTe;

impl RosaDeTe {
    pub const PAPER: Rgba = color(0xfff9f5);
    pub const CARD: Rgba = color(0xfffdfb);
    pub const SIDE: Rgba = color(0xf7dfe4);
    pub const SOFT: Rgba = color(0xfdf0f1);
    pub const BLUSH: Rgba = color(0xf1cbd5);
    pub const INK: Rgba = color(0x402334);
    pub const WINE: Rgba = color(0x883957);
    pub const MUTED: Rgba = color(0x765463);
    pub const LINE: Rgba = color(0xe7cbd1);
    pub const GOLD: Rgba = color(0xbd915d);
    pub const ROSE: Rgba = color(0xca728c);
    pub const TRACK: Rgba = color(0xebd6da);
    pub const GREEN: Rgba = color(0x465e41);
    pub const SAGE: Rgba = color(0xe3ecdb);
    /// What darkens the window behind a dialog. It comes from the prototype, not the tokens.
    pub const SHADE: Rgba = Rgba {
        a: 0x63 as f32 / 255.,
        ..color(0x2a1425)
    };
}

#[cfg(test)]
#[test]
fn coincide_con_los_colores_de_rosa_de_te() {
    let tokens: serde_json::Value = serde_json::from_str(include_str!(
        "../../../docs/design/tokens/akashic-tokens.json"
    ))
    .unwrap();
    let colors = &tokens["RosaDeTe"];
    for (name, color) in [
        ("paper", RosaDeTe::PAPER),
        ("card", RosaDeTe::CARD),
        ("side", RosaDeTe::SIDE),
        ("soft", RosaDeTe::SOFT),
        ("blush", RosaDeTe::BLUSH),
        ("ink", RosaDeTe::INK),
        ("wine", RosaDeTe::WINE),
        ("muted", RosaDeTe::MUTED),
        ("line", RosaDeTe::LINE),
        ("gold", RosaDeTe::GOLD),
        ("rose", RosaDeTe::ROSE),
        ("track", RosaDeTe::TRACK),
        ("green", RosaDeTe::GREEN),
        ("sage", RosaDeTe::SAGE),
    ] {
        assert_eq!(
            color,
            Rgba::try_from(colors[name].as_str().unwrap()).unwrap(),
            "{name}"
        );
    }
}
