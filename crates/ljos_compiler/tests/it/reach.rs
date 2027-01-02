//! What a project reaches from `Main` (docs/research/14-tree-shaking.md §3):
//! each kind of edge the pass follows, read from a project on disk.

use std::collections::BTreeSet;
use std::path::Path;

use ljos_compiler::reach::{self, Analysis, DynamicKind, InlineReach, Need, ReachFile};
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
    // The compiler's own (a shader file's type) has none.
    let sources: Vec<Option<String>> = results
        .iter()
        .map(|result| std::fs::read_to_string(dir.join(result.name())).ok())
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
                source: source.as_deref(),
            }
        })
        .collect();
    reach::analyse(&files, Some("Main"), QtTypeOracle)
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
fn a_type_a_qmldir_lists_reaches_the_file_the_line_gives() {
    let part = "import QtQuick\n\nItem {\n}\n";
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\nimport \"parts\"\n\nItem {\n    Badge {\n    }\n    Far {\n    }\n}\n",
        ),
        (
            "parts/qmldir",
            "Badge 1.0 Tag.qml\nFar 1.0 ../other/Thing.qml\n",
        ),
        ("parts/Tag.qml", part),
        ("parts/Badge.qml", part),
        ("other/Thing.qml", part),
    ]);
    let reach = &analysis.reach;
    assert_eq!(
        reach.files,
        set(&["Main.qml", "other/Thing.qml", "parts/Tag.qml"])
    );
    assert_eq!(reach.unreached, set(&["parts/Badge.qml"]));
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
fn a_script_a_qmldir_lists_is_reached_where_it_is_read() {
    let (analysis, results) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\nimport Shop\nimport Shop as S\n\n\
             Item {\n    width: Prices.twice(2)\n    height: S.Rates.rate(1)\n}\n",
        ),
        (
            "Shop/qmldir",
            "module Shop\nPrices 1.0 prices.js\nRates 1.0 rates.js\nSpare 1.0 spare.js\n",
        ),
        (
            "Shop/prices.js",
            "function twice(n) { return n * 2 }\nfunction half(n) { return n / 2 }\n",
        ),
        ("Shop/rates.js", "function rate(n) { return n }\n"),
        ("Shop/spare.js", "function never() { return 0 }\n"),
    ]);
    let main = results
        .iter()
        .find(|result| result.key == "Main")
        .expect("Main");
    let main = &main.result.as_ref().expect("Main compiles").file;
    let carried: BTreeSet<&str> = main.scripts.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(
        carried,
        BTreeSet::from(["./Shop/prices.js", "./Shop/rates.js"]),
        "the script nothing reads is not carried"
    );
    let read: Vec<&BTreeSet<String>> = analysis.reach.scripts.values().collect();
    assert_eq!(read.len(), 2, "{:?}", analysis.reach.scripts);
    assert!(read.contains(&&set(&["twice"])), "{read:?}");
    assert!(read.contains(&&set(&["rate"])), "{read:?}");
}

#[test]
fn every_script_behind_an_import_handed_on_is_reached() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\nimport Shop as S\n\n\
             Item {\n    property var shop: S\n}\n",
        ),
        (
            "Shop/qmldir",
            "module Shop\nPrices 1.0 prices.js\nRates 1.0 rates.js\n",
        ),
        ("Shop/prices.js", "function twice(n) { return n * 2 }\n"),
        ("Shop/rates.js", "function rate(n) { return n }\n"),
    ]);
    let read: Vec<&BTreeSet<String>> = analysis.reach.scripts.values().collect();
    assert_eq!(read, [&set(&["*"]), &set(&["*"])]);
}

#[test]
fn an_export_imported_under_another_name_is_read() {
    let (analysis, results) = analyse(&[
        (
            "Main.ljos",
            "import { cube as volume } from \"./logic.lts\"\n\nItem {\n    width: volume(2)\n}\n",
        ),
        (
            "logic.lts",
            "export function square(n: number): number {\n  return n * n\n}\n\n\
             export function cube(n: number): number {\n  return n * n * n\n}\n",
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
    let logic = &main
        .scripts
        .iter()
        .find(|script| script.path.ends_with("logic.lts"))
        .unwrap_or_else(|| panic!("logic.lts in {:?}", main.scripts))
        .key;
    // The binding reads `volume`, the name it sees; the module is read for
    // `cube`, the name it exports.
    let scripts = &analysis.reach.scripts;
    assert!(
        scripts.get(logic).is_some_and(|read| read.contains("cube")),
        "{scripts:?}"
    );
    assert!(
        scripts
            .get(logic)
            .is_some_and(|read| !read.contains("square")),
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

/// The native types of `module` the program reaches.
fn natives(analysis: &Analysis, module: &str) -> BTreeSet<String> {
    let types = analysis.reach.modules.get(module);
    types.map_or_else(BTreeSet::new, |types| types.iter().cloned().collect())
}

#[test]
fn a_type_read_by_its_name_in_brackets_is_reached_and_no_other() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\nimport QtQuick as Q\n\nItem {\n    \
         property var a: Q[\"ListView\"][\"Contain\"]\n    \
         property var b: Text[\"AlignRight\"]\n}\n",
    )]);
    let types = natives(&analysis, "QtQuick");
    assert!(
        types.contains("ListView") && types.contains("Text"),
        "{types:?}"
    );
    assert!(!types.contains("Flickable"), "{types:?}");
}

#[test]
fn an_import_read_by_a_name_worked_out_reaches_each_of_its_types() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\nimport QtQuick as Q\nimport \"parts\" as Parts\n\nItem {\n    \
             property string type: \"Badge\"\n    \
             property var a: Q[type]\n    property var b: Parts[type]\n}\n",
        ),
        ("parts/Badge.qml", "import QtQuick\nItem { }\n"),
        ("other/Unread.qml", "import QtQuick\nItem { }\n"),
    ]);
    let types = natives(&analysis, "QtQuick");
    for name in ["ListView", "Text", "Flickable"] {
        assert!(types.contains(name), "{name} in {types:?}");
    }
    let files = &analysis.reach.files;
    assert!(files.contains("parts/Badge.qml"), "{files:?}");
    assert!(!files.contains("other/Unread.qml"), "{files:?}");
}

#[test]
fn a_script_reaches_the_types_it_reads_of_a_module_it_imports() {
    let main = "import QtQuick\nimport \"read.js\" as Read\nItem { property var a: Read.own(\"Contain\") }\n";
    let reached = |script: &str| {
        let (analysis, _) = analyse(&[("Main.qml", main), ("read.js", script)]);
        natives(&analysis, "QtQuick")
    };
    let written = reached(
        ".import QtQuick as Quick\nfunction own(n) { return Quick.ListView[n] || Quick[\"Text\"][n] }\n",
    );
    assert!(
        written.contains("ListView") && written.contains("Text"),
        "{written:?}"
    );
    assert!(!written.contains("Flickable"), "{written:?}");
    let worked_out =
        reached(".import QtQuick as Quick\nfunction own(n) { return Quick[\"List\" + n] }\n");
    assert!(
        worked_out.contains("ListView") && worked_out.contains("Flickable"),
        "{worked_out:?}"
    );
}

/// `item[key]` reads a type in scope: one is kept where a string of the
/// program's is its name and something reads by a key.
#[test]
fn a_type_is_reached_where_a_string_names_it_and_a_key_reads() {
    let reached = |files: &[(&str, &str)]| {
        let (analysis, _) = analyse(files);
        natives(&analysis, "QtQuick")
    };
    let by = |read: &str| {
        let main = format!(
            "import QtQuick\nItem {{\n    property string key: \"Keys\"\n    \
             property string shown: \"Text\"\n    property var a: {read}\n}}\n"
        );
        reached(&[("Main.qml", main.as_str())])
    };
    for read in [
        "this[key].enabled",
        "Reflect.get(this, key)",
        "{ const { [key]: it } = this; return it }",
    ] {
        let types = by(read);
        // One that attaches, one that does not, and one no string names.
        assert!(types.contains("Keys"), "{read}: {types:?}");
        assert!(types.contains("Text"), "{read}: {types:?}");
        assert!(!types.contains("Accessible"), "{read}: {types:?}");
    }
    for read in ["key", "[1, 2][0]"] {
        let types = by(read);
        assert!(!types.contains("Keys"), "{read}: {types:?}");
        assert!(!types.contains("Text"), "{read}: {types:?}");
    }
    // A script reads with the names of the file that imports it.
    let types = reached(&[
        (
            "Main.qml",
            "import QtQuick\nimport \"read.js\" as Read\n\
             Item { property var a: Read.of(this, \"Keys\") }\n",
        ),
        ("read.js", "function of(o, name) { return o[name] }\n"),
    ]);
    assert!(types.contains("Keys"), "{types:?}");
}

/// An object of Ljós's API gives what a type attaches and no type.
#[test]
fn a_type_an_object_does_not_give_is_not_reached_by_a_key() {
    let (analysis, results) = analyse(&[
        (
            "Main.ljos",
            "Item {\n    property string native: \"Text\"\n    \
             property string own: \"Panel\"\n    \
             property unknown a: [this[native], this[own]]\n}\n",
        ),
        ("Panel.ljos", "Item {\n}\n"),
    ]);
    let types = analysis.reach.types();
    assert!(!types.contains("Text"), "{types:?}");
    assert_eq!(analysis.reach.files, set(&["Main.ljos"]));
    for result in &results {
        let compiled = result.result.as_ref().expect("compiles");
        assert!(compiled.file.named.is_empty(), "{:?}", compiled.file.named);
    }
}

