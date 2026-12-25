//! Each check with a component that passes and one that fails, and the
//! audit over the Basic style.

use ljos_engine::{Engine, ObjectId};
use ljos_quick::QuickScene;
use ljos_render::kurbo;
use ljos_runtime::Time;

use super::{Options, Report, Severity, audit};

/// An engine whose turns take no time unless the test says so, so that no
/// report here depends on how fast the machine is.
pub(super) fn engine() -> Engine {
    let e = on_the_machine_s_clock();
    crate::steady_turns(&e);
    e
}

/// An engine as an application has it, its turns timed on the wall clock.
pub(super) fn on_the_machine_s_clock() -> Engine {
    let e = Engine::new();
    ljos_quick::register(&e);
    ljos_controls::register(&e);
    e
}

/// Compiles `source` as `Main.qml` and creates it.
fn load(e: &Engine, source: &str) -> ObjectId {
    use ljos_compiler::{Project, compile_file};
    let mut project = Project::new(ljos_front::QtTypeOracle);
    project.add("Main", source);
    let c = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let mut files = ljos_engine::MapSource::new();
    files.insert("Main", c.file);
    e.set_component_source(files);
    e.create_from_url("Main", None, Vec::new())
        .unwrap_or_else(|err| panic!("Main.qml: {err}"))
}

pub(super) fn mount(e: &Engine, source: &str) -> QuickScene {
    let root = load(e, source);
    let mut s = QuickScene::new(kurbo::Size::new(640.0, 480.0));
    s.set_root(e, root).unwrap();
    s.frame(e, Time::ZERO);
    s
}

/// What the hand-made stops here leave out on purpose: they draw no
/// focus, which `focus-indicator-missing` reports, and its own fixtures
/// test.
const BARE: [&str; 1] = ["focus-indicator-missing"];

fn audit_with(source: &str, options: &Options) -> Report {
    let e = engine();
    let mut s = mount(&e, source);
    let report = audit(&e, &mut s, Time::ZERO, options).without(&BARE);
    let warnings = e.take_warnings();
    assert!(warnings.is_empty(), "{warnings:?}");
    report
}

fn run(source: &str) -> Report {
    audit_with(source, &Options::desktop())
}

/// The body in a window-sized white item, so that only the body is what
/// a check can find.
fn page(body: &str) -> String {
    format!(
        "import QtQuick\nimport QtQuick.Controls.Basic\nRectangle {{\n    id: root\n    \
         width: 640; height: 480\n    color: \"white\"\n{body}\n}}\n"
    )
}

#[track_caller]
fn clean(body: &str) {
    let report = run(&page(body));
    assert!(report.is_clean(), "expected nothing, found:\n{report}");
}

/// The one finding of a component that fails one check.
#[track_caller]
fn one(body: &str, code: &str) -> super::Finding {
    let report = run(&page(body));
    assert_eq!(report.codes(), [code], "\n{report}");
    assert_eq!(report.findings.len(), 1, "\n{report}");
    report.findings[0].clone()
}

#[test]
fn every_code_is_a_rule_of_ljos_design_checked_at_run_time() {
    for code in crate::rules::implemented() {
        let rule = ljos_design::rule(code).unwrap_or_else(|| panic!("{code} is no rule"));
        assert_ne!(rule.check, ljos_design::Check::Static, "{code}");
    }
}

const BUTTON: &str = r##"
    Rectangle {
        objectName: "save"
        width: 80; height: 32
        color: "#1565c0"
        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        NAME
    }"##;

#[test]
fn something_to_act_on_has_a_name() {
    clean(&BUTTON.replace("NAME", "Accessible.name: \"Save\""));
    let found = one(&BUTTON.replace("NAME", ""), "a11y-unnamed-interactive");
    assert!(
        found.message.starts_with("the button with no name"),
        "{found}"
    );
    // The file, and the line and column of the item in it.
    assert_eq!(
        found.place.as_deref(),
        Some("file:///Main.qml:8:5"),
        "{found}"
    );
    assert!(
        found
            .to_string()
            .starts_with("file:///Main.qml:8:5: [a11y-unnamed-interactive] ")
    );
}

#[test]
fn a_label_names_what_it_is_for() {
    clean(
        r##"
    Text { id: label; text: "Name"; color: "black" }
    Rectangle {
        y: 30; width: 80; height: 32
        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        Accessible.labelledBy: label
    }"##,
    );
}

const PICTURE: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAIAAACQkWg2AAAAIUlEQVR42mN4n8OAFf3/8RArYhjVQBMNuCRwGTSqgSYaAMXJGZ+uT/rTAAAAAElFTkSuQmCC";

#[test]
fn a_picture_is_named_or_left_out() {
    let image = |more: &str| {
        format!(
            "    Image {{ objectName: \"logo\"; width: 48; height: 48; source: \"{PICTURE}\"; {more} }}"
        )
    };
    clean(&image(
        "Accessible.role: Accessible.Graphic; Accessible.name: \"Ljós\"",
    ));
    clean(&image("Accessible.name: \"Ljós\""));
    clean(&image("Accessible.ignored: true"));
    let found = one(&image(""), "a11y-unnamed-image");
    assert!(found.message.contains("\"logo\""), "{found}");
    assert!(
        found
            .place
            .as_deref()
            .is_some_and(|p| p.starts_with("file:///Main.qml:7:"))
    );
    // A role and no name is no better.
    one(
        &image("Accessible.role: Accessible.Graphic"),
        "a11y-unnamed-image",
    );
}

#[test]
fn the_icon_of_a_named_button_is_the_button_s() {
    clean(&format!(
        r##"
    Rectangle {{
        width: 48; height: 48
        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        Accessible.name: "Home"
        Item {{
            anchors.fill: parent
            Image {{ anchors.fill: parent; source: "{PICTURE}" }}
        }}
    }}"##
    ));
}

#[test]
fn something_that_says_it_is_a_picture_needs_a_name_too() {
    let chart = |more: &str| {
        format!(
            "    Rectangle {{ width: 100; height: 60; Accessible.role: Accessible.Chart; {more} }}"
        )
    };
    clean(&chart("Accessible.name: \"Sales by month\""));
    one(&chart(""), "a11y-unnamed-image");
}

#[test]
fn two_things_to_act_on_side_by_side_have_names_of_their_own() {
    let two = |a: &str, b: &str| {
        format!(
            r##"
    Row {{
        Rectangle {{
            width: 80; height: 32; activeFocusOnTab: true
            Accessible.role: Accessible.Button; Accessible.name: "{a}"
        }}
        Rectangle {{
            objectName: "second"
            width: 80; height: 32; activeFocusOnTab: true
            Accessible.role: Accessible.Button; Accessible.name: "{b}"
        }}
    }}"##
        )
    };
    clean(&two("Delete draft", "Delete all"));
    let found = one(&two("Delete", "Delete"), "a11y-duplicate-name");
    assert!(
        found.message.starts_with("the button \"Delete\""),
        "{found}"
    );
    // It names the second and points at the first.
    assert_eq!(found.place.as_deref(), Some("file:///Main.qml:13:9"));
    assert!(found.message.contains("file:///Main.qml:9:9"), "{found}");
}

#[test]
fn text_may_repeat() {
    clean(
        r##"
    Column {
        Text { text: "0"; color: "black" }
        Text { text: "0"; color: "black" }
    }"##,
    );
}

fn sized(w: u32, h: u32) -> String {
    format!(
        r##"
    Rectangle {{
        width: {w}; height: {h}; activeFocusOnTab: true
        Accessible.role: Accessible.Button; Accessible.name: "Close"
    }}"##
    )
}

#[test]
fn something_to_press_is_24_wide_and_high_on_a_desktop() {
    clean(&sized(24, 24));
    let found = one(&sized(30, 20), "a11y-target-size");
    assert!(found.message.contains("is 30 by 20"), "{found}");
    assert!(found.message.contains("24 by 24"), "{found}");
    one(&sized(16, 40), "a11y-target-size");
}

#[test]
fn something_to_press_is_44_wide_and_high_under_a_finger() {
    let report = audit_with(&page(&sized(30, 30)), &Options::mobile());
    assert_eq!(report.codes(), ["a11y-target-size"], "\n{report}");
    assert!(report.findings[0].message.contains("44 by 44"));
    let report = audit_with(&page(&sized(44, 44)), &Options::mobile());
    assert!(report.is_clean(), "\n{report}");
}

#[test]
fn what_cannot_be_pressed_may_be_small() {
    clean(
        r##"
    Rectangle {
        width: 30; height: 12
        Accessible.role: Accessible.ProgressBar; Accessible.name: "Done"
    }
    Rectangle {
        y: 20; width: 16; height: 16; enabled: false
        Accessible.role: Accessible.Button; Accessible.name: "Later"
        Accessible.description: "Comes on once the upload is done"
    }"##,
    );
}

/// Three stops; `MORE` goes into the last.
const STOPS: &str = r##"
    Row {
        Rectangle {
            id: a
            width: 60; height: 30; activeFocusOnTab: true
            Accessible.role: Accessible.Button; Accessible.name: "One"
        }
        Rectangle {
            id: b
            width: 60; height: 30; activeFocusOnTab: true
            Accessible.role: Accessible.Button; Accessible.name: "Two"
            SECOND
        }
        Rectangle {
            id: c
            width: 60; height: 30; activeFocusOnTab: true
            Accessible.role: Accessible.Button; Accessible.name: "Three"
            THIRD
        }
    }"##;

fn stops(second: &str, third: &str) -> String {
    STOPS.replace("SECOND", second).replace("THIRD", third)
}

#[test]
fn tab_goes_round_every_stop_once() {
    clean(&stops("", ""));
    // Said in so many words, the same round.
    clean(&stops("KeyNavigation.tab: c", "KeyNavigation.tab: a"));
}

#[test]
fn a_round_that_does_not_come_back_is_a_trap() {
    let found = one(&stops("", "KeyNavigation.tab: b"), "a11y-tab-trap");
    assert!(
        found
            .message
            .starts_with("Tab from the button \"Three\" goes back to the button \"Two\""),
        "{found}"
    );
    assert!(found.message.contains("the button \"One\""), "{found}");
    assert_eq!(found.place.as_deref(), Some("file:///Main.qml:20:9"));

    let found = one(&stops("KeyNavigation.tab: b", ""), "a11y-tab-trap");
    assert!(
        found
            .message
            .starts_with("Tab does not leave the button \"Two\""),
        "{found}"
    );
}

#[test]
fn a_stop_that_tab_passes_by_is_never_reached() {
    // One, Two, and back to One: Three is in the order and not on the way.
    let found = one(&stops("KeyNavigation.tab: a", ""), "a11y-tab-unreachable");
    assert!(found.message.contains("the button \"Three\""), "{found}");
}

