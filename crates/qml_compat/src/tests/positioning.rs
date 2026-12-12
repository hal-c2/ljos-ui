//! Tests of Qt's positioning, `QtPositioning`, whose types `Ljos.Positioning`
//! has under their own names.

use super::*;

/// The import becomes `Ljos.Positioning`', on a line of its own, and nothing
/// of its types changes.
#[test]
fn a_file_of_positioning_lowers_with_its_types_as_they_are() {
    let body = "Item {\n\
    PositionSource { id: source; updateInterval: 1000; PluginParameter { name: \"a\"; value: 1 } }\n\
    property real north: QtPositioning.coordinate(64, -21).latitude\n\
}\n";
    assert_eq!(
        lowered(&format!("import QtQuick\nimport QtPositioning\n{body}")),
        format!("pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Positioning\n{body}")
    );
    assert_eq!(
        lowered("import QtQuick\nimport QtPositioning as A\nItem { A.PositionSource { } }\n"),
        lowered("import QtQuick\nimport QtPositioning\nItem { PositionSource { } }\n")
    );
}

/// Every type of `QtPositioning` the table describes is `Ljos.Positioning`',
/// or keeps a file that makes one.
#[test]
fn a_type_of_qtpositioning_ljos_positioning_has_not_keeps_the_file() {
    let ljos = qt_types::module(POSITIONING).expect("Ljos.Positioning is described");
    let types = qt_types::native_types("QtPositioning").expect("QtPositioning is described");
    assert!(types.contains(&"PositionSource"), "{types:?}");
    // A value type's name starts in lower case, and is not written as an
    // object.
    for name in types
        .into_iter()
        .filter(|name| name.starts_with(char::is_uppercase))
    {
        let source = format!("import QtQuick\nimport QtPositioning\nItem {{ {name} {{ }} }}\n");
        match (ljos.type_named(name).is_some(), lower(&source, &no_locals)) {
            (true, Outcome::Lowered(_)) => {}
            (false, Outcome::Kept(kept)) => {
                assert_eq!(
                    kept.to_string(),
                    format!("`{name}` is not in {POSITIONING} yet")
                );
            }
            (has, other) => panic!("{name} (in Ljos.Positioning: {has}): {other:?}"),
        }
    }
}

/// The checker's error for a `.ljos` file that imports `QtPositioning` names
/// the module that takes its place.
#[test]
fn ljos_positioning_takes_the_place_of_qtpositioning() {
    assert_eq!(crate::ljos_module_for("QtPositioning"), Some(POSITIONING));
    assert_eq!(crate::ljos_module_as_is("QtPositioning"), Some(POSITIONING));
}
