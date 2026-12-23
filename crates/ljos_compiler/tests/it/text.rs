//! QML a running program holds as text (`Qt.createQmlObject`), and the
//! `Qt` a module is given when its scripts ask for files by address.

use crate::oracle;

use ljos_compiler::{Project, Severity, compile_file, compile_text, compile_text_beside};
use oracle::Runtime;

fn project() -> Project<Runtime> {
    let mut project = Project::new(Runtime::new());
    project.add("Panel", "import QtQuick\nItem { property int n: 1 }\n");
    project.add("sub/Panel", "import QtQuick\nItem { property int n: 2 }\n");
    project.add("Main", "import QtQuick\nItem { Panel { } }\n");
    project
}

fn keys(project: &Project<Runtime>) -> Vec<String> {
    project.files().map(|k| k.to_string()).collect()
}

#[test]
fn a_text_sees_what_a_file_of_its_key_sees_and_leaves_the_project_as_it_was() {
    let mut project = project();
    let before = keys(&project);
    let here = compile_text(&mut project, "inline", "import QtQuick\nPanel { }\n")
        .expect("compiles")
        .file;
    let there = compile_text(&mut project, "sub/inline", "import QtQuick\nPanel { }\n")
        .expect("compiles")
        .file;
    assert_ne!(
        format!("{:?}", here.components),
        format!("{:?}", there.components),
        "each finds the Panel beside it"
    );
    assert_eq!(keys(&project), before);
}

#[test]
fn a_text_under_the_key_of_a_file_leaves_the_file() {
    let mut project = project();
    let main = project.source("Main").map(str::to_owned);
    compile_text(&mut project, "Main", "import QtQuick\nItem { }\n").expect("compiles");
    assert_eq!(project.source("Main").map(str::to_owned), main);
    let file = compile_file(&project, "Main").expect("compiles").file;
    assert_eq!(file.components[0].objects.len(), 2, "Main has its Panel");
}

#[test]
fn a_text_sees_the_files_beside_it_and_leaves_the_project_as_it_was() {
    let mut project = project();
    let before = keys(&project);
    let panel = project.source("Panel").map(str::to_owned);
    let beside = [
        (
            "plugins/Helper".to_owned(),
            "import QtQuick\nItem { property int n: 3 }\n".to_owned(),
        ),
        // Beside it, a file of a key the project has: the project's is
        // the one seen, and is left as it was.
        (
            "Panel".to_owned(),
            "import QtQuick\nItem { property int n: 4 }\n".to_owned(),
        ),
    ];
    let compiled = compile_text_beside(
        &mut project,
        "plugins/Plugin",
        "import QtQuick\nHelper { }\n",
        &beside,
    )
    .expect("compiles");
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics);
    // Without them, the plugin's own directory is not the project's.
    let alone = compile_text(
        &mut project,
        "plugins/Plugin",
        "import QtQuick\nHelper { }\n",
    )
    .expect("in part");
    assert!(alone.has_errors());
    assert_eq!(keys(&project), before);
    assert_eq!(project.source("Panel").map(str::to_owned), panel);
}

#[test]
fn a_file_named_with_its_extension_compiles_in_its_dialect_and_leaves_the_project_as_it_was() {
    let mut project = project();
    let before = keys(&project);
    let text = "import Ljos.Ui\nHelper { }\n";
    // Of a `.qml` and a `.ljos` file of one name beside it, one is added:
    // the project has no key twice to leave behind.
    let beside = [
        (
            "plugins/Helper.qml".to_owned(),
            "import QtQuick\nItem { property int n: 1 }\n".to_owned(),
        ),
        (
            "plugins/Helper.ljos".to_owned(),
            "import Ljos.Ui\nItem { property int n: match (1) { when 1: 2; default: 0 } }\n"
                .to_owned(),
        ),
    ];
    let ljos =
        compile_text_beside(&mut project, "plugins/Plugin.ljos", text, &beside).expect("compiles");
    assert!(!ljos.has_errors(), "{:?}", ljos.diagnostics);
    assert_eq!(ljos.file.dialect, ljos_ir::Dialect::Ljos);
    assert_eq!(keys(&project), before);
    // The same text as a `.qml` file is Ljós's API where Qt's tools read.
    let qml = match compile_text_beside(&mut project, "plugins/Plugin.qml", text, &beside) {
        Ok(compiled) => compiled.diagnostics,
        Err(diagnostics) => diagnostics,
    };
    assert!(
        qml.iter()
            .any(|d| d.code == ljos_compiler::Code::QmlLjosSyntax),
        "{qml:?}"
    );
    assert_eq!(keys(&project), before);
}