/// `item.Panel` is the project's `Panel`: what a file reads so is part of
/// the program, and a file nothing names is not.
#[test]
fn a_component_read_off_an_object_is_reached() {
    let files = |read: &str| {
        let main = format!("import QtQuick\nItem {{\n    property var a: {read}\n}}\n");
        let part = "import QtQuick\nItem {}\n";
        let (analysis, _) = analyse(&[
            ("Main.qml", main.as_str()),
            ("Panel.qml", part),
            ("Other.qml", part),
        ]);
        analysis.reach.files
    };
    for read in [
        "parent.Panel",
        "parent[\"Panel\"]",
        "[\"Panel\"].map(k => ({})[k])",
    ] {
        assert_eq!(files(read), set(&["Main.qml", "Panel.qml"]), "{read}");
    }
    // A key read off an object may be any name in scope, so all are kept.
    assert_eq!(
        files("[\"Panel\"].map(k => parent[k])"),
        set(&["Main.qml", "Other.qml", "Panel.qml"])
    );
    // A text is a text where nothing reads by a key.
    assert_eq!(files("\"Panel\""), set(&["Main.qml"]));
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

fn needs(analysis: &Analysis) -> Vec<Need> {
    analysis.reach.needs.iter().copied().collect()
}

#[test]
fn a_program_that_reaches_no_dependency_needs_none() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nColumn {\n    Image { source: \"icons/logo.png\" }\n    \
         Text { text: \"Hello\"; textFormat: Text.RichText }\n    \
         TextInput { validator: IntValidator { bottom: 0 } }\n}\n",
    )]);
    assert!(
        analysis.reach.needs.is_empty(),
        "{:?}",
        analysis.reach.needs
    );
}

#[test]
fn a_picture_from_the_network_needs_the_client() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nImage {\n    source: \"https://example.org/logo.png\"\n}\n",
    )]);
    assert_eq!(needs(&analysis), [Need::Network]);
    // An address on the network is no file of the project's.
    assert!(
        analysis.reach.assets.is_empty(),
        "{:?}",
        analysis.reach.assets
    );
}

#[test]
fn a_picture_at_an_address_put_together_needs_the_client() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nImage {\n    source: \"https\" + \"://example.org/logo.png\"\n}\n",
    )]);
    assert_eq!(needs(&analysis), [Need::Network]);
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nImage {\n    property string host\n    \
         source: \"https\" + \"://\" + host + \"/logo.png\"\n}\n",
    )]);
    assert_eq!(needs(&analysis), [Need::Network]);
}

#[test]
fn a_request_a_handler_sends_needs_the_client() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nItem {\n    property string address\n    \
         Component.onCompleted: {\n        const request = new XMLHttpRequest()\n        \
         request.open(\"GET\", address)\n        request.send()\n    }\n}\n",
    )]);
    assert_eq!(needs(&analysis), [Need::Network]);
}

#[test]
fn a_script_module_that_fetches_needs_the_client() {
    let (analysis, _) = analyse(&[
        (
            "feed.js",
            "function load(address) {\n    return fetch(address)\n}\n",
        ),
        (
            "Main.qml",
            "import QtQuick\nimport \"feed.js\" as Feed\n\n\
             Item {\n    Component.onCompleted: Feed.load(\"feed.json\")\n}\n",
        ),
    ]);
    assert_eq!(needs(&analysis), [Need::Network]);
}

#[test]
fn a_pattern_validator_needs_the_regular_expressions() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nTextInput {\n    \
         validator: RegularExpressionValidator { regularExpression: /[0-9]+/ }\n}\n",
    )]);
    assert_eq!(needs(&analysis), [Need::Regex]);
}

#[test]
fn a_worker_needs_the_workers() {
    for source in [
        "import QtQuick\nimport QtQml.WorkerScript\n\nItem {\n    WorkerScript { }\n}\n",
        "import QtQuick\nimport QtQml\n\nItem {\n    WorkerScript { }\n}\n",
        "import QtQuick\nimport Ljos.Core\n\nItem {\n    Worker { }\n}\n",
    ] {
        let (analysis, _) = analyse(&[("Main.qml", source)]);
        assert_eq!(needs(&analysis), [Need::Worker], "{source}");
    }
}

#[test]
fn a_type_needs_by_its_module_and_its_name() {
    // Ljós's dialect reaches them through its own modules.
    let (analysis, _) = analyse(&[(
        "Main.ljos",
        "TextInput {\n    validator: RegularExpressionValidator { regularExpression: /[0-9]+/ }\n}\n",
    )]);
    assert_eq!(
        needs(&analysis),
        [Need::Regex],
        "{:?}",
        analysis.reach.modules
    );
    // A type of the same name in a module that is not the runtime's is
    // another type, and needs nothing of these.
    let mut reach = reach::Reach {
        version: reach::VERSION,
        ..Default::default()
    };
    reach.modules.insert(
        "Slow".to_owned(),
        set(&["Worker", "WorkerScript", "RegularExpressionValidator"]),
    );
    assert!(reach::type_needs(&reach).is_empty());
    reach
        .modules
        .insert("Ljos.Core".to_owned(), set(&["Worker"]));
    assert_eq!(
        reach::type_needs(&reach).into_iter().collect::<Vec<_>>(),
        [Need::Worker]
    );
}

/// The places only a GPU draws, as a build's report names them.
fn gpu(analysis: &Analysis) -> Vec<String> {
    analysis.reach.gpu.iter().map(ToString::to_string).collect()
}

#[test]
fn a_shader_effect_and_a_3d_view_need_the_gpu_where_they_are_made() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\nimport QtQuick3D\n\nItem {\n    ShaderEffect { }\n    \
             Glow { }\n    View3D { }\n}\n",
        ),
        ("Glow.qml", "import QtQuick\n\nShaderEffect { }\n"),
        ("Old.qml", "import QtQuick\n\nShaderEffect { }\n"),
    ]);
    assert_eq!(
        gpu(&analysis),
        [
            "Glow.qml:3:1: ShaderEffect",
            "Main.qml:5:5: ShaderEffect",
            "Main.qml:7:5: View3D",
        ]
    );
    // No dependency the program links by name.
    assert!(needs(&analysis).is_empty(), "{:?}", needs(&analysis));
}

#[test]
fn ljos_dialect_needs_the_gpu_through_its_own_modules() {
    let (analysis, _) = analyse(&[(
        "Main.ljos",
        "import Ljos.Scene3D\n\nItem {\n    ShaderItem { }\n    View3D { }\n}\n",
    )]);
    assert_eq!(
        gpu(&analysis),
        ["Main.ljos:4:5: ShaderItem", "Main.ljos:5:5: View3D"],
        "{:?}",
        analysis.reach.modules
    );
}

#[test]
fn a_shader_file_needs_the_gpu_where_it_is_placed_and_not_where_it_is_imported() {
    let files = |body: &str| {
        analyse(&[
            (
                "Main.ljos",
                &format!("import Ljos.Ui\nimport \"fx/tint.frag\" as Tint\n\nItem {{\n{body}}}\n"),
            ),
            (
                "fx/tint.frag",
                "#version 440\nlayout(location = 0) out vec4 color;\n\
                 void main() { color = vec4(1.0); }\n",
            ),
        ])
        .0
    };
    let placed = files("    Tint { }\n    Item { Tint { } }\n");
    assert_eq!(
        gpu(&placed),
        ["Main.ljos:5:5: tint.frag", "Main.ljos:6:12: tint.frag"]
    );
    let imported = files("    property Tint glow: null\n");
    assert!(gpu(&imported).is_empty(), "{:?}", gpu(&imported));
}

#[test]
fn a_type_made_by_its_module_and_name_needs_the_gpu() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nItem {\n    \
         Component.onCompleted: Qt.createComponent(\"QtQuick\", \"ShaderEffect\")\n}\n",
    )]);
    let places = gpu(&analysis);
    assert_eq!(places.len(), 1, "{places:?}");
    assert!(
        places[0].starts_with("Main.qml:4:") && places[0].ends_with(": ShaderEffect"),
        "{places:?}"
    );
}

