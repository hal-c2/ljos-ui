//! `LjosFrontEnd` against fixture QML files and throwaway projects. They hold
//! of a build with a table of Qt's types and of one with Ljós's own
//! description of its types alone; the few that are about one of the two say
//! which.

use std::path::{Path, PathBuf};

use ljos_mcp_author::{Diagnostic, FrontEnd, LjosFrontEnd, Resolution, Severity};
use ljos_mcp_core::{ErrorCode, SurfaceError};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn run(root: &Path, files: &[&str], lint: bool) -> Vec<Diagnostic> {
    let front = LjosFrontEnd::new(root);
    let files: Vec<PathBuf> = files.iter().map(|f| root.join(f)).collect();
    let result = if lint {
        front.lint(&files)
    } else {
        front.check(&files)
    };
    result.expect("the analysis itself does not fail")
}

fn check(file: &str) -> Vec<Diagnostic> {
    run(&fixtures(), &[file], false)
}

fn lint(file: &str) -> Vec<Diagnostic> {
    run(&fixtures(), &[file], true)
}

/// `line:column code` of each diagnostic, for compact assertions.
fn brief(diagnostics: &[Diagnostic]) -> Vec<String> {
    diagnostics
        .iter()
        .map(|d| format!("{}:{} {}", d.line, d.column, d.code))
        .collect()
}

fn with_code<'d>(diagnostics: &'d [Diagnostic], code: &str) -> Vec<&'d Diagnostic> {
    diagnostics.iter().filter(|d| d.code == code).collect()
}

/// A project of `files` (path, text) in a temp dir.
fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

// --- check ---------------------------------------------------------------

#[test]
fn clean_file_has_no_diagnostics_in_check_and_lint() {
    assert_eq!(brief(&check("clean.qml")), Vec::<String>::new());
    assert_eq!(brief(&lint("clean.qml")), Vec::<String>::new());
}

#[test]
fn syntax_error_is_reported_with_position_and_stops_the_analysis() {
    let diagnostics = check("syntax_error.qml");
    assert_eq!(diagnostics.len(), 1);
    let syntax = with_code(&diagnostics, "syntax");
    assert_eq!(syntax.len(), 1, "{diagnostics:?}");
    assert_eq!((syntax[0].line, syntax[0].column), (9, 1));
    assert_eq!(syntax[0].severity, Severity::Error);
    assert!(syntax[0].file.ends_with("syntax_error.qml"));
}

#[test]
fn unknown_type_is_an_error_with_a_suggestion() {
    let diagnostics = check("unknown_type.qml");
    assert_eq!(brief(&diagnostics), ["4:5 unknown-type"]);
    assert_eq!(diagnostics[0].severity, Severity::Error);
    assert!(
        diagnostics[0].message.contains("`Rectangle`"),
        "{:?}",
        diagnostics[0]
    );
}

#[test]
fn unknown_properties_signals_and_attached_members_are_found() {
    let diagnostics = check("unknown_property.qml");
    assert_eq!(
        brief(&diagnostics),
        [
            "5:5 unknown-property",
            "7:5 unknown-property",
            "8:5 unknown-signal",
            "9:5 unknown-property",
            "11:9 unknown-property",
        ]
    );
    assert!(diagnostics[0].message.contains("did you mean `color`"));
    assert!(diagnostics[1].message.contains("did you mean `fill`"));
    assert!(diagnostics[3].message.contains("Layout"));
    // Errors where Qt's table describes the types, as Qt fails to load
    // the file; read against Ljós's own table, which may lack what Qt
    // has, warnings, as the compiler's are.
    let severity = if qt_types::has_qt_table() {
        Severity::Error
    } else {
        Severity::Warning
    };
    assert!(diagnostics.iter().all(|d| d.severity == severity));
}

#[test]
fn a_misspelt_property_a_component_declares_is_suggested() {
    let dir = project(&[
        (
            "Gauge.qml",
            "import QtQuick\nRectangle {\n    property real level\n}\n",
        ),
        (
            "Main.qml",
            "import QtQuick\nItem {\n    property int count\n    Gauge { levl: 0.5 }\n    cont: 1\n}\n",
        ),
    ]);
    let diagnostics = run(dir.path(), &["Main.qml"], false);
    assert_eq!(
        brief(&diagnostics),
        ["4:13 unknown-property", "5:5 unknown-property"]
    );
    assert!(
        diagnostics[0].message.contains("did you mean `level`"),
        "{:?}",
        diagnostics[0]
    );
    assert!(
        diagnostics[1].message.contains("did you mean `count`"),
        "{:?}",
        diagnostics[1]
    );
}

#[test]
fn check_leaves_lint_rules_to_lint() {
    assert_eq!(brief(&check("a11y.qml")), Vec::<String>::new());
    assert_eq!(brief(&check("i18n.qml")), Vec::<String>::new());
}

#[test]
fn siblings_are_types_and_undeclared_names_are_warnings() {
    let root = fixtures().join("app");
    let diagnostics = run(&root, &["Main.qml"], false);
    assert_eq!(
        brief(&diagnostics),
        [
            "14:9 unknown-property",
            "15:9 unknown-signal",
            "18:15 unresolved-name"
        ],
        "{diagnostics:?}"
    );
    let unresolved = with_code(&diagnostics, "unresolved-name")[0];
    assert_eq!(unresolved.severity, Severity::Warning);
    assert!(unresolved.message.contains("`missingName`"));
}

#[test]
fn a_name_another_component_provides_is_not_unresolved() {
    // `gadgetScale` is declared by Provider, which makes a Gizmo.
    let root = fixtures().join("app");
    assert_eq!(
        brief(&run(&root, &["Gizmo.qml"], false)),
        Vec::<String>::new()
    );
}

#[test]
fn duplicate_ids_and_dangling_aliases_are_errors() {
    let dir = project(&[(
        "Dup.qml",
        "import QtQuick\nItem {\n  id: a\n  Rectangle { id: a }\n  property alias x: missing.width\n}\n",
    )]);
    let diagnostics = run(dir.path(), &["Dup.qml"], false);
    let codes: Vec<&str> = diagnostics.iter().map(|d| d.code.as_str()).collect();
    assert!(codes.contains(&"duplicate-id"), "{diagnostics:?}");
    assert!(codes.contains(&"unknown-alias-target"), "{diagnostics:?}");
}

#[test]
fn unknown_module_is_a_warning_and_holds_back_type_errors() {
    let dir = project(&[(
        "Main.qml",
        "import QtQuick\nimport Vendor.Widgets\nItem {\n  Gadget { sparkle: 1; onFizzed: x }\n}\n",
    )]);
    let diagnostics = run(dir.path(), &["Main.qml"], false);
    assert_eq!(
        brief(&diagnostics),
        ["2:1 unknown-module"],
        "{diagnostics:?}"
    );
    assert_eq!(diagnostics[0].severity, Severity::Warning);
}

#[test]
fn a_type_some_cpp_registers_is_not_unknown() {
    let dir = project(&[
        (
            "Main.qml",
            "import QtQuick\nItem { Backend { } Missing { } }\n",
        ),
        (
            "backend.h",
            "class Backend : public QObject { Q_OBJECT QML_ELEMENT };\n",
        ),
    ]);
    let diagnostics = run(dir.path(), &["Main.qml"], false);
    assert_eq!(
        brief(&diagnostics),
        ["2:20 unknown-type"],
        "{diagnostics:?}"
    );
    assert!(diagnostics[0].message.contains("`Missing`"));
}

#[test]
fn types_of_a_module_the_project_describes_resolve_through_its_qmldir() {
    let dir = project(&[
        ("lib/qmldir", "module Lib\nBadge 1.0 Badge.qml\n"),
        (
            "lib/Badge.qml",
            "import QtQuick\nRectangle { property int n: 0 }\n",
        ),
        (
            "Main.qml",
            "import QtQuick\nimport Lib\nItem { Badge { n: 2 } }\n",
        ),
    ]);
    assert_eq!(
        brief(&run(dir.path(), &["Main.qml"], false)),
        Vec::<String>::new()
    );
}

