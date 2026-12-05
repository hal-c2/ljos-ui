//! What a project reaches from `Main` (docs/research/14-tree-shaking.md §3):
//! each kind of edge the pass follows, read from a project on disk.

use std::collections::BTreeSet;
use std::path::Path;

use ljos_compiler::reach::{self, Analysis, DynamicKind, InlineReach, ReachFile};
use ljos_compiler::{Code, Severity, compile_project};
use ljos_front::QtTypeOracle;

/// Writes the files, compiles the project and reads what it reaches from
/// `Main`.
fn analyse(files: &[(&str, &str)]) -> (Analysis, Vec<ljos_compiler::FileResult>) {
    let dir = tempfile::tempdir().expect("a temporary directory");
    for (name, text) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("its directory");
        std::fs::write(&path, text).expect("written");
    }
    let results = compile_project(dir.path()).expect("readable");
    let analysis = analyse_results(dir.path(), &results);
    (analysis, results)
}

fn analyse_results(dir: &Path, results: &[ljos_compiler::FileResult]) -> Analysis {
    let sources: Vec<String> = results
        .iter()
        .map(|result| std::fs::read_to_string(dir.join(result.name())).expect("its source"))
        .collect();
    let files: Vec<ReachFile<'_>> = results
        .iter()
        .zip(&sources)
        .map(|(result, source)| {
            let compiled = result
                .result
                .as_ref()
                .unwrap_or_else(|errors| panic!("{} compiles: {errors:?}", result.name()));
            ReachFile {
                key: &result.key,
                compiled: &compiled.file,
                source: Some(source),
            }
        })
        .collect();
    reach::analyse(&files, Some("Main"), &QtTypeOracle)
}

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn a_prelude_module_is_not_reached_unless_a_type_of_it_is_used() {
    let (analysis, results) = analyse(&[("Main.ljos", "Rectangle {\n}\n")]);
    let main = &results[0].result.as_ref().expect("Main compiles").file;
    // The prelude is imported, all of it...
    assert!(main.imports.len() >= 2, "{:?}", main.imports);
    // ...and only the module the one type used comes from is reached.
    let reach = &analysis.reach;
    assert_eq!(reach.types(), BTreeSet::from(["Rectangle"]), "{reach:?}");
    assert_eq!(reach.modules.len(), 1, "{:?}", reach.modules);
    assert_eq!(reach.root.as_deref(), Some("Main"));
    assert_eq!(reach.version, reach::VERSION);
}

#[test]
fn an_inline_component_nothing_names_is_not_reached() {
    let (analysis, _) = analyse(&[
        (
            "Kit.ljos",
            "export component Badge: Rectangle {\n}\n\n\
             export component Chip: Item {\n    Spacer {\n    }\n}\n\n\
             component Spacer: Item {\n}\n",
        ),
        (
            "Main.ljos",
            "import { Badge } from \"./Kit.ljos\"\n\nItem {\n    Badge {\n    }\n}\n",
        ),
    ]);
    let reach = &analysis.reach;
    assert_eq!(reach.files, set(&["Kit.ljos", "Main.ljos"]));
    let inline = |name: &str, exported, reached| InlineReach {
        name: name.to_owned(),
        exported,
        reached,
    };
    assert_eq!(
        reach.inline.get("Kit.ljos").map(Vec::as_slice),
        Some(
            [
                inline("Badge", true, true),
                inline("Chip", true, false),
                inline("Spacer", false, false),
            ]
            .as_slice()
        ),
        "{:?}",
        reach.inline
    );
}

#[test]
fn a_directory_import_reaches_the_files_used_of_it() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\nimport \"parts\"\n\nItem {\n    Gauge {\n    }\n}\n",
        ),
        ("parts/Gauge.qml", "import QtQuick\n\nItem {\n}\n"),
        ("parts/Dial.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    let reach = &analysis.reach;
    assert_eq!(reach.files, set(&["Main.qml", "parts/Gauge.qml"]));
    assert_eq!(reach.unreached, set(&["parts/Dial.qml"]));
    let hints: Vec<_> = analysis
        .findings
        .iter()
        .filter(|finding| finding.diagnostic.code == Code::UnreachedFile)
        .collect();
    assert_eq!(hints.len(), 1, "{:?}", analysis.findings);
    assert_eq!(hints[0].file, "parts/Dial.qml");
    assert_eq!(hints[0].diagnostic.severity, Severity::Hint);
    assert_eq!(
        hints[0].line("parts/Dial.qml"),
        "parts/Dial.qml: hint: nothing reaches this file from Main [unreached-file]"
    );
}