/// A script's own `Qt.createComponent`, whichever kind of script it is and
/// whoever imports it. Its line is the file's, though the compiler has
/// rewritten what is above it.
#[test]
fn a_type_a_script_makes_by_its_module_and_name_needs_the_gpu() {
    let make = "Qt.createComponent(\"QtQuick\", \"ShaderEffect\")";
    let importer = |import: &str, call: &str| {
        format!("import QtQuick\n{import}\n\nItem {{\n    Component.onCompleted: {call}\n}}\n")
    };
    let classic = format!("// the glow\nfunction glow() {{\n    return {make}\n}}\n");
    let module = format!("export function glow() {{\n    return {make}\n}}\n");
    let matched = format!(
        "export function kind(x: number): string {{\n    return match (x) {{\n        \
         when 1: \"one\";\n        default: \"many\";\n    }}\n}}\n\n\
         export function glow(): unknown {{\n    return {make}\n}}\n"
    );
    for (name, text, line) in [
        ("glow.js", classic.clone(), 3),
        ("glow.mjs", module.clone(), 2),
        ("glow.ts", module.clone(), 2),
        ("glow.lts", matched, 9),
    ] {
        let main = importer(&format!("import \"{name}\" as Glow"), "Glow.glow()");
        let (analysis, _) = analyse(&[("Main.qml", &main), (name, &text)]);
        assert_eq!(
            gpu(&analysis),
            [format!("{name}:{line}: ShaderEffect")],
            "{text}"
        );
        assert!(
            natives(&analysis, "QtQuick").contains("ShaderEffect"),
            "a shaken build links what the script makes: {:?}",
            analysis.reach.modules
        );
    }
    // A script only another script imports.
    let main = importer("import \"outer.js\" as Outer", "Outer.glow()");
    let (analysis, _) = analyse(&[
        ("Main.qml", &main),
        (
            "outer.js",
            ".import \"glow.js\" as Glow\nfunction glow() { return Glow.glow() }\n",
        ),
        ("glow.js", &classic),
    ]);
    assert_eq!(gpu(&analysis), ["glow.js:3: ShaderEffect"]);
    // What it only names, or makes of what the processor draws.
    let main = importer("import \"glow.js\" as Glow", "Glow.glow()");
    let (analysis, _) = analyse(&[
        ("Main.qml", &main),
        (
            "glow.js",
            "function glow() {\n    say(\"QtQuick\", \"ShaderEffect\")\n    \
             return Qt.createComponent(\"QtQuick\", \"Text\")\n}\n",
        ),
    ]);
    assert!(gpu(&analysis).is_empty(), "{:?}", gpu(&analysis));
}

/// A file an author wrote, where the compiler puts a shader's type.
#[test]
fn a_component_named_as_a_shaders_type_is_the_authors() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nItem {\n    Loader { source: \"glow.frag/Shader.qml\" }\n}\n",
        ),
        (
            "glow.frag/Shader.qml",
            "import QtQuick\n\nItem {\n    ShaderEffect { }\n}\n",
        ),
    ]);
    assert_eq!(gpu(&analysis), ["glow.frag/Shader.qml:4:5: ShaderEffect"]);
}

/// The windows whose colour lets what is behind them through.
fn see_through(analysis: &Analysis) -> Vec<String> {
    let windows = &analysis.reach.see_through;
    windows.iter().map(ToString::to_string).collect()
}

#[test]
fn a_window_is_seen_through_where_its_colour_is_written_so() {
    let window = |colour: &str| {
        let main = format!(
            "import QtQuick\n\nWindow {{\n    id: root\n    property bool glass\n    \
             property color theme\n    color: {colour}\n    \
             Rectangle {{ color: \"transparent\" }}\n}}\n"
        );
        see_through(&analyse(&[("Main.qml", &main)]).0)
    };
    for colour in [
        "\"transparent\"",
        "\"#80ffffff\"",
        "Qt.rgba(0, 0, 0, 0.5)",
        "Qt.alpha(theme, 0.5)",
        "glass ? \"transparent\" : \"white\"",
    ] {
        assert_eq!(window(colour), ["Main.qml:3:1: Window"], "{colour}");
    }
    for colour in ["\"white\"", "\"#ff102030\"", "Qt.rgba(0, 0, 0, 1)", "theme"] {
        assert!(window(colour).is_empty(), "{colour}: {:?}", window(colour));
    }
}

#[test]
fn a_window_is_seen_through_by_any_of_its_names() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\nimport QtQuick.Controls\n\nApplicationWindow {\n    \
             color: \"transparent\"\n    Glass { }\n    Dim { color: \"#80000000\" }\n    \
             Window {\n        id: late\n    }\n    Item {\n        states: State {\n            \
             PropertyChanges { target: late; color: \"transparent\" }\n        }\n    }\n}\n",
        ),
        (
            "Glass.qml",
            "import QtQuick\n\nWindow { color: \"transparent\" }\n",
        ),
        ("Dim.qml", "import QtQuick\n\nWindow { }\n"),
        (
            "Old.qml",
            "import QtQuick\n\nWindow { color: \"transparent\" }\n",
        ),
    ]);
    assert_eq!(
        see_through(&analysis),
        [
            "Glass.qml:3:1: Window",
            "Main.qml:4:1: ApplicationWindow",
            "Main.qml:7:5: Dim",
            "Main.qml:8:5: Window",
        ]
    );
    assert!(gpu(&analysis).is_empty(), "{:?}", gpu(&analysis));
    // In Ljós's dialect too.
    let (analysis, _) = analyse(&[(
        "Main.ljos",
        "import Ljos.Ui\n\nWindow {\n    color: rgba(0, 0, 0, 0.5)\n}\n",
    )]);
    assert_eq!(see_through(&analysis), ["Main.ljos:3:1: Window"]);
}

#[test]
fn a_type_the_processor_draws_needs_no_gpu() {
    // A test of a type (`is`) and a property's type make nothing.
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\nimport QtQuick.Effects\n\nItem {\n    \
         property ShaderEffect glow\n    \
         MultiEffect { blurEnabled: true }\n    Canvas { }\n}\n",
    )]);
    assert!(gpu(&analysis).is_empty(), "{:?}", gpu(&analysis));
    let json = analysis.reach.to_json().unwrap();
    assert!(!json.contains("\"gpu\""), "{json}");
}

#[test]
fn what_needs_the_gpu_is_read_back_from_the_reach() {
    let (analysis, _) = analyse(&[("Main.qml", "import QtQuick\n\nShaderEffect { }\n")]);
    let json = analysis.reach.to_json().unwrap();
    assert_eq!(reach::Reach::from_json(&json).unwrap(), analysis.reach);
}

#[test]
fn markdown_text_needs_the_markdown_reader() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nText {\n    text: \"# Hello\"\n    textFormat: Text.MarkdownText\n}\n",
    )]);
    // Markdown sets its code in the fixed-pitch face.
    assert_eq!(needs(&analysis), [Need::Markdown, Need::Monospace]);
    assert!(analysis.findings.is_empty(), "{:?}", analysis.findings);
}

#[test]
fn a_format_chosen_between_written_ones_is_seen() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nText {\n    property bool rich\n    \
         textFormat: rich ? Text.MarkdownText : Text.PlainText\n}\n",
    )]);
    assert_eq!(needs(&analysis), [Need::Markdown, Need::Monospace]);
    assert!(
        analysis.reach.dynamic.is_empty(),
        "{:?}",
        analysis.reach.dynamic
    );
    assert!(analysis.findings.is_empty(), "{:?}", analysis.findings);
}

#[test]
fn what_a_match_chooses_between_is_seen_as_what_a_condition_does() {
    let program = |picture: &str, format: &str| {
        format!(
            "import Ljos.Core\nimport Ljos.Ui\n\nItem {{\n    id: root\n    \
             property int kind: 0\n    Image {{ source: {picture} }}\n    \
             Text {{ text: \"x\"; format: {format} }}\n}}\n"
        )
    };
    let matched = program(
        "match (root.kind) { when 0: \"a.svg\"; default: \"b.svg\"; }",
        "match (root.kind) { when 0: Text.PlainText; default: Text.MarkdownText; }",
    );
    let conditional = program(
        "root.kind === 0 ? \"a.svg\" : \"b.svg\"",
        "root.kind === 0 ? Text.PlainText : Text.MarkdownText",
    );
    for text in [&matched, &conditional] {
        let (analysis, _) = analyse(&[("Main.ljos", text)]);
        assert_eq!(
            needs(&analysis),
            [Need::Markdown, Need::Monospace, Need::Svg],
            "{text}"
        );
        assert!(
            analysis.reach.dynamic.is_empty(),
            "{text}: {:?}",
            analysis.reach.dynamic
        );
    }
}

#[test]
fn a_computed_format_is_a_warning_that_names_markdown() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nItem {\n    property int format: Text.PlainText\n    \
         Text { text: \"Hello\"; textFormat: format }\n}\n",
    )]);
    assert!(
        analysis.reach.needs.is_empty(),
        "{:?}",
        analysis.reach.needs
    );
    let formats: Vec<_> = analysis
        .reach
        .dynamic
        .iter()
        .filter(|dynamic| dynamic.kind == DynamicKind::TextFormat)
        .collect();
    assert_eq!(formats.len(), 1, "{:?}", analysis.reach.dynamic);
    assert!(formats[0].keep.is_empty(), "{:?}", formats[0].keep);
    let warnings: Vec<_> = analysis
        .findings
        .iter()
        .filter(|finding| finding.diagnostic.code == Code::DynamicReach)
        .collect();
    assert_eq!(warnings.len(), 1, "{:?}", analysis.findings);
    assert!(
        warnings[0].diagnostic.message.contains("--with markdown"),
        "{}",
        warnings[0].diagnostic.message
    );
}

#[test]
fn a_format_set_through_an_alias_is_the_texts() {
    let label = (
        "Label.qml",
        "import QtQuick\n\nItem {\n    property alias format: text.textFormat\n    \
         Text {\n        id: text\n    }\n}\n",
    );
    let (analysis, _) = analyse(&[
        ("Main.qml", "import QtQuick\n\nLabel {\n    format: 3\n}\n"),
        label,
    ]);
    assert_eq!(needs(&analysis), [Need::Markdown, Need::Monospace]);
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nLabel {\n    property int chosen\n    format: chosen\n}\n",
        ),
        label,
    ]);
    assert!(
        analysis.reach.needs.is_empty(),
        "{:?}",
        analysis.reach.needs
    );
    assert_eq!(
        keeps(&analysis, DynamicKind::TextFormat),
        [Vec::<String>::new()]
    );
    // One the author declares as a number of their own is no format.
    let (analysis, _) = analyse(&[
        ("Main.qml", "import QtQuick\n\nNote {\n    format: 3\n}\n"),
        (
            "Note.qml",
            "import QtQuick\n\nText {\n    property int format\n}\n",
        ),
    ]);
    assert!(
        analysis.reach.needs.is_empty(),
        "{:?}",
        analysis.reach.needs
    );
}