/// A script a `qmldir` lists is the project's by the name it is listed
/// under, for a module and for a directory imported by its path: a `.ljos`
/// file that reads JavaScript's `Map` is told of it.
#[test]
fn a_script_a_qmldir_lists_is_known_by_its_name() {
    let script = "function road() { return 1 }\n";
    for (qmldir, import) in [
        ("module Lib\nMap 1.0 map.js\n", "import Lib"),
        ("Map 1.0 map.js\n", "import \"Lib\""),
    ] {
        let main =
            format!("import Ljos.Ui\n{import}\nItem {{ property bool a: Map.name === \"\" }}\n");
        let codes = |files: &[(&str, &str)]| {
            let dir = project(files);
            let diagnostics = run(dir.path(), &["Main.ljos"], false);
            with_code(&diagnostics, "global-shadow").len()
        };
        let listed = [
            ("Lib/qmldir", qmldir),
            ("Lib/map.js", script),
            ("Main.ljos", main.as_str()),
        ];
        assert_eq!(codes(&listed), 1, "{import}");
        let other = qmldir.replace("Map", "Plan");
        let unlisted = [("Lib/qmldir", other.as_str()), listed[1], listed[2]];
        assert_eq!(codes(&unlisted), 0, "{import}");
    }
}

#[test]
fn types_a_directory_s_qmldir_lists_resolve_and_its_internal_ones_do_not() {
    let dir = project(&[
        (
            "parts/qmldir",
            "Badge 1.0 Tag.qml\nFar 1.0 ../other/Thing.qml\ninternal Bare Bare.qml\n",
        ),
        (
            "parts/Tag.qml",
            "import QtQuick\nRectangle { property int n: 0; Bare {} }\n",
        ),
        ("parts/Bare.qml", "import QtQuick\nItem {}\n"),
        (
            "other/Thing.qml",
            "import QtQuick\nItem { property int m: 0 }\n",
        ),
        (
            "Main.qml",
            "import QtQuick\nimport \"parts\"\nItem { Badge { n: 2 } Far { m: 1 } }\n",
        ),
        (
            "Asks.qml",
            "import QtQuick\nimport \"parts\"\nItem { Bare {} }\n",
        ),
    ]);
    let files = ["Main.qml", "parts/Tag.qml"];
    let told = run(dir.path(), &files, false);
    assert_eq!(brief(&told), Vec::<String>::new());
    let told = run(dir.path(), &["Asks.qml"], false);
    assert_eq!(brief(&told), ["3:8 unknown-type"], "{told:?}");
}

#[test]
fn unreadable_file_is_an_io_diagnostic() {
    let dir = project(&[]);
    let diagnostics = run(dir.path(), &["Nope.qml"], false);
    let io = with_code(&diagnostics, "io");
    assert_eq!(io.len(), 1, "{diagnostics:?}");
    assert_eq!(io[0].severity, Severity::Error);
}

#[test]
fn several_files_are_reported_in_the_order_given() {
    let diagnostics = run(
        &fixtures(),
        &["unknown_type.qml", "syntax_error.qml", "clean.qml"],
        false,
    );
    let files: Vec<&str> = diagnostics
        .iter()
        .map(|d| d.file.rsplit('/').next().unwrap())
        .collect();
    assert_eq!(files, ["unknown_type.qml", "syntax_error.qml"]);
}

/// A build without a table of Qt's types cannot tell a misspelt name from a
/// type of Qt's that Ljós lacks, and says so; a build with one can, and has
/// nothing to add.
#[test]
fn an_unknown_type_says_what_a_build_without_qt_s_table_cannot_know() {
    let dir = project(&[("Main.qml", "import QtQuick\nItem { Sparkle {} }\n")]);
    let diagnostics = run(dir.path(), &["Main.qml"], false);
    assert_eq!(brief(&diagnostics), ["2:8 unknown-type"]);
    assert_eq!(
        diagnostics[0].message.contains(qt_types::WITHOUT_QT_TABLE),
        !qt_types::has_qt_table(),
        "{:?}",
        diagnostics[0]
    );
}

// --- lint ----------------------------------------------------------------

#[test]
fn lint_includes_everything_check_reports() {
    let checked = check("unknown_property.qml");
    let linted = lint("unknown_property.qml");
    for d in &checked {
        assert!(linted.contains(d), "{d:?} missing from lint");
    }
}

#[test]
fn a11y_unnamed_interactive_covers_mouse_areas_and_tap_handlers() {
    let diagnostics = lint("a11y.qml");
    let hits = with_code(&diagnostics, "a11y-unnamed-interactive");
    // The MouseArea with a handler and no name; not the one under a named
    // parent, not the one without a handler; the TapHandler in a plain Item.
    assert_eq!(
        hits.iter().map(|d| (d.line, d.column)).collect::<Vec<_>>(),
        [(6, 5), (24, 9)]
    );
    assert!(hits.iter().all(|d| d.severity == Severity::Error));
}

#[test]
fn a11y_unnamed_icon_button_needs_an_icon_and_no_label() {
    let diagnostics = lint("a11y.qml");
    let hits = with_code(&diagnostics, "a11y-unnamed-icon-button");
    // The ToolButton with only an icon; not the named one, not the one with text.
    assert_eq!(
        hits.iter().map(|d| (d.line, d.column)).collect::<Vec<_>>(),
        [(29, 5)]
    );
}

#[test]
fn a11y_unnamed_image_accepts_ignored_and_named() {
    let diagnostics = lint("a11y.qml");
    let hits = with_code(&diagnostics, "a11y-unnamed-image");
    assert_eq!(
        hits.iter().map(|d| (d.line, d.column)).collect::<Vec<_>>(),
        [(43, 5)]
    );
}

#[test]
fn i18n_untranslated_string_is_a_hint_on_visible_text_only() {
    let diagnostics = lint("i18n.qml");
    let hits = with_code(&diagnostics, "i18n-untranslated-string");
    // "Hello", the placeholder, and the three tooltip/accessibility texts;
    // not qsTr, not "123", not a TextField's typed text, not a ListElement.
    assert_eq!(
        hits.iter().map(|d| (d.line, d.column)).collect::<Vec<_>>(),
        [(8, 9), (21, 9), (27, 9), (28, 9), (29, 9)]
    );
    assert!(hits.iter().all(|d| d.severity == Severity::Hint));
}

#[test]
fn i18n_qstr_non_literal_is_a_warning() {
    let diagnostics = lint("i18n.qml");
    let hits = with_code(&diagnostics, "i18n-qstr-non-literal");
    assert_eq!(hits.len(), 1, "{diagnostics:?}");
    assert_eq!((hits[0].line, hits[0].column), (17, 15));
    assert_eq!(hits[0].severity, Severity::Warning);
}

#[test]
fn a_component_built_on_a_button_is_not_judged_by_its_own_use_site() {
    // `Fancy` may give its base a text; the use site cannot tell.
    let dir = project(&[
        (
            "Fancy.qml",
            "import QtQuick.Controls\nButton { text: qsTr(\"Go\") }\n",
        ),
        (
            "Main.qml",
            "import QtQuick\nItem { Fancy { icon.source: \"a.svg\" } }\n",
        ),
    ]);
    let diagnostics = run(dir.path(), &["Main.qml"], true);
    assert!(with_code(&diagnostics, "a11y-unnamed-icon-button").is_empty());
}

// --- type_lookup ---------------------------------------------------------

fn lookup(module: &str, name: &str) -> Result<ljos_mcp_author::TypeInfo, SurfaceError> {
    LjosFrontEnd::new(fixtures()).type_lookup(module, name)
}

