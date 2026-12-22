//! Tests of Qt's effects: `MultiEffect` and `RectangularShadow`, and
//! `ShaderEffect` and `ShaderEffectSource`, which are `ShaderItem` and
//! `Capture`.

use super::*;

/// `Ljos.Ui` has Qt's effects as they are: the import's line is left
/// empty, and nothing of the effects changes.
#[test]
fn a_file_of_effects_lowers_with_its_effects_as_they_are() {
    let source = "import QtQuick\n\
import QtQuick.Effects\n\
Item {\n\
    Image { id: photo; source: \"a.png\"; visible: false }\n\
    MultiEffect { source: photo; anchors.fill: photo; blurEnabled: true; blur: 0.5 }\n\
    RectangularShadow { width: 10; height: 10; radius: 4; color: \"black\" }\n\
}\n";
    assert_eq!(
        lowered(source),
        format!(
            "pragma Scripts: JavaScript; import Ljos.Ui\n\n{}",
            source.split_once("Effects\n").unwrap().1
        )
    );
    assert_eq!(
        lowered("import QtQuick\nimport QtQuick.Effects as E\nE.MultiEffect { }\n"),
        lowered("import QtQuick\nimport QtQuick.Effects\nMultiEffect { }\n")
    );
}

/// Every type of `QtQuick.Effects` the table describes is in `Ljos.Ui`, or
/// keeps a file that makes one.
#[test]
fn a_type_of_qt_effects_ljos_ui_has_not_keeps_the_file() {
    let ui = qt_types::module(MODULE).expect("Ljos.Ui is described");
    let types = qt_types::native_types("QtQuick.Effects").expect("QtQuick.Effects is described");
    assert!(types.contains(&"MultiEffect"), "{types:?}");
    for name in types {
        let source = format!("import QtQuick\nimport QtQuick.Effects\nItem {{ {name} {{ }} }}\n");
        match (ui.type_named(name).is_some(), lower(&source, &no_locals)) {
            (true, Outcome::Lowered(_)) => {}
            (false, Outcome::Kept(kept)) => {
                assert_eq!(kept.to_string(), format!("`{name}` is not in {MODULE} yet"));
            }
            (has, other) => panic!("{name} (in Ljos.Ui: {has}): {other:?}"),
        }
    }
}