#[test]
fn a_format_a_binding_object_sets_is_its_targets() {
    let main = |binding: &str| {
        let text = format!(
            "import QtQuick\n\nItem {{\n    property int chosen\n    \
             Text {{\n        id: label\n    }}\n    {binding}\n}}\n"
        );
        analyse(&[("Main.qml", text.as_str())]).0
    };
    let markdown = main("Binding { target: label; property: \"textFormat\"; value: 3 }");
    assert_eq!(needs(&markdown), [Need::Markdown, Need::Monospace]);
    let on = main("Text {\n        Binding on textFormat { value: 3 }\n    }");
    assert_eq!(needs(&on), [Need::Markdown, Need::Monospace]);
    let computed = main("Binding { target: label; property: \"textFormat\"; value: chosen }");
    assert!(
        computed.reach.needs.is_empty(),
        "{:?}",
        computed.reach.needs
    );
    assert_eq!(
        keeps(&computed, DynamicKind::TextFormat),
        [Vec::<String>::new()]
    );
    // What a binding sets on a property that is no format says nothing.
    let width = main("Binding { target: label; property: \"width\"; value: 3 }");
    assert!(width.reach.needs.is_empty(), "{:?}", width.reach.needs);
    assert!(width.reach.dynamic.is_empty(), "{:?}", width.reach.dynamic);
}

#[test]
fn a_format_a_state_sets_on_a_target_not_known_may_be_markdown() {
    let main = |changes: &str| {
        let text = format!(
            "import QtQuick\n\nItem {{\n    property int chosen\n    \
             Loader {{\n        id: loader\n    }}\n    \
             states: State {{\n        name: \"on\"\n        \
             PropertyChanges {{\n            target: loader.item\n            \
             {changes}\n        }}\n    }}\n}}\n"
        );
        analyse(&[("Main.qml", text.as_str())]).0
    };
    assert_eq!(
        needs(&main("textFormat: 3")),
        [Need::Markdown, Need::Monospace]
    );
    let computed = main("textFormat: chosen");
    assert!(
        computed.reach.needs.is_empty(),
        "{:?}",
        computed.reach.needs
    );
    assert_eq!(
        keeps(&computed, DynamicKind::TextFormat),
        [Vec::<String>::new()]
    );
    // The PropertyChanges's own, and what is no format, say nothing.
    let other = main("explicit: true; width: 3");
    assert!(other.reach.needs.is_empty(), "{:?}", other.reach.needs);
    assert!(other.reach.dynamic.is_empty(), "{:?}", other.reach.dynamic);
}

#[test]
fn a_computed_address_of_a_markdown_file_needs_the_reader() {
    let (written, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nTextEdit {\n    textDocument.source: \"docs/intro.md\"\n}\n",
    )]);
    assert_eq!(needs(&written), [Need::Markdown, Need::Monospace]);
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nTextEdit {\n    property string page: \"intro\"\n    \
         textDocument.source: \"docs/\" + page + \".md\"\n}\n",
    )]);
    assert_eq!(needs(&analysis), [Need::Markdown, Need::Monospace]);
}

#[test]
fn a_computed_format_says_nothing_where_markdown_is_linked_anyway() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nColumn {\n    property int format: Text.PlainText\n    \
         Text { textFormat: format }\n    Text { textFormat: Text.MarkdownText }\n}\n",
    )]);
    assert_eq!(needs(&analysis), [Need::Markdown, Need::Monospace]);
    assert!(
        analysis.reach.dynamic.is_empty(),
        "{:?}",
        analysis.reach.dynamic
    );
    assert!(analysis.findings.is_empty(), "{:?}", analysis.findings);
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

/// The files nothing reaches from `Main`, which the check says are unused.
fn unreached(analysis: &Analysis) -> BTreeSet<String> {
    analysis
        .findings
        .iter()
        .filter(|finding| finding.diagnostic.code == Code::UnreachedFile)
        .map(|finding| finding.file.clone())
        .collect()
}

fn warnings(analysis: &Analysis) -> Vec<String> {
    analysis
        .findings
        .iter()
        .filter(|finding| finding.diagnostic.code == Code::DynamicReach)
        .map(|finding| finding.line(&finding.file))
        .collect()
}

fn keeps(analysis: &Analysis, kind: DynamicKind) -> Vec<Vec<String>> {
    analysis
        .reach
        .dynamic
        .iter()
        .filter(|dynamic| dynamic.kind == kind)
        .map(|dynamic| dynamic.keep.clone())
        .collect()
}

