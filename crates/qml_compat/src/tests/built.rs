//! Tests of a style's files: the modules a style is built from stay as
//! written, their types keeping Qt's names, and QtQuick's around them are
//! lowered.

use super::*;

/// `T.Button` stays as written, and so do its members; the `Text` and
/// `Rectangle` it is given are Ljós's (a `Text`'s `color` is Ljós's name
/// too, a `Rectangle`'s is `fill`).
#[test]
fn a_control_built_on_the_templates_is_lowered_around_them() {
    assert_eq!(
        lowered(
            "import QtQuick\nimport QtQuick.Templates as T\nT.Button {\n  id: control\n  text: \"Go\"\n  contentItem: Text { text: control.text; color: \"white\" }\n  background: Rectangle { color: control.down ? \"gray\" : \"white\" }\n}\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport QtQuick.Templates as T\nT.Button {\n  id: control\n  text: \"Go\"\n  contentItem: Text { text: control.text; color: \"white\" }\n  background: Rectangle { fill: control.down ? \"gray\" : \"white\" }\n}\n"
    );
}

/// A type of the templates keeps Qt's names, as the `.ljos` checker takes
/// them: a `T.Label`'s `font.pixelSize` is not renamed as a `Text`'s is.
#[test]
fn a_template_keeps_qt_s_names() {
    assert_eq!(
        lowered(
            "import QtQuick\nimport QtQuick.Templates as T\nT.Label {\n  font.pixelSize: 14\n  Text { font.pixelSize: 12 }\n}\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport QtQuick.Templates as T\nT.Label {\n  font.pixelSize: 14\n  Text { font.size: 12 }\n}\n"
    );
}

/// An attached object of the templates (`T.Overlay.modal`) is theirs, and
/// stays as written; what it is given is lowered.
#[test]
fn an_attached_object_of_the_templates_stays_as_written() {
    assert_eq!(
        lowered(
            "import QtQuick\nimport QtQuick.Templates as T\nT.Popup {\n  T.Overlay.modal: Rectangle { color: \"black\" }\n}\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport QtQuick.Templates as T\nT.Popup {\n  T.Overlay.modal: Rectangle { fill: \"black\" }\n}\n"
    );
}

/// The controls' `impl` module, imported without a qualifier, names its
/// types as it is written.
#[test]
fn an_impl_module_is_lowered_around_as_written() {
    assert_eq!(
        lowered(
            "import QtQuick\nimport QtQuick.Controls.impl\nItem {\n  IconLabel { text: \"x\" }\n  Rectangle { color: \"red\" }\n}\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport QtQuick.Controls.impl\nItem {\n  IconLabel { text: \"x\" }\n  Rectangle { fill: \"red\" }\n}\n"
    );
}

/// The templates written before QtQuick change nothing: QtQuick's types
/// are lowered wherever its import is, and the line that takes Ljós's
/// modules is QtQuick's.
#[test]
fn the_templates_written_first_are_kept_where_they_are() {
    assert_eq!(
        lowered(
            "import QtQuick.Templates as T\nimport QtQuick\nT.Control { background: Rectangle { color: \"red\" } }\n"
        ),
        "import QtQuick.Templates as T\npragma Scripts: JavaScript; import Ljos.Ui\nT.Control { background: Rectangle { fill: \"red\" } }\n"
    );
}

/// A qualified name of a module the pass does not know keeps the file, as
/// before.
#[test]
fn a_qualified_type_of_an_unknown_module_keeps_the_file() {
    assert!(matches!(
        cause_of("import QtQuick\nimport \"parts\" as P\nP.Thing { }\n"),
        Cause::QualifiedType { .. } | Cause::ImportedUnderName { .. }
    ));
}

/// A type of the templates stays as written, and Ljós reads it as the
/// table has it: built on `Item`, whose final members it has.
#[test]
fn a_template_declaring_a_final_member_keeps_the_file() {
    assert_eq!(
        kept_for("import QtQuick\nimport QtQuick.Templates as T\nT.Button { property int x: 0 }\n"),
        "it declares `x`, which Ljós's `Item` has as a final member: give it another name"
    );
    lowered("import QtQuick\nimport QtQuick.Templates as T\nT.Button { property int inset: 0 }\n");
}