#[test]
fn what_takes_the_keyboard_is_a_stop() {
    let button = |more: &str| {
        format!(
            r##"
    Rectangle {{
        width: 60; height: 30; {more}
        Accessible.role: Accessible.Button; Accessible.name: "Go"
    }}"##
        )
    };
    clean(&button("activeFocusOnTab: true"));
    clean(&button("Accessible.focusable: false"));
    let found = one(&button(""), "a11y-tab-unreachable");
    assert!(
        found
            .message
            .starts_with("the button \"Go\" takes the keyboard"),
        "{found}"
    );
}

#[test]
fn what_is_inside_a_stop_is_reached_through_it() {
    clean(
        r##"
    Rectangle {
        width: 200; height: 40; activeFocusOnTab: true
        Accessible.role: Accessible.ToolBar; Accessible.name: "Tools"
        Rectangle {
            width: 40; height: 40
            Accessible.role: Accessible.Button; Accessible.name: "Cut"
        }
    }"##,
    );
}

#[test]
fn a_stop_says_something_of_itself() {
    let found = one(
        "    Item { objectName: \"well\"; width: 60; height: 30; activeFocusOnTab: true }",
        "a11y-unnamed-interactive",
    );
    assert!(
        found.message.starts_with("Tab stops at the Item \"well\""),
        "{found}"
    );
}

fn text_on(colour: &str, behind: &str, more: &str) -> String {
    format!(
        r##"
    Rectangle {{
        width: 200; height: 60; color: "{behind}"
        Text {{ anchors.centerIn: parent; text: "Reading"; color: "{colour}"; {more} }}
    }}"##
    )
}

#[test]
fn text_stands_out_from_what_is_behind_it() {
    clean(&text_on("#212121", "white", ""));
    clean(&text_on("white", "#1565c0", ""));
    // #767676 on white is the lightest grey that passes.
    clean(&text_on("#767676", "white", ""));
    let found = one(&text_on("#999999", "white", ""), "color-text-contrast");
    assert!(
        found
            .message
            .starts_with("the text \"Reading\" is #999999 on #ffffff, a contrast of 2.85:1"),
        "{found}"
    );
    assert!(
        found.message.contains("4.5:1 is the least (APCA Lc "),
        "{found}"
    );
    assert_eq!(found.place.as_deref(), Some("file:///Main.qml:10:9"));
}

#[test]
fn large_text_needs_less() {
    // 3.54:1.
    clean(&text_on("#888888", "white", "font.pixelSize: 24"));
    let found = one(
        &text_on("#888888", "white", "font.pixelSize: 23"),
        "color-text-contrast",
    );
    assert!(found.message.contains("3.54:1"), "{found}");
    let found = one(
        &text_on("#aaaaaa", "white", "font.pixelSize: 30"),
        "color-text-contrast",
    );
    assert!(
        found.message.contains("3:1 is the least (APCA Lc "),
        "{found}"
    );
}

#[test]
fn colours_are_the_ones_shown() {
    // Half-clear black over white is a grey of 3.95:1; black behind it,
    // nearly nothing.
    one(&text_on("#80000000", "white", ""), "color-text-contrast");
    // What is painted last is what is behind.
    clean(
        r##"
    Rectangle {
        width: 200; height: 60; color: "white"
        Rectangle { anchors.fill: parent; color: "#1b1b1b" }
        Text { anchors.centerIn: parent; text: "Reading"; color: "white" }
    }"##,
    );
    // The opacity of what the text is in is its own too.
    one(
        r##"
    Item {
        width: 200; height: 60; opacity: 0.4
        Text { anchors.centerIn: parent; text: "Reading"; color: "black" }
    }"##,
        "color-text-contrast",
    );
}

#[test]
fn text_that_is_switched_off_is_not_held_to_it() {
    clean(
        r##"
    Item {
        width: 200; height: 60; enabled: false
        Text { anchors.centerIn: parent; text: "Reading"; color: "#bbbbbb" }
    }"##,
    );
}

#[test]
fn where_nothing_is_painted_the_window_shows() {
    let bare = "import QtQuick\nItem { width: 200; height: 60\n    Text { text: \"Reading\"; color: \"white\" }\n}\n";
    let report = run(bare);
    assert_eq!(report.codes(), ["color-text-contrast"], "\n{report}");
    assert!(report.findings[0].message.contains("#ffffff on #ffffff"));
    let dark = Options {
        backdrop: Some([18, 18, 18]),
        ..Options::desktop()
    };
    assert!(audit_with(bare, &dark).is_clean());
}

const ROWS: &str = r##"
    Column {
        Accessible.role: Accessible.List; Accessible.name: "Files"
        Repeater {
            model: 3
            Rectangle {
                width: 100; height: 30
                Accessible.role: Accessible.ListItem; Accessible.name: "File " + (index + 1)
                Accessible.focusable: false
            }
        }
        MORE
    }"##;

#[test]
fn rows_say_which_row_they_are_or_none_does() {
    clean(&ROWS.replace("MORE", ""));
    // By hand, none of them says: an assistive technology counts them.
    clean(
        r##"
    Column {
        Accessible.role: Accessible.List; Accessible.name: "Files"
        Rectangle {
            width: 100; height: 30
            Accessible.role: Accessible.ListItem; Accessible.name: "One"
            Accessible.focusable: false
        }
        Rectangle {
            width: 100; height: 30
            Accessible.role: Accessible.ListItem; Accessible.name: "Two"
            Accessible.focusable: false
        }
    }"##,
    );
    let found = one(
        &ROWS.replace(
            "MORE",
            r##"Rectangle {
            width: 100; height: 30
            Accessible.role: Accessible.ListItem; Accessible.name: "More"
            Accessible.focusable: false
        }"##,
        ),
        "a11y-set-size",
    );
    assert!(
        found
            .message
            .starts_with("the listitem \"More\" does not say its place among rows that do"),
        "{found}"
    );
}

#[test]
fn the_audit_leaves_the_scene_as_it_was() {
    let e = engine();
    let mut s = mount(&e, &page(&stops("", "")));
    assert!(!s.accessibility_active());
    let focus = s.active_focus_item(&e);
    let report = audit(&e, &mut s, Time::ZERO, &Options::desktop()).without(&BARE);
    assert!(report.is_clean(), "\n{report}");
    assert!(!s.accessibility_active());
    assert_eq!(s.active_focus_item(&e), focus);
    assert!(!ljos_quick::system_prefs(&e).screen_reader_active);

    // And as it was when an assistive technology listens.
    s.set_accessibility_active(&e, true);
    s.frame(&e, Time::ZERO);
    let nodes = s.accessibility_tree().len();
    assert!(
        audit(&e, &mut s, Time::ZERO, &Options::desktop())
            .without(&BARE)
            .is_clean()
    );
    assert!(s.accessibility_active());
    assert_eq!(s.accessibility_tree().len(), nodes);
}

#[test]
fn a_report_reads_one_finding_to_a_line() {
    let report = run(&page(&sized(10, 10)));
    let text = report.to_string();
    assert_eq!(text.lines().count(), 1);
    assert!(
        text.starts_with(
            "file:///Main.qml:8:5: [a11y-target-size] the button \"Close\" is 10 by 10"
        ),
        "{text}"
    );
    assert!(report.clone().without(&["a11y-target-size"]).is_clean());
    assert_eq!(report.of("a11y-target-size").count(), 1);
}

/// Every control of the Basic style that there is, named as an author
/// would name it.
const STYLE: &str = r##"
    Column {
        x: 8; y: 8; spacing: 8
        ToolBar {
            width: 600
            Row {
                ToolButton { text: "Back" }
                ToolButton { text: "Forward" }
            }
        }
        Row {
            spacing: 8
            Button { text: "Save" }
            Button { text: "Off"; enabled: false; Accessible.description: "Nothing to turn off" }
            Button { text: "Bold"; checkable: true; checked: true }
            Button { text: "Lit"; highlighted: true }
            Button { text: "Flat"; flat: true }
        }
        Row {
            spacing: 8
            CheckBox { text: "Wrap" }
            CheckBox { text: "Some"; tristate: true; checkState: Qt.PartiallyChecked }
            RadioButton { text: "One"; checked: true }
            RadioButton { text: "Two" }
            Switch { text: "Sound" }
        }
        Row {
            spacing: 8
            Label { id: who; text: "Name"; height: 40; verticalAlignment: Text.AlignVCenter }
            TextField { Accessible.labelledBy: who; text: "Ada" }
            SpinBox { Accessible.name: "Copies"; value: 2 }
            ComboBox { Accessible.name: "Paper"; model: ["A4", "A5", "Letter"] }
        }
        Row {
            spacing: 8
            Frame { Label { text: "In a frame" } }
            GroupBox { title: "Margins"; Label { text: "In a group" } }
            Pane { Label { text: "In a pane" } }
            ScrollView {
                width: 160; height: 80
                TextArea { Accessible.name: "Notes"; text: "one\ntwo\nthree\nfour\nfive\nsix" }
            }
        }
    }"##;

#[test]
fn the_basic_style_is_clean() {
    clean(STYLE);
}

/// The one thing of the style's the audit holds against it. The colour
/// is the one Qt's Basic style has (`features/controls/control-palette.feature`
/// pins the palette to it), so it stays until a style of our own says
/// otherwise; this test is where that is written down.
#[test]
fn the_placeholder_of_the_basic_style_is_fainter_than_the_audit_allows() {
    let e = engine();
    let mut s = mount(
        &e,
        &page(
            r##"
    TextField { Accessible.name: "Name"; placeholderText: "Given name" }"##,
        ),
    );
    let report = audit(&e, &mut s, Time::ZERO, &Options::desktop());
    assert_eq!(report.codes(), ["color-text-contrast"], "\n{report}");
    let f = &report.findings[0];
    // The style's text, found where the application can fix it: its
    // field, with `placeholderTextColor`.
    let own = f.item.and_then(|i| crate::cx::place_of(&e, i)).unwrap();
    assert!(own.contains("Basic/TextField.qml:"), "{own}");
    assert!(f.place.as_deref().unwrap().contains("Main.qml:8:"), "{f}");
    assert!(f.message.contains("#939494 on #ffffff"), "{f}");
}

/// What is in a popup is audited while the popup is open.
#[test]
fn the_popups_of_the_basic_style_are_clean() {
    for (what, body) in [
        (
            "combo box",
            r##"
    ComboBox {
        Accessible.name: "Paper"
        model: ["A4", "A5", "Letter"]
        Component.onCompleted: popup.open()
    }"##,
        ),
        (
            "menu",
            r##"
    Menu {
        Component.onCompleted: open()
        MenuItem { text: "Cut" }
        MenuItem { text: "Copy"; enabled: false; Accessible.description: "Select something first" }
        MenuSeparator {}
        MenuItem { text: "Wrap"; checkable: true; checked: true }
        Menu { title: "More"; MenuItem { text: "Deep" } }
    }"##,
        ),
        (
            "dialog",
            r##"
    Dialog {
        title: "Discard the changes?"
        standardButtons: Dialog.Ok | Dialog.Cancel
        Component.onCompleted: open()
        Label { text: "They cannot be brought back." }
    }"##,
        ),
        (
            "tool tip",
            r##"
    Button {
        text: "Save"
        ToolTip.visible: true
        ToolTip.text: "Writes the file"
    }"##,
        ),
    ] {
        let report = run(&page(body));
        assert!(
            report.is_clean(),
            "{what}: expected nothing, found:\n{report}"
        );
    }
}