#[test]
fn type_lookup_describes_a_type_with_its_chain() {
    let info = lookup("QtQuick", "Rectangle").unwrap();
    assert_eq!(info.name, "Rectangle");
    assert_eq!(info.base_chain.first().map(String::as_str), Some("Item"));
    assert!(
        info.properties.contains(&"color: color".to_owned()),
        "{:?}",
        info.properties
    );
    assert_eq!(info.default_property.as_deref(), Some("data"));

    let area = lookup("QtQuick", "MouseArea").unwrap();
    assert!(
        area.signals.iter().any(|s| s.starts_with("clicked(")),
        "{:?}",
        area.signals
    );

    let text = lookup("QtQuick", "Text").unwrap();
    assert!(
        text.enums.iter().any(|e| e.starts_with("HAlignment")),
        "{:?}",
        text.enums
    );
}

/// No module exports either type, so Ljós's table calls each by its class
/// (`QtQuick.PinchEvent`); a handler's author knows it by its name alone.
/// Qt's table describes neither.
#[test]
fn type_lookup_names_what_a_signal_hands_as_a_script_does() {
    if qt_types::has_qt_table() {
        return;
    }
    let signal = |name: &str, signal: &str| {
        let info = lookup("QtQuick", name).unwrap();
        let found = info.signals.iter().find(|s| s.starts_with(signal)).cloned();
        found.unwrap_or_else(|| panic!("{name}: {:?}", info.signals))
    };
    assert_eq!(
        signal("PinchArea", "pinchStarted("),
        "pinchStarted(pinch: PinchEvent)"
    );
    assert_eq!(
        signal("Text", "lineLaidOut("),
        "lineLaidOut(line: TextLine)"
    );
}

/// No type of the chain lists them, so an answer without them reads as if
/// `destroy` were a misspelt name.
#[test]
fn type_lookup_lists_the_methods_every_object_has() {
    let item = lookup("QtQuick", "Item").unwrap();
    assert_eq!(item.object_methods[0], "destroy");
    assert!(item.object_methods.iter().any(|m| m == "toString"));
    assert!(!item.methods.iter().any(|m| m == "destroy"), "{item:?}");

    let font = lookup("QtQuick", "font").unwrap();
    assert!(!font.object_methods.iter().any(|m| m == "destroy"));
    assert!(font.object_methods.iter().any(|m| m == "toString"));
}

#[test]
fn type_lookup_reports_attached_types() {
    let layout = lookup("QtQuick.Layouts", "Layout").unwrap();
    assert!(layout.attached.is_some(), "{layout:?}");
}

#[test]
fn type_lookup_unknown_type_suggests_names() {
    let err = lookup("QtQuick", "Rectangel").unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
    let details = err.details.unwrap().to_string();
    assert!(details.contains("Rectangle"), "{details}");
}

#[test]
fn type_lookup_unknown_module_is_not_found() {
    let err = lookup("QtQuik", "Item").unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
    assert!(err.details.unwrap().to_string().contains("QtQuick"));
}

/// The answer is "not found" in either build, never "unavailable": a build
/// always has a table. Without Qt's the message says what it cannot know.
#[test]
fn a_type_that_is_not_found_says_what_a_build_without_qt_s_table_cannot_know() {
    let err = lookup("QtQuick", "Sparkle").unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
    assert_eq!(
        err.message.contains(qt_types::WITHOUT_QT_TABLE),
        !qt_types::has_qt_table(),
        "{}",
        err.message
    );
}

#[test]
fn module_types_lists_the_types_of_a_module_sorted() {
    let front = LjosFrontEnd::new(fixtures());
    let info = front.module_types("QtQuick").unwrap();
    assert_eq!(info.module, "QtQuick");
    for name in ["Item", "Rectangle", "MouseArea"] {
        assert!(info.types.iter().any(|t| t == name), "{name}");
    }
    let mut sorted = info.types.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(info.types, sorted);
    // Every one of them can be looked up.
    assert!(front.type_lookup("QtQuick", "Item").is_ok());
}

#[test]
fn module_types_of_an_unknown_module_suggests_modules() {
    let err = LjosFrontEnd::new(fixtures())
        .module_types("QtQuik.Controls")
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
    let details = err.details.unwrap().to_string();
    assert!(details.contains("QtQuick.Controls"), "{details}");
    // The suggestions come from the table, not from a fixed list: a module
    // the old list lacked is found.
    let err = LjosFrontEnd::new(fixtures())
        .type_lookup("Qt.labs.sharedimag", "Item")
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
}

#[test]
fn a_module_that_is_not_found_says_what_a_build_without_qt_s_table_cannot_know() {
    let err = LjosFrontEnd::new(fixtures())
        .module_types("QtSparkle")
        .unwrap_err();
    assert_eq!(err.code, ErrorCode::NotFound);
    assert_eq!(
        err.message.contains(qt_types::WITHOUT_QT_TABLE),
        !qt_types::has_qt_table(),
        "{}",
        err.message
    );
}

/// The modules Ljós implements are in the table of either build. (Not
/// `QtQuick.Controls`: to Qt its types are the style's, which come with it.)
#[test]
fn the_modules_ljos_implements_are_listed_in_either_build() {
    let front = LjosFrontEnd::new(fixtures());
    for module in ["QtQml", "QtQuick", "QtQuick.Layouts", "QtTest", "Ljos"] {
        let info = front.module_types(module).unwrap();
        assert!(!info.types.is_empty(), "{module}");
    }
}

// --- what is definitely missing and what is not --------------------------

#[test]
fn a_name_missing_from_a_component_that_did_not_parse_whole_is_not_reported() {
    let dir = project(&[
        // Whole: a typo on it is an error.
        ("Whole.qml", "import QtQuick\nItem { property int size }\n"),
        // Not whole: the part that did not parse may declare `more`.
        (
            "Part.qml",
            "import QtQuick\nItem {\n    property int size\n    property int = \n    property int more\n}\n",
        ),
        (
            "Main.qml",
            "import QtQuick\nItem {\n    Whole { sise: 1; onNope: 1 }\n    Part { more: 1; sise: 1; onNope: 1 }\n}\n",
        ),
    ]);
    let diagnostics = run(dir.path(), &["Main.qml"], false);
    let lines: Vec<u32> = diagnostics
        .iter()
        .filter(|d| d.code.starts_with("unknown-"))
        .map(|d| d.line)
        .collect();
    // Line 3 (Whole): both the property and the handler. Line 4 (Part): none.
    assert_eq!(lines, [3, 3], "{diagnostics:#?}");
    // The file that did not parse still says why, in its own check.
    let own = run(dir.path(), &["Part.qml"], false);
    assert!(own.iter().any(|d| d.code == "syntax"), "{own:#?}");
}

#[test]
fn a_type_whose_members_qt_does_not_list_gets_no_unknown_property() {
    let dir = project(&[(
        "Main.qml",
        "import QtQuick\nItem {\n    Loader { anything: 1 }\n    ListModel { ListElement { anything: 1 } }\n}\n",
    )]);
    let diagnostics = run(dir.path(), &["Main.qml"], false);
    // `Loader` is an ordinary type, so its typo is reported; what a row of
    // a model has is the row's to say.
    let lines: Vec<u32> = diagnostics
        .iter()
        .filter(|d| d.code == "unknown-property")
        .map(|d| d.line)
        .collect();
    assert_eq!(lines, [3], "{diagnostics:#?}");
}

// --- the whole corpus ----------------------------------------------------

fn qml_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            qml_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "qml") {
            out.push(path);
        }
    }
}

/// `cargo test --release -p ljos_mcp_author --test it -- front:: --ignored --nocapture`
///
/// Qt's own documentation and examples are valid QML, so almost everything
/// reported is a false positive or a project that cannot be seen whole.
#[test]
#[ignore = "reads corpus/qtdoc; run in release for the timing"]
fn check_over_the_qtdoc_corpus_is_quick_and_quiet() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/qtdoc")
        .canonicalize()
        .expect("corpus/qtdoc (git submodule update --init --checkout)");
    let mut files = Vec::new();
    qml_files(&root, &mut files);
    files.sort();
    let started = std::time::Instant::now();
    let diagnostics = LjosFrontEnd::new(&root).check(&files).unwrap();
    let elapsed = started.elapsed();
    let mut by_code = std::collections::BTreeMap::<&str, usize>::new();
    for d in &diagnostics {
        *by_code.entry(d.code.as_str()).or_default() += 1;
    }
    eprintln!("{} files in {elapsed:?}: {by_code:?}", files.len());
    assert!(files.len() > 400);
    assert!(elapsed.as_secs() < 10, "{elapsed:?}");
    // What Qt ships must not be called wrong: no property, signal or name error.
    for code in [
        "unknown-property",
        "unknown-signal",
        "unresolved-name",
        "syntax",
    ] {
        assert_eq!(by_code.get(code), None, "{code}: {diagnostics:#?}");
    }
}

