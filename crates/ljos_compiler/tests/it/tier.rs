//! What a file uses that its size tier lacks (docs/research/17-size-tiers.md
//! §4): each way a file names a type or a member, and what is left alone.

use std::path::Path;

use ljos_compiler::{
    Code, FileResult, Severity, compile_project,
    reach::ReachFile,
    tier::{Checker, NeedsEngine, Tier},
};
use ljos_ir::{BindingKind, SourceSpan};

/// What the tier lacks of each file of the project in `dir`, as
/// `line:column message` under the file's key.
fn findings(dir: &Path, tier: Tier, scripts: &[NeedsEngine]) -> Vec<(String, String)> {
    let results: Vec<FileResult> = compile_project(dir).expect("readable");
    let sources: Vec<String> = results
        .iter()
        .map(|result| std::fs::read_to_string(dir.join(result.name())).expect("its source"))
        .collect();
    let compiled: Vec<_> = results
        .iter()
        .map(|result| {
            result
                .result
                .as_ref()
                .unwrap_or_else(|errors| panic!("{} compiles: {errors:?}", result.name()))
        })
        .collect();
    let files: Vec<ReachFile<'_>> = results
        .iter()
        .zip(&sources)
        .zip(&compiled)
        .map(|((result, source), compiled)| ReachFile {
            key: &result.key,
            compiled: &compiled.file,
            source: Some(source),
        })
        .collect();
    let checker = Checker::new(tier, &files);
    let mut out = Vec::new();
    for (result, compiled) in results.iter().zip(&compiled) {
        for found in checker.file(&result.key, &compiled.reads, scripts) {
            assert_eq!(found.code, Code::OutsideTier);
            assert_eq!(found.severity, Severity::Error);
            out.push((
                result.key.clone(),
                format!(
                    "{}:{} {}",
                    found.span.line, found.span.column, found.message
                ),
            ));
        }
    }
    out
}

fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a temporary directory");
    for (name, text) in files {
        std::fs::write(dir.path().join(name), text).expect("written");
    }
    dir
}

/// What `tier` lacks of a `Main.ljos` alone.
fn of_main(tier: Tier, main: &str) -> Vec<String> {
    let dir = project(&[("Main.ljos", main)]);
    findings(dir.path(), tier, &[])
        .into_iter()
        .map(|(_, found)| found)
        .collect()
}

/// The place and the name of each finding.
fn names(found: &[String]) -> Vec<&str> {
    found
        .iter()
        .map(|found| found.split(" is not in the ").next().expect("a name"))
        .collect()
}

#[test]
fn a_type_outside_the_tier_names_the_smallest_that_has_it() {
    let main = "import Ljos.Ui\nItem {\n    ListView {}\n    Canvas {}\n}\n";
    assert_eq!(
        of_main(Tier::Device, main),
        [
            "3:5 ListView is not in the \"device\" tier: it is there from \"compact\" on, where \
             it is not built yet, so today from \"app\" on",
            "4:5 Canvas is not in the \"device\" tier: it is there from \"app\" on",
        ]
    );
    assert_eq!(
        of_main(Tier::Compact, main),
        [
            "3:5 ListView is not in the \"compact\" tier yet: it is there from \"app\" on",
            "4:5 Canvas is not in the \"compact\" tier: it is there from \"app\" on",
        ]
    );
}

/// Each tier has what the one before it has: what one lacks, every smaller
/// one lacks at the same places.
#[test]
fn a_larger_tier_lacks_nothing_a_smaller_one_has() {
    let main = "import Ljos.Ui\nRectangle {\n    state: \"on\"\n    \
                ListView {}\n    Canvas {}\n    Text { text: \"a\" }\n}\n";
    let lacks: Vec<Vec<String>> = Tier::ALL
        .into_iter()
        .map(|tier| {
            names(&of_main(tier, main))
                .into_iter()
                .map(str::to_owned)
                .collect()
        })
        .collect();
    for pair in lacks.windows(2) {
        assert!(
            pair[1].iter().all(|name| pair[0].contains(name)),
            "{lacks:?}"
        );
    }
    assert!(!lacks[0].is_empty());
    for (tier, lacks) in Tier::ALL.into_iter().zip(&lacks) {
        assert_eq!(lacks.is_empty(), tier.has_scripts(), "{tier}: {lacks:?}");
    }
}

#[test]
fn a_member_outside_the_tier_is_named_where_it_is_given_or_read() {
    let found = of_main(
        Tier::Device,
        "import Ljos.Ui\nRectangle {\n    id: root\n    state: \"on\"\n    Item {\n        \
         visible: root.state === \"on\"\n        opacity: parent.states.length\n    }\n}\n",
    );
    let names = names(&found);
    // A value that never changes has its own place, not its property's.
    assert_eq!(
        names,
        [
            "4:12 Rectangle.state",
            "6:18 Rectangle.state",
            "7:18 Item.parent.states"
        ]
    );
}