#[test]
fn what_is_wrong_in_an_open_popup_is_found() {
    let f = one(
        r##"
    Dialog {
        title: "Discard the changes?"
        Component.onCompleted: open()
        Button {}
    }"##,
        "a11y-unnamed-interactive",
    );
    assert_eq!(f.place.as_deref(), Some("file:///Main.qml:11:9"));
}

/// The finding says what a reader announces for the dialog: "dialog", or
/// "alert dialog" for one whose role says it is an alert.
#[test]
fn an_unnamed_dialog_is_reported_as_a_reader_announces_it() {
    let said = |role: &str| {
        let report = run(&page(&format!(
            r##"
    Dialog {{
        {role}
        standardButtons: Dialog.Ok
        Component.onCompleted: open()
    }}"##
        )));
        let found: Vec<_> = report.of("a11y-unnamed-dialog").collect();
        assert_eq!(found.len(), 1, "{role}:\n{report}");
        found[0].message.clone()
    };
    let plain = said("");
    assert!(plain.contains("says only \"dialog\""), "{plain}");
    let alert = said("Accessible.role: Accessible.AlertDialog");
    assert!(alert.starts_with("the alert dialog has no name"), "{alert}");
    assert!(alert.contains("says only \"alert dialog\""), "{alert}");
}

#[test]
fn tab_goes_round_inside_an_open_popup() {
    // The stops of a popup are a round of their own: one that Tab is sent
    // past is found there as it is in the window.
    let f = one(
        r##"
    Button { text: "Under" }
    Dialog {
        title: "Three"
        Component.onCompleted: open()
        Row {
            Button { id: a; text: "First"; KeyNavigation.tab: c }
            Button { text: "Second" }
            Button { id: c; text: "Third" }
        }
    }"##,
        "a11y-tab-unreachable",
    );
    assert!(f.message.contains("\"Second\""), "{f}");
}

/// The demo of the shell is the application the style is tried on: what
/// the audit finds there is the demo's own to name, and nothing of the
/// style's.
#[test]
fn the_demo_of_the_shell_has_nothing_of_the_styles() {
    let e = engine();
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ljos_shell/examples/qml/Main.qml"
    ));
    let root = load(&e, source);
    // As a viewer has it: the root fills the window.
    e.set(root, ljos_quick::Item::WIDTH, 900.0).unwrap();
    e.set(root, ljos_quick::Item::HEIGHT, 600.0).unwrap();
    let mut s = QuickScene::new(kurbo::Size::new(900.0, 600.0));
    s.set_root(&e, root).unwrap();
    s.frame(&e, Time::ZERO);
    let report = audit(&e, &mut s, Time::ZERO, &Options::desktop());
    for f in &report.findings {
        let place = f.place.as_deref().unwrap_or_default();
        let own = f.item.and_then(|i| crate::cx::place_of(&e, i));
        // Known (ARCHITECTURE.md section 14): the Basic style's placeholder
        // grey is Qt's palette value, 3.04:1 on white.
        let style = own.as_deref().unwrap_or_default();
        if f.code == "color-text-contrast"
            && (style.contains("Basic/TextField.qml") || style.contains("Basic/TextArea.qml"))
        {
            assert!(f.message.contains("3.04:1"), "{f}");
            continue;
        }
        assert!(
            place.contains("Main.qml:") && own.as_deref() == Some(place),
            "a finding of the style's:\n{report}"
        );
        // The demo's icon-only "Add" button has no tooltip, and its "Go"
        // menu is sixteen lines with no group: the demo's too.
        assert!(
            matches!(
                f.code,
                "a11y-unnamed-interactive"
                    | "a11y-unnamed-image"
                    | "a11y-icon-button-no-tooltip"
                    | "layout-menu-ungrouped"
            )
                // The demo's button draws its own background, and no focus.
                || (f.code == "focus-indicator-missing" && f.message.contains("Click me")),
            "the demo is missing names and nothing else:\n{report}"
        );
    }
    eprintln!("the demo of the shell:\n{report}");
}

/// Mounted as a viewer mounts it: the root fills the window.
fn hosted(e: &Engine, source: &str, w: f64, h: f64) -> QuickScene {
    let root = load(e, source);
    e.set(root, ljos_quick::Item::WIDTH, w).unwrap();
    e.set(root, ljos_quick::Item::HEIGHT, h).unwrap();
    let mut s = QuickScene::new(kurbo::Size::new(w, h));
    s.set_root(e, root).unwrap();
    s.frame(e, Time::ZERO);
    s
}

const ROW_OF_FOUR: &str = r##"import QtQuick
import QtQuick.Controls.Basic
Rectangle {
    color: "white"
    Row {
        objectName: "row"
        spacing: 8
        Button { text: "Open the file" }
        Button { text: "Save the file" }
        Button { text: "Print the file" }
        Button { objectName: "last"; text: "Close the file" }
    }
}
"##;

#[test]
fn what_shows_only_at_a_larger_font_shows_once_with_its_points() {
    let e = engine();
    // The row is 424 px wide, and 621 px at font scale 2.
    let mut s = hosted(&e, ROW_OF_FOUR, 560.0, 420.0);
    let now = audit(&e, &mut s, Time::ZERO, &Options::desktop());
    assert!(now.is_clean(), "\n{now}");
    let options = Options {
        matrix: crate::Matrix::Full,
        ..Options::desktop()
    }
    .only(&["layout-offscreen"])
    .unwrap();
    let report = audit(&e, &mut s, Time::ZERO, &options);
    let last: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.locator.as_deref() == Some("#last"))
        .collect();
    assert_eq!(last.len(), 1, "one finding however many points:\n{report}");
    let points: Vec<String> = last[0].points.iter().map(ToString::to_string).collect();
    assert!(!points.iter().any(|p| p == "current"), "{points:?}");
    assert!(points.iter().any(|p| p == "font-scale=2"), "{points:?}");
    assert!(
        points.iter().any(|p| p.starts_with("size=small")),
        "{points:?}"
    );
    assert_eq!(report.points.len(), crate::Matrix::full_points().len());
}

#[test]
fn a_larger_font_is_not_a_shift() {
    let e = engine();
    let mut s = hosted(&e, ROW_OF_FOUR, 560.0, 420.0);
    let options = Options {
        matrix: crate::Matrix::Full,
        before: Some(std::sync::Arc::new(crate::Placement::of(&e, &s))),
        ..Options::desktop()
    }
    .only(&["layout-shift"])
    .unwrap();
    let report = audit(&e, &mut s, Time::ZERO, &options);
    assert!(report.is_clean(), "\n{report}");
}

#[test]
fn a_full_audit_leaves_the_scene_as_it_was() {
    let e = engine();
    let source = r##"import QtQuick
import QtQuick.Controls.Basic
Rectangle {
    id: root
    color: palette.window
    property real wide: label.contentWidth
    Label { id: label; text: "Settings"; width: root.width / 2 }
    Rectangle {
        objectName: "fading"
        width: 40; height: 40
        color: root.width > 600 ? "red" : "blue"
        Behavior on color { ColorAnimation { duration: 400 } }
    }
}
"##;
    let mut s = hosted(&e, source, 640.0, 480.0);
    // A setting the application made, which a later report of the host's
    // does not undo.
    ljos_quick::update_system_prefs(&e, |p| p.contrast = ljos_a11y::Contrast::High);
    s.frame(&e, Time::ZERO);
    let root = s.root().unwrap();
    let read = |name: &str| e.read_by_name(root, name).to_number();
    let before = (
        ljos_quick::system_prefs(&e),
        ljos_quick::hold_system_prefs(&e),
        s.viewport(),
        read("width"),
        read("height"),
        read("wide"),
    );
    let current = audit(&e, &mut s, Time::ZERO, &Options::desktop());
    let options = Options {
        matrix: crate::Matrix::Full,
        ..Options::desktop()
    };
    audit(&e, &mut s, Time::ZERO, &options);
    let after = (
        ljos_quick::system_prefs(&e),
        ljos_quick::hold_system_prefs(&e),
        s.viewport(),
        read("width"),
        read("height"),
        read("wide"),
    );
    assert_eq!(before, after);
    // Turning the accessibility tree back off asks for one frame; after it
    // nothing is left animating.
    s.frame(&e, Time::ZERO);
    assert!(!s.needs_frame());
    let again = audit(&e, &mut s, Time::ZERO, &Options::desktop());
    assert_eq!(current.to_string(), again.to_string());
    // The label still follows the root: its binding was not broken.
    e.set(root, ljos_quick::Item::WIDTH, 400.0).unwrap();
    s.frame(&e, Time::ZERO);
    let label = ljos_quick::child_items(&e, root)[0];
    assert_eq!(e.read_by_name(label, "width").to_number(), 200.0);
}

/// An outline sets text off from what is behind it: the text is held to
/// the outline's colour, and the outline is no text of its own.
#[test]
fn a_styled_text_is_held_to_the_colour_about_its_glyphs() {
    clean(
        r##"
    Text { text: "Set off"; color: "white"; style: Text.Outline; styleColor: "black" }"##,
    );
    let report = run(&page(
        r##"
    Text { text: "Faint"; color: "white"; style: Text.Raised; styleColor: "#eeeeee" }"##,
    ));
    assert_eq!(report.codes(), ["color-text-contrast"], "\n{report}");
    assert!(
        report.findings[0].message.contains("on #eeeeee"),
        "{report}"
    );
}

/// What a module Ljós does not have would show is not known, so text on
/// nothing but the window is not held to the window's colour, and the
/// report says what it did not see.
#[test]
fn text_over_a_view_ljos_does_not_have_is_left_alone() {
    let e = engine();
    let mut s = mount(
        &e,
        r##"
import QtQuick
import QtGraphs
Item {
    width: 400; height: 300
    GraphsView { anchors.fill: parent }
    Text { text: "Tap to throw"; color: "white" }
}
"##,
    );
    let report = audit(&e, &mut s, Time::ZERO, &Options::desktop()).without(&BARE);
    assert!(report.is_clean(), "\n{report}");
    assert_eq!(report.unseen, ["QtGraphs"]);
    assert!(
        report
            .by_rule("")
            .contains("Not audited: what the items of QtGraphs show")
    );
}

