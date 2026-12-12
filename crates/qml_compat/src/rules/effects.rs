//! Rules of Qt's effects: `MultiEffect` and `RectangularShadow`, which
//! `Ljos.Ui` has as they are, and `ShaderEffect` and `ShaderEffectSource`,
//! which are its `ShaderItem` and `Capture` (`shader.rs`).

pub(crate) mod shader;

use super::Area;

pub(super) const AREA: Area = Area {
    types: &[
        ("ShaderEffect", "ShaderItem"),
        ("ShaderEffectSource", "Capture"),
    ],
    members: &[
        ("ShaderEffect", &[("fragmentShader", "shader")]),
        (
            "ShaderEffectSource",
            &[
                ("sourceItem", "item"),
                ("sourceRect", "area"),
                ("textureSize", "size"),
                ("hideSource", "hideItem"),
                ("generateMipmap", "mipmap"),
            ],
        ),
    ],
};