#[test]
fn a_file_a_test_may_load_is_not_said_to_be_unused() {
    let (analysis, _) = analyse(&[
        ("Main.qml", "import QtQuick\n\nItem {\n}\n"),
        (
            "tst_navigation.qml",
            "import QtQuick\n\nItem {\n    property string page: \"pages/\"\n    \
             Loader {\n        source: page + \"Details.qml\"\n    }\n}\n",
        ),
        ("pages/Details.qml", "import QtQuick\n\nItem {\n}\n"),
        ("Old.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    assert_eq!(unreached(&analysis), set(&["Old.qml"]));
    // The program's own report is still what Main reaches.
    assert_eq!(analysis.reach.files, set(&["Main.qml"]));
}

#[test]
fn what_a_kept_file_reaches_is_not_said_to_be_unused() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nItem {\n    property string page: \"pages/\"\n    \
             Loader {\n        source: page + \"Details.qml\"\n    }\n}\n",
        ),
        (
            "pages/Details.qml",
            "import QtQuick\nimport \"../parts\"\n\nItem {\n    Gauge {\n    }\n}\n",
        ),
        ("parts/Gauge.qml", "import QtQuick\n\nItem {\n}\n"),
        ("parts/Dial.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    assert_eq!(unreached(&analysis), set(&["parts/Dial.qml"]));
}

#[test]
fn a_kept_file_only_a_component_of_is_used_still_reaches_from_its_root() {
    let (analysis, _) = analyse(&[
        (
            "Main.ljos",
            "import { Badge } from \"./Kit.ljos\"\n\nItem {\n    property string page\n    \
             Badge {\n    }\n    Loader {\n        source: `${page}Kit.ljos`\n    }\n}\n",
        ),
        (
            "Kit.ljos",
            "Item {\n    export component Badge: Rectangle {\n    }\n\n    Detail {\n    }\n}\n",
        ),
        ("Detail.ljos", "Item {\n}\n"),
        ("Old.ljos", "Item {\n}\n"),
    ]);
    // Main walks `Badge` alone; the Loader may load Kit.ljos's root,
    // which places Detail.
    assert_eq!(keeps(&analysis, DynamicKind::Loader), [["*Kit.ljos"]]);
    assert_eq!(unreached(&analysis), set(&["Old.ljos"]));
}

#[test]
fn a_type_only_a_script_names_is_reached_and_a_computed_name_keeps_each() {
    let main = "import QtQuick\nimport \"kinds.js\" as Kinds\n\nItem {\n    \
                property bool named: Kinds.is(parent, \"Text\")\n}\n";
    let types = |script: &str| {
        let (analysis, _) = analyse(&[("Main.qml", main), ("kinds.js", script)]);
        let told = analysis
            .findings
            .iter()
            .filter(|finding| finding.diagnostic.code == Code::DynamicReach)
            .map(|finding| finding.file.clone())
            .collect::<Vec<_>>();
        let names = analysis.reach.modules.values().flatten().cloned();
        (
            names.collect::<BTreeSet<_>>(),
            keeps(&analysis, DynamicKind::Type),
            told,
        )
    };
    // `Nothing` is undefined in any build: there is nothing to keep.
    let (names, kept, told) = types(
        ".import QtQuick as Q\n\
         function is(o) { return o instanceof Q.Rectangle || o instanceof Q.Nothing }\n",
    );
    assert_eq!(names, set(&["Item", "Rectangle"]));
    assert!(kept.is_empty() && told.is_empty(), "{kept:?} {told:?}");

    // Nothing is missing then, so nothing is told.
    let (names, kept, told) =
        types(".import QtQuick as Q\nfunction is(o, name) { return o instanceof Q[name] }\n");
    for name in ["Item", "Rectangle", "ListView", "Text"] {
        assert!(names.contains(name), "{name} in {names:?}");
    }
    assert!(kept.is_empty() && told.is_empty(), "{kept:?} {told:?}");
}

#[test]
fn a_type_a_script_names_by_its_importers_imports_is_reached() {
    let types = |script: &str| {
        let (analysis, _) = analyse(&[
            (
                "Main.qml",
                "import QtQuick\nimport QtQuick as Q\nimport \"kit\" as K\n\
                 import \"kinds.js\" as Kinds\n\n\
                 Item {\n    property bool plain: Kinds.is(this, \"Text\")\n}\n",
            ),
            ("kit/Dial.qml", "import QtQuick\n\nItem {\n}\n"),
            ("kit/Knob.qml", "import QtQuick\n\nItem {\n}\n"),
            ("kinds.js", script),
        ]);
        let names = analysis.reach.modules.values().flatten().cloned();
        (
            names.collect::<BTreeSet<_>>(),
            analysis.reach.files.clone(),
            keeps(&analysis, DynamicKind::Type),
        )
    };
    let (names, files, kept) = types(
        "function is(o) { return o instanceof Rectangle || o instanceof Q.Text\n\
         || o instanceof K[\"Dial\"] || o instanceof Q.Nothing\n\
         || o instanceof Q[\"ListView\"] }\n",
    );
    assert_eq!(names, set(&["Item", "ListView", "Rectangle", "Text"]));
    assert_eq!(files, set(&["Main.qml", "kit/Dial.qml"]));
    assert!(kept.is_empty(), "{kept:?}");

    // A cast names its type as `instanceof` does.
    let (names, files, _) = types("function is(o) { return (o as Text) ?? (o as K.Dial) }\n");
    assert_eq!(names, set(&["Item", "Text"]));
    assert_eq!(files, set(&["Main.qml", "kit/Dial.qml"]));

    // Which one is not written: every type it may be, and nothing told.
    let (_, files, kept) = types("function is(o, name) { return o instanceof K[name] }\n");
    assert_eq!(files, set(&["Main.qml", "kit/Dial.qml", "kit/Knob.qml"]));
    assert!(kept.is_empty(), "{kept:?}");
    let (names, _, kept) = types("function is(o, name) { return o instanceof Q[name] }\n");
    for name in ["Item", "Rectangle", "ListView", "Text"] {
        assert!(names.contains(name), "{name} in {names:?}");
    }
    assert!(kept.is_empty(), "{kept:?}");

    // One with an import of its own is given none of them.
    let (names, _, _) =
        types(".import QtQml as M\nfunction is(o) { return o instanceof Rectangle }\n");
    assert_eq!(names, set(&["Item"]));
}

#[test]
fn a_type_made_by_its_module_and_name_keeps_no_file() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nItem {\n    property string uri: \"QtQuick\"\n    \
             property string kind: \"Text\"\n    \
             Component.onCompleted: Qt.createComponent(uri, `${kind}`)\n}\n",
        ),
        ("Old.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    assert_eq!(keeps(&analysis, DynamicKind::Type), [["*.*"]]);
    assert_eq!(unreached(&analysis), set(&["Old.qml"]));
}

#[test]
fn an_address_with_a_query_reaches_its_file() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nItem {\n    Loader {\n        \
             source: \"Page.qml?generation=3\"\n    }\n    \
             Component.onCompleted: Qt.createComponent(\"Other.qml#top\")\n}\n",
        ),
        ("Page.qml", "import QtQuick\n\nItem {\n}\n"),
        ("Other.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    let reach = &analysis.reach;
    assert_eq!(reach.files, set(&["Main.qml", "Other.qml", "Page.qml"]));
    assert!(reach.assets.is_empty(), "{:?}", reach.assets);
    assert!(reach.unresolved.is_empty(), "{:?}", reach.unresolved);
    assert!(unreached(&analysis).is_empty(), "{:?}", analysis.findings);
}

#[test]
fn a_file_address_reaches_its_file_from_the_project_root() {
    // The engine keys a project file `file:///{key}.qml`, so a Loader
    // given that address loads the page; nothing may call it unused.
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nItem {\n    Loader {\n        \
             source: \"file:///pages/Page.qml\"\n    }\n}\n",
        ),
        ("pages/Page.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    let reach = &analysis.reach;
    assert!(reach.files.contains("pages/Page.qml"), "{:?}", reach.files);
    assert!(reach.unresolved.is_empty(), "{:?}", reach.unresolved);
    assert!(unreached(&analysis).is_empty(), "{:?}", analysis.findings);
}

#[test]
fn an_address_that_is_all_computed_may_name_a_file_of_either_api() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nItem {\n    id: root\n    property string page\n    \
             Loader {\n        source: root.page\n    }\n    \
             Loader {\n        source: \"pages/\" + root.page + \".qml\"\n    }\n}\n",
        ),
        ("Page.ljos", "Item {\n}\n"),
        ("pages/Settings.ljos", "Item {\n}\n"),
    ]);
    assert_eq!(
        keeps(&analysis, DynamicKind::Loader),
        [
            vec!["*.qml".to_owned(), "*.ljos".to_owned()],
            vec!["*.qml".to_owned()]
        ]
    );
    assert!(unreached(&analysis).is_empty(), "{:?}", analysis.findings);
}

#[test]
fn a_computed_part_stepped_back_over_may_hold_directories() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nItem {\n    property string route\n    \
             Loader {\n        source: \"pages/\" + route + \"/../Details.qml\"\n    }\n}\n",
        ),
        ("pages/admin/Details.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    assert_eq!(keeps(&analysis, DynamicKind::Loader), [["*Details.qml"]]);
    assert!(unreached(&analysis).is_empty(), "{:?}", analysis.findings);
}

#[test]
fn a_computed_part_may_step_out_of_the_directory_written_before_it() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nItem {\n    property string name: \"../Help\"\n    \
             Loader {\n        source: \"pages/\" + name + \".qml\"\n    }\n}\n",
        ),
        ("pages/Details.qml", "import QtQuick\n\nItem {\n}\n"),
        ("Help.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    // `pages/../Help.qml` is `Help.qml` to the engine.
    assert_eq!(keeps(&analysis, DynamicKind::Loader), [["*.qml"]]);
    assert!(unreached(&analysis).is_empty(), "{:?}", analysis.findings);
}

#[test]
fn what_a_state_sets_is_its_targets() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nItem {\n    Image {\n        id: picture\n    }\n    \
             Loader {\n        id: loader\n    }\n    \
             states: State {\n        name: \"on\"\n        \
             PropertyChanges {\n            target: picture\n            \
             source: \"icons/active.png\"\n        }\n        \
             PropertyChanges {\n            loader.source: \"Page.qml\"\n        }\n    }\n}\n",
        ),
        ("Page.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    let reach = &analysis.reach;
    assert_eq!(reach.assets, set(&["icons/active.png"]));
    assert_eq!(reach.files, set(&["Main.qml", "Page.qml"]));
}

#[test]
fn a_state_sets_the_id_of_its_own_component() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nItem {\n    \
         component Card: Item {\n        Image {\n            id: pane\n        }\n    }\n    \
         Image {\n        id: pane\n    }\n    \
         states: State {\n        name: \"on\"\n        \
         PropertyChanges {\n            pane.source: \"icons/active.png\"\n        }\n    }\n}\n",
    )]);
    // Card's `pane` is its own: the state's is Main's Image.
    assert_eq!(analysis.reach.assets, set(&["icons/active.png"]));
}

#[test]
fn a_state_whose_target_is_not_known_keeps_what_it_may_load() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nItem {\n    property string page\n    \
             Loader {\n        id: loader\n    }\n    \
             states: State {\n        name: \"on\"\n        \
             PropertyChanges {\n            target: loader.item\n            \
             source: \"pages/\" + page + \".qml\"\n        }\n    }\n}\n",
        ),
        ("pages/Help.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    assert_eq!(keeps(&analysis, DynamicKind::Loader), [["*.qml"]]);
    // Not known to be a url: kept, and not warned of.
    assert!(warnings(&analysis).is_empty(), "{:?}", analysis.findings);
    assert!(unreached(&analysis).is_empty(), "{:?}", analysis.findings);
}

#[test]
fn an_alias_of_a_loaders_source_is_its_source() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nShell {\n    property string name: \"Help\"\n    \
             page: \"pages/\" + name + \".qml\"\n}\n",
        ),
        (
            "Shell.qml",
            "import QtQuick\n\nItem {\n    property alias page: loader.source\n    \
             Loader {\n        id: loader\n    }\n}\n",
        ),
        ("pages/Help.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    assert_eq!(keeps(&analysis, DynamicKind::Loader), [["*.qml"]]);
    assert_eq!(warnings(&analysis).len(), 1, "{:?}", analysis.findings);
    assert!(unreached(&analysis).is_empty(), "{:?}", analysis.findings);
}

#[test]
fn a_renamed_import_reads_the_name_it_is_exported_as() {
    let (analysis, _) = analyse(&[
        (
            "logic.lts",
            "export function count(n: number): number {\n  return n\n}\n\
             export function other(n: number): number {\n  return n\n}\n",
        ),
        (
            "Main.ljos",
            "import { count as tally } from \"./logic.lts\"\nItem {\n  \
             property int size: tally(2)\n}\n",
        ),
    ]);
    let scripts = &analysis.reach.scripts;
    assert_eq!(
        scripts.values().collect::<Vec<_>>(),
        [&set(&["count"])],
        "{scripts:?}"
    );
}

#[test]
fn a_text_edited_after_its_file_compiled_is_not_read() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    std::fs::write(
        dir.path().join("logic.lts"),
        "export function count(n: number): number {\n  return n\n}\n\
         export function other(n: number): number {\n  return n\n}\n",
    )
    .expect("written");
    std::fs::write(
        dir.path().join("Main.ljos"),
        "import { count as tally } from \"./logic.lts\"\nItem {\n  \
         property int size: tally(2)\n}\n",
    )
    .expect("written");
    let results = compile_project(dir.path()).expect("readable");
    // The file as it is after an edit the compiled file does not have:
    // the compiled code still calls `count`.
    let edited = "import { other as tally } from \"./logic.lts\"\nItem {\n  \
                  property int size: tally(2)\n}\n";
    let files: Vec<ReachFile<'_>> = results
        .iter()
        .map(|result| ReachFile {
            key: &result.key,
            compiled: &result.result.as_ref().expect("compiles").file,
            source: (result.key == "Main").then_some(edited),
        })
        .collect();
    let analysis = reach::analyse(&files, Some("Main"), QtTypeOracle);
    // Without the text it compiled from, any name of the module may be
    // read; never the edit's `other` alone.
    let scripts = &analysis.reach.scripts;
    assert_eq!(
        scripts.values().collect::<Vec<_>>(),
        [&set(&["*"])],
        "{scripts:?}"
    );
}

#[test]
fn a_component_made_with_a_computed_mode_is_made_by_its_address() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nItem {\n    property int mode: Component.PreferSynchronous\n    \
             property string name: \"Help\"\n    \
             Component.onCompleted: Qt.createComponent(\"pages/\" + name + \".qml\", mode)\n}\n",
        ),
        ("pages/Help.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    assert_eq!(keeps(&analysis, DynamicKind::Component), [["*.qml"]]);
    assert!(
        keeps(&analysis, DynamicKind::Type).is_empty(),
        "{:?}",
        analysis.reach.dynamic
    );
    assert!(unreached(&analysis).is_empty(), "{:?}", analysis.findings);
}

#[test]
fn a_component_made_by_an_address_with_no_extension_and_a_computed_mode_is_reached() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nItem {\n    property int mode: Component.PreferSynchronous\n    \
             Component.onCompleted: Qt.createComponent(\"pages/Help\", mode)\n}\n",
        ),
        ("pages/Help.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    assert!(
        analysis.reach.files.contains("pages/Help.qml"),
        "{:?}",
        analysis.reach.files
    );
    assert!(unreached(&analysis).is_empty(), "{:?}", analysis.findings);
}

#[test]
fn a_module_made_by_its_name_and_a_computed_type_is_no_unresolved_address() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nItem {\n    property string kind: \"Rectangle\"\n    \
         Component.onCompleted: Qt.createComponent(\"QtQuick\", kind)\n}\n",
    )]);
    assert!(
        analysis.reach.unresolved.is_empty(),
        "{:?}",
        analysis.reach.unresolved
    );
}

#[test]
fn a_picture_named_as_a_component_is_kept_as_a_picture() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nItem {\n    Image {\n        source: \"Badge.png\"\n    }\n}\n",
        ),
        ("Badge.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    assert_eq!(analysis.reach.assets, set(&["Badge.png"]));
    assert_eq!(unreached(&analysis), set(&["Badge.qml"]));
}

#[test]
fn a_computed_qrc_address_on_a_components_root_is_from_the_project_root() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\nimport \"parts\"\n\nItem {\n    Chooser {\n    }\n}\n",
        ),
        (
            "parts/Chooser.qml",
            "import QtQuick\n\nLoader {\n    property string page: \"Help\"\n    \
             source: \"qrc:/pages/\" + page + \".qml\"\n}\n",
        ),
        ("pages/Help.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    assert_eq!(keeps(&analysis, DynamicKind::Loader), [["*.qml"]]);
    assert!(unreached(&analysis).is_empty(), "{:?}", analysis.findings);
}

#[test]
fn set_source_on_what_is_no_loader_loads_nothing() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nItem {\n    property string page\n    \
             QtObject {\n        id: settings\n        property string kept\n        \
             function setSource(value) { kept = value }\n    }\n    \
             Loader {\n        id: loader\n    }\n    \
             Component.onCompleted: {\n        settings.setSource(page)\n        \
             loader.setSource(page + \"Page.qml\")\n    }\n}\n",
        ),
        ("Old.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    assert_eq!(keeps(&analysis, DynamicKind::Component), [["*Page.qml"]]);
    assert_eq!(warnings(&analysis).len(), 1, "{:?}", analysis.findings);
    assert_eq!(unreached(&analysis), set(&["Old.qml"]));
}

#[test]
fn a_url_on_a_components_root_may_be_read_beside_the_file_that_places_it() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\nimport \"parts\"\n\nItem {\n    Chooser {\n    }\n}\n",
        ),
        (
            "parts/Chooser.qml",
            "import QtQuick\n\nLoader {\n    source: \"Page.qml\"\n}\n",
        ),
        ("Page.qml", "import QtQuick\n\nItem {\n}\n"),
    ]);
    // Beside Chooser.qml, and beside whatever places it, silently.
    assert_eq!(keeps(&analysis, DynamicKind::Loader), [["*Page.qml"]]);
    assert!(warnings(&analysis).is_empty(), "{:?}", analysis.findings);
    assert!(unreached(&analysis).is_empty(), "{:?}", analysis.findings);
}

