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
        "function a(it) { return it[key] }",
        "function a(it) { return Reflect.get(it, key) }",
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
    let read = "property string key: \"Panel 1\"; function a(it) { return it[key] }";
    assert!(named(read).is_empty());
}

/// The name may be any then, and no text of the file has to spell it.
#[test]
fn all_of_the_project_s_are_written_down_where_an_object_is_read_by_a_key() {
    let every = ["Panel", "Parts.Knob", "Row", "Theme"];
    for read in [
        "property var a: held[key]",
        "property var a: held?.[key]",
        "property var a: (held)[key]",
        "property var a: parent[key]",
        "property var a: kept[key]",
        "property var a: Reflect.get(held, key)",
        "function a() { return this[key] }",
        "function a() { return [key].map(k => this[k]) }",
        "property var a: function () { return this[key] }",
        "function a() { const { [key]: found } = held; return found }",
        "function a() { return held[key][key] }",
        "onKeptChanged: console.log(held[key])",
    ] {
        let body =
            format!("property string key; property Item kept; Item {{ id: held }}\n    {read}");
        assert_eq!(named(&body), every, "{read}");
    }
}

/// The names the file has in scope, which are a `qmldir`'s too.
#[test]
fn the_names_a_qmldir_lists_are_written_down_and_its_internal_ones_are_not() {
    let main = "import QtQuick\nimport \"parts\"\nimport Kit as K\n\
                Item { id: held; property string key; property var a: held[key] }\n";
    let mut project = Project::new(Runtime::new());
    for key in ["parts/Tag", "parts/Bare", "kit/Outer", "kit/Inner"] {
        project.add(key, PART);
    }
    project.add_qmldir("parts", "Badge 1.0 Tag.qml\ninternal Bare Bare.qml\n");
    project.add_qmldir(
        "kit",
        "module Kit\nOuter 1.0 Outer.qml\ninternal Inner Inner.qml\n",
    );
    project.add("Main", main);
    let file = compile_file(&project, "Main").expect("compiles").file;
    let names: Vec<String> = file.named.iter().map(|ty| ty.name.to_string()).collect();
    assert_eq!(names, ["Badge", "K.Outer", "Tag"]);
    assert_eq!(
        file.named[0].ty,
        TypeRef::Component {
            file: "parts/Tag".into(),
            inline: None
        }
    );
}

/// Nearly every key a script works out reads data, and a file that does
/// keeps no component for it.
#[test]
fn none_is_written_down_where_what_a_key_reads_is_not_known_to_be_an_object() {
    for read in [
        "property var a: map[key]",
        "property var a: rows[0][key]",
        "property var a: key[count]",
        "function a(held) { return held[key] }",
        "function a() { const held = map; return held[key] }",
        "function a() { held[key] = 1 }",
        "function a() { held[key]() }",
        // `this` is the script's own data, or nothing.
        "function a() { const data = { pick(k) { return this[k] } }; return data.pick(key) }",
        "property var a: ({ pick(k) { return this[k] } })",
        "onMapChanged: { const data = { pick: function (k) { return this[k] } }; data.pick(key) }",
        "property var a: held[0]",
        "signal asked(var held); onAsked: held => console.log(held[key])",
    ] {
        let body = format!(
            "property string key; property int count; property var map; property var rows; \
             Item {{ id: held }}\n    {read}"
        );
        assert!(named(&body).is_empty(), "{read}: {:?}", named(&body));
    }
}

#[test]
fn what_is_behind_an_import_is_written_down_where_a_key_reads_the_import() {
    for read in [
        "function a(it) { return it.Parts[key] }",
        "function a(it) { return it[\"Parts\"][key] }",
    ] {
        let body = format!("property string key; {read}");
        assert_eq!(named(&body), ["Parts.Knob"], "{read}");
    }
}

#[test]
fn a_module_of_the_project_s_is_written_down_by_its_names() {
    let mut project = Project::new(Runtime::new());
    project.add("Kit/Badge", PART);
    project.add(
        "Kit/Look",
        "pragma Singleton\nimport QtQuick\nQtObject {}\n",
    );
    project.add_qmldir(
        "Kit",
        "module Kit\nBadge 1.0 Badge.qml\nsingleton Look 1.0 Look.qml\n",
    );
    project.add(
        "Main",
        "import QtQuick\nimport Kit\nimport Kit as K\n\
         Item { id: root; property string key; property var a: root[key] }\n",
    );
    let file = compile_file(&project, "Main").expect("compiles").file;
    let named: Vec<_> = file.named.iter().map(|ty| ty.name.as_str()).collect();
    assert_eq!(named, ["Badge", "K.Badge", "K.Look", "Look"]);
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
