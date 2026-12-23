//! Tests of Qt's 3D scenes, `QtQuick3D` and its `Helpers`, `Particles3D`,
//! `Physics` and `Effects`, whose types the `Ljos.Scene3D` family has under their
//! own names.

use super::*;

/// Each Qt module of the family and the Ljós module that takes its place.
const FAMILY: [(&str, &str); 4] = [
    ("QtQuick3D", SCENE3D),
    ("QtQuick3D.Helpers", SCENE3D_HELPERS),
    ("QtQuick3D.Particles3D", SCENE3D_PARTICLES),
    ("QtQuick3D.Physics", SCENE3D_PHYSICS),
];

/// The import becomes `Ljos.Scene3D`'s, on a line of its own, and nothing
/// of the scene changes: an enum read through its type's name either.
#[test]
fn a_file_of_a_scene_lowers_with_its_types_as_they_are() {
    let body = "Item {\n\
    View3D {\n\
        anchors.fill: parent\n\
        PerspectiveCamera { z: 300 }\n\
        DirectionalLight { }\n\
        Model {\n\
            source: \"#Cube\"\n\
            materials: DefaultMaterial { cullMode: Material.NoCulling }\n\
        }\n\
    }\n\
}\n";
    assert_eq!(
        lowered(&format!("import QtQuick\nimport QtQuick3D\n{body}")),
        format!("pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Scene3D\n{body}")
    );
    assert_eq!(
        lowered("import QtQuick\nimport QtQuick3D as Q3\nItem { Q3.View3D { } }\n"),
        lowered("import QtQuick\nimport QtQuick3D\nItem { View3D { } }\n")
    );
}

/// The helpers, the particles and physics each lower to their own module
/// of the family, a helper written in QML (`AxisHelper`) among them.
#[test]
fn the_helpers_particles_and_physics_lower_each_to_their_own_module() {
    let body = "Item {\n\
    View3D {\n\
        AxisHelper { }\n\
        Model { geometry: GridGeometry { } }\n\
        ParticleSystem3D { ParticleEmitter3D { } }\n\
        StaticRigidBody { }\n\
    }\n\
    PhysicsWorld { }\n\
}\n";
    assert_eq!(
        lowered(&format!(
            "import QtQuick\nimport QtQuick3D\nimport QtQuick3D.Helpers\n\
             import QtQuick3D.Particles3D\nimport QtQuick3D.Physics\n{body}"
        )),
        format!(
            "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Scene3D\n\
             import Ljos.Scene3D.Helpers\nimport Ljos.Scene3D.Particles\n\
             import Ljos.Scene3D.Physics\n{body}"
        )
    );
}

/// The effects lower to a module of the family too. They are not in
/// [`FAMILY`], whose modules have every type Qt's have: Qt deprecated its
/// effects, and Ljós has the ones docs/quick3d.md names.
#[test]
fn the_effects_lower_to_their_own_module() {
    let body = "Item {\n\
    View3D {\n\
        environment: SceneEnvironment { effects: [HDRBloomTonemap { }, ColorMaster { }] }\n\
    }\n\
}\n";
    assert_eq!(
        lowered(&format!(
            "import QtQuick\nimport QtQuick3D\nimport QtQuick3D.Effects\n{body}"
        )),
        format!(
            "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Scene3D\n\
             import Ljos.Scene3D.Effects\n{body}"
        )
    );
    let qt = "QtQuick3D.Effects";
    assert_eq!(crate::ljos_module_for(qt), Some(SCENE3D_EFFECTS));
    assert_eq!(crate::ljos_module_as_is(qt), Some(SCENE3D_EFFECTS));
}

/// A file in Ljós's API that imports `QtQuick3D` is the checker's rename's
/// to rewrite (`ljos_compiler::rename::qt_imports`), not the pass's: beside
/// `Ljos.Ui`, whose types Qt's name otherwise, it is not lowered.
#[test]
fn a_file_in_ljos_api_beside_a_scene_is_not_lowered() {
    assert!(!matches!(
        lower(
            "import Ljos.Ui\nimport QtQuick3D\nItem { View3D { } }\n",
            &no_locals
        ),
        Outcome::Lowered(_)
    ));
}

/// The doc that says what of Qt's 3D modules Ljós leaves out, and why.
const QUICK3D_DOC: &str = include_str!("../../../../docs/quick3d.md");