/// A `ShaderEffect` is a `ShaderItem` of the source its `fragmentShader`'s
/// `.qsb` was made of; its uniforms stay declared as they were, and a
/// `vertexShader` of the same name goes, as a `ShaderItem` reads it by
/// itself.
#[test]
fn a_shader_effect_is_a_shader_item_of_its_source() {
    assert_eq!(
        lowered(
            "import QtQuick\nItem {\n    Image { id: photo; source: \"a.png\" }\n    ShaderEffect {\n        property real amount: 0.5\n        vertexShader: \"wobble.vert.qsb\"\n        fragmentShader: \"wobble.frag.qsb\"\n        onFragmentShaderChanged: amount = 1\n    }\n}\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nItem {\n    Image { id: photo; source: \"a.png\" }\n    ShaderItem {\n        property real amount: 0.5\n\n        shader: \"wobble.frag\"\n        onShaderChanged: amount = 1\n    }\n}\n"
    );
    // A shader made as it runs is found as Qt finds it.
    assert_eq!(
        lowered(
            "import QtQuick\nShaderEffect { property string name; fragmentShader: name + \".frag.qsb\" }\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nShaderItem { property string name; shader: name + \".frag.qsb\" }\n"
    );
}

/// A uniform keeps its name, so the `UniformAnimator` that names it does.
#[test]
fn a_uniform_animator_moves_the_shader_item_s_uniform() {
    assert_eq!(
        lowered(
            "import QtQuick\nShaderEffect {\n    property real amount: 0\n    fragmentShader: \"a.frag.qsb\"\n    UniformAnimator on amount { uniform: \"amount\"; to: 1 }\n}\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nShaderItem {\n    property real amount: 0\n    shader: \"a.frag\"\n    UniformAnimator on amount { uniform: \"amount\"; to: 1 }\n}\n"
    );
}

/// What a `ShaderItem` has nothing of by Qt's name, or writes as a string
/// where Qt has an enum, keeps the file.
#[test]
fn what_a_shader_item_says_otherwise_keeps_the_file() {
    for (member, name) in [
        ("mesh: GridMesh { resolution: Qt.size(4, 2) }", "mesh"),
        ("cullMode: ShaderEffect.BackFaceCulling", "cullMode"),
        ("onStatusChanged: console.log(\"done\")", "onStatusChanged"),
        ("supportsAtlasTextures: true", "supportsAtlasTextures"),
    ] {
        assert_eq!(
            kept_for(&format!(
                "import QtQuick\nShaderEffect {{ fragmentShader: \"a.frag.qsb\"; {member} }}\n"
            )),
            format!("a `ShaderEffect`'s `{name}` is not lowered to Ljos.Ui's `ShaderItem` yet"),
            "{member}"
        );
    }
    assert_eq!(
        kept_for(
            "import QtQuick\nItem { ShaderEffect { id: fx; fragmentShader: \"a.frag.qsb\" }\n    Text { text: fx.log } }\n"
        ),
        "a `ShaderEffect`'s `log` is not lowered to Ljos.Ui's `ShaderItem` yet"
    );
    assert_eq!(
        kept_for(
            "import QtQuick\nShaderEffect { vertexShader: \"other.vert.qsb\"; fragmentShader: \"a.frag.qsb\" }\n"
        ),
        "a `ShaderEffect`'s `vertexShader` is \"other.vert.qsb\", and a `ShaderItem` reads only the `.vert` of its fragment shader's name"
    );
    assert_eq!(
        kept_for(
            "import QtQuick\nShaderEffect { property string name; vertexShader: name + \".vert.qsb\"; fragmentShader: \"a.frag.qsb\" }\n"
        ),
        "a `ShaderEffect`'s `vertexShader` is made as it runs, and a `ShaderItem` reads only the `.vert` of its fragment shader's name"
    );
}

/// A script that names `ShaderEffect` itself, not one of its members,
/// reads a value of Qt's the file would lose, so the file is kept.
#[test]
fn a_script_naming_the_shader_type_keeps_the_file() {
    assert_eq!(
        kept_for(
            "import QtQuick\nItem {\n    ShaderEffect { fragmentShader: \"a.frag.qsb\" }\n    Text { text: ShaderEffect.Compiled ? \"ready\" : \"not yet\" }\n}\n"
        ),
        "a script names `ShaderEffect`, which is `ShaderItem` in Ljos.Ui, whose values are not lowered yet"
    );
}

/// A `ShaderEffectSource` is a `Capture`, its members by `Capture`'s names.
#[test]
fn a_shader_effect_source_is_a_capture() {
    assert_eq!(
        lowered(
            "import QtQuick\nItem {\n    Rectangle { id: card; width: 10; height: 10 }\n    ShaderEffectSource { sourceItem: card; hideSource: true; live: false; generateMipmap: true }\n}\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nItem {\n    Rectangle { id: card; width: 10; height: 10 }\n    Capture { item: card; hideItem: true; live: false; mipmap: true }\n}\n"
    );
    for member in ["wrapMode: ShaderEffectSource.Repeat", "recursive: true"] {
        let name = member.split_once(':').unwrap().0;
        assert_eq!(
            kept_for(&format!(
                "import QtQuick\nItem {{ Rectangle {{ id: card }}\n    ShaderEffectSource {{ sourceItem: card; {member} }} }}\n"
            )),
            format!("a `ShaderEffectSource`'s `{name}` is not lowered to Ljos.Ui's `Capture` yet"),
            "{member}"
        );
    }
}
