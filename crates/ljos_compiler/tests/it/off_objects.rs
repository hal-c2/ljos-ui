//! The types a script of a `.qml` file may read off an object by their
//! names ([`CompiledFile::named`]): which the compiler writes down.

use crate::oracle::Runtime;

use ljos_compiler::{Project, compile_file};
use ljos_ir::{CompiledFile, NamedTypeKind, TypeRef};

const PART: &str = "import QtQuick\nItem {}\n";

fn compile(main: &str, others: &[(&str, &str)]) -> CompiledFile {
    let mut project = Project::new(Runtime::new());
    for (key, text) in others {
        project.add(key, *text);
    }
    project.add("Main", main);
    compile_file(&project, "Main").expect("compiles").file
}

/// The names in the table of a file whose object has `body`, beside a
/// `Panel`, a singleton `Theme` and `parts/Knob`.
fn named(body: &str) -> Vec<String> {
    let main = format!(
        "import QtQuick\nimport \"parts\" as Parts\n\
         Item {{\n    component Row: Item {{}}\n    {body}\n}}\n"
    );
    let file = compile(
        &main,
        &[
            ("Panel", PART),
            ("parts/Knob", PART),
            (
                "Theme",
                "pragma Singleton\nimport QtQuick\nQtObject { property int base: 4 }\n",
            ),
        ],
    );
    file.named.iter().map(|ty| ty.name.to_string()).collect()
}

#[test]
fn a_component_is_written_down_where_a_script_reads_its_name() {
    for read in [
        "property var a: parent.Panel",
        "property var a: parent?.Panel",
        "property var a: parent[\"Panel\"]",
        "function a(it) { const { Panel } = it; return Panel }",
        "function a(it) { const { Panel: found } = it; return found }",
        "function a(it) { const { \"Panel\": found } = it; return found }",
        "function a(it) { const { [`Panel`]: found } = it; return found }",
        "function a(it) { let Panel; ({ Panel } = it); return Panel }",
        "function a(it) { let found; ({ Panel: found } = it); return found }",
    ] {
        assert_eq!(named(read), ["Panel"], "{read}");
    }
}

#[test]
fn a_text_is_a_name_where_a_script_reads_by_a_key() {
    let key = "property string key: \"Panel\"; ";
    for read in [
        "property var a: parent[key]",
        "property var a: Reflect.get(parent, key)",
        "function a(it) { const { [key]: found } = it; return found }",
    ] {
        assert_eq!(named(&format!("{key}{read}")), ["Panel"], "{read}");
    }
    // A key of an object the script makes, whichever way it is written.
    for made in [
        "Panel: 1",
        "\"Panel\": 1",
        "Panel() {}",
        "get Panel() { return 1 }",
    ] {
        let read = format!("function a(it) {{ for (const k in {{ {made} }}) return it[k] }}");
        assert_eq!(named(&read), ["Panel"], "{read}");
    }
    for read in ["property var a: key", "property var a: [1, 2][0]"] {
        assert!(named(&format!("{key}{read}")).is_empty(), "{read}");
    }
    // No name of a type, though one is in it.
    assert!(named("property string key: \"Panel 1\"; property var a: parent[key]").is_empty());
}

#[test]
fn what_is_not_in_scope_is_not_written_down() {
    for read in [
        // Qt 6.12.1: a file's own name is not in its scope.
        "property var a: parent.Main",
        "property var a: parent.Nope",
        "property var a: parent.panel",
        // Behind the name of an import.
        "property var a: parent.Knob",
        // Keys of a type.
        "property int a: Qt.Window",
    ] {
        assert!(named(read).is_empty(), "{read}: {:?}", named(read));
    }
}

#[test]
fn a_type_behind_an_import_is_written_down_with_its_name() {
    assert_eq!(named("property var a: parent.Parts.Knob"), ["Parts.Knob"]);
    assert_eq!(
        named("property var a: parent[\"Parts\"][\"Knob\"]"),
        ["Parts.Knob"]
    );
}

#[test]
fn the_table_says_what_each_name_is_and_is_sorted() {
    let file = compile(
        "import QtQuick\nItem {\n    component Row: Item {}\n    \
         property var a: [parent.Theme, parent.Row, parent.Panel]\n}\n",
        &[
            ("Panel", PART),
            ("Theme", "pragma Singleton\nimport QtQuick\nQtObject {}\n"),
        ],
    );
    let named: Vec<_> = file
        .named
        .iter()
        .map(|ty| (ty.name.as_str(), ty.kind))
        .collect();
    assert_eq!(
        named,
        [
            ("Panel", NamedTypeKind::Type),
            ("Row", NamedTypeKind::Type),
            ("Theme", NamedTypeKind::Singleton),
        ]
    );
    // The inline component of the file.
    assert!(
        matches!(&file.named[1].ty, TypeRef::Component { file, inline: Some(_) } if file == "Main"),
        "{:?}",
        file.named[1]
    );
    assert_eq!(
        file.named_type("Theme").map(|ty| ty.kind),
        Some(NamedTypeKind::Singleton)
    );
    assert!(file.named_type("Item").is_none());
}

#[test]
fn a_script_reads_with_the_names_of_the_file_that_imports_it() {
    let read = |script: &str| {
        let mut project = Project::new(Runtime::new());
        project.add("Panel", PART);
        project.add_script("read.js", script);
        project.add(
            "Main",
            "import QtQuick\nimport \"read.js\" as Read\n\
             Item { property var a: Read.of(this) }\n",
        );
        let file = compile_file(&project, "Main").expect("compiles").file;
        file.named.len()
    };
    let of = "function of(it) { return it.Panel }\n";
    assert_eq!(read(of), 1);
    // A library has nothing of a file's.
    assert_eq!(read(&format!(".pragma library\n{of}")), 0);
}
