//! What a file gives the members of a value (`font.pixelSize`, `area.x`):
//! one there is, and what it takes. A value type's members are all known to
//! the runtime, so anything else refuses a file that is to run, as qml6
//! 6.12.1 refuses it.

use crate::oracle;

use ljos_compiler::{Project, Severity, compile_file};
use oracle::Runtime;

/// Values under names of its own and by aliases.
const HELD: &str = r#"import QtQuick
Item {
    id: root
    property font label
    property rect area
    property real level
    property string said
    property var any
    property Text caption: Text { }
    property alias toLabel: root.label
    property alias toLabelSize: root.label.pixelSize
    property alias toCaption: root.caption
    property alias toCase: root.caption.font.capitalization
}
"#;

/// The ways a file writes `path` of an object of `Held`.
fn writes(path: &str, value: &str) -> [String; 4] {
    let group = match path.rsplit_once('.') {
        Some((of, name)) => format!("{of} {{ {name}: {value} }}"),
        None => format!("{path}: {value}"),
    };
    [
        format!("Held {{ {path}: {value} }}"),
        format!("Held {{ {group} }}"),
        format!("Held {{ id: held }}\nBinding {{ held.{path}: {value} }}"),
        format!(
            "Held {{ id: held }}\nstates: State {{ PropertyChanges {{ held.{path}: {value} }} }}"
        ),
    ]
    .map(|objects| format!("import QtQuick\nItem {{\n{objects}\n}}\n"))
}

/// The errors the compiler says of `source`, beside `Held.qml`.
fn errors(source: &str) -> Vec<String> {
    said(source, false)
        .into_iter()
        .filter(|(severity, _)| *severity == Severity::Error)
        .map(|(_, message)| message)
        .collect()
}

/// All it says, where the files are to run or are only checked.
fn said(source: &str, only_checked: bool) -> Vec<(Severity, String)> {
    let mut project = Project::new(Runtime::new());
    project.set_only_checked(only_checked);
    project.add("Held", HELD);
    project.add("Page", source);
    let compiled = compile_file(&project, "Page").expect("compiles");
    compiled
        .diagnostics
        .iter()
        .map(|d| (d.severity, d.message.clone()))
        .collect()
}

fn is_told(source: &str, said: &str) -> bool {
    errors(source).iter().any(|message| message.contains(said))
}

#[test]
fn a_member_a_value_does_not_have_is_refused() {
    for path in [
        "label.nope",
        "area.nope",
        "caption.font.nope",
        "toLabel.nope",
        "toCaption.font.nope",
        "any.nope",
    ] {
        for source in writes(path, "1") {
            assert!(
                is_told(&source, "Cannot assign to non-existent property \"nope\""),
                "let by: {source}"
            );
        }
    }
}

#[test]
fn a_member_of_what_has_none_is_refused() {
    for path in ["level.x", "said.length", "label.pixelSize.x"] {
        for source in writes(path, "1") {
            assert!(
                is_told(&source, "Invalid grouped property access"),
                "let by: {source}"
            );
        }
    }
}

#[test]
fn what_is_set_on_a_member_a_value_does_not_have_is_refused() {
    for set in [
        "Behavior on label.nope { NumberAnimation { duration: 100 } }",
        "NumberAnimation on label.nope { to: 1 }",
        "label { Behavior on nope { NumberAnimation { duration: 100 } } }",
        "NumberAnimation on toLabel.nope { to: 1 }",
    ] {
        let source = format!("import QtQuick\nItem {{\nHeld {{ {set} }}\n}}\n");
        assert!(
            is_told(&source, "Cannot assign to non-existent property \"nope\""),
            "let by: {source}"
        );
    }
}

/// The table may lack what Qt has, so a check does not say the file is
/// wrong, by whichever way it names the member. A member of a number the
/// file declares is no member with any table, nor is one of a type a member
/// the table lists does not take.
#[test]
fn a_member_only_the_table_does_not_have_is_a_warning_in_a_check() {
    let set = [
        "Behavior on label.nope { NumberAnimation { duration: 100 } }",
        "NumberAnimation on toLabel.nope { to: 1 }",
    ]
    .map(|set| format!("import QtQuick\nItem {{\nHeld {{ {set} }}\n}}\n"));
    let unsure = [
        "label.nope",
        "area.nope",
        "caption.font.nope",
        "toLabel.nope",
        "toCaption.font.nope",
        "label.pixelSize.x",
    ];
    for source in unsure.iter().flat_map(|path| writes(path, "1")).chain(set) {
        let found = said(&source, true);
        assert!(
            !found.is_empty() && found.iter().all(|(s, _)| *s == Severity::Warning),
            "{source}: {found:?}"
        );
    }
    for (path, value) in [
        ("any.nope", "1"),
        ("level.x", "1"),
        ("label.pixelSize", "\"x\""),
    ] {
        for source in writes(path, value) {
            let found = said(&source, true);
            assert!(
                found.iter().any(|(s, _)| *s == Severity::Error),
                "{source}: {found:?}"
            );
        }
    }
}

#[test]
fn a_member_given_what_it_does_not_take_is_refused() {
    for (path, value, said) in [
        ("label.pixelSize", "\"x\"", "int expected"),
        ("label.pixelSize", "1.5", "int expected"),
        ("label.bold", "\"x\"", "boolean expected"),
        ("label.capitalization", "\"x\"", "unknown enumeration"),
        ("area.x", "\"x\"", "number expected"),
        ("area.x", "true", "number expected"),
        ("caption.font.pixelSize", "\"x\"", "int expected"),
        ("toLabel.pixelSize", "\"x\"", "int expected"),
        ("toLabelSize", "\"x\"", "int expected"),
        ("toCaption.width", "\"x\"", "number expected"),
    ] {
        for source in writes(path, value) {
            assert!(is_told(&source, said), "let by: {source}");
        }
    }
}

#[test]
fn a_member_given_what_it_takes_is_not_refused() {
    for (path, value) in [
        ("label.pixelSize", "12"),
        ("label.bold", "true"),
        ("label.capitalization", "\"AllUppercase\""),
        ("label.capitalization", "Font.AllUppercase"),
        // What a binding comes to is for the run to convert.
        ("label.pixelSize", "\"1\" + \"2\""),
        ("area.x", "-1.5"),
        ("caption.font.pixelSize", "12"),
        ("toLabel.pixelSize", "12"),
        ("toLabelSize", "12"),
        ("toCaption.width", "3"),
        // Through an alias an enum is given by number, and by no name.
        ("toCase", "1"),
    ] {
        for source in writes(path, value) {
            assert_eq!(errors(&source), Vec::<String>::new(), "{source}");
        }
    }
}