/// The small set says only that an item's parent is an object. What it has
/// of an item is there all the same, and a component's own member may be
/// what is read.
#[test]
fn a_member_of_the_parent_is_an_items_or_the_components_own() {
    let of_parent = "import Ljos.Ui\nRectangle {\n    Item {\n        width: parent.width\n        \
                     anchors.top: parent.bottom\n        visible: parent.state === \"on\"\n    }\n}\n";
    let found = of_main(Tier::Device, of_parent);
    assert_eq!(names(&found), ["6:18 Item.parent.state"]);

    let own = of_parent.replacen(
        "    Item {",
        "    property string state: \"on\"\n    Item {",
        1,
    );
    assert_eq!(of_main(Tier::Device, &own), Vec::<String>::new());
}

/// A component's own members are its own; what it does not declare is its
/// root's, whichever file that is in.
#[test]
fn a_components_member_is_its_own_or_its_roots() {
    let dir = project(&[
        (
            "Panel.ljos",
            "import Ljos.Ui\nRectangle {\n    property string transitions: \"\"\n}\n",
        ),
        (
            "Main.ljos",
            "import Ljos.Ui\nItem {\n    Panel {\n        transitions: \"fast\"\n        \
             state: \"on\"\n    }\n}\n",
        ),
    ]);
    let found = findings(dir.path(), Tier::Device, &[]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "Main");
    assert!(
        found[0].1.starts_with("5:16 Panel.state is not in the "),
        "{found:?}"
    );
}

#[test]
fn what_the_small_set_has_is_right_and_so_is_what_no_set_knows() {
    let found = of_main(
        Tier::Device,
        "import Ljos.Ui\nRectangle {\n    id: root\n    property int count: 0\n    \
         signal chosen(int at)\n    width: 40; height: 20; fill: \"steelblue\"\n    \
         Accessible.role: Accessible.Button\n    Accessible.name: \"Dim\"\n    \
         Text { text: `${root.count}`; font.bold: true }\n    \
         Tap { onTapped: { root.count += 1; root.chosen(root.count) } }\n    \
         Timer { interval: 100; running: true; onTriggered: root.opacity = 0.5 }\n}\n",
    );
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn a_module_outside_the_tier_is_named_at_its_import() {
    let found = of_main(
        Tier::Device,
        "import Ljos.Ui\nimport QtQuick.Controls\nItem {\n    Slider {}\n}\n",
    );
    assert_eq!(names(&found), ["2:1 QtQuick.Controls", "4:5 Slider"]);
}

/// What needs the engine is the caller's to find; it is an error in a tier
/// without one only.
#[test]
fn a_script_is_refused_in_a_tier_without_the_engine() {
    let dir = project(&[("Main.ljos", "import Ljos.Ui\nItem {\n    width: 4\n}\n")]);
    let scripts = [NeedsEngine::Expression {
        kind: BindingKind::Property,
        span: SourceSpan {
            start: 0,
            end: 0,
            line: 3,
            column: 12,
        },
        tier1: "a call".to_owned(),
        ahead: "method call: .reduce()".to_owned(),
    }];
    for tier in Tier::ALL {
        let found = findings(dir.path(), tier, &scripts);
        if tier.has_scripts() {
            assert_eq!(found, [], "{tier}");
            continue;
        }
        assert_eq!(
            found,
            [(
                "Main".to_owned(),
                format!(
                    "3:12 this binding runs as a script, and the \"{tier}\" tier has no \
                     JavaScript engine: method call: .reduce()"
                )
            )]
        );
    }
}

/// The checker's list of the design module's types a device cannot make is
/// held to the module's own files: those made of a type the small set lacks.
#[test]
fn the_design_modules_types_outside_the_small_set_are_those_made_of_one() {
    let qml = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ljos_design_qml/qml");
    let mut made_of_one: Vec<String> = findings(&qml, Tier::Device, &[])
        .into_iter()
        // What the files read of the person's settings a device's program
        // does without (`examples/smartwatch` draws with them): only a type
        // an object is made of keeps one from being made.
        .filter(|(_, found)| {
            let name = names(std::slice::from_ref(found))[0];
            let what = name.split(' ').next_back().expect("a name");
            what != "Application" && !what.contains('.')
        })
        .map(|(key, _)| key.rsplit('/').next().expect("a name").to_owned())
        .collect();
    made_of_one.dedup();
    assert_eq!(made_of_one, ["EnterTransition", "ExitTransition"]);

    let found = of_main(
        Tier::Device,
        "import Ljos.Ui\nimport Ljos.Design\nItem {\n    property var ink: Colors.text\n    \
         property var gap: Spacing.medium\n    EnterTransition {}\n    ExitTransition {}\n}\n",
    );
    assert_eq!(names(&found), ["6:5 EnterTransition", "7:5 ExitTransition"]);
}
