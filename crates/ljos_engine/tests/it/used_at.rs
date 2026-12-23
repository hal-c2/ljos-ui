//! [`Engine::used_at`]: the lines that lead to an object a component's
//! file declares.

use crate::support;

use ljos_engine::ObjectId;
use support::{Harness, engine};

/// The uses of what is called `name`, as `file:line` without the scheme.
fn uses(h: &Harness, root: ObjectId, name: &str) -> Vec<String> {
    h.engine
        .used_at(h.find(root, name))
        .into_iter()
        .map(|p| format!("{}:{}", p.file.trim_start_matches("file:///"), p.line))
        .collect()
}

fn main_of(h: &Harness, files: &[(&str, &str)]) -> ObjectId {
    h.files(files);
    h.engine
        .create_from_url("Main", None, Vec::new())
        .expect("Main.qml creates")
}

const ENTRY: &str = r#"import QtQuick
Item {
    property string tag
    Item { objectName: "in-" + parent.tag }
}"#;

#[test]
fn each_use_of_a_component_is_told_apart() {
    let h = engine();
    let root = main_of(
        &h,
        &[
            ("Entry", ENTRY),
            (
                "Main",
                r#"import QtQuick
Item {
    Entry { objectName: "first"; tag: "a" }
    Entry { tag: "b" }
}"#,
            ),
        ],
    );
    assert_eq!(uses(&h, root, "in-a"), ["Main.qml:3"]);
    assert_eq!(uses(&h, root, "in-b"), ["Main.qml:4"]);
    // The use itself is the page's own: its place already says so.
    assert_eq!(uses(&h, root, "first"), Vec::<String>::new());
    assert!(h.engine.used_at(root).is_empty());
}

#[test]
fn a_component_inside_another_has_both_lines_the_nearest_first() {
    let h = engine();
    let root = main_of(
        &h,
        &[
            ("Entry", ENTRY),
            (
                "Form",
                "import QtQuick\nItem {\n\n    Entry { tag: \"a\" }\n}",
            ),
            ("Main", "import QtQuick\nItem {\n    Form {}\n}"),
        ],
    );
    assert_eq!(uses(&h, root, "in-a"), ["Form.qml:4", "Main.qml:3"]);
}

#[test]
fn a_component_that_is_another_one_has_the_line_that_uses_it() {
    let h = engine();
    let root = main_of(
        &h,
        &[
            ("Entry", ENTRY),
            ("Special", "import QtQuick\nEntry { tag: \"a\" }"),
            ("Main", "import QtQuick\nItem {\n    Special {}\n}"),
        ],
    );
    assert_eq!(uses(&h, root, "in-a"), ["Main.qml:3"]);
}

#[test]
fn an_inline_component_is_used_in_its_own_file() {
    let h = engine();
    let root = main_of(
        &h,
        &[(
            "Main",
            r#"import QtQuick
Item {
    component Entry: Item {
        property string tag
        Item { objectName: "in-" + parent.tag }
    }
    Entry { tag: "a" }
    Entry { tag: "b" }
}"#,
        )],
    );
    assert_eq!(uses(&h, root, "in-a"), ["Main.qml:7"]);
    assert_eq!(uses(&h, root, "in-b"), ["Main.qml:8"]);
}

/// Rust can put an object among a component's, and it then lives in the
/// component's scope; no line declares it, so none uses it.
#[test]
fn what_rust_made_inside_a_component_is_used_nowhere() {
    let h = engine();
    let root = main_of(
        &h,
        &[
            ("Entry", ENTRY),
            (
                "Main",
                "import QtQuick\nItem {\n    Entry { tag: \"a\" }\n}",
            ),
        ],
    );
    let inside = h.find(root, "in-a");
    let made = h
        .engine
        .create_by_name("QtQuick", "Item", Some(inside))
        .expect("an Item is made");
    assert!(h.engine.used_at(made).is_empty());
    assert_eq!(uses(&h, root, "in-a"), ["Main.qml:3"]);
}