#[test]
fn a_page_of_a_swipe_view_that_is_not_shown_is_not_judged() {
    // The buttons of the pages past the current one are on the Tab round
    // and outside the view's clip, where Ljós describes nothing.
    let report = run(
        "import QtQuick\nimport QtQuick.Controls.Basic\nimport QtQuick.Layouts\n\
         Rectangle {\n    width: 400; height: 300\n    color: \"white\"\n    \
         SwipeView {\n        anchors.fill: parent\n        clip: true\n        \
         Repeater {\n            model: 3\n            Pane {\n                \
         RowLayout {\n                    anchors.fill: parent\n                    \
         Repeater {\n                        model: [\"Heat\", \"Cool\"]\n                        \
         Button { text: modelData; Layout.fillWidth: true }\n                    }\n                \
         }\n            }\n        }\n    }\n}\n",
    );
    assert!(report.is_clean(), "{report}");
}

#[test]
fn a_page_is_a_pane_and_a_tab_button_a_tab() {
    // Both have the role of a tab; only the button is pressed.
    let report = run("import QtQuick\nimport QtQuick.Controls.Basic\n\
         Page {\n    width: 400; height: 300\n    \
         Button { x: 20; y: 20; text: \"Save\" }\n}\n");
    assert!(report.is_clean(), "{report}");
    let f = one(
        "    TabBar { x: 20; y: 20; width: 200\n        TabButton { icon.source: \"\" }\n    }",
        "a11y-unnamed-interactive",
    );
    assert!(f.message.contains("tab"), "{}", f.message);
}

#[test]
fn what_cannot_be_seen_is_not_in_the_accessibility_tree() {
    let f = one(
        "    Button { x: 20; y: 20; text: \"Delete\"; opacity: 0 }",
        "a11y-hidden-exposed",
    );
    assert!(f.message.contains("opacity of 0"), "{}", f.message);
    // Squeezed to nothing: hidden, not a small target.
    let f = one(
        "    Button { x: 20; y: 20; text: \"Settings\"; width: 0; height: 0 }",
        "a11y-hidden-exposed",
    );
    assert!(
        f.message.contains("no area") || f.message.contains("an area"),
        "{}",
        f.message
    );
    // Under a transparent parent, once, for the outer node.
    one(
        "    Rectangle { x: 20; y: 20; width: 200; height: 60; opacity: 0\n        \
         Accessible.role: Accessible.Grouping; Accessible.name: \"Tools\"\n        \
         Button { text: \"Cut\" }\n    }",
        "a11y-hidden-exposed",
    );
    clean("    Button { x: 20; y: 20; text: \"Delete\"; visible: false }");
    // Left out of the tree, it is still a stop of the Tab round, which
    // the rule of an ignored stop says.
    let report = run(&page(
        "    Button { x: 20; y: 20; text: \"Delete\"; opacity: 0; Accessible.ignored: true }",
    ));
    assert_eq!(report.codes(), ["a11y-ignored-focusable"], "\n{report}");
    // A box of no size whose content hangs out of it is seen.
    clean("    Item { x: 20; y: 20\n        Button { text: \"Open\" }\n    }");
}

#[test]
fn a_tap_handler_is_a_click_an_assistive_technology_must_find() {
    let f = one(
        "    Rectangle { x: 20; y: 20; width: 160; height: 40; color: \"#eeeeee\"\n        \
         TapHandler { onTapped: console.log(\"open\") }\n    }",
        "a11y-unnamed-interactive",
    );
    assert!(f.message.contains("TapHandler"), "{}", f.message);
    assert!(f.bounds.is_some_and(|b| b.width == 160.0));
    // Only the secondary button: a second way to what is offered.
    clean(
        "    Rectangle { x: 20; y: 20; width: 160; height: 40; color: \"#eeeeee\"\n        \
         TapHandler { acceptedButtons: Qt.RightButton; onTapped: console.log(\"menu\") }\n    }",
    );
}

/// Each flip puts back every button: checking one of an exclusive group
/// unchecked another, and that one is checked again.
#[test]
fn an_exclusive_group_keeps_its_choice_after_the_audit() {
    let e = engine();
    let mut s = mount(
        &e,
        &page(
            "    Column { x: 20; y: 20\n        \
             RadioButton { objectName: \"first\"; text: \"First\"; checked: true }\n        \
             RadioButton { objectName: \"second\"; text: \"Second\" }\n    }",
        ),
    );
    let root = s.root().unwrap();
    let column = ljos_quick::child_items(&e, root)[0];
    let radios = ljos_quick::child_items(&e, column);
    let checked = |i: usize| e.read_by_name(radios[i], "checked").to_boolean();
    for code in ["motion-duration", "color-state-only"] {
        let options = Options::desktop().only(&[code]).unwrap();
        audit(&e, &mut s, Time::ZERO, &options);
        assert!(checked(0) && !checked(1), "after {code}");
    }
}

/// Focus is put back as the focus chain gives it, not assigned: a binding
/// on `focus` still decides afterwards.
#[test]
fn a_binding_on_focus_outlives_the_audit() {
    let e = engine();
    let mut s = mount(
        &e,
        &page(
            "    property bool editing: true\n    \
             TextField { objectName: \"field\"; x: 20; y: 20; width: 200; focus: root.editing }\n    \
             Button { x: 20; y: 80; text: \"Save\" }",
        ),
    );
    let root = s.root().unwrap();
    let field = ljos_quick::child_items(&e, root)[0];
    let focus = || e.read_by_name(field, "focus").to_boolean();
    assert!(focus());
    audit(&e, &mut s, Time::ZERO, &Options::desktop());
    assert!(focus());
    let editing = e.property_index(root, "editing").unwrap();
    for on in [false, true, false] {
        let _ = e.write(
            root,
            editing,
            ljos_engine::Value::Bool(on),
            ljos_engine::WriteKind::Imperative,
        );
        s.frame(&e, Time::ZERO);
        assert_eq!(focus(), on, "editing: {on}");
    }
}

/// The rules that time a popup's ways out and in share one closing and
/// opening of it.
#[test]
fn an_audit_opens_each_popup_again_once() {
    let e = engine();
    let mut s = mount(
        &e,
        &page(
            "    property int opens: 0\n    \
             Popup {\n        x: 20; y: 20; width: 200; height: 100; visible: true\n        \
             onOpened: root.opens += 1\n        \
             enter: Transition { NumberAnimation { property: \"opacity\"; from: 0; to: 1; duration: 100 } }\n    \
             }",
        ),
    );
    let root = s.root().unwrap();
    let opens = || e.read_by_name(root, "opens").to_number();
    let options = Options::desktop().only(&["motion"]).unwrap();
    audit(&e, &mut s, Time::ZERO, &options);
    let first = opens();
    assert!(first >= 1.0, "the popup opened when the scene began");
    audit(&e, &mut s, Time::ZERO, &options);
    assert_eq!(opens() - first, 1.0, "one audit opens the popup once more");
}

/// A node of an item's that draws nothing is passed by, and its fill is
/// found on the next.
#[test]
fn an_item_whose_first_node_draws_nothing_has_its_fill_found() {
    let e = engine();
    let s = mount(
        &e,
        &page("    Rectangle { x: 20; y: 20; width: 100; height: 60; color: \"#336699\" }"),
    );
    let root = s.root().unwrap();
    let panel = ljos_quick::child_items(&e, root)[0];
    let snapshot = s.snapshot().unwrap();
    let at = snapshot
        .items
        .iter()
        .position(|p| s.item_of(p.node) == Some(panel))
        .unwrap();
    let mut items = snapshot.items.clone();
    let mut bare = items[at].clone();
    bare.list = None;
    items.insert(at, bare);
    let two_nodes = ljos_render::FrameSnapshot {
        frame: snapshot.frame,
        viewport: snapshot.viewport,
        items,
        clips: snapshot.clips.clone(),
        stats: snapshot.stats,
    };
    let options = Options::desktop();
    let cx = crate::cx::Cx::new(&e, &s, &options);
    let (fill, _) = crate::surfaces::own_rect(&cx, &two_nodes, panel).expect("its fill");
    assert_eq!(
        [fill.r, fill.g, fill.b, fill.a].map(|c| (c * 255.0).round() as u8),
        [0x33, 0x66, 0x99, 0xff]
    );
}

/// A check box, so that the acting checks frame the scene later than the
/// audit's `now`, and a bar that grows over a second once the scheme is
/// dark. `grown` is how far it got while the scheme was dark.
const GROWS_WHEN_DARK: &str = r#"
import QtQuick
import QtQuick.Controls
Rectangle {
    id: root
    width: 640; height: 480
    color: "white"
    property bool dark: Qt.styleHints.colorScheme === Qt.ColorScheme.Dark
    property real grown: 0
    CheckBox { text: "Remember me" }
    Rectangle {
        y: 100
        height: 20
        color: "black"
        width: root.dark ? 600 : 100
        Behavior on width { NumberAnimation { duration: 1000 } }
        onWidthChanged: if (root.dark) root.grown = Math.max(root.grown, width)
    }
}
"#;

#[test]
fn what_a_later_point_starts_runs_on_from_where_the_checks_left_the_clock() {
    use std::{cell::RefCell, rc::Rc};
    let e = engine();
    let mut s = mount(&e, GROWS_WHEN_DARK);
    // Every time the scene is framed at, in order.
    let times = Rc::new(RefCell::new(Vec::new()));
    let seen = times.clone();
    s.set_timer_hook(Box::new(move |_, now| {
        seen.borrow_mut().push(now);
        None
    }));
    let options = Options {
        matrix: crate::Matrix::Points(vec![
            crate::MatrixPoint::CURRENT,
            "scheme=dark reduced-motion=false".parse().unwrap(),
        ]),
        ..Options::desktop()
    };
    let report = audit(&e, &mut s, Time::ZERO, &options);
    let times = times.borrow();
    assert!(report.until > Time::ZERO, "the acting checks let time pass");
    assert!(
        times.windows(2).all(|w| w[0] <= w[1]),
        "the scene's clock never goes back: {times:?}"
    );
    assert_eq!(times.last(), Some(&report.until), "{times:?}");
    let grown = e.read_by_name(s.root().unwrap(), "grown").to_number();
    assert!(
        grown > 100.0,
        "the bar grew while the scheme was dark: {grown}"
    );
}

