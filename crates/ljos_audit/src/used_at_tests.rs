//! Findings inside a component: which use of it each is about, and an
//! allow entry for just that use.

use ljos_quick::QuickScene;
use ljos_render::kurbo;
use ljos_runtime::Time;

use super::tests::engine;
use super::{Options, Report, audit};

const FIELD: &str = r#"import QtQuick
import QtQuick.Controls.Basic
Column {
    property string label
    TextField { Accessible.name: parent.label }
}
"#;

/// What the audit says of the names in `Main` of `files`.
fn run(files: &[(&str, &str)]) -> Report {
    run_for("a11y-unnamed-interactive", files)
}

/// What one rule finds in `Main` of `files`.
fn run_for(code: &str, files: &[(&str, &str)]) -> Report {
    use ljos_compiler::{Project, compile_file};
    let e = engine();
    let mut project = Project::new(ljos_front::QtTypeOracle);
    for (name, source) in files {
        project.add(name, *source);
    }
    let mut compiled = ljos_engine::MapSource::new();
    for (name, _) in files {
        let c = compile_file(&project, name).unwrap_or_else(|d| panic!("{name}: {d:?}"));
        assert!(!c.has_errors(), "{name}: {:?}", c.diagnostics);
        compiled.insert(*name, c.file);
    }
    e.set_component_source(compiled);
    let root = e
        .create_from_url("Main", None, Vec::new())
        .unwrap_or_else(|err| panic!("Main.qml: {err}"));
    let mut s = QuickScene::new(kurbo::Size::new(640.0, 480.0));
    s.set_root(&e, root).unwrap();
    s.frame(&e, Time::ZERO);
    let mut report = audit(&e, &mut s, Time::ZERO, &Options::desktop());
    report.findings.retain(|f| f.code == code);
    report
}

/// Two fields without a name, at lines 6 and 7, and one with, at 8.
fn page() -> Report {
    run(&[
        ("Field", FIELD),
        (
            "Main",
            r#"import QtQuick
Rectangle {
    width: 640; height: 480
    Column {
        spacing: 20
        Field {}
        Field {}
        Field { label: "Street" }
    }
}
"#,
        ),
    ])
}

fn uses(report: &Report) -> Vec<Vec<String>> {
    report.findings.iter().map(|f| f.used_at.clone()).collect()
}

#[test]
fn each_use_of_a_component_is_a_finding_of_its_own() {
    let report = page();
    assert_eq!(
        uses(&report),
        [["file:///Main.qml:6:9"], ["file:///Main.qml:7:9"]],
        "\n{report}"
    );
    for f in &report.findings {
        assert_eq!(f.place.as_deref(), Some("file:///Field.qml:5:5"), "{f}");
    }
}

#[test]
fn a_finding_says_where_the_component_is_used() {
    let report = page();
    let first = &report.findings[0];
    assert!(
        first
            .to_string()
            .starts_with("file:///Field.qml:5:5, used at file:///Main.qml:6:9: ["),
        "{first}"
    );
    let json = first.json();
    assert_eq!(json["source"], "file:///Field.qml:5:5");
    assert_eq!(json["usedAt"], serde_json::json!(["file:///Main.qml:6:9"]));
    let by_rule = report.by_rule("file:///");
    assert!(
        by_rule.contains("  Field.qml:5:5, used at Main.qml:7:9: "),
        "{by_rule}"
    );
}

#[test]
fn what_the_page_itself_declares_is_used_nowhere_else() {
    let report = run(&[(
        "Main",
        "import QtQuick\nimport QtQuick.Controls.Basic\nItem {\n    \
         width: 640; height: 480\n    TextField {}\n}\n",
    )]);
    assert_eq!(uses(&report), [Vec::<String>::new()], "\n{report}");
    assert!(report.findings[0].json().get("usedAt").is_none());
}

#[test]
fn an_allow_entry_can_name_one_use() {
    let left = |entry: &str| uses(&page().without(&[entry]));
    // One use, by the application's own line.
    assert_eq!(
        left("a11y-unnamed-interactive at Main.qml:6"),
        [["file:///Main.qml:7:9"]]
    );
    // Every use in a file, every use of the component, every finding.
    assert!(left("a11y-unnamed-interactive at Main.qml").is_empty());
    assert!(left("a11y-unnamed-interactive at Field.qml:5").is_empty());
    assert!(left("a11y-unnamed-interactive").is_empty());
    // Another line, another rule.
    assert_eq!(left("a11y-unnamed-interactive at Main.qml:8").len(), 2);
    assert_eq!(left("layout-occluded at Main.qml:6").len(), 2);
}

/// What an acting check finds in the rows of a list is one finding, as one
/// line makes them all; what it finds in another use of the same component
/// is a second one, in the same words.
#[test]
fn an_acting_check_tells_uses_apart_and_not_rows() {
    let report = run_for(
        "focus-indicator-missing",
        &[
            (
                "Tile",
                r##"import QtQuick
Item {
    width: 240; height: 40
    Rectangle {
        anchors.fill: parent; color: "#e0e0e0"
        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        Accessible.name: "Open"
    }
}
"##,
            ),
            (
                "Main",
                r#"import QtQuick
Rectangle {
    width: 640; height: 480
    Column {
        spacing: 20
        Repeater { model: 3; Tile {} }
        Tile {}
    }
}
"#,
            ),
        ],
    );
    let mut uses = uses(&report);
    uses.sort();
    assert_eq!(
        uses,
        [["file:///Main.qml:6:30"], ["file:///Main.qml:7:9"]],
        "\n{report}"
    );
}