// --- through the protocol ------------------------------------------------

#[tokio::test]
async fn tools_and_type_resource_are_served_by_the_real_front_end() {
    use std::sync::Arc;

    use ljos_mcp_author::{AuthorServer, Project};
    use ljos_mcp_core::{CapSet, glue::RmcpServer};
    use rmcp::{
        ServiceExt,
        model::{CallToolRequestParams, ReadResourceRequestParams, ResourceContents},
    };
    use serde_json::{Value, json};

    let dir = project(&[("Main.qml", "import QtQuick\nItem { Rectngle {} }\n")]);
    let root = dir.path().canonicalize().unwrap();
    let front = LjosFrontEnd::new(&root);
    let server = AuthorServer::new(Project::open(&root).unwrap(), Arc::new(front));
    let (client_io, server_io) = tokio::io::duplex(256 * 1024);
    tokio::spawn(async move {
        let _ = RmcpServer::new(Arc::new(server), CapSet::EMPTY)
            .serve(server_io)
            .await;
    });
    let client = ().serve(client_io).await.expect("handshake");

    let args = json!({ "paths": ["Main.qml"] })
        .as_object()
        .cloned()
        .unwrap();
    let result = client
        .call_tool(CallToolRequestParams::new("qml_check").with_arguments(args))
        .await
        .unwrap();
    let body: Value = result.structured_content.expect("structured content");
    let first = &body["diagnostics"][0];
    assert_eq!(first["code"], "unknown-type", "{body}");
    assert_eq!(first["file"], "Main.qml");
    assert_eq!(
        (first["line"].as_u64(), first["column"].as_u64()),
        (Some(2), Some(8))
    );

    let res = client
        .read_resource(ReadResourceRequestParams::new(
            "ljos://types/QtQuick/Rectangle",
        ))
        .await
        .unwrap();
    let ResourceContents::TextResourceContents { text, .. } = &res.contents[0] else {
        panic!("expected text");
    };
    let info: Value = serde_json::from_str(text).unwrap();
    assert_eq!(info["name"], "Rectangle");
}

// --- with the compiler ---------------------------------------------------

/// `qml_check` reports what `ljos check` does: what only compiling finds,
/// such as a value a property cannot hold, comes with the front end's, with
/// the compiler's code for its kind.
#[test]
fn what_only_the_compiler_finds_is_reported_with_its_place_and_code() {
    let dir = project(&[(
        "Main.qml",
        "import QtQuick\nItem {\n    Text { horizontalAlignment: \"left\" }\n    height: \"tall\"\n}\n",
    )]);
    let diagnostics = run(dir.path(), &["Main.qml"], false);
    assert_eq!(
        brief(&diagnostics),
        ["3:33 invalid-assignment", "4:13 invalid-assignment"],
        "{diagnostics:?}"
    );
    assert_eq!(diagnostics[0].severity, Severity::Error);
    assert_eq!(
        diagnostics[0].message,
        "Invalid property assignment: unknown enumeration"
    );
    assert_eq!(
        diagnostics[1].message,
        "Invalid property assignment: number expected"
    );
}

/// Where the compiler says what the front end says, at one place, the front
/// end's finding, with its code, is the one reported.
#[test]
fn what_the_front_end_and_the_compiler_both_find_is_reported_once() {
    let dir = project(&[(
        "Main.qml",
        "import QtQuick\nItem {\n    id: a\n    widht: 1\n    Rectanglez { }\n    Item { id: a }\n    property alias al: missing.width\n}\n",
    )]);
    let diagnostics = run(dir.path(), &["Main.qml"], false);
    assert_eq!(
        brief(&diagnostics),
        [
            "4:5 unknown-property",
            "5:5 unknown-type",
            "6:5 duplicate-id",
            "7:5 unknown-alias-target"
        ],
        "{diagnostics:?}"
    );
}

/// A module the front end does not know may provide any name, so what the
/// compiler says of a file importing one is held back as the front end's is.
#[test]
fn a_file_importing_an_unknown_module_has_only_the_front_end_s_findings() {
    let dir = project(&[(
        "Main.qml",
        "import QtQuick\nimport Vendor.Widgets\nItem {\n  property int mode: Gadget.Bright\n  Gadget { }\n}\n",
    )]);
    let diagnostics = run(dir.path(), &["Main.qml"], false);
    assert_eq!(
        brief(&diagnostics),
        ["2:1 unknown-module"],
        "{diagnostics:?}"
    );
}

#[test]
fn a_type_given_as_a_component_is_a_use_of_it() {
    // In Ljos.Ui, `component: Rectangle` is a `Rectangle` with nothing in
    // it, as the compiler reads it.
    let dir = project(&[(
        "Main.ljos",
        "import Ljos.Ui\nItem {\n    Loader { component: Rectangle }\n}\n",
    )]);
    let usage = LjosFrontEnd::new(dir.path()).api_uses();
    let types: Vec<&str> = usage
        .uses
        .iter()
        .filter(|u| u.member.is_none())
        .map(|u| u.type_name.as_str())
        .collect();
    assert_eq!(types, ["Item", "Loader", "Rectangle"], "{usage:?}");
}

/// The types `names` of `App.Gauges`, which the program registers.
fn gauges(names: &[&str]) -> Vec<(String, String)> {
    names
        .iter()
        .map(|&name| ("App.Gauges".to_owned(), name.to_owned()))
        .collect()
}

/// `Module:Type` and `Module:Type.member` of each use in `Main.qml`, with a
/// `?` before one the front end could not place.
fn uses(
    files: &[(&str, &str)],
    types: &[(String, String)],
    import_path: &[PathBuf],
) -> Vec<String> {
    let dir = project(files);
    let usage = LjosFrontEnd::new(dir.path())
        .with_types(types.iter().cloned())
        .with_import_path(import_path.iter().cloned())
        .api_uses();
    usage
        .uses
        .iter()
        .filter(|used| used.file == "Main.qml")
        .map(|used| {
            let unsure = match used.resolution {
                Resolution::Resolved => "",
                Resolution::Unresolved(_) => "?",
            };
            let member = used
                .member
                .as_ref()
                .map_or_else(String::new, |member| format!(".{member}"));
            format!("{unsure}{}:{}{member}", used.module, used.type_name)
        })
        .collect()
}

#[test]
fn a_type_the_program_registers_is_a_use_of_nothing() {
    let main = "import QtQuick\nimport App.Gauges\nimport QtWebEngine\n\
        Item {\n    Gauge { value: 3; onTapped: value = 0 }\n    Gauge.level: 2\n}\n";
    assert_eq!(
        uses(&[("Main.qml", main)], &gauges(&["Gauge"]), &[]),
        ["QtQuick:Item"]
    );
    // Nor is what is built on it, but for the name it has not. Whose that is
    // only Qt's table can say: without it `QtQuick` may have more.
    let needle = if qt_types::has_qt_table() {
        "?:Needle"
    } else {
        "QtQuick:Needle"
    };
    let built =
        "import QtQuick\nimport App.Gauges\nItem {\n    Dial { value: 3 }\n    Needle { }\n}\n";
    assert_eq!(
        uses(
            &[
                ("Main.qml", built),
                ("Dial.qml", "import App.Gauges\nGauge { }\n")
            ],
            &gauges(&["Gauge"]),
            &[]
        ),
        ["QtQuick:Item", needle]
    );
}