/// Not let act, the audit runs none of the application's handlers, and
/// the report says which codes that left unchecked instead of finding
/// nothing of them.
#[test]
fn an_audit_not_let_act_runs_no_handler_and_says_what_it_did_not_check() {
    let e = engine();
    let mut s = mount(
        &e,
        &page(
            "    property int ran: 0\n    \
             CheckBox { x: 20; y: 20; text: \"Sync\"; onCheckedChanged: root.ran++ }",
        ),
    );
    let root = s.root().unwrap();
    let ran = || e.read_by_name(root, "ran").to_number();
    let options = Options {
        act: false,
        ..Options::desktop()
    };
    let report = audit(&e, &mut s, Time::ZERO, &options);
    assert_eq!(ran(), 0.0, "a handler ran");
    assert!(
        report
            .not_checked
            .iter()
            .all(|c| !report.codes().contains(c)),
        "\n{report}"
    );
    // The checks that act, and those that let the application run.
    let mut acting: Vec<&str> = crate::rules::acting_only()
        .into_iter()
        .chain(crate::health::RUNNING.iter().copied())
        .collect();
    // What a reading check reports as well is checked without acting.
    assert!(!acting.contains(&"layout-offscreen"));
    acting.sort_unstable();
    assert_eq!(report.not_checked, acting);
    assert!(
        report.by_rule("").contains("Not checked: "),
        "{}",
        report.by_rule("")
    );
    assert_eq!(
        report.json()["notChecked"].as_array().map(Vec::len),
        Some(acting.len())
    );

    let only = Options {
        act: false,
        ..Options::desktop()
            .only(&["motion-duration", "a11y-unnamed-interactive"])
            .unwrap()
    };
    assert_eq!(
        audit(&e, &mut s, Time::ZERO, &only).not_checked,
        ["motion-duration"]
    );

    // With no clock to let it run on, the application is not let run.
    let report = audit(&e, &mut s, Time::ZERO, &Options::desktop());
    assert!(ran() > 0.0, "the acting checks toggled the box");
    let mut running = crate::health::RUNNING.to_vec();
    running.sort_unstable();
    assert_eq!(report.not_checked, running);
}

/// The findings of an audit of only `part` of `source` (a property of
/// its root that names an item).
fn audit_within(source: &str, part: &str) -> Report {
    let e = engine();
    let mut s = mount(&e, source);
    let root = s.root().expect("a root");
    let within = e.read_by_name(root, part).as_object();
    assert!(within.is_some(), "{part} names no item");
    let options = Options {
        within,
        ..Options::desktop()
    };
    audit(&e, &mut s, Time::ZERO, &options).without(&BARE)
}

#[test]
fn what_is_wrong_in_a_popup_declared_inside_the_audited_item_is_found() {
    // The popup draws in the window's overlay, yet it is the panel's.
    let body = r##"
    property Item part: panel
    Item {
        id: panel
        width: 200; height: 100
        Dialog {
            title: "Discard the changes?"
            Component.onCompleted: open()
            Button {}
        }
    }
    Item {
        id: other
        y: 200; width: 200; height: 100
    }"##;
    let report = audit_within(&page(body), "part");
    assert_eq!(report.codes(), ["a11y-unnamed-interactive"], "\n{report}");
}

#[test]
fn what_is_wrong_in_a_popup_outside_the_audited_item_is_not_found() {
    let body = r##"
    property Item part: panel
    Item { id: panel; width: 200; height: 100 }
    Dialog {
        title: "Discard the changes?"
        Component.onCompleted: open()
        Button {}
    }"##;
    let report = audit_within(&page(body), "part");
    assert!(report.is_clean(), "expected nothing, found:\n{report}");
}

#[test]
fn two_popups_with_no_place_are_two_findings() {
    // Made in Rust, the popups have no place in any source: the same
    // message about each is still about two of them.
    let e = engine();
    let mut s = mount(&e, &page(""));
    let root = s.root().expect("a root");
    for _ in 0..2 {
        let popup = e
            .create_by_name("QtQuick.Controls", "Popup", Some(root))
            .expect("a Popup");
        e.write_by_name(popup, "parent", ljos_engine::Value::Object(root))
            .unwrap();
        e.write_by_name(popup, "width", 100.0.into()).unwrap();
        e.write_by_name(popup, "height", 50.0.into()).unwrap();
        e.write_by_name(popup, "closePolicy", 0x01.into()).unwrap();
        e.invoke_by_name(popup, "open", &[]).unwrap();
    }
    s.frame(&e, Time::ZERO);
    let options = Options::desktop().only(&["focus-escape-dismiss"]).unwrap();
    let report = audit(&e, &mut s, Time::ZERO, &options);
    assert_eq!(report.findings.len(), 2, "\n{report}");
    assert_ne!(report.findings[0].item, report.findings[1].item);
}

#[test]
fn a_spin_box_scrolled_out_of_view_is_reached_through_its_number() {
    // Issue #149: Tab reaches the editor of a spin box below the fold,
    // and the editor is the box's whether it is drawn or not.
    let report = run(&page(
        r##"
    Flickable {
        width: 300; height: 200
        contentHeight: column.height
        clip: true
        Column {
            id: column
            spacing: 8
            Repeater {
                model: 10
                Button { text: "Button " + index }
            }
            SpinBox {
                editable: true
                Accessible.name: "Retries"
            }
        }
    }"##,
    ));
    assert!(
        !report.codes().contains(&"a11y-tab-unreachable"),
        "\n{report}"
    );
}

fn offscreen(source: &str) -> Report {
    let options = Options::desktop().only(&["layout-offscreen"]).unwrap();
    audit_with(source, &options)
}

/// A limit on what is listed is not a limit on what is counted: the
/// errors left out are still errors, so `ljos audit --max-findings 0`
/// exits as it would without the limit.
#[test]
fn findings_left_out_still_count() {
    let body = r#"
    Button { x: 600; y: 200; text: "Help" }
    Button { x: 620; y: 300; text: "More" }"#;
    let all = offscreen(&page(body));
    let errors = all.count(Severity::Error);
    assert!(errors >= 2, "\n{all}");
    let mut options = Options::desktop().only(&["layout-offscreen"]).unwrap();
    for max in [0, 1] {
        options.max_findings = Some(max);
        let some = audit_with(&page(body), &options);
        assert_eq!(some.findings.len(), max, "\n{some}");
        assert_eq!(some.left_out, all.findings.len() - max);
        assert_eq!(some.count(Severity::Error), errors, "\n{some}");
        assert_eq!(some.json()["counts"]["error"], errors, "\n{some}");
    }
}

/// A popup whose list opens at `y` in the 640x480 page.
fn list_popup_at(y: u32, height: &str) -> String {
    page(&format!(
        r##"
    Popup {{
        id: popup
        y: {y}
        width: 160
        padding: 4
        contentItem: ListView {{
            implicitHeight: {height}
            clip: true
            model: ["Low", "Medium", "High", "Extra High", "Max"]
            delegate: ItemDelegate {{
                required property string modelData
                width: ListView.view.width
                height: 28
                text: modelData
            }}
        }}
        Component.onCompleted: open()
    }}"##
    ))
}

#[test]
fn rows_of_a_list_past_the_window_that_cannot_scroll_are_offscreen() {
    // Issue #153: the list is as tall as its rows, so scrolling it brings
    // nothing back into the window.
    let report = offscreen(&list_popup_at(452, "contentHeight"));
    let names: Vec<_> = report
        .findings
        .iter()
        .filter_map(|f| f.name.clone())
        .collect();
    assert_eq!(names, ["Medium", "High", "Extra High", "Max"], "\n{report}");
}

/// More stops above the window than an audit gives focus to see whether
/// they come in (#963): the ones past that are reported as they stand, as
/// an audit that may not act reports them, and say they were not focused.
#[test]
fn stops_past_the_most_an_audit_focuses_are_still_reported() {
    let most = super::rules::layout_offscreen::MOST;
    let count = most + 2;
    let report = offscreen(&page(&format!(
        r##"
    Repeater {{
        model: {count}
        Rectangle {{
            required property int index
            x: 12; y: -52
            width: 160; height: 40
            activeFocusOnTab: true
            Accessible.role: Accessible.Link
            Accessible.name: "Link " + index
        }}
    }}"##
    )));
    let found: Vec<_> = report
        .findings
        .iter()
        .filter(|f| f.code == "layout-offscreen")
        .collect();
    assert_eq!(found.len(), count, "\n{report}");
    let focused = found
        .iter()
        .filter(|f| f.message.ends_with("even with keyboard focus"))
        .count();
    assert_eq!(focused, most, "\n{report}");
    let rest: Vec<_> = found
        .iter()
        .filter(|f| f.message.contains("not given keyboard focus"))
        .filter_map(|f| f.name.as_deref())
        .collect();
    assert_eq!(
        rest,
        [format!("Link {most}"), format!("Link {}", most + 1)],
        "\n{report}"
    );
}

#[test]
fn rows_of_a_list_that_scrolls_them_into_the_window_are_not_offscreen() {
    let report = offscreen(&list_popup_at(300, "100"));
    assert!(report.is_clean(), "expected nothing, found:\n{report}");
}

fn popup_fit(source: &str) -> Report {
    let options = Options::desktop().only(&["layout-popup-fit"]).unwrap();
    audit_with(source, &options)
}

/// A 320x240 popup holding `body` in a column that fills it.
fn popup_holding(body: &str) -> String {
    page(&format!(
        r##"
    Popup {{
        width: 320; height: 240
        Component.onCompleted: open()
        ColumnLayout {{
            anchors.fill: parent
{body}
        }}
    }}"##
    ))
    .replace(
        "import QtQuick\n",
        "import QtQuick\nimport QtQuick.Layouts\n",
    )
}

#[test]
fn fixed_content_beside_a_small_scroller_does_not_fit_its_popup() {
    // Issue #247: the 60 px view scrolls, but the 600 px item beside it
    // does not, and the popup clips it out of reach.
    let report = popup_fit(&popup_holding(
        "            Item { implicitWidth: 280; implicitHeight: 600 }\n            \
         ScrollView { Layout.fillWidth: true; implicitHeight: 60; TextArea {} }",
    ));
    assert_eq!(report.codes(), ["layout-popup-fit"], "\n{report}");
}

#[test]
fn a_page_that_scrolls_deep_in_the_layouts_fits_its_popup() {
    // Issue #205: what the popup is missing is the page's to scroll.
    let report = popup_fit(&popup_holding(
        "            StackLayout {\n                Layout.fillWidth: true; Layout.fillHeight: true\n                \
         Flickable { implicitWidth: 280; implicitHeight: contentHeight; contentHeight: 600 }\n            }",
    ));
    assert!(report.is_clean(), "expected nothing, found:\n{report}");
}

#[test]
fn a_tall_scroller_beside_a_tall_fixed_item_in_a_row_does_not_fit_its_popup() {
    // The row is as high as its tallest child, and the fixed one takes
    // none of the height the popup is missing however tall the scroller
    // beside it is: the row clips it out of reach.
    let report = popup_fit(&popup_holding(
        "            RowLayout {\n                \
         Item { implicitWidth: 140; implicitHeight: 600 }\n                \
         Flickable { implicitWidth: 140; implicitHeight: 600; contentHeight: 600 }\n            }",
    ));
    assert_eq!(report.codes(), ["layout-popup-fit"], "\n{report}");
}

