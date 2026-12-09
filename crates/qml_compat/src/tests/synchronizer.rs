//! Tests of `Qt.labs.synchronizer`, whose `Synchronizer` `Ljos.Core` has
//! as it is.

use super::*;

/// The import takes `Ljos.Core`'s line, and nothing of the synchronizer
/// changes.
#[test]
fn a_synchronizer_lowers_to_ljos_core_as_it_is() {
    let body = "Item {\n\
    id: root\n\
    property int a: 1\n\
    property int b: 2\n\
    Synchronizer { sourceObject: root; sourceProperty: \"a\"; targetObject: root; targetProperty: \"b\" }\n\
}\n";
    assert_eq!(
        lowered(&format!(
            "import QtQuick\nimport Qt.labs.synchronizer\n{body}"
        )),
        format!("import Ljos.Ui\nimport {CORE}\n{body}")
    );
    assert_eq!(
        lowered("import QtQuick\nimport Qt.labs.synchronizer as S\nItem { S.Synchronizer { } }\n"),
        lowered("import QtQuick\nimport Qt.labs.synchronizer\nItem { Synchronizer { } }\n")
    );
    assert_eq!(crate::ljos_module_for("Qt.labs.synchronizer"), Some(CORE));
    assert_eq!(crate::ljos_module_as_is("Qt.labs.synchronizer"), Some(CORE));
}

/// Beside `QtQml`, whose types are `Ljos.Core`'s too, one line imports
/// `Ljos.Core`: the last of the two imports'.
#[test]
fn a_synchronizer_beside_qtqml_shares_ljos_core_s_line() {
    let body = "QtObject {\n  Synchronizer { }\n  Timer { }\n}\n";
    let text = lowered(&format!(
        "import QtQml\nimport Qt.labs.synchronizer\n{body}"
    ));
    assert_eq!(text.matches("import Ljos.Core").count(), 1, "{text}");
    assert!(!text.contains("Qt.labs"), "{text}");
}

/// The declared `on` form is lowered as it is written.
#[test]
fn a_synchronizer_on_a_property_lowers() {
    let body = "Item {\n  id: root\n  property int p: 1\n  property int q: 2\n  Synchronizer on p { property alias source: root.q }\n}\n";
    assert_eq!(
        lowered(&format!(
            "import QtQuick\nimport Qt.labs.synchronizer\n{body}"
        )),
        format!("import Ljos.Ui\nimport {CORE}\n{body}")
    );
}