/// Of the imports that have a type themselves the last is the one meant.
#[test]
fn a_described_type_is_the_program_s_only_where_the_file_means_it() {
    let types = gauges(&["Rectangle"]);
    let after = "import QtQuick\nimport App.Gauges\nRectangle { }\n";
    assert!(uses(&[("Main.qml", after)], &types, &[]).is_empty());
    let before = "import App.Gauges\nimport QtQuick\nRectangle { }\n";
    assert_eq!(
        uses(&[("Main.qml", before)], &types, &[]),
        ["QtQuick:Rectangle"]
    );
    let qualified = "import App.Gauges as G\nimport QtQuick\nG.Rectangle { Rectangle { } }\n";
    assert_eq!(
        uses(&[("Main.qml", qualified)], &types, &[]),
        ["QtQuick:Rectangle"]
    );
}

/// An import that has the type itself is the one meant, before one that only
/// brings it, wherever the two are written.
#[test]
fn a_type_is_a_use_of_the_import_that_has_it_itself() {
    let basic = "QtQuick.Controls.Basic";
    for (first, second, name, module) in [
        ("QtQml", "QtQuick", "Timer", "QtQml"),
        ("QtQuick", "QtQml", "Timer", "QtQml"),
        (basic, "QtQuick.Controls", "Button", basic),
        ("QtQuick", "QtQuick.Controls", "Button", "QtQuick.Controls"),
    ] {
        let main = format!("import {first}\nimport {second}\n{name} {{ }}\n");
        assert_eq!(
            uses(&[("Main.qml", &main)], &[], &[]),
            [format!("{module}:{name}")],
            "{main}"
        );
        let main = format!("import {first} as T\nimport {second} as T\nT.{name} {{ }}\n");
        assert_eq!(
            uses(&[("Main.qml", &main)], &[], &[]),
            [format!("{module}:{name}")],
            "{main}"
        );
    }
}

/// What stands in for a type is an `Item`; the file named the type.
#[test]
fn a_type_that_stands_in_is_a_use_of_its_own_module() {
    let main = "import QtQuick\nimport QtWebEngine\nItem {\n    WebEngineView { }\n}\n";
    assert_eq!(
        uses(&[("Main.qml", main)], &[], &[]),
        ["QtQuick:Item", "QtWebEngine:WebEngineView"]
    );
}

/// `App.Gauges` may have the name as well as `QtWebEngine`, unless a table
/// says what the second has.
#[test]
fn a_name_of_one_of_two_modules_no_table_describes_is_not_placed() {
    let main = "import QtQuick\nimport App.Gauges\nimport QtWebEngine\nItem {\n    Gauge { value: 3 }\n}\n";
    let found = uses(&[("Main.qml", main)], &[], &[]);
    let gauge = if qt_types::module("QtWebEngine").is_some() {
        "?App.Gauges:Gauge"
    } else {
        "?:Gauge"
    };
    assert_eq!(found, ["QtQuick:Item", gauge]);
}

/// The path of `dir` as the program is given it (`ljos check -I`).
fn on_path(dir: &tempfile::TempDir) -> Vec<PathBuf> {
    vec![dir.path().canonicalize().unwrap()]
}

/// A type of the import path is what its file is built on, however many
/// files down. What those files use is not the project's.
#[test]
fn a_type_of_the_import_path_is_a_use_of_what_it_is_built_on() {
    let shared = project(&[
        (
            "Parts/qmldir",
            "module Parts\nBadge 1.0 Badge.qml\nTag 1.0 Tag.qml\nTorn 1.0 Torn.qml\n",
        ),
        ("Parts/Badge.qml", "import QtQuick\nPlate { Text { } }\n"),
        // Not in the qmldir: a type to the files beside it.
        ("Parts/Plate.qml", "import QtQuick\nRectangle { }\n"),
        // Of a module only this one imports.
        ("Parts/Tag.qml", "import Paper\nSheet { }\n"),
        // No object in it: known by its name.
        ("Parts/Torn.qml", "import QtQuick\n"),
        ("Paper/qmldir", "module Paper\nSheet 1.0 Sheet.qml\n"),
        ("Paper/Sheet.qml", "import QtQuick\nImage { }\n"),
    ]);
    let main = "import QtQuick\nimport Parts\nItem {\n    Badge { radius: 3 }\n\
        \x20   Tag { source: \"a.png\" }\n    Torn { radius: 3 }\n}\n";
    assert_eq!(
        uses(&[("Main.qml", main)], &[], &on_path(&shared)),
        [
            "QtQuick:Item",
            "QtQuick:Rectangle.radius",
            "QtQuick:Image.source"
        ]
    );
    // One the program registers is no file's.
    let types = [("Parts".to_owned(), "Badge".to_owned())];
    let main = "import QtQuick\nimport Parts\nItem {\n    Badge { radius: 3 }\n}\n";
    assert_eq!(
        uses(&[("Main.qml", main)], &types, &on_path(&shared)),
        ["QtQuick:Item"]
    );
}

/// A name the files of a module do not have is of another module, unless its
/// `qmldir` says there is more to it than files.
#[test]
fn a_module_of_the_import_path_has_what_its_qmldir_lists() {
    let main = "import QtQuick.Layouts\nimport Parts\nRowLayout {\n    Needle { }\n}\n";
    let used = |qmldir: &str| {
        let shared = project(&[
            ("Parts/qmldir", qmldir),
            ("Parts/Badge.qml", "import QtQuick\nRectangle { }\n"),
        ]);
        uses(&[("Main.qml", main)], &[], &on_path(&shared))
    };
    let table = qt_types::has_qt_table();
    assert_eq!(
        used("module Parts\nBadge 1.0 Badge.qml\n"),
        [
            "QtQuick.Layouts:RowLayout",
            if table {
                "?:Needle"
            } else {
                "QtQuick.Layouts:Needle"
            }
        ]
    );
    assert_eq!(
        used("module Parts\nplugin parts\nBadge 1.0 Badge.qml\n"),
        [
            "QtQuick.Layouts:RowLayout",
            if table { "?Parts:Needle" } else { "?:Needle" }
        ]
    );
}

/// Qt's own directory may be on the import path. What its modules have is
/// for the table to say, not for the files there.
#[test]
fn a_module_of_qt_on_the_import_path_stays_qt_s() {
    let shared = project(&[
        (
            "QtQuick/qmldir",
            "module QtQuick\nRectangle 2.0 Rectangle.qml\n",
        ),
        ("QtQuick/Rectangle.qml", "import QtQml\nQtObject { }\n"),
        (
            "QtWebEngine/qmldir",
            "module QtWebEngine\nWebEngineView 1.0 WebEngineView.qml\n",
        ),
        (
            "QtWebEngine/WebEngineView.qml",
            "import QtQuick\nItem { }\n",
        ),
    ]);
    let main = "import QtQuick\nimport QtWebEngine\nRectangle {\n    radius: 3\n    WebEngineView { }\n}\n";
    assert_eq!(
        uses(&[("Main.qml", main)], &[], &on_path(&shared)),
        [
            "QtQuick:Rectangle",
            "QtWebEngine:WebEngineView",
            "QtQuick:Rectangle.radius"
        ]
    );
}

/// `import "../shared"` is read where the import path has the directory.
/// Where it has not, what is in it cannot be said.
#[test]
fn a_directory_outside_the_project_is_read_on_the_import_path_alone() {
    let tree = project(&[
        ("shared/Badge.qml", "import QtQuick\nRectangle { }\n"),
        (
            "ui/Main.qml",
            "import QtQuick\nimport \"../shared\"\nItem {\n    Badge { radius: 3 }\n}\n",
        ),
    ]);
    let root = tree.path().canonicalize().unwrap();
    let used = |path: &[PathBuf]| {
        LjosFrontEnd::new(root.join("ui"))
            .with_import_path(path.iter().cloned())
            .api_uses()
            .uses
    };
    let read = used(&[root.join("shared")]);
    let member = read.last().unwrap();
    assert_eq!(
        (member.type_name.as_str(), member.member.as_deref()),
        ("Rectangle", Some("radius")),
        "{read:?}"
    );
    let unread = used(&[]);
    let badge = unread.last().unwrap();
    assert_eq!(
        (badge.module.as_str(), badge.type_name.as_str()),
        ("", "Badge")
    );
    assert_eq!(
        badge.resolution,
        Resolution::Unresolved(
            "may be in `../shared`, which is outside the project and its import path and was not read"
                .to_owned()
        )
    );
}

