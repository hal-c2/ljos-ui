//! Tests of Qt's particles, `QtQuick.Particles`, whose types `Ljos.Particles`
//! has under their own names.

use super::*;

/// The import becomes `Ljos.Particles`', on a line of its own, and nothing of
/// its types changes.
#[test]
fn a_file_of_particles_lowers_with_its_types_as_they_are() {
    let body = "Item {\n\
    ParticleSystem { id: sys }\n\
    Emitter { system: sys; emitRate: 10; velocity: PointDirection { y: 40 } }\n\
    ImageParticle { system: sys; source: \"dot.png\" }\n\
    Wander { system: sys; xVariance: 20 }\n\
}\n";
    assert_eq!(
        lowered(&format!("import QtQuick\nimport QtQuick.Particles\n{body}")),
        format!("pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Particles\n{body}")
    );
    assert_eq!(
        lowered("import QtQuick\nimport QtQuick.Particles as A\nItem { A.Emitter { } }\n"),
        lowered("import QtQuick\nimport QtQuick.Particles\nItem { Emitter { } }\n")
    );
}

/// Every type of `QtQuick.Particles` the table describes is
/// `Ljos.Particles`', or keeps a file that makes one.
#[test]
fn a_type_of_qtquick_particles_ljos_particles_has_not_keeps_the_file() {
    let ljos = qt_types::module(PARTICLES).expect("Ljos.Particles is described");
    let types =
        qt_types::native_types("QtQuick.Particles").expect("QtQuick.Particles is described");
    assert!(types.contains(&"ParticleSystem"), "{types:?}");
    // A value type's name starts in lower case, and is not written as an
    // object.
    for name in types
        .into_iter()
        .filter(|name| name.starts_with(char::is_uppercase))
    {
        let source = format!("import QtQuick\nimport QtQuick.Particles\nItem {{ {name} {{ }} }}\n");
        match (ljos.type_named(name).is_some(), lower(&source, &no_locals)) {
            (true, Outcome::Lowered(_)) => {}
            (false, Outcome::Kept(kept)) => {
                assert_eq!(
                    kept.to_string(),
                    format!("`{name}` is not in {PARTICLES} yet")
                );
            }
            (has, other) => panic!("{name} (in Ljos.Particles: {has}): {other:?}"),
        }
    }
}

/// The checker's error for a `.ljos` file that imports `QtQuick.Particles`
/// names the module that takes its place.
#[test]
fn ljos_particles_takes_the_place_of_qtquick_particles() {
    assert_eq!(crate::ljos_module_for("QtQuick.Particles"), Some(PARTICLES));
    assert_eq!(
        crate::ljos_module_as_is("QtQuick.Particles"),
        Some(PARTICLES)
    );
}