#[test]
fn text_set_in_monospace_needs_the_fixed_pitch_face() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nColumn {\n    Text { text: \"ls -l\"; font.family: \"monospace\" }\n    \
         Text { text: \"Run <code>ljos check</code>\"; textFormat: Text.RichText }\n}\n",
    )]);
    assert_eq!(needs(&analysis), [Need::Monospace]);
}

#[test]
fn a_font_packed_as_woff_needs_its_reader() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nItem {\n    FontLoader { source: \"fonts/Icons.woff2\" }\n}\n",
    )]);
    assert_eq!(needs(&analysis), [Need::Woff]);
}

#[test]
fn a_picture_needs_the_reader_of_the_format_written_out() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nColumn {\n    Image { source: \"icons/logo.svg\" }\n    \
         Image { source: \"photo.JPG\" }\n    \
         AnimatedImage { source: \"data:image/gif;base64,R0lGODlhAQABAAAAACw=\" }\n    \
         Image { source: \"plain.png\" }\n}\n",
    )]);
    assert_eq!(needs(&analysis), [Need::Gif, Need::Jpeg, Need::Svg]);
    assert!(keeps(&analysis, DynamicKind::Picture).is_empty());
}

#[test]
fn a_computed_picture_source_needs_every_reader_and_says_where() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nItem {\n    property string name\n    Image { source: name }\n}\n",
    )]);
    assert_eq!(needs(&analysis), Need::PICTURES);
    let places: Vec<(String, u32)> = analysis
        .reach
        .dynamic
        .iter()
        .filter(|dynamic| dynamic.kind == DynamicKind::Picture)
        .map(|dynamic| (dynamic.file.clone(), dynamic.line))
        .collect();
    assert_eq!(places, [("Main.qml".to_owned(), 5)]);
}

#[test]
fn a_type_that_decodes_its_own_pictures_says_so_rather_than_asking_for_an_extension() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\nimport Ljos.Lottie\n\nItem {\n    \
         LottieAnimation { source: \"dance.json\" }\n}\n",
    )]);
    assert_eq!(needs(&analysis), Need::PICTURES);
    let kinds: Vec<(DynamicKind, u32)> = analysis
        .reach
        .dynamic
        .iter()
        .filter(|dynamic| {
            matches!(
                dynamic.kind,
                DynamicKind::Picture | DynamicKind::PictureType
            )
        })
        .map(|dynamic| (dynamic.kind, dynamic.line))
        .collect();
    assert_eq!(kinds, [(DynamicKind::PictureType, 5)]);
}

#[test]
fn a_computed_picture_source_with_its_extension_written_needs_that_reader() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nItem {\n    property string name\n    \
         Image { source: \"icons/\" + name + \".svg\" }\n    \
         Image { source: \"thumbs/\" + name + \".png\" }\n}\n",
    )]);
    assert_eq!(needs(&analysis), [Need::Svg]);
    assert!(keeps(&analysis, DynamicKind::Picture).is_empty());
}

#[test]
fn a_picture_from_the_network_whose_address_names_no_format_needs_every_reader() {
    for source in [
        "\"https://example.org/photo.php?id=7\"",
        "\"https://example.org/photo?id=\" + name",
        "\"https://example.org/\" + name + \".php?id=7\"",
    ] {
        let text = format!(
            "import QtQuick\n\nItem {{\n    property string name\n    \
             Image {{ source: {source} }}\n}}\n"
        );
        let (analysis, _) = analyse(&[("Main.qml", text.as_str())]);
        let mut wanted = vec![Need::Network];
        wanted.extend(Need::PICTURES);
        wanted.sort();
        assert_eq!(needs(&analysis), wanted, "{source}");
        let kinds: Vec<DynamicKind> = analysis
            .reach
            .dynamic
            .iter()
            .map(|dynamic| dynamic.kind)
            .filter(|kind| matches!(kind, DynamicKind::Picture | DynamicKind::NetworkPicture))
            .collect();
        // From the network, not computed: no extension written out would
        // read fewer, since the server's bytes say what it sends.
        assert_eq!(kinds, [DynamicKind::NetworkPicture], "{source}");
    }
    // One that names its format reads that one; a PNG, none.
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nColumn {\n    Image { source: \"https://example.org/a.jpg?w=2\" }\n    \
         Image { source: \"https://example.org/b.png\" }\n    \
         Image { source: \"https://example.org/\" + name + \".jpg\" }\n    \
         Image { source: \"https://example.org/\" + name + \".png\" }\n    \
         property string name\n}\n",
    )]);
    assert_eq!(needs(&analysis), [Need::Jpeg, Need::Network]);
}