/// A component's own member is no use of Qt's of the same name, its handler
/// and what a script says of it among them. Another handler of that name is.
#[test]
fn a_member_a_component_declares_is_a_use_of_nothing() {
    let badge = "import QtQuick\nMouseArea {\n    property bool pressed\n    signal entered()\n\
        \x20   function clicked() { }\n}\n";
    let main = "import QtQuick\nBadge {\n    id: badge\n    pressed: true\n\
        \x20   onPressedChanged: badge.clicked()\n    onEntered: badge.pressed = false\n\
        \x20   onClicked: badge.enabled = false\n}\n";
    assert_eq!(
        uses(&[("Main.qml", main), ("Badge.qml", badge)], &[], &[]),
        ["QtQuick:MouseArea.onClicked", "QtQuick:MouseArea.enabled"]
    );
}

/// Its type and its members are of the module below `QtQuick3D`.
#[test]
fn a_runtime_loader_is_a_use_of_the_module_it_is_imported_from() {
    let main =
        "import QtQuick3D.AssetUtils as Assets\nAssets.RuntimeLoader { source: \"a.glb\" }\n";
    assert_eq!(
        uses(&[("Main.qml", main)], &[], &[]),
        [
            "QtQuick3D.AssetUtils:RuntimeLoader",
            "QtQuick3D.AssetUtils:RuntimeLoader.source"
        ]
    );
}

/// `Button` is known to be of Controls: a file without that import lacks it,
/// and `QtQuick` does not.
#[test]
fn a_type_of_a_module_the_file_does_not_import_is_not_placed() {
    let main = "import QtQuick\nItem {\n    Button { }\n    WebEngineView { }\n}\n";
    assert_eq!(
        uses(&[("Main.qml", main)], &[], &[]),
        ["QtQuick:Item", "?:Button", "?:WebEngineView"]
    );
}

/// `ScrollBar.vertical.policy` is a member of the value `ScrollBar` attaches
/// as `vertical`, not of a type `vertical` of a module called `ScrollBar`.
#[test]
fn a_member_of_an_attached_value_is_a_use_of_the_type_that_attaches() {
    let main = "import QtQuick\nimport QtQuick.Controls\nimport QtQuick.Controls as C\n\
        ScrollView {\n    ScrollBar.vertical.policy: 0\n    C.ScrollBar.horizontal.policy: 0\n\
        \x20   Drag.hotSpot.x: 3\n    ScrollBar.vertical.nowhere: 0\n}\n";
    let nowhere = if qt_types::has_qt_table() {
        "?QtQuick.Controls:ScrollBar.vertical.nowhere"
    } else {
        "QtQuick.Controls:ScrollBar.vertical.nowhere"
    };
    assert_eq!(
        uses(&[("Main.qml", main)], &[], &[]),
        [
            "QtQuick.Controls:ScrollView",
            "QtQuick.Controls:ScrollBar",
            "QtQuick.Controls:ScrollBar.vertical.policy",
            "QtQuick.Controls:ScrollBar",
            "QtQuick.Controls:ScrollBar.horizontal.policy",
            "QtQuick:Drag",
            "QtQuick:Drag.hotSpot.x",
            "QtQuick.Controls:ScrollBar",
            nowhere
        ]
    );
}

/// `Helpers` is the file that exports `View`, not a type that attaches: what
/// `Helpers.View` attaches is looked for there, and is no use of a type of
/// the runtime's called `Helpers`.
#[test]
fn a_member_an_exported_type_attaches_is_not_the_files() {
    let main = "import QtQuick\nItem {\n    Helpers.View.delayRemove: true\n    \
                Helpers.View.nowhere: true\n}\n";
    let files = [
        ("Main.qml", main),
        ("Helpers.ljos", "export component View: ListView { }\n"),
    ];
    assert_eq!(uses(&files, &[], &[]), ["QtQuick:Item"]);
    let dir = project(&files);
    let diagnostics = run(dir.path(), &["Main.qml"], false);
    assert_eq!(brief(&diagnostics), ["4:5 unknown-property"]);
    assert!(
        diagnostics[0]
            .message
            .contains("not a member of what `Helpers.View` attaches"),
        "{:?}",
        diagnostics[0]
    );
}

/// A method holds no value whose member could be set, so such a binding is
/// not one of a member the type has. Without Qt's table no name is told to be
/// absent here: `api_status` answers for it.
#[test]
fn a_member_of_a_method_is_no_member_of_the_type() {
    let main = "import QtQuick\nItem {\n    destroy.nowhere: 0\n    \
                forceActiveFocus.nowhere: 0\n}\n";
    let unsure = if qt_types::has_qt_table() { "?" } else { "" };
    assert_eq!(
        uses(&[("Main.qml", main)], &[], &[]),
        [
            "QtQuick:Item".to_owned(),
            format!("{unsure}QtQuick:Item.destroy.nowhere"),
            format!("{unsure}QtQuick:Item.forceActiveFocus.nowhere"),
        ]
    );
}

/// No table lists `destroy`, and its call is a use of the type's all the
/// same: a ledger may have a row for it. The `toString` a component declares
/// is the project's own.
#[test]
fn a_call_to_what_every_object_has_is_a_use_unless_the_project_declares_it() {
    let dir = project(&[
        (
            "Card.qml",
            "import QtQuick\nRectangle { function toString() { return \"card\" } }\n",
        ),
        (
            "Main.qml",
            "import QtQuick\nItem {\n    Card { id: card }\n    Text { id: label }\n    \
             Component.onCompleted: { card.destroy(); card.toString(); label.toString(); label.destory() }\n}\n",
        ),
    ]);
    let usage = LjosFrontEnd::new(dir.path()).api_uses();
    let calls: Vec<(&str, &str)> = usage
        .uses
        .iter()
        .filter(|u| u.kind == ljos_mcp_author::MemberKind::Method)
        .filter_map(|u| Some((u.type_name.as_str(), u.member.as_deref()?)))
        .collect();
    assert_eq!(
        calls,
        [("Rectangle", "destroy"), ("Text", "toString")],
        "{usage:?}"
    );
}

#[test]
fn a_ljos_file_sees_its_prelude() {
    // `Text` is `Ljos.Ui`'s without an import (DIALECT.md §4.24), in the
    // file checked and in the file beside it the check reads.
    let dir = project(&[
        ("Main.ljos", "Item {\n    Text { }\n    Card { }\n}\n"),
        ("Card.ljos", "Item {\n    Text { }\n}\n"),
    ]);
    let diagnostics = run(dir.path(), &["Main.ljos"], false);
    assert!(
        with_code(&diagnostics, "unknown-type").is_empty(),
        "{diagnostics:?}"
    );
    let diagnostics = run(dir.path(), &["Card.ljos", "Main.ljos"], false);
    assert!(
        with_code(&diagnostics, "unknown-type").is_empty(),
        "{diagnostics:?}"
    );
}

#[test]
fn a_ljos_files_scripts_are_read_as_typed() {
    // Read as QML's, the two lines are a cast, `count() as (value)`, that a
    // `!` cannot follow (DIALECT.md §4.24).
    let script = "Item {\n    function count(): number { return 3 }\n    \
                  function read(value: number): void {\n        \
                  const as = (n: number): string | undefined => `${n} `\n        \
                  count()\n        as(value)!.trim()\n    }\n}\n";
    let dir = project(&[
        ("Main.ljos", "Item {\n    Card { }\n}\n"),
        ("Card.ljos", script),
    ]);
    let diagnostics = run(dir.path(), &["Card.ljos", "Main.ljos"], false);
    assert!(
        with_code(&diagnostics, "syntax").is_empty(),
        "{diagnostics:?}"
    );
}

