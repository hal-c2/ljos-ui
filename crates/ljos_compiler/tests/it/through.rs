//! Which properties a file gives members through are in its IR, with where
//! they are written, for the engine to name one that holds no object.

use ljos_compiler::{Project, compile_file};
use ljos_front::QtTypeOracle;

const PAGE: &str = r#"import QtQuick
import QtQuick.Controls
Item {
    ColorAnimation { easing.type: Easing.OutCubic }
    Text { anchors.fill: parent; layer.enabled: true; font.bold: true }
    Button { icon.name: "open"; font.bold: true }
    Rectangle { border.width: 1; border.color: "red" }
    ListView { currentItem.x: 5 }
    Popup { anchors.centerIn: parent }
}
"#;

/// A build has Qt's table of types or Ljós's own alone, and the code
/// compiled ahead of time from a file is matched by its IR: the list is one
/// with both. Qt's has values in `easing` and `icon`, and a `currentItem`
/// and a popup's `anchors` that are final, as `Item`'s `anchors` are.
#[test]
fn what_members_are_given_through_is_the_same_with_either_table() {
    let mut project = Project::new(QtTypeOracle);
    project.add("Page", PAGE);
    let compiled = compile_file(&project, "Page").expect("compiles");
    let through: Vec<(&str, u32, u32)> = compiled
        .file
        .through
        .iter()
        .map(|place| (place.path.as_str(), place.line, place.column))
        .collect();
    assert_eq!(
        through,
        [
            ("easing", 4, 22),
            ("icon", 6, 14),
            ("border", 7, 17),
            ("currentItem", 8, 16),
            ("anchors", 9, 13),
        ]
    );
}