#[test]
fn a_computed_address_of_what_is_no_picture_needs_no_reader() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nItem {\n    property string name\n    \
         FontLoader { source: name }\n    Loader { source: name }\n}\n",
    )]);
    assert!(
        !needs(&analysis)
            .iter()
            .any(|need| Need::PICTURES.contains(need)),
        "{:?}",
        analysis.reach.needs
    );
}

#[test]
fn a_lottie_animation_or_a_texture_made_by_a_script_may_hold_pictures_of_any_format() {
    for (module, name) in [
        ("Qt.labs.lottieqt", "LottieAnimation"),
        ("Ljos.Lottie", "LottieAnimation"),
        ("QtQuick3D", "TextureData"),
    ] {
        let mut reach = reach::Reach {
            version: reach::VERSION,
            ..Default::default()
        };
        reach.modules.insert(module.to_owned(), set(&[name]));
        assert_eq!(
            reach::type_needs(&reach).into_iter().collect::<Vec<_>>(),
            Need::PICTURES,
            "{module} {name}"
        );
    }
}

#[test]
fn a_script_that_orders_by_the_locale_needs_the_collator() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nListView {\n    property var names: []\n    \
         model: names.slice().sort((a, b) => a.localeCompare(b))\n}\n",
    )]);
    assert_eq!(needs(&analysis), [Need::Collation]);
}

#[test]
fn the_characters_written_are_those_of_the_strings_reached() {
    let (analysis, _) = analyse(&[
        (
            "Main.qml",
            "import QtQuick\n\nColumn {\n    property int count\n    Text { text: \"\\ue88a\" }\n    \
             Text { text: qsTr(\"Total\") + \": \" + count }\n}\n",
        ),
        (
            "Unused.qml",
            "import QtQuick\n\nText { text: \"\u{00e6}\" }\n",
        ),
    ]);
    let characters = &analysis.reach.characters;
    assert!(characters.contains('\u{e88a}'), "{characters:?}");
    assert!(
        characters.contains('T') && characters.contains(':'),
        "{characters:?}"
    );
    // What nothing reaches has no say in what a subset keeps.
    assert!(!characters.contains('\u{00e6}'), "{characters:?}");
    // In code point order, each once.
    let mut sorted: Vec<char> = characters.chars().collect();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.into_iter().collect::<String>(), *characters);
}

#[test]
fn a_text_translated_inside_an_expression_is_reached() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nText {\n    property int count\n    \
         text: qsTr(\"Total\") + \": \" + count\n}\n",
    )]);
    assert_eq!(
        analysis.reach.strings.get("Main"),
        Some(&set(&["Total"])),
        "{:?}",
        analysis.reach.strings
    );
    assert!(
        analysis.reach.translating.is_empty(),
        "{:?}",
        analysis.reach.translating
    );
}

#[test]
fn a_text_translated_by_a_computed_key_keeps_the_catalogue() {
    let (analysis, _) = analyse(&[(
        "Main.qml",
        "import QtQuick\n\nText {\n    property string key: \"Total\"\n    text: qsTr(key)\n}\n",
    )]);
    assert_eq!(analysis.reach.translating, set(&["Main.qml"]));
}

#[test]
fn a_character_made_from_its_number_is_told_of_where_a_font_is_named() {
    let glyph = "Text {\n        property int code: 0xe88a\n        text: String.fromCodePoint(code)\n    }";
    let warned = |analysis: &Analysis| {
        analysis
            .findings
            .iter()
            .filter(|finding| finding.diagnostic.code == Code::DynamicReach)
            .count()
    };
    let (analysis, _) = analyse(&[("Main.qml", &format!("import QtQuick\n\n{glyph}\n"))]);
    let glyphs: Vec<_> = analysis
        .reach
        .dynamic
        .iter()
        .filter(|dynamic| dynamic.kind == DynamicKind::Glyph)
        .collect();
    assert_eq!(glyphs.len(), 1, "{:?}", analysis.reach.dynamic);
    assert_eq!(warned(&analysis), 0, "{:?}", analysis.findings);
    let (analysis, _) = analyse(&[(
        "Main.qml",
        &format!(
            "import QtQuick\n\nItem {{\n    FontLoader {{ source: \"fonts/icons.ttf\" }}\n    {glyph}\n}}\n"
        ),
    )]);
    assert_eq!(warned(&analysis), 1, "{:?}", analysis.findings);
    let finding = analysis
        .findings
        .iter()
        .find(|finding| finding.diagnostic.code == Code::DynamicReach)
        .expect("the warning");
    assert!(
        finding.diagnostic.message.contains("--subset-font"),
        "{}",
        finding.diagnostic.message
    );
    assert_eq!(finding.diagnostic.severity, Severity::Warning);
}

#[test]
fn the_text_styles_written_are_reached_and_a_computed_one_is_placed() {
    let (analysis, _) = analyse(&[(
        "Main.ljos",
        "Column {\n    property bool on: false\n    property int big: 30\n    Text {\n        \
         text: \"a\"\n        font.size: 15\n        font.weight: on ? Font.DemiBold : \
         Font.Normal\n    }\n    Text {\n        text: \"b\"\n        font.size: big\n    }\n    \
         Text {\n        text: \"c\"\n        font.pointSize: 9\n        font.italic: true\n    \
         }\n}\n",
    )]);
    let reach = &analysis.reach;
    let styles: Vec<_> = reach
        .text_styles
        .iter()
        .map(|style| {
            (
                style.pixel_size,
                style.point_size.map(reach::PointSize::get),
                style.weight,
                style.italic,
            )
        })
        .collect();
    assert_eq!(
        styles,
        [
            // The computed size leaves the default's, and is placed.
            (None, None, 400, false),
            (None, Some(9.0), 400, true),
            (Some(15), None, 400, false),
            (Some(15), None, 600, false),
        ],
        "{:?}",
        reach.text_styles
    );
    let computed: Vec<_> = reach
        .dynamic
        .iter()
        .filter(|dynamic| dynamic.kind == DynamicKind::TextStyle)
        .map(|dynamic| (dynamic.file.as_str(), dynamic.line))
        .collect();
    assert_eq!(computed, [("Main.ljos", 11)], "{:?}", reach.dynamic);
    // Nothing is said of it to the author of a desktop build.
    assert!(
        analysis
            .findings
            .iter()
            .all(|finding| finding.diagnostic.code != Code::DynamicReach),
        "{:?}",
        analysis.findings
    );
}

/// Each style reached as (pixels, points, weight, italic).
fn sizes(reach: &reach::Reach) -> Vec<(Option<f64>, Option<f64>, u16, bool)> {
    reach
        .text_styles
        .iter()
        .map(|style| {
            (
                style.pixel_size.map(f64::from),
                style.point_size.map(reach::PointSize::get),
                style.weight,
                style.italic,
            )
        })
        .collect()
}

fn computed_styles(reach: &reach::Reach) -> Vec<(&str, u32)> {
    reach
        .dynamic
        .iter()
        .filter(|dynamic| dynamic.kind == DynamicKind::TextStyle)
        .map(|dynamic| (dynamic.file.as_str(), dynamic.line))
        .collect()
}

#[test]
fn a_size_that_draws_nothing_or_too_much_is_said_where_it_is_written() {
    let (analysis, _) = analyse(&[(
        "Main.ljos",
        "Column {\n    Text {\n        text: \"a\"\n        font.size: 0\n        font.weight: \
         Font.Bold\n    }\n    Text {\n        text: \"b\"\n        font.pointSize: -5\n    }\n    \
         Text {\n        text: \"c\"\n        font.pixelSize: 100000\n    }\n}\n",
    )]);
    let reach = &analysis.reach;
    // Each is known when it is written, so nothing is computed at runtime:
    // the runtime draws the first two at the default size.
    assert_eq!(computed_styles(reach), [], "{:?}", reach.dynamic);
    assert_eq!(
        sizes(reach),
        [(None, None, 400, false), (None, None, 700, false)],
        "{:?}",
        reach.text_styles
    );
    let said: Vec<_> = analysis
        .findings
        .iter()
        .filter(|finding| finding.diagnostic.code == Code::FontSize)
        .map(|finding| {
            assert_eq!(finding.diagnostic.severity, Severity::Warning);
            (
                finding.diagnostic.span.line,
                finding.diagnostic.message.as_str(),
            )
        })
        .collect();
    assert_eq!(said.len(), 3, "{:?}", analysis.findings);
    for (line, value) in [(4, "0 px"), (9, "-5 pt"), (13, "100000 px")] {
        assert!(
            said.iter()
                .any(|(at, message)| *at == line && message.contains(value)),
            "line {line} names {value}: {said:?}"
        );
    }
}

#[test]
fn a_pixel_size_is_cut_to_whole_pixels_and_a_point_size_kept_as_written() {
    let (analysis, _) = analyse(&[(
        "Main.ljos",
        // A fraction written straight to `pixelSize` is refused (an int
        // is expected), so it comes from a binding.
        "Column {\n    Text {\n        text: \"a\"\n        font.pixelSize: visible ? 19.999 : 12\n    }\n    \
         Text {\n        text: \"b\"\n        font.pointSize: 9.374\n    }\n}\n",
    )]);
    let styles = sizes(&analysis.reach);
    // The runtime takes a pixel size's whole part, and converts a point
    // size to pixels before rounding it.
    assert!(
        styles.contains(&(Some(19.0), None, 400, false)),
        "{styles:?}"
    );
    assert!(
        styles.contains(&(None, Some(9.374), 400, false)),
        "{styles:?}"
    );
}