#[test]
fn a_text_under_the_key_of_a_file_a_selector_replaces_leaves_both() {
    let (one, two) = (
        "import QtQuick\nItem { property int n: 1 }\n",
        "import QtQuick\nItem { property int n: 2 }\n",
    );
    let mut project = Project::new(Runtime::new());
    project.set_controls_style(Some(ljos_front::project::ControlsStyle {
        name: "Material".to_owned(),
        fallback: None,
    }));
    project.add("Panel", one);
    project.add("+Material/Panel", two);
    assert_eq!(project.source("Panel"), Some(two));
    // The text is what compiles, not the variant in the file's place.
    let compiled = compile_text(&mut project, "Panel", "import QtQuick\nItem { Item { } }\n")
        .expect("compiles");
    assert_eq!(compiled.file.components[0].objects.len(), 2);
    assert_eq!(project.source("Panel"), Some(two));
    // The file the variant was in the place of is the file it was.
    project.remove("+Material/Panel");
    assert_eq!(project.source("Panel"), Some(one));
}

#[test]
fn a_text_that_does_not_parse_says_where() {
    let mut project = project();
    // A file with errors compiles in part, and so does a text.
    let compiled =
        compile_text(&mut project, "inline", "import QtQuick\nItem { ").expect("in part");
    assert!(compiled.has_errors());
    let error = compiled
        .diagnostics
        .iter()
        .find(|d| d.severity == Severity::Error)
        .expect("an error");
    assert_eq!(error.span.line, 2);
    assert_eq!(keys(&project).len(), 3);
}

#[test]
fn a_module_that_asks_for_files_by_address_has_a_qt_of_its_own() {
    let mut project = Project::new(Runtime::new());
    project.add(
        "Asks",
        "import QtQuick\nItem { function make() { return Qt.createComponent(\"Panel.qml\") } }\n",
    );
    project.add(
        "Plain",
        "import QtQuick\nItem { function quit() { Qt.quit() } }\n",
    );
    let asks = compile_file(&project, "Asks").expect("compiles").file;
    let source = &asks.js.source;
    assert!(
        source.contains("export function __ljos_at(url)"),
        "{source}"
    );
    let plain = compile_file(&project, "Plain").expect("compiles").file;
    let source = &plain.js.source;
    assert!(!source.contains("__ljos_at"), "{source}");
}

/// What a text brings beside it takes the place of an import that cannot be
/// read only while the text compiles: what is said of the project's own is
/// said afterwards too.
#[test]
fn a_text_with_files_beside_it_leaves_what_could_not_be_read_as_it_was() {
    let mut project = project();
    for path in ["calc.js", "calc.d.ts", "glow.wgsl"] {
        project.set_unread_import(path, Some("not UTF-8".to_owned()));
    }
    let beside = [
        (
            "calc.js".to_owned(),
            "function side() { return 1 }\n".to_owned(),
        ),
        (
            "glow.wgsl".to_owned(),
            "@fragment fn main() -> @location(0) vec4f { return vec4f(1.0); }\n".to_owned(),
        ),
    ];
    let text = "import QtQuick\nimport \"calc.js\" as Calc\nItem { width: Calc.side() }\n";
    let compiled = compile_text_beside(&mut project, "inline", text, &beside).expect("compiles");
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics);
    assert_eq!(project.script("calc.js"), None);
    assert_eq!(project.shader("glow.wgsl"), None);
    assert_eq!(
        project.unread_imports().collect::<Vec<_>>(),
        [
            ("calc.d.ts", "not UTF-8"),
            ("calc.js", "not UTF-8"),
            ("glow.wgsl", "not UTF-8"),
        ]
    );
}