#[test]
fn a_scroller_beside_an_item_of_a_preferred_height_in_a_row_does_not_fit_its_popup() {
    // The row sizes the fixed item by its preferred height, not its
    // implicit one (0): it is 600 high, and the row clips it.
    let report = popup_fit(&popup_holding(
        "            RowLayout {\n                \
         Item { Layout.preferredWidth: 140; Layout.preferredHeight: 600 }\n                \
         Flickable { implicitWidth: 140; implicitHeight: 600; contentHeight: 600 }\n            }",
    ));
    assert_eq!(report.codes(), ["layout-popup-fit"], "\n{report}");
}

#[test]
fn an_item_of_a_preferred_width_beside_a_scroller_does_not_fit_its_popup() {
    // Across the column the widest child sets the width: the fixed one,
    // 600 px by its preferred width, which no scroller gives back.
    let report = popup_fit(&popup_holding(
        "            Item { Layout.preferredWidth: 600; Layout.preferredHeight: 100 }\n            \
         Flickable { implicitWidth: 600; implicitHeight: 100; contentWidth: 600 }",
    ));
    assert_eq!(report.codes(), ["layout-popup-fit"], "\n{report}");
}

#[test]
fn a_scroller_kept_from_shrinking_does_not_fit_its_popup() {
    // The view may scroll, but its minimum height keeps it 500 high: it
    // gives back 100 of the 360 px the popup is missing.
    let report = popup_fit(&popup_holding(
        "            Flickable {\n                \
         Layout.fillWidth: true; Layout.minimumHeight: 500\n                \
         implicitWidth: 280; implicitHeight: 600; contentHeight: 600\n            }",
    ));
    assert_eq!(report.codes(), ["layout-popup-fit"], "\n{report}");
}

#[test]
fn a_scroller_of_a_preferred_height_fits_its_popup() {
    // What the popup is missing is the view's to scroll, however its
    // height is given, as long as the layout may make it smaller.
    let report = popup_fit(&popup_holding(
        "            Flickable {\n                \
         Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredHeight: 600\n                \
         implicitWidth: 280; contentHeight: 600\n            }",
    ));
    assert!(report.is_clean(), "expected nothing, found:\n{report}");
}

#[test]
fn a_scroller_a_layout_does_not_fill_with_does_not_fit_its_popup() {
    // A child that does not fill is as high as it prefers: the column
    // lays the view out 600 high, and the popup clips what it cannot
    // show, however much the view could scroll.
    let report = popup_fit(&popup_holding(
        "            Flickable {\n                \
         Layout.fillWidth: true; Layout.preferredHeight: 600\n                \
         implicitWidth: 280; contentHeight: 600\n            }",
    ));
    assert_eq!(report.codes(), ["layout-popup-fit"], "\n{report}");
}

#[test]
fn a_scroller_a_layout_gives_no_layout_attached_to_does_not_fit_its_popup() {
    // Said nothing, a view in a column is as high as it asks.
    let report = popup_fit(&popup_holding(
        "            Flickable { implicitWidth: 280; implicitHeight: 600; contentHeight: 600 }",
    ));
    assert_eq!(report.codes(), ["layout-popup-fit"], "\n{report}");
}

#[test]
fn a_filling_scroller_in_a_nested_layout_fits_its_popup() {
    // Said nothing, a layout in a layout fills it, so the column inside
    // may be made as small as its view lets it be.
    let report = popup_fit(&popup_holding(
        "            ColumnLayout {\n                \
         Flickable { Layout.fillHeight: true; implicitWidth: 280; implicitHeight: 600; contentHeight: 600 }\n            }",
    ));
    assert!(report.is_clean(), "expected nothing, found:\n{report}");
}

#[test]
fn a_scroller_on_a_stack_page_told_not_to_fill_does_not_fit_its_popup() {
    // A stack's pages fill it unless told not to; this one is, so it is
    // as high as it asks and the popup clips it.
    let report = popup_fit(&popup_holding(
        "            StackLayout {\n                Layout.fillWidth: true; Layout.fillHeight: true\n                \
         Flickable { Layout.fillHeight: false; implicitWidth: 280; implicitHeight: 600; contentHeight: 600 }\n            }",
    ));
    assert_eq!(report.codes(), ["layout-popup-fit"], "\n{report}");
}

#[test]
fn a_scroller_inside_an_item_a_layout_keeps_does_not_fit_its_popup() {
    // The column keeps the item 600 high, so the view filling it cannot
    // scroll any of that away.
    let report = popup_fit(&popup_holding(
        "            Item {\n                implicitWidth: 280; implicitHeight: 600\n                \
         Flickable { anchors.fill: parent; contentHeight: 600 }\n            }",
    ));
    assert_eq!(report.codes(), ["layout-popup-fit"], "\n{report}");
}

#[test]
fn a_hidden_scroller_does_not_fit_its_popup() {
    // A layout leaves the hidden view out, so the popup asks for the
    // fixed item's height alone, and nothing shown scrolls through it.
    let report = popup_fit(&popup_holding(
        "            Item { implicitWidth: 280; implicitHeight: 600 }\n            \
         Flickable { visible: false; implicitWidth: 280; implicitHeight: 600; contentHeight: 600 }",
    ));
    assert_eq!(report.codes(), ["layout-popup-fit"], "\n{report}");
}

#[test]
fn a_scroller_on_a_hidden_page_of_a_stack_does_not_fit_its_popup() {
    // The page shown is fixed; the one that scrolls is not shown.
    let report = popup_fit(&popup_holding(
        "            StackLayout {\n                Layout.fillWidth: true; Layout.fillHeight: true\n                \
         Item { implicitWidth: 280; implicitHeight: 600 }\n                \
         Flickable { implicitWidth: 280; implicitHeight: 600; contentHeight: 600 }\n            }",
    ));
    assert_eq!(report.codes(), ["layout-popup-fit"], "\n{report}");
}

#[test]
fn a_tall_scroller_inside_a_small_one_does_not_fit_its_popup() {
    // What the inner view asks for is the outer one's to scroll, and the
    // outer one is too small to take what the fixed item leaves missing.
    let report = popup_fit(&popup_holding(
        "            Item { implicitWidth: 280; implicitHeight: 600 }\n            \
         Flickable {\n                Layout.fillWidth: true; implicitHeight: 60; contentHeight: 600\n                \
         Flickable { width: 280; height: 600; implicitHeight: 600; contentHeight: 900 }\n            }",
    ));
    assert_eq!(report.codes(), ["layout-popup-fit"], "\n{report}");
}

#[test]
fn layouts_with_no_scroller_in_them_give_back_nothing() {
    // Two fixed 200 px columns side by side, 5 apart, straight in a 320
    // px popup: the grid asks for 405 across, and nothing in it scrolls.
    let report = popup_fit(
        &page(
            r##"
    Popup {
        width: 320; height: 80
        Component.onCompleted: open()
        GridLayout {
            columns: 2
            Item { implicitWidth: 200; implicitHeight: 50 }
            Item { implicitWidth: 200; implicitHeight: 50 }
        }
    }"##,
        )
        .replace(
            "import QtQuick\n",
            "import QtQuick\nimport QtQuick.Layouts\n",
        ),
    );
    assert_eq!(report.codes(), ["layout-popup-fit"], "\n{report}");
    let message = &report.findings[0].message;
    assert!(message.contains("nothing in it scrolls"), "{message}");
}
#[test]
fn a_stack_of_pages_that_scroll_fits_its_popup() {
    // The stack lays out the page shown alone, at the height it is given;
    // the hidden one holds the stack no higher than the least it can be.
    let report = popup_fit(&popup_holding(
        "            StackLayout {\n                Layout.fillWidth: true; Layout.fillHeight: true\n                \
         Flickable { implicitWidth: 280; implicitHeight: 600; contentHeight: 600 }\n                \
         Flickable { implicitWidth: 280; implicitHeight: 600; contentHeight: 600 }\n            }",
    ));
    assert!(report.is_clean(), "expected nothing, found:\n{report}");
}
#[test]
fn text_under_an_opacity_is_measured_over_what_is_behind_it() {
    // Issue #150: the faded tile and its text lie on the light page, not
    // on black. Without a layer each item fades on its own: the tile at
    // 0.14 × 0.4 over #fafafa is #faf2ed, the text at 0.4 over that is
    // #fabf97.
    let source = r##"
import QtQuick
Rectangle {
    width: 200; height: 100
    color: "#fafafa"
    Item {
        opacity: 0.4
        width: 16; height: 16
        Rectangle {
            anchors.fill: parent
            color: Qt.alpha("#f97316", 0.14)
            Text {
                anchors.centerIn: parent
                text: "AB"
                color: "#f97316"
                font.pixelSize: 8
            }
        }
    }
}
"##;
    let options = Options::desktop().only(&["color-text-contrast"]).unwrap();
    let report = audit_with(source, &options);
    assert_eq!(report.findings.len(), 1, "\n{report}");
    let message = &report.findings[0].message;
    assert!(message.contains("#fabf97 on #faf2ed"), "{message}");
}

/// A row with a flow of buttons beside a Send button, `width` wide.
fn composer(width: u32) -> String {
    page(&format!(
        r#"    RowLayout {{
        x: 12; y: 200; width: {width}
        Flow {{
            Layout.fillWidth: true
            spacing: 4
            Button {{ width: 100; text: "Model" }}
            Button {{ width: 100; text: "High" }}
        }}
        Button {{ width: 100; text: "Send" }}
    }}"#
    ))
    .replace(
        "import QtQuick\n",
        "import QtQuick\nimport QtQuick.Layouts\n",
    )
}

#[test]
fn a_button_of_a_flow_crossing_its_neighbour_in_a_row_layout_overlaps() {
    // Issue #155: the flow gets 80 of the 180, its buttons are 100 wide,
    // so they reach 20 into the Send button beside it. The flow wraps to
    // two rows, 84 tall, and Send is centred on them, 22 to 62: each
    // button crosses it by 18.
    let options = Options::desktop().only(&["layout-overlap"]).unwrap();
    let report = audit_with(&composer(180), &options);
    assert_eq!(report.findings.len(), 2, "\n{report}");
    for (f, other) in report.findings.iter().zip(["\"Model\"", "\"High\""]) {
        assert_eq!(f.name.as_deref(), Some("Send"), "\n{report}");
        assert!(f.message.contains(other), "\n{report}");
        assert_eq!(f.measured.as_deref(), Some("20x18 overlap"), "\n{report}");
    }
}

#[test]
fn a_flow_of_buttons_with_room_beside_its_neighbour_does_not_overlap() {
    let options = Options::desktop().only(&["layout-overlap"]).unwrap();
    let report = audit_with(&composer(400), &options);
    assert!(report.is_clean(), "\n{report}");
}

