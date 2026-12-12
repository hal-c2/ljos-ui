//! Tests of Qt's 3D scenes, `QtQuick3D` and its `Helpers`, `Particles3D`
//! and `Physics`, whose types the `Ljos.Scene3D` family has under their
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

/// Every type of each module of the family, native or written in QML, is
/// its Ljós module's: the runtime registers one list under both names.
#[test]
fn every_type_of_qt_s_3d_modules_is_the_scene3d_family_s() {
    for (qt, ljos) in FAMILY {
        let module = qt_types::module(ljos).unwrap_or_else(|| panic!("{ljos} is described"));
        let native = qt_types::native_types(qt).unwrap_or_else(|| panic!("{qt} is described"));
        let written = qt_types::written_types(qt).unwrap_or_default();
        assert!(!native.is_empty(), "{qt}");
        for name in native.into_iter().chain(written) {
            assert!(
                module.type_named(name).is_some(),
                "`{name}` of {qt} is not in {ljos}"
            );
        }
    }
    let written = qt_types::written_types("QtQuick3D.Helpers").unwrap_or_default();
    assert!(written.contains(&"AxisHelper"), "{written:?}");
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

/// Qt's 3D scenes and its media each have a `Camera`: a file that imports
/// both names the one it imports last, as Qt does.
#[test]
fn a_camera_is_the_last_imported_module_s() {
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
