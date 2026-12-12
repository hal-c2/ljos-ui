//! Tests of Qt's timeline, `QtQuick.Timeline`, whose types `Ljos.Timeline`
//! has under their own names.

use super::*;

/// The import becomes `Ljos.Timeline`', on a line of its own, and nothing of
/// its types changes.
#[test]
fn a_file_of_timeline_lowers_with_its_types_as_they_are() {
    let body = "Item {\n\
    Rectangle { id: box }\n\
    Timeline {\n\
        startFrame: 0; endFrame: 100; enabled: true\n\
        KeyframeGroup { target: box; property: \"x\"; Keyframe { frame: 100; value: 200 } }\n\
        animations: TimelineAnimation { from: 0; to: 100; running: true }\n\
    }\n\
}\n";
    assert_eq!(
        lowered(&format!("import QtQuick\nimport QtQuick.Timeline\n{body}")),
        format!("pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Timeline\n{body}")
    );
    assert_eq!(
        lowered("import QtQuick\nimport QtQuick.Timeline as A\nItem { A.TimelineAnimation { } }\n"),
        lowered("import QtQuick\nimport QtQuick.Timeline\nItem { TimelineAnimation { } }\n")
    );
}

/// Every type of `QtQuick.Timeline` the table describes is `Ljos.Timeline`',
/// or keeps a file that makes one.
#[test]
fn a_type_of_qtquick_timeline_ljos_timeline_has_not_keeps_the_file() {
    let ljos = qt_types::module(TIMELINE).expect("Ljos.Timeline is described");
    let types = qt_types::native_types("QtQuick.Timeline").expect("QtQuick.Timeline is described");
    assert!(types.contains(&"Timeline"), "{types:?}");
    // A value type's name starts in lower case, and is not written as an
    // object.
    for name in types
        .into_iter()
        .filter(|name| name.starts_with(char::is_uppercase))
    {
        let source = format!("import QtQuick\nimport QtQuick.Timeline\nItem {{ {name} {{ }} }}\n");
        match (ljos.type_named(name).is_some(), lower(&source, &no_locals)) {
            (true, Outcome::Lowered(_)) => {}
            (false, Outcome::Kept(kept)) => {
                assert_eq!(
                    kept.to_string(),
                    format!("`{name}` is not in {TIMELINE} yet")
                );
            }
            (has, other) => panic!("{name} (in Ljos.Timeline: {has}): {other:?}"),
        }
    }
}

/// The checker's error for a `.ljos` file that imports `QtQuick.Timeline`
/// names the module that takes its place.
#[test]
fn ljos_timeline_takes_the_place_of_qtquick_timeline() {
    assert_eq!(crate::ljos_module_for("QtQuick.Timeline"), Some(TIMELINE));
    assert_eq!(crate::ljos_module_as_is("QtQuick.Timeline"), Some(TIMELINE));
}