fn with_layouts(body: &str) -> String {
    page(body).replace(
        "import QtQuick\n",
        "import QtQuick\nimport QtQuick.Layouts\n",
    )
}

/// A row of 300: a panel that prefers `panel` beside a column that fills
/// and holds a flow of two 80 px buttons beside an 80 px Send button;
/// `column` is more of the column's QML. Measured in qml6 as well.
fn panel_beside(panel: &str, column: &str) -> String {
    with_layouts(&format!(
        r##"    RowLayout {{
        width: 300; height: 100
        Rectangle {{ {panel}; Layout.fillHeight: true; color: "#eee" }}
        ColumnLayout {{
            objectName: "column"
            Layout.fillWidth: true
            {column}
            RowLayout {{
                Flow {{
                    Layout.fillWidth: true
                    spacing: 4
                    Button {{ implicitWidth: 80; text: "Open" }}
                    Button {{ implicitWidth: 80; text: "Save" }}
                }}
                Button {{ implicitWidth: 80; text: "Send" }}
            }}
        }}
    }}"##
    ))
}

#[test]
fn a_fill_column_crushed_by_a_panel_that_keeps_its_width_is_found() {
    // Issue #156: a flow asks for no least width, so the panel keeps its
    // 180 and the column gets 300 - 180 - 5 = 115, while its widest
    // button, the gap and Send need 80 + 5 + 80 = 165.
    let options = Options::desktop().only(&["layout-fill-crushed"]).unwrap();
    let report = audit_with(&panel_beside("Layout.preferredWidth: 180", ""), &options);
    assert_eq!(report.findings.len(), 1, "\n{report}");
    let f = &report.findings[0];
    assert_eq!(f.measured.as_deref(), Some("115 < 165"), "\n{report}");
    assert!(f.message.contains("the Rectangle"), "{}", f.message);
    assert!(f.message.contains("180"), "{}", f.message);
}

#[test]
fn a_fill_column_with_a_minimum_is_not_crushed() {
    let options = Options::desktop().only(&["layout-fill-crushed"]).unwrap();
    let source = panel_beside("Layout.preferredWidth: 180", "Layout.minimumWidth: 165");
    let report = audit_with(&source, &options);
    assert!(report.is_clean(), "\n{report}");
}

#[test]
fn a_fill_column_beside_what_cannot_give_the_room_is_not_crushed_by_it() {
    // The panel could give 10 of the 50 the column lacks: the row is too
    // narrow for both, which is for the window's minimum to say.
    let options = Options::desktop().only(&["layout-fill-crushed"]).unwrap();
    let source = panel_beside("Layout.preferredWidth: 180; Layout.minimumWidth: 170", "");
    let report = audit_with(&source, &options);
    assert!(report.is_clean(), "\n{report}");
}

#[test]
fn a_fill_body_crushed_by_a_header_that_keeps_its_height_is_found() {
    // A plain item asks for no least height: the header keeps 80 and the
    // body gets 100 - 80 - 5 = 15 for a 40 px button, as in qml6.
    let source = with_layouts(
        r##"    ColumnLayout {
        width: 200; height: 100
        Rectangle { Layout.preferredHeight: 80; Layout.fillWidth: true; color: "#eee" }
        Item {
            Layout.fillHeight: true
            Layout.fillWidth: true
            Button { text: "Open" }
        }
    }"##,
    );
    let options = Options::desktop().only(&["layout-fill-crushed"]).unwrap();
    let report = audit_with(&source, &options);
    assert_eq!(report.findings.len(), 1, "\n{report}");
    assert_eq!(
        report.findings[0].measured.as_deref(),
        Some("15 < 40"),
        "\n{report}"
    );
}

/// An item delegate `height` tall whose content is `content`, with the
/// style's 12 px of padding at each end.
fn delegate(height: u32, content: &str) -> String {
    with_layouts(&format!(
        r##"    ItemDelegate {{
        x: 10; y: 10; width: 300; height: {height}
        background: Rectangle {{ color: "#dde" }}
        contentItem: RowLayout {{
            {content}
        }}
    }}"##
    ))
}

#[test]
fn content_taller_than_a_delegate_s_padding_leaves_overflows() {
    // Issue #154: a 28 px row with 12 px padding at each end leaves 4 px
    // for a label that is 19 tall.
    let options = Options::desktop()
        .only(&["layout-content-overflow"])
        .unwrap();
    let source = delegate(
        28,
        r##"Text { text: "Medium"; font.pixelSize: 14; Layout.fillWidth: true }"##,
    );
    let report = audit_with(&source, &options);
    assert_eq!(report.findings.len(), 1, "\n{report}");
    let f = &report.findings[0];
    assert!(f.message.contains("bottom edge"), "{}", f.message);
    assert!(f.message.contains("padding"), "{}", f.message);
}

#[test]
fn content_that_fits_a_delegate_s_padding_does_not_overflow() {
    let options = Options::desktop()
        .only(&["layout-content-overflow"])
        .unwrap();
    let source = delegate(
        48,
        r##"Text { text: "Medium"; font.pixelSize: 14; Layout.fillWidth: true }"##,
    );
    let report = audit_with(&source, &options);
    assert!(report.is_clean(), "\n{report}");
}

#[test]
fn a_squeezed_control_of_the_style_is_not_an_overflow_of_its_content() {
    // What the style puts in a control is the style's to fit; a control
    // squeezed below its implicit size is layout-under-minimum's.
    let options = Options::desktop()
        .only(&["layout-content-overflow"])
        .unwrap();
    let report = audit_with(
        &page(r##"    Button { width: 40; height: 12; text: "A long label" }"##),
        &options,
    );
    assert!(report.is_clean(), "\n{report}");
}

/// A toggle that changes no pixel when flipped is measured by the pixels
/// that changed, not by a contrast no pixel has.
#[test]
fn a_toggle_that_changes_nothing_is_measured_in_pixels() {
    let source = page(
        r##"    Button {
        text: "Bold"; checkable: true
        background: Rectangle { implicitWidth: 80; implicitHeight: 32; color: "#1c71d8" }
        contentItem: Text { text: parent.text; color: "white" }
    }"##,
    );
    let options = Options::desktop().only(&["color-state-only"]).unwrap();
    let report = audit_with(&source, &options);
    assert_eq!(report.findings.len(), 1, "\n{report}");
    assert_eq!(
        report.findings[0].measured.as_deref(),
        Some(
            format!(
                "0 px < {} px",
                ljos_design::limits::audit::VISIBLE_CHANGE_MIN_PX
            )
            .as_str()
        ),
        "\n{report}"
    );
}

/// A row of the lists the cost tests build: what the stop that draws
/// nothing is, in a delegate 20 high with a grey fill.
const ROW_STOP: &str = r##"MouseArea {
                    anchors.fill: parent
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Button
                    Accessible.name: "Row " + index
                }"##;

/// A checkable button whose look does not change with its state.
const ROW_TOGGLE: &str = r##"AbstractButton {
                    anchors.fill: parent
                    checkable: true
                    text: "Row " + index
                    background: Rectangle { color: "#c0c0c0" }
                }"##;

/// Steps through the item tree `rule` takes over a list of `rows`
/// delegates, each holding `row` over a grey fill, and how many of them
/// it reports.
fn steps_over_rows(rule: &str, row: &str, rows: usize) -> (usize, usize) {
    let height = rows * 20;
    let source = format!(
        r##"import QtQuick
import QtQuick.Controls.Basic
Rectangle {{
    width: 300; height: {height}
    color: "white"
    Column {{
        Repeater {{
            model: {rows}
            Item {{
                width: 240; height: 20
                Rectangle {{ anchors.fill: parent; color: "#e0e0e0" }}
                {row}
            }}
        }}
    }}
}}
"##
    );
    let e = engine();
    let root = load(&e, &source);
    let mut s = QuickScene::new(kurbo::Size::new(300.0, height as f64));
    s.set_root(&e, root).unwrap();
    s.frame(&e, Time::ZERO);
    let options = Options::desktop().only(&[rule]).unwrap();
    crate::cx::STEPS.with(|c| c.set(0));
    let report = audit(&e, &mut s, Time::ZERO, &options);
    (
        crate::cx::STEPS.with(std::cell::Cell::get),
        report.findings.len(),
    )
}

/// Whether the window shows a stop that draws nothing is asked of the
/// draw order once per check, not of the whole tree once per stop: twice
/// the rows, about twice the steps.
#[test]
fn whether_a_stop_shows_costs_the_same_per_row() {
    // Both under the most stops the check acts on, so twice the rows is
    // twice the stops it asks about.
    let (small, found) = steps_over_rows("focus-indicator-missing", ROW_STOP, 32);
    assert_eq!(found, 32);
    let (large, found) = steps_over_rows("focus-indicator-missing", ROW_STOP, 64);
    assert_eq!(found, 64);
    eprintln!("steps: 32 rows {small}, 64 rows {large}");
    assert!(
        large * 2 <= small * 5,
        "32 rows take {small} steps, 64 take {large}: more than linear"
    );
}

/// Where the parts of a toggle are, before it is flipped and after, is
/// asked of the toggle's own items, not of the whole tree once per
/// toggle: twice the rows, about twice the steps.
#[test]
fn where_a_toggle_s_parts_are_costs_the_same_per_row() {
    // Both under the most buttons the check flips.
    let (small, found) = steps_over_rows("color-state-only", ROW_TOGGLE, 32);
    assert_eq!(found, 32);
    let (large, found) = steps_over_rows("color-state-only", ROW_TOGGLE, 64);
    assert_eq!(found, 64);
    eprintln!("steps: 32 rows {small}, 64 rows {large}");
    assert!(
        large * 2 <= small * 5,
        "32 rows take {small} steps, 64 take {large}: more than linear"
    );
}

/// An audit of `source` on a clock it may let run, of only `codes`: the
/// report, and the engine (watched before the load when `watch` says).
fn audit_running(source: &str, codes: &[&str], watch: bool) -> (Report, Engine) {
    use ljos_runtime::{Clock, VirtualClock};
    use std::{rc::Rc, sync::Arc};
    let e = engine();
    let clock = Arc::new(VirtualClock::new());
    e.set_clock(Rc::new(Arc::clone(&clock)));
    if watch {
        crate::watch(&e);
    }
    let mut s = mount(&e, source);
    let options = Options {
        clock: (*clock).clone().into(),
        ..Options::desktop().only(codes).unwrap()
    };
    let report = audit(&e, &mut s, clock.now(), &options);
    (report, e)
}

/// A live host does not watch: the audit records its own run alone, and
/// leaves the recording as it found it.
#[test]
fn an_audit_turns_recording_off_again_unless_the_host_watched() {
    let source = page("");
    let (_, e) = audit_running(&source, &["health-turn-over-budget"], false);
    assert!(e.recorded_turns().is_none());
    let (_, e) = audit_running(&source, &["health-turn-over-budget"], true);
    assert!(e.recorded_turns().is_some_and(|r| r.turns > 0));
}