/// Qt's render-pass API, and what reads or draws into the textures of its
/// passes: a non-goal of docs/quick3d.md, as Ljós has no `RenderPass` API.
/// `ContentLayer` names the layers a `RenderablesFilter` picks; `AddDefine`
/// is a pass's command, not an `Effect`'s.
const RENDER_PASSES: [(&str, &str); 16] = [
    ("QtQuick3D", "AddDefine"),
    ("QtQuick3D", "ColorAttachment"),
    ("QtQuick3D", "ContentLayer"),
    ("QtQuick3D", "DepthStencilAttachment"),
    ("QtQuick3D", "DepthTextureAttachment"),
    ("QtQuick3D", "PipelineStateOverride"),
    ("QtQuick3D", "RenderExtension"),
    ("QtQuick3D", "RenderPass"),
    ("QtQuick3D", "RenderPassTexture"),
    ("QtQuick3D", "RenderTargetBlend"),
    ("QtQuick3D", "RenderablesFilter"),
    ("QtQuick3D", "SubRenderPass"),
    ("QtQuick3D", "TextureProviderExtension"),
    ("QtQuick3D.Helpers", "QuadTextureProvider"),
    ("QtQuick3D.Helpers", "RenderOutputProvider"),
    ("QtQuick3D.Helpers", "SimpleQuadRenderer"),
];

/// Types Ljós is to have and has not yet, each with the issue that builds
/// it; docs/quick3d.md lists them with the same numbers. None, now.
const NOT_YET: [(&str, &str, u32); 0] = [];

/// Why Ljós has no type of this name, if it is on a list.
fn left_out(qt: &str, name: &str) -> Option<&'static str> {
    if RENDER_PASSES.contains(&(qt, name)) {
        Some("RENDER_PASSES")
    } else if NOT_YET.iter().any(|(m, n, _)| (*m, *n) == (qt, name)) {
        Some("NOT_YET")
    } else {
        None
    }
}

/// Every type of each module of the family, native or written in QML, is
/// its Ljós module's, but for those on a list of what is left out, which
/// are not: the runtime registers one list under both names. With a Qt
/// whose 3D modules are not installed (CI's), the table Qt's names come
/// from is Ljós's own, and only the second half has anything to find.
#[test]
fn every_type_of_qt_s_3d_modules_is_the_scene3d_family_s() {
    for (qt, ljos) in FAMILY {
        let module = qt_types::module(ljos).unwrap_or_else(|| panic!("{ljos} is described"));
        let native = qt_types::native_types(qt).unwrap_or_else(|| panic!("{qt} is described"));
        let written = qt_types::written_types(qt).unwrap_or_default();
        assert!(!native.is_empty(), "{qt}");
        for name in native.into_iter().chain(written) {
            if let Some(list) = left_out(qt, name) {
                assert!(
                    module.type_named(name).is_none(),
                    "`{name}` is in {ljos}: take it off {list} and docs/quick3d.md's non-goals"
                );
                continue;
            }
            assert!(
                module.type_named(name).is_some(),
                "`{name}` of {qt} is not in {ljos}: build it, or put it on RENDER_PASSES or \
                 NOT_YET (with an issue) and in docs/quick3d.md's non-goals"
            );
        }
    }
    for (qt, name) in RENDER_PASSES {
        let ljos = FAMILY.iter().find(|(m, _)| *m == qt).map(|f| f.1).unwrap();
        let module = qt_types::module(ljos).unwrap();
        assert!(
            module.type_named(name).is_none(),
            "`{name}` is in {ljos}: take it off RENDER_PASSES"
        );
    }
    for (qt, name, _) in NOT_YET {
        let ljos = FAMILY.iter().find(|(m, _)| *m == qt).map(|f| f.1).unwrap();
        let module = qt_types::module(ljos).unwrap();
        assert!(
            module.type_named(name).is_none(),
            "`{name}` is in {ljos}: take it off NOT_YET"
        );
    }
    let written = qt_types::written_types("QtQuick3D.Helpers").unwrap_or_default();
    assert!(written.contains(&"AxisHelper"), "{written:?}");
}

/// What the lists leave out, docs/quick3d.md's non-goals say: each name, and
/// for those not built yet the issue that builds them.
#[test]
fn what_ljos_leaves_out_of_qt_s_3d_modules_the_doc_names() {
    let (_, rest) = QUICK3D_DOC
        .split_once("## Non-goals")
        .expect("docs/quick3d.md has its non-goals");
    let non_goals = rest.split("\n## ").next().unwrap_or(rest);
    for (_, name) in RENDER_PASSES {
        assert!(
            non_goals.contains(&format!("`{name}`")),
            "`{name}` is not in the non-goals"
        );
    }
    for (_, name, issue) in NOT_YET {
        let line = non_goals
            .lines()
            .find(|l| l.contains(&format!("`{name}`")))
            .unwrap_or_else(|| panic!("`{name}` is not in the non-goals"));
        assert!(
            line.contains(&format!("#{issue}")),
            "`{name}`'s line names no #{issue}: {line}"
        );
    }
}