/// The directories the project walk reads at most, the root among them.
const SCANNED_DIRS: usize = 20_000;

/// What the spacing lint says in a project of `dirs` directories, the root
/// among them, that has no theme where the walk looks.
fn spacing_hints_in(dirs: usize) -> usize {
    let dir = project(&[(
        "Main.qml",
        "import QtQuick\nItem {\n    Column { spacing: 7 }\n}\n",
    )]);
    for n in 1..dirs {
        std::fs::create_dir(dir.path().join(format!("d{n}"))).unwrap();
    }
    let found = run(dir.path(), &["Main.qml"], true);
    with_code(&found, "layout-spacing-scale").len()
}

#[test]
fn a_scan_that_hit_its_limit_leaves_the_spacing_unit_unknown() {
    // The theme may be in the directory that was not read.
    assert_eq!(spacing_hints_in(SCANNED_DIRS + 1), 0);
}

#[test]
fn a_scan_that_read_every_directory_up_to_its_limit_knows_the_spacing_unit() {
    assert_eq!(spacing_hints_in(SCANNED_DIRS), 1);
}

/// Gives a directory its permissions back when the test ends, so the temp
/// dir can go even when an assertion failed.
#[cfg(unix)]
struct Unreadable(PathBuf);

#[cfg(unix)]
impl Drop for Unreadable {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

#[cfg(unix)]
#[test]
fn a_directory_the_walk_cannot_read_leaves_the_spacing_unit_unknown() {
    use std::os::unix::fs::PermissionsExt;
    let dir = project(&[
        (
            "Main.qml",
            "import QtQuick\nItem {\n    Column { spacing: 7 }\n}\n",
        ),
        ("theme.json", "{ \"Spacing\": { \"unit\": 6 } }\n"),
        ("app/theme.json", "{ \"Spacing\": { \"unit\": 4 } }\n"),
    ]);
    let app = dir.path().join("app");
    std::fs::set_permissions(&app, std::fs::Permissions::from_mode(0o000)).unwrap();
    let _restore = Unreadable(app.clone());
    if std::fs::read_dir(&app).is_ok() {
        // Running as root, which reads it all the same.
        return;
    }
    // The unreadable directory's theme may give another unit than the root's
    // 6, so the lint cannot advise a multiple of 6.
    let found = run(dir.path(), &["Main.qml"], true);
    assert_eq!(
        with_code(&found, "layout-spacing-scale").len(),
        0,
        "{found:?}"
    );
}

/// What the spacing lint says about `spacing: 7` under a root theme of
/// `theme`.
fn spacing_hints_under(theme: &str) -> usize {
    let dir = project(&[
        (
            "Main.qml",
            "import QtQuick\nItem {\n    Column { spacing: 7 }\n}\n",
        ),
        ("theme.json", theme),
    ]);
    let found = run(dir.path(), &["Main.qml"], true);
    with_code(&found, "layout-spacing-scale").len()
}

#[test]
fn a_theme_that_cannot_be_read_and_names_no_unit_leaves_the_spacing_unit_unknown() {
    // A running application keeps the theme before a refused one, and that
    // one may have set any unit, so 4 is not known to be the unit.
    assert_eq!(spacing_hints_under("{ \"Spacing\": { \"md\": 20, } }\n"), 0);
}

#[test]
fn a_theme_refused_for_its_contrast_that_names_no_unit_leaves_the_spacing_unit_unknown() {
    assert_eq!(
        spacing_hints_under("{ \"Colors\": { \"text\": \"#ffffff\" } }\n"),
        0
    );
}

#[test]
fn an_accepted_theme_that_names_no_unit_keeps_the_scale_at_4() {
    assert_eq!(spacing_hints_under("{ \"Spacing\": { \"md\": 20 } }\n"), 1);
}

/// What a type of a module Ljós does not have has is not known, whichever
/// way the module is imported, nor is what a type it hides has: the one the
/// file means may be of a module described nowhere.
#[test]
fn nothing_is_said_of_a_member_of_a_type_that_stands_in() {
    for (imports, name) in [
        ("import QtWebEngine", "WebEngineView"),
        ("import QtWebEngine 1.10", "WebEngineView"),
        ("import QtWebEngine as W", "W.WebEngineView"),
        ("import QtLocation", "Map"),
        ("import QtQuick3D.Helpers", "NoSuchHelper"),
        ("import QtWebEngine\nimport Vendor.Gauges", "Gauge"),
        ("import Vendor.Gauges\nimport QtWebEngine", "Gauge"),
    ] {
        let main = format!(
            "import QtQuick\n{imports}\nItem {{\n\
             {name} {{ id: it; level: 3; onPoked: level = 0 }}\n\
             State {{ PropertyChanges {{ target: it; level: 4 }} }}\n\
             Page {{ level: 5 }}\n\
             Item {{ widht: 6 }}\n}}\n"
        );
        let page = format!("import QtQuick\n{imports}\n{name} {{ }}\n");
        let dir = project(&[("Main.qml", &main), ("Page.qml", &page)]);
        let front = LjosFrontEnd::new(dir.path());
        for lint in [false, true] {
            let found = front.front_findings(&[dir.path().join("Main.qml")], lint);
            let members: Vec<&str> = found
                .iter()
                .filter(|d| matches!(d.code.as_str(), "unknown-property" | "unknown-signal"))
                .map(|d| d.message.as_str())
                .collect();
            assert_eq!(
                members,
                ["`widht` is not a property of `Item`; did you mean `width`?"],
                "{imports}"
            );
        }
    }
}

/// A type the program says it has is that type by name, and none of the
/// table's of the same name; a type of the project's own stays known whole.
#[test]
fn a_type_the_program_adds_is_no_type_of_the_table() {
    let dir = project(&[
        (
            "path/Widgets/qmldir",
            "module Widgets\nImage 1.0 Image.qml\n",
        ),
        (
            "path/Widgets/Image.qml",
            "import QtQuick\nItem { property int level }\n",
        ),
        (
            "app/Main.qml",
            "import QtQuick\nimport App.Gauges\nimport App.Own\nimport Widgets\nItem {\n\
             Text { level: 1; onPoked: level = 0 }\n\
             Image { level: 2 }\n\
             Card { turns: 3; level: 4 }\n\
             Rectangle { level: 5 }\n}\n",
        ),
        ("app/own/qmldir", "module App.Own\nCard 1.0 Card.qml\n"),
        (
            "app/own/Card.qml",
            "import QtQuick\nItem { property int turns }\n",
        ),
    ]);
    let app = dir.path().join("app");
    let main = [app.join("Main.qml")];
    let types = ["Text", "Card"].map(|name| ("App.Gauges".to_owned(), name.to_owned()));
    let types = types
        .into_iter()
        .chain([("App.Own".to_owned(), "Card".to_owned())]);
    let front = LjosFrontEnd::new(&app)
        .with_types(types)
        .with_import_path([dir.path().join("path")]);
    let found = front.front_findings(&main, false);
    assert_eq!(
        brief(&found),
        ["8:18 unknown-property", "9:13 unknown-property"],
        "{found:?}"
    );
    // Told of neither, it takes both for the table's.
    let found = LjosFrontEnd::new(&app).front_findings(&main, false);
    assert_eq!(with_code(&found, "unknown-property").len(), 4, "{found:?}");
}

/// The compiler reads the import path with the project, as the front end
/// does: what a file has of a module there is known whole, and what is wrong
/// in such a file is still said.
#[test]
fn the_compiler_reads_the_modules_of_the_import_path() {
    let dir = project(&[
        (
            "path/Widgets/qmldir",
            "module Widgets\nMeter 1.0 Meter.qml\n",
        ),
        (
            "path/Widgets/Meter.qml",
            "import QtQuick\nItem { property int level }\n",
        ),
        (
            "app/Main.qml",
            "import QtQuick\nimport Widgets\nItem {\n\
             Meter { id: m; level: 2; onLevelChanged: level = 0 }\n\
             Text { text: m.level; horizontalAlignment: \"left\" }\n}\n",
        ),
        (
            "app/Own.ljos",
            "import Widgets\nItem {\n  id: root\n  property int wide: 0\n  \
             Meter { id: m; level: 3; onLevelChanged: root.wide = m.level }\n}\n",
        ),
    ]);
    let app = dir.path().join("app");
    let files = ["Main.qml", "Own.ljos"].map(|file| app.join(file));
    // One that cannot be read has no module, and hides nothing of the rest.
    let front = LjosFrontEnd::new(&app)
        .with_import_path(["path", "missing"].map(|root| dir.path().join(root)));
    let found = front.check(&files).unwrap();
    assert_eq!(brief(&found), ["5:44 invalid-assignment"], "{found:?}");
    let found = front.lint(&files).unwrap();
    assert_eq!(
        with_code(&found, "invalid-assignment").len(),
        1,
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .all(|d| d.severity != Severity::Error || d.code == "invalid-assignment"),
        "{found:?}"
    );
}

/// Of a type the program registers only the name is known, so the compiler
/// is held back in each file that has one, itself or through a component
/// that is one or gives one, and in no other.
#[test]
fn the_compiler_is_held_back_where_only_the_name_of_a_type_is_known() {
    let uses = |name: &str, member: &str| {
        format!(
            "import \".\"\nItem {{\n  id: root\n  property int wide: 0\n  \
             {name} {{ id: g }}\n  function go(): int {{ return g.{member} }}\n}}\n"
        )
    };
    let dir = project(&[
        (
            "Main.qml",
            "import QtQuick\nimport App.Gauges\nItem {\n\
             Dial { id: d; level: 1; onPoked: level = 0 }\n\
             Text { text: d.level }\n}\n",
        ),
        ("Gadget.qml", "import App.Gauges\nDial { }\n"),
        ("Uses.ljos", uses("Gadget", "level").as_str()),
        (
            "Holds.qml",
            "import QtQuick\nimport App.Gauges\nItem { property alias dial: d; Dial { id: d } }\n",
        ),
        ("Reads.ljos", uses("Holds", "dial.level").as_str()),
        // Only holds one inside, and gives none.
        (
            "Leaf.qml",
            "import QtQuick\nimport App.Gauges\nItem { property int turns; Dial { } }\n",
        ),
        (
            "Other.qml",
            "import QtQuick\nItem {\nLeaf { turns: 1 }\nText { horizontalAlignment: \"left\" }\n}\n",
        ),
    ]);
    let files = [
        "Main.qml",
        "Gadget.qml",
        "Uses.ljos",
        "Holds.qml",
        "Reads.ljos",
        "Leaf.qml",
        "Other.qml",
    ]
    .map(|file| dir.path().join(file));
    let front =
        LjosFrontEnd::new(dir.path()).with_types([("App.Gauges".to_owned(), "Dial".to_owned())]);
    let found = front.check(&files).unwrap();
    assert_eq!(brief(&found), ["4:29 invalid-assignment"], "{found:?}");
    assert!(found[0].file.ends_with("Other.qml"), "{found:?}");
}

/// A script goes by the same: of two with one mistake, the one that names a
/// type of which only the name is known is held back. That one does not
/// parse is said whatever it names.
#[test]
fn a_script_that_names_a_type_known_by_name_alone_is_held_back() {
    let dir = project(&[
        ("Main.qml", "import QtQuick\nItem { }\n"),
        (
            "level.lts",
            "import type { Dial } from \"App.Gauges\"\n\
             export function level(dial: Dial): number { return dial.level }\n\
             export const gap = [1].length\n",
        ),
        ("size.lts", "export const gap = [1].length\n"),
        (
            "broken.lts",
            "import type { Dial } from \"App.Gauges\"\n\
             export function level(dial: Dial): number { return dial.level }\n\
             export const = 2\n",
        ),
    ]);
    let files = ["level.lts", "size.lts", "broken.lts"].map(|file| dir.path().join(file));
    let front =
        LjosFrontEnd::new(dir.path()).with_types([("App.Gauges".to_owned(), "Dial".to_owned())]);
    let found = front.check(&files).unwrap();
    assert_eq!(
        brief(&found),
        ["3:14 syntax", "1:14 lts-export-type"],
        "{found:?}"
    );
    assert!(found[0].file.ends_with("broken.lts"), "{found:?}");
    assert!(found[1].file.ends_with("size.lts"), "{found:?}");
}

/// A file names a type in its code. One whose comments and strings alone
/// spell the name has none, and what the compiler finds in it is said.
#[test]
fn a_type_that_only_a_comment_or_a_string_spells_holds_nothing_back() {
    let dir = project(&[
        // The module is known, and one of its types by its name alone.
        (
            "gauges/qmldir",
            "module App.Gauges\nNeedle 1.0 Needle.qml\n",
        ),
        (
            "gauges/Needle.qml",
            "import QtQuick\nItem { property int turns }\n",
        ),
        (
            "Words.qml",
            "import QtQuick\nimport App.Gauges\nItem {\n// A Dial beside it.\n\
             Text { text: \"Dial reading\"; horizontalAlignment: \"left\" }\n\
             Needle { turns: 1 }\n}\n",
        ),
        (
            "Reads.qml",
            "import QtQuick\nimport App.Gauges\nItem {\n\
             Text { text: `at ${Dial.Full}`; horizontalAlignment: \"left\" }\n}\n",
        ),
        (
            "words.lts",
            "import type { Needle } from \"App.Gauges\"\n// A Dial has none.\n\
             export function turns(needle: Needle): number { return needle.turns }\n\
             export const label: string = \"Dial\"\nexport const gap = [1].length\n",
        ),
        // A type of its own, and the module's name as a text.
        (
            "own.lts",
            "type Dial = { level: number }\nconst uri: string = \"App.Gauges\"\n\
             export function level(dial: Dial): number { return dial.level + uri.length }\n\
             export const gap = [1].length\n",
        ),
    ]);
    let files = ["Words.qml", "Reads.qml", "words.lts", "own.lts"].map(|f| dir.path().join(f));
    let front =
        LjosFrontEnd::new(dir.path()).with_types([("App.Gauges".to_owned(), "Dial".to_owned())]);
    let found: Vec<(String, String)> = front
        .check(&files)
        .unwrap()
        .iter()
        .map(|d| {
            let file = d.file.rsplit('/').next().unwrap().to_owned();
            (file, format!("{}:{} {}", d.line, d.column, d.code))
        })
        .collect();
    // The documents, then the scripts by their paths.
    let expected = [
        ("Words.qml", "5:51 invalid-assignment"),
        ("own.lts", "4:14 lts-export-type"),
        ("words.lts", "5:14 lts-export-type"),
    ]
    .map(|(file, said)| (file.to_owned(), said.to_owned()));
    assert_eq!(found, expected);
}

/// `qml_check` has what the front end and what the compiler say of a path:
/// one of them tells of a wrong one, whichever step of it is wrong.
#[test]
fn a_path_that_is_wrong_is_told_once() {
    for written in [
        "label.sparkle: 1",
        "label.pixelSize.sparkle: 1",
        "data.sparkle: 1",
        "Keys.onSparkle: {}",
        "shut.sparkle: 1",
        "shut.pixelSize: 1",
        "childrenRect.sparkle: 1",
    ] {
        let main = format!(
            "import QtQuick\nItem {{\nproperty font label\n\
             readonly property font shut: label\n{written}\n}}\n"
        );
        let dir = project(&[("Main.qml", &main)]);
        let front = LjosFrontEnd::new(dir.path());
        let found = front.check(&[dir.path().join("Main.qml")]).unwrap();
        assert_eq!(found.len(), 1, "{written}: {found:#?}");
    }
}