/// What a clean report says is of the scene, not of the machine. A budget
/// of no time at all is the slowest machine there is: on the machine's
/// clock every turn is over it, without a sleep or a load.
#[test]
fn a_clean_scene_is_clean_however_slow_the_machine() {
    let e = engine();
    e.set_turn_budget(Some(std::time::Duration::ZERO));
    crate::watch(&e);
    let mut s = mount(&e, &page(""));
    let report = audit(&e, &mut s, Time::ZERO, &Options::desktop());
    assert!(report.is_clean(), "expected nothing, found:\n{report}");
}

/// The report of `focus-indicator-missing` on an editor whose cursor is all
/// it shows of its focus, on a machine that stalls for longer than the
/// cursor stays shown each time the cursor starts to blink.
fn focus_on_a_machine_that_stalls(read_only: bool) -> Report {
    use ljos_engine::Timer;
    use ljos_quick::focus::{FocusReason, force_active_focus};
    use ljos_runtime::{Clock, VirtualClock};
    use std::{rc::Rc, sync::Arc};
    let e = engine();
    let clock = Arc::new(VirtualClock::new());
    e.set_clock(Rc::new(Arc::clone(&clock)));
    let body = format!(
        "    TextEdit {{ x: 20; y: 20; width: 200; height: 60; font.pixelSize: 20; \
         text: \"Dear Ada\"; activeFocusOnTab: true; readOnly: {read_only} }}"
    );
    let mut s = mount(&e, &page(&body));
    let root = s.root().unwrap();
    let editor = ljos_quick::child_items(&e, root)[0];
    let focus = |to: ObjectId| {
        let reason = if to == editor {
            FocusReason::Tab
        } else {
            FocusReason::Other
        };
        force_active_focus(&e, to, reason);
    };
    // The machine stalls once the cursor's timer runs, so the timer is
    // overdue before the next frame. The first focus makes the timer, and
    // what watches it from then on hears of a start after it is armed.
    focus(editor);
    let blink = e.running_timers().first().map(|t| t.object);
    assert_eq!(blink.is_none(), read_only, "only a cursor has a timer");
    focus(root);
    if let Some(blink) = blink {
        let stalls = Arc::clone(&clock);
        e.watch(blink, Timer::RUNNING.index, move |_, runs| {
            if runs.to_boolean() {
                stalls.advance_ms(600);
            }
        })
        .unwrap();
        focus(editor);
        let due = e.running_timers()[0].due.unwrap();
        assert!(due <= clock.now(), "the cursor's timer is overdue");
        focus(root);
    }
    s.frame(&e, Time::ZERO);
    let options = Options::desktop()
        .only(&["focus-indicator-missing"])
        .unwrap();
    let report = audit(&e, &mut s, Time::ZERO, &options);
    // The cursor blinks again once the audit is done.
    focus(editor);
    assert_eq!(e.running_timers().is_empty(), read_only);
    report
}

/// A cursor shows where the keyboard is, also when the machine is so slow
/// that the picture is taken in the half of the blink that hides it.
#[test]
fn a_blinking_cursor_shows_focus_however_slow_the_machine() {
    let report = focus_on_a_machine_that_stalls(false);
    assert!(report.is_clean(), "expected nothing, found:\n{report}");
    // Without a cursor the same editor shows nothing.
    let report = focus_on_a_machine_that_stalls(true);
    assert_eq!(report.codes(), ["focus-indicator-missing"], "\n{report}");
}

/// A host that holds the cursors itself, to take pictures around the
/// audit, still has them held after it.
#[test]
fn cursors_are_held_after_an_audit_only_if_they_were_before() {
    let options = Options::desktop();
    assert!(options.act);
    for held in [false, true] {
        let e = engine();
        let mut s = mount(&e, &page(""));
        ljos_quick::hold_cursor_blink(&e, held);
        audit(&e, &mut s, Time::ZERO, &options);
        assert_eq!(ljos_quick::hold_cursor_blink(&e, false), held);
    }
}

const TICKER: &str = "import QtQuick
Item {
    width: 200; height: 100
    Rectangle { id: dot; width: 10; height: 10 }
    Timer { interval: 16; repeat: true; running: true; onTriggered: HANDLER }
}
";

/// A timer that fires every frame and changes nothing shown keeps the
/// scene at rest; one that moves something does not.
#[test]
fn only_frames_that_show_something_new_count_against_settling() {
    let codes = ["health-never-settles"];
    let (report, _) = audit_running(&TICKER.replace("HANDLER", "{}"), &codes, false);
    assert!(report.is_clean(), "\n{report}");
    assert!(report.not_checked.is_empty(), "{:?}", report.not_checked);
    let moves = TICKER.replace("HANDLER", "dot.x = (dot.x + 1) % 190");
    let (report, _) = audit_running(&moves, &codes, false);
    assert_eq!(report.codes(), codes, "\n{report}");
}

/// An animation that ends inside the last window is not idle work for
/// the frames it ran.
#[test]
fn an_animation_that_ends_in_the_last_window_is_not_idle() {
    // The windows run from 0 to 4 s; this ends at 3.9 s.
    let source = "import QtQuick
Item {
    width: 200; height: 100
    Rectangle {
        width: 10; height: 10
        NumberAnimation on x { from: 0; to: 190; duration: 3900; running: true }
    }
}
";
    let (report, _) = audit_running(source, &["health-never-settles"], false);
    assert!(report.is_clean(), "\n{report}");
}

/// A scene whose first script runs after the first window cannot have its
/// heap's growth judged over every window, and says so.
#[test]
fn a_scene_whose_first_script_runs_late_says_growth_was_not_judged() {
    let source = "import QtQuick
Item {
    id: root
    width: 200; height: 100
    property int n: 0
    Timer { interval: 1500; running: true; onTriggered: root.n = root.n + 1 }
}
";
    let (report, e) = audit_running(source, &["health-heap-growth"], false);
    assert!(e.script_memory().is_some(), "no script ran");
    assert!(report.is_clean(), "\n{report}");
    assert_eq!(report.not_checked, ["health-heap-growth"], "\n{report}");
    assert!(
        report.by_rule("").contains("first script ran after"),
        "{}",
        report.by_rule("")
    );
}

/// A scene that never ran a script has no heap to grow: the run was not
/// cut short, so nothing is listed as unjudged.
#[test]
fn a_scene_with_no_script_heap_is_not_called_cut_short() {
    let source = "import QtQuick
Item { width: 200; height: 100 }
";
    let (report, e) = audit_running(source, &["health-heap-growth"], false);
    assert!(e.script_memory().is_none(), "the scene ran a script");
    assert!(report.is_clean(), "\n{report}");
    assert!(
        report.not_checked.is_empty(),
        "{:?}",
        report.why_not_checked
    );
}

/// Without a clock it may move, the audit says so, not that it was not
/// asked to act.
#[test]
fn an_audit_with_no_clock_says_why_it_did_not_let_the_application_run() {
    let e = engine();
    let mut s = mount(&e, &page(""));
    let report = audit(&e, &mut s, Time::ZERO, &Options::desktop());
    let text = report.by_rule("");
    assert!(text.contains("given none it may move"), "{text}");
    assert!(!text.contains("not asked to"), "{text}");
}

/// What the application put in a message reaches a terminal escaped.
#[test]
fn a_fault_s_text_reaches_the_terminal_escaped() {
    let source = "import QtQuick
Item {
    width: 200; height: 100
    Component.onCompleted: { throw new Error(\"\\u001b[2Jgone\") }
}
";
    let (report, _) = audit_running(source, &["health-fault"], true);
    assert_eq!(report.codes(), ["health-fault"], "\n{report}");
    let text = report.by_rule("");
    assert!(!text.contains('\u{1b}'), "{text:?}");
    assert!(text.contains("\\u{1b}[2Jgone"), "{text}");
    // The JSON keeps what was thrown.
    assert!(report.findings[0].message.contains('\u{1b}'));
}

/// A host that makes scenes one after another in one engine gives the
/// count of faults from before each: what an earlier scene threw is not
/// this one's, and is not counted as more faults than the engine keeps.
#[test]
fn a_fault_filed_before_the_scene_is_not_the_scene_s() {
    use ljos_runtime::{Clock, VirtualClock};
    use std::{rc::Rc, sync::Arc};
    let e = engine();
    let clock = Arc::new(VirtualClock::new());
    e.set_clock(Rc::new(Arc::clone(&clock)));
    crate::watch(&e);
    let thrower = "import QtQuick
Item {
    width: 200; height: 100
    Component.onCompleted: { throw new Error(\"earlier\") }
}
";
    let mut earlier = mount(&e, thrower);
    let only = Options::desktop().only(&["health-fault"]).unwrap();
    let options = Options {
        clock: (*clock).clone().into(),
        ..only.clone()
    };
    let report = audit(&e, &mut earlier, clock.now(), &options);
    assert_eq!(report.codes(), ["health-fault"], "\n{report}");
    drop(earlier);
    let after = e.faults_reported();
    let mut later = mount(&e, &page(""));
    let options = Options {
        clock: (*clock).clone().into(),
        faults_after: after,
        ..only
    };
    let report = audit(&e, &mut later, clock.now(), &options);
    assert!(report.codes().is_empty(), "\n{report}");
}

/// Of the Loaders one place makes, those inside the audited item are
/// reported, whichever comes first.
#[test]
fn a_failed_loader_inside_the_audited_item_is_found_when_one_outside_comes_first() {
    let source = "import QtQuick
Item {
    width: 400; height: 100
    property Item part: rows.itemAt(1)
    Row {
        Repeater {
            id: rows
            model: 2
            delegate: Item {
                width: 100; height: 100
                Loader { anchors.fill: parent; source: \"RowThatIsNotThere.qml\" }
            }
        }
    }
}
";
    let report = audit_within(source, "part");
    assert_eq!(report.of("health-loader-failed").count(), 1, "\n{report}");
}

#[test]
fn advice_names_a_property_as_the_type_of_the_item_calls_it() {
    use crate::cx::own_name;
    let e = engine();
    let make = |uri: &str| {
        e.create(e.lookup_type(uri, "Text").unwrap(), None)
            .unwrap_or_else(|err| panic!("{uri}: {err}"))
    };
    let (ljos, qt) = (make("Ljos.Ui"), make("QtQuick"));
    assert_eq!(own_name(&e, ljos, "textFormat"), "format");
    assert_eq!(own_name(&e, qt, "textFormat"), "textFormat");
    assert_eq!(own_name(&e, ljos, "elide"), "elide");
    assert_eq!(own_name(&e, ljos, "nothing"), "nothing");
}