/// The checker's error for a `.ljos` file that imports one of Qt's 3D
/// modules names the module that takes its place.
#[test]
fn the_scene3d_family_takes_the_place_of_qt_s_3d_modules() {
    for (qt, ljos) in FAMILY {
        assert_eq!(crate::ljos_module_for(qt), Some(ljos), "{qt}");
        assert_eq!(crate::ljos_module_as_is(qt), Some(ljos), "{qt}");
    }
}

/// Qt's 3D scenes and its media each have a `Camera`, and which one a file
/// names follows its import lines' order: the pass keeps that order when it
/// rewrites them. `Camera` is not renamed by either module, so the lowered
/// text is the same whichever `Camera` wins; that the runtime names the one
/// imported last is `modules::tests::no_two_qt_modules_have_a_name_for_two_types`'s
/// and the render features' to show, not this test's.
#[test]
fn lowering_keeps_the_order_of_a_scene_s_and_media_s_imports() {
    assert_eq!(
        lowered("import QtQuick\nimport QtMultimedia\nimport QtQuick3D\nItem { Camera { } }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Media\nimport Ljos.Scene3D\n\
         Item { Camera { } }\n"
    );
    assert_eq!(
        lowered("import QtQuick\nimport QtQuick3D\nimport QtMultimedia\nItem { Camera { } }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Scene3D\nimport Ljos.Media\n\
         Item { Camera { } }\n"
    );
}

/// `QtQuick3D.AssetUtils` takes `Ljos.Scene3D`'s line from `QtQuick3D`: a
/// `Camera` that is `QtMultimedia`'s, imported between them, would be the
/// scene's, and keeps the file.
#[test]
fn a_camera_the_lowered_file_would_find_in_the_scene_keeps_the_file() {
    let source = |imports: &str| format!("import QtQuick\n{imports}Item {{ Camera {{ }} }}\n");
    assert_eq!(
        kept_for(&source(
            "import QtQuick3D\nimport QtMultimedia\nimport QtQuick3D.AssetUtils\n"
        )),
        format!(
            "`Camera` is `QtMultimedia`'s, but {SCENE3D}, which the lowered file imports later, has a `Camera` that would be found first"
        )
    );
    assert_eq!(
        lowered(&source(
            "import QtQuick3D\nimport QtQuick3D.AssetUtils\nimport QtMultimedia\n"
        )),
        "pragma Scripts: JavaScript; import Ljos.Ui\n\nimport Ljos.Scene3D\nimport Ljos.Media\nItem { Camera { } }\n"
    );
}

/// `QtQuick3D.AssetUtils` has one type, `RuntimeLoader`, which
/// `Ljos.Scene3D` has as it is, with its `status`, its `errorString` and its
/// `Status` enum read through the type's name: the import becomes
/// `Ljos.Scene3D`'s, once beside `QtQuick3D`'s.
#[test]
fn a_runtime_loader_lowers_to_the_scene3d_module() {
    let body = "Item {\n\
    View3D {\n\
        RuntimeLoader {\n\
            id: loader\n\
            source: \"model.gltf\"\n\
            onStatusChanged: if (status === RuntimeLoader.Error) console.log(errorString)\n\
        }\n\
    }\n\
    property bool ready: loader.status === RuntimeLoader.Success\n\
}\n";
    assert_eq!(
        lowered(&format!(
            "import QtQuick\nimport QtQuick3D\nimport QtQuick3D.AssetUtils\n{body}"
        )),
        format!("pragma Scripts: JavaScript; import Ljos.Ui\n\nimport Ljos.Scene3D\n{body}")
    );
    assert_eq!(
        lowered("import QtQuick\nimport QtQuick3D.AssetUtils\nItem { RuntimeLoader { } }\n"),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Scene3D\nItem { RuntimeLoader { } }\n"
    );
    assert_eq!(
        crate::ljos_module_for("QtQuick3D.AssetUtils"),
        Some(SCENE3D)
    );
    assert_eq!(
        crate::ljos_module_as_is("QtQuick3D.AssetUtils"),
        Some(SCENE3D)
    );
    let module = qt_types::module(SCENE3D).expect("Ljos.Scene3D is described");
    assert!(module.type_named("RuntimeLoader").is_some());
}