#[test]
fn a_script_module_is_reached_for_the_exports_read_of_it() {
    let (analysis, results) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\nimport \"calc.js\" as Calc\nimport \"used.js\" as Used\n\n\
             Item {\n    width: Used.twice(2)\n}\n",
        ),
        ("calc.js", "function add(a, b) { return a + b }\n"),
        (
            "used.js",
            "function twice(n) { return n * 2 }\nfunction half(n) { return n / 2 }\n",
        ),
    ]);
    let main = &results
        .iter()
        .find(|result| result.key == "Main")
        .expect("Main")
        .result
        .as_ref()
        .expect("Main compiles")
        .file;
    let key = |path: &str| {
        main.scripts
            .iter()
            .find(|script| script.path == path)
            .unwrap_or_else(|| panic!("{path} in {:?}", main.scripts))
            .key
            .clone()
    };
    let scripts = &analysis.reach.scripts;
    assert_eq!(scripts.get(&key("calc.js")), Some(&set(&[])), "{scripts:?}");
    assert_eq!(
        scripts.get(&key("used.js")),
        Some(&set(&["twice"])),
        "{scripts:?}"
    );
}

#[test]
fn an_asset_written_out_is_reached() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nImage {\n    source: \"icons/logo.png\"\n}\n",
    )]);
    assert_eq!(analysis.reach.assets, set(&["icons/logo.png"]));
    assert!(
        analysis.reach.dynamic.is_empty(),
        "{:?}",
        analysis.reach.dynamic
    );
    assert!(analysis.findings.is_empty(), "{:?}", analysis.findings);
}

#[test]
fn a_native_type_made_by_its_module_and_name_is_reached() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nItem {\n    property string kind: \"Text\"\n    \
         Component.onCompleted: {\n        \
         Qt.createComponent(\"QtQuick\", \"Rectangle\")\n        \
         Qt.createComponent(\"QtQuick\", kind)\n    }\n}\n",
    )]);
    let reach = &analysis.reach;
    assert!(
        reach
            .modules
            .values()
            .any(|types| types.contains("Rectangle")),
        "{:?}",
        reach.modules
    );
    // The one whose type is computed: kept by a pattern, and said.
    let computed: Vec<_> = reach
        .dynamic
        .iter()
        .filter(|dynamic| dynamic.kind == DynamicKind::Type)
        .collect();
    assert_eq!(computed.len(), 1, "{:?}", reach.dynamic);
    assert_eq!(computed[0].keep, ["QtQuick.*"]);
    assert_eq!((computed[0].line, computed[0].column), (7, 28));
    let warnings: Vec<_> = analysis
        .findings
        .iter()
        .filter(|finding| finding.diagnostic.code == Code::DynamicReach)
        .collect();
    assert_eq!(warnings.len(), 1, "{:?}", analysis.findings);
    assert_eq!(warnings[0].diagnostic.severity, Severity::Warning);
    assert!(
        warnings[0]
            .diagnostic
            .message
            .contains("--keep \"QtQuick.*\""),
        "{}",
        warnings[0].diagnostic.message
    );
}

#[test]
fn what_a_build_writes_reads_back_the_same() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nImage {\n    source: \"icons/logo.png\"\n}\n",
    )]);
    let text = analysis.reach.to_json().expect("serialises");
    assert_eq!(
        reach::Reach::from_json(&text).expect("reads"),
        analysis.reach
    );
    assert!(text.contains("\"version\": 1"), "{text}");
}

#[test]
fn a_reach_file_of_another_version_is_refused() {
    let (analysis, _) = analyse(&[("Main.qml", "import QtQuick\n\nItem { }\n")]);
    let text = analysis.reach.to_json().expect("serialises");
    let newer = text.replace("\"version\": 1", "\"version\": 2");
    assert_ne!(newer, text, "{text}");
    match reach::Reach::from_json(&newer) {
        Err(reach::ReachError::Version { found: 2 }) => {}
        other => panic!("a version 2 file reads as {other:?}"),
    }
}

#[test]
fn a_reach_file_with_no_version_is_refused() {
    let (analysis, _) = analyse(&[("Main.qml", "import QtQuick\n\nItem { }\n")]);
    let text = analysis.reach.to_json().expect("serialises");
    let bare = text.replace("\"version\": 1,", "");
    assert!(!bare.contains("\"version\""), "{bare}");
    match reach::Reach::from_json(&bare) {
        Err(reach::ReachError::NoVersion) => {}
        other => panic!("a file with no version reads as {other:?}"),
    }
}
