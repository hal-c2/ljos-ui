//! A file that gives a read-only property a value is refused where it is
//! written, also through an id in a PropertyChanges or a Binding; a group
//! written on any other object is the object's own, whatever ids are in
//! sight.

use crate::oracle;

use ljos_compiler::{Diagnostic, Project, compile_file};
use oracle::Runtime;

fn diagnostics(source: &str) -> Vec<String> {
    let mut project = Project::new(Runtime::new());
    project.add("Page", source);
    let compiled = compile_file(&project, "Page").expect("compiles");
    compiled.diagnostics.iter().map(place).collect()
}

fn place(d: &Diagnostic) -> String {
    format!("{}:{} {}", d.span.line, d.span.column, d.message)
}

fn refused(found: &[String]) -> bool {
    found
        .iter()
        .any(|d| d.contains("\"implicitWidth\" is a read-only property"))
}

#[test]
fn a_read_only_property_given_in_its_own_object_is_refused() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    Sized { implicitWidth: 3 }
}
"#,
    );
    assert!(refused(&found), "{found:?}");
}

#[test]
fn a_read_only_property_given_through_an_id_in_a_property_changes_is_refused() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    Sized { id: sized }
    states: State { PropertyChanges { sized.implicitWidth: 3 } }
}
"#,
    );
    assert!(refused(&found), "{found:?}");
}

#[test]
fn a_read_only_property_given_through_an_id_in_a_binding_is_refused() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    Sized { id: sized }
    Binding { sized.implicitWidth: 3 }
}
"#,
    );
    assert!(refused(&found), "{found:?}");
}

/// `font.implicitWidth` on an object whose members are not all known is a
/// group of its own, as qml6 reads it, though an id `font` is in sight
/// whose object's implicit width is read-only.
#[test]
fn a_group_on_an_object_of_unlisted_members_is_not_taken_for_an_id_of_the_same_name() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    Sized { id: font }
    Loose { font.implicitWidth: 3 }
}
"#,
    );
    assert!(!refused(&found), "{found:?}");
}

/// What is set on a property (`Behavior on`, `NumberAnimation on`) writes
/// it, so one set on a read-only property refuses the file there, as qml6
/// refuses it.
#[test]
fn a_behavior_on_a_read_only_property_is_refused() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    Sized { Behavior on implicitWidth { NumberAnimation { duration: 100 } } }
}
"#,
    );
    assert!(refused(&found), "{found:?}");
}

#[test]
fn an_animation_on_a_read_only_property_is_refused() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    Sized { NumberAnimation on implicitWidth { to: 3 } }
}
"#,
    );
    assert!(refused(&found), "{found:?}");
}

/// The object's own read-only declaration counts here, though it gives the
/// property its value: a Behavior on it would write it again.
#[test]
fn a_behavior_on_a_read_only_property_the_object_declares_is_refused() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    Item { id: inner }
    readonly property alias size: inner.width
    Behavior on size { NumberAnimation { duration: 100 } }
}
"#,
    );
    assert!(
        found
            .iter()
            .any(|d| d.contains("\"size\" is a read-only property")),
        "{found:?}"
    );
}

#[test]
fn a_behavior_on_a_property_the_file_may_write_is_not_refused() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    property real size: 3
    Behavior on size { NumberAnimation { duration: 100 } }
    Behavior on width { NumberAnimation { duration: 100 } }
}
"#,
    );
    assert!(
        !found.iter().any(|d| d.contains("read-only property")),
        "{found:?}"
    );
}