#[test]
fn a_state_s_font_is_its_target_s_with_the_members_it_changes() {
    let (analysis, _) = analyse(&[(
        "Main.ljos",
        "Item {\n    Text {\n        id: label\n        text: \"a\"\n        font.size: 20\n    \
         }\n    Text {\n        id: other\n        text: \"b\"\n        font.size: 10\n        \
         font.weight: Font.DemiBold\n    }\n    states: [\n        State {\n            name: \
         \"big\"\n            PropertyChanges {\n                label.font.size: 40\n                \
         label.font.weight: Font.Bold\n            }\n        },\n        State {\n            \
         name: \"wide\"\n            PropertyChanges {\n                target: other\n                \
         font.pixelSize: 40\n            }\n        }\n    ]\n}\n",
    )]);
    let reach = &analysis.reach;
    assert_eq!(computed_styles(reach), [], "{:?}", reach.dynamic);
    let styles = sizes(reach);
    for style in [
        (Some(20.0), None, 400, false),
        (Some(10.0), None, 600, false),
        (Some(40.0), None, 700, false),
        (Some(40.0), None, 600, false),
    ] {
        assert!(styles.contains(&style), "{style:?} in {styles:?}");
    }
    assert_eq!(styles.len(), 4, "{styles:?}");
}

#[test]
fn a_property_named_font_is_a_font_only_when_it_holds_one() {
    let (analysis, _) = analyse(&[(
        "Main.ljos",
        "Column {\n    property string name: \"x\"\n    Item {\n        property string font: \
         name\n    }\n    Text {\n        id: other\n        text: \"a\"\n    }\n    Text {\n        \
         text: \"b\"\n        font: other.font\n    }\n}\n",
    )]);
    // The string is no font; the second Text's is computed.
    assert_eq!(
        computed_styles(&analysis.reach),
        [("Main.ljos", 12)],
        "{:?}",
        analysis.reach.dynamic
    );
}

#[test]
fn a_state_writing_a_target_s_whole_font_computes_it() {
    let (analysis, _) = analyse(&[(
        "Main.ljos",
        "Item {\n    Text {\n        id: label\n        text: \"a\"\n        font.size: 20\n    \
         }\n    Text {\n        id: other\n        text: \"b\"\n    }\n    states: [\n        \
         State {\n            name: \"s\"\n            PropertyChanges {\n                \
         label.font: other.font\n            }\n        }\n    ]\n}\n",
    )]);
    assert_eq!(
        computed_styles(&analysis.reach),
        [("Main.ljos", 15)],
        "{:?}",
        analysis.reach.dynamic
    );
}

#[test]
fn a_placed_component_s_font_starts_from_its_root_s() {
    let (analysis, _) = analyse(&[
        (
            "Label.ljos",
            "Text {\n    text: \"a\"\n    font.size: 20\n}\n",
        ),
        ("Badge.ljos", "Label {\n    font.italic: true\n}\n"),
        (
            "Main.ljos",
            "Column {\n    Badge {\n        font.weight: Font.Bold\n    }\n}\n",
        ),
    ]);
    let reach = &analysis.reach;
    assert_eq!(computed_styles(reach), [], "{:?}", reach.dynamic);
    // Each writes its members over the font of the root it places.
    assert_eq!(
        sizes(reach),
        [
            (Some(20.0), None, 400, false),
            (Some(20.0), None, 400, true),
            (Some(20.0), None, 700, true),
        ],
        "{:?}",
        reach.text_styles
    );
}

#[test]
fn a_state_s_point_size_does_not_draw_over_a_pixel_size() {
    let (analysis, _) = analyse(&[(
        "Main.ljos",
        "Item {\n    Text {\n        id: label\n        text: \"a\"\n        font.size: 20\n    \
         }\n    Text {\n        id: plain\n        text: \"b\"\n        font.italic: true\n    \
         }\n    states: [\n        State {\n            name: \"s\"\n            PropertyChanges \
         {\n                label.font.pointSize: 9\n                label.font.weight: \
         Font.Bold\n                plain.font.pointSize: 9\n            }\n        }\n    ]\n}\n",
    )]);
    let reach = &analysis.reach;
    assert_eq!(computed_styles(reach), [], "{:?}", reach.dynamic);
    // The runtime keeps a pixel size above zero where a point size is
    // written; one without takes the points.
    assert_eq!(
        sizes(reach),
        [
            (None, None, 400, true),
            (None, Some(9.0), 400, true),
            (Some(20.0), None, 400, false),
            (Some(20.0), None, 700, false),
        ],
        "{:?}",
        reach.text_styles
    );
}

#[test]
fn a_size_too_large_to_bake_leaves_its_style_out() {
    let (analysis, _) = analyse(&[(
        "Main.ljos",
        "Column {\n    Text {\n        text: \"a\"\n        font.pixelSize: 100000\n        \
         font.weight: Font.Bold\n    }\n    Text {\n        text: \"b\"\n        \
         font.pointSize: 100000\n        font.italic: true\n    }\n    Text {\n        text: \
         \"c\"\n        font.pointSize: 100000\n        font.pixelSize: 12\n    }\n}\n",
    )]);
    let reach = &analysis.reach;
    assert_eq!(computed_styles(reach), [], "{:?}", reach.dynamic);
    // Not the default size in their place: the runtime draws them larger
    // than a bake holds. A pixel size beside one wins, and is baked.
    assert_eq!(
        sizes(reach),
        [(Some(12.0), None, 400, false)],
        "{:?}",
        reach.text_styles
    );
}

#[test]
fn a_size_that_is_no_finite_number_is_said_as_one() {
    let (analysis, _) = analyse(&[(
        "Main.ljos",
        "Column {\n    Text {\n        text: \"a\"\n        font.pixelSize: visible ? 1e400 : \
         12\n    }\n    Text {\n        text: \"b\"\n        font.pointSize: 1e400\n    }\n}\n",
    )]);
    let reach = &analysis.reach;
    // Each is written out, so neither is computed while the program runs.
    assert_eq!(computed_styles(reach), [], "{:?}", reach.dynamic);
    // The runtime stores an infinite pixel size as 0, unset; an infinite
    // point size is larger than any bake.
    assert_eq!(
        sizes(reach),
        [(None, None, 400, false), (Some(12.0), None, 400, false)],
        "{:?}",
        reach.text_styles
    );
    let said: Vec<_> = analysis
        .findings
        .iter()
        .filter(|finding| finding.diagnostic.code == Code::FontSize)
        .map(|finding| {
            (
                finding.diagnostic.span.line,
                finding.diagnostic.message.as_str(),
            )
        })
        .collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(
        said.iter()
            .any(|(line, message)| *line == 4 && message.contains("inf px is no finite number")),
        "{said:?}"
    );
    assert!(
        said.iter()
            .any(|(line, message)| *line == 8 && message.contains("inf pt is larger than")),
        "{said:?}"
    );
}

#[test]
fn a_state_writing_a_target_s_font_that_is_no_font_computes_nothing() {
    let (analysis, _) = analyse(&[(
        "Main.ljos",
        "Item {\n    Text {\n        id: label\n        property string font: \"a\"\n        \
         text: \"a\"\n    }\n    Text {\n        id: other\n        text: \"b\"\n    }\n    \
         states: [\n        State {\n            name: \"s\"\n            PropertyChanges {\n                \
         target: label\n                font: other.text + \"!\"\n            }\n            \
         PropertyChanges {\n                label.font: other.text + \"?\"\n            }\n        \
         }\n    ]\n}\n",
    )]);
    assert_eq!(
        computed_styles(&analysis.reach),
        [],
        "{:?}",
        analysis.reach.dynamic
    );
}

/// A name two imports have reaches the type the file makes.
#[test]
fn a_type_is_reached_in_the_import_it_is_found_in() {
    let item = "import QtQuick\nItem { }\n";
    for (imports, name, of_the_kit) in [
        ("import QtQuick\nimport \"kit\"", "Rectangle", true),
        ("import \"kit\"\nimport QtQuick", "Rectangle", false),
        // `QtQuick` only brings QtQml's `Timer`.
        ("import QtQuick\nimport \"kit\"", "Timer", true),
        ("import \"kit\"\nimport QtQuick", "Timer", true),
        (
            "import \"kit\"\nimport QtQml\nimport QtQuick",
            "Timer",
            false,
        ),
        // An import comes before the file beside it.
        ("import QtQuick", "Timer", false),
    ] {
        let main = format!("{imports}\nItem {{\n    {name} {{ }}\n}}\n");
        let (analysis, _) = analyse(&[
            ("Main.qml", &main),
            ("Timer.qml", item),
            ("kit/Timer.qml", item),
            ("kit/Rectangle.qml", item),
        ]);
        let types = analysis.reach.types();
        assert_eq!(types.contains(name), !of_the_kit, "{main}: {types:?}");
        let files = &analysis.reach.files;
        assert_eq!(
            files.len(),
            1 + usize::from(of_the_kit),
            "{main}: {files:?}"
        );
    }
}
