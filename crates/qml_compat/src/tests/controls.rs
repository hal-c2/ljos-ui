//! Tests of the controls: `QtQuick.Controls` lowered to `Ljos.Controls.Basic`.

use super::*;

#[test]
fn qt_controls_are_lowered_to_ljos_controls() {
    let lowered_text = "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Basic\nItem {\n  Button { text: \"Save\"; ToolTip.text: \"Writes\" }\n  Label { color: \"red\" }\n}\n";
    for uri in QT_CONTROLS {
        let source = format!(
            "import QtQuick\nimport {uri} 2.15\nItem {{\n  Button {{ text: \"Save\"; ToolTip.text: \"Writes\" }}\n  Label {{ color: \"red\" }}\n}}\n"
        );
        let Outcome::Lowered(done) = in_style(&source, "Basic") else {
            panic!("{uri} is not lowered");
        };
        assert_eq!(done.text, lowered_text, "{uri}");
    }
}

/// A Label is built on Qt's Text, not on Ljós's face of it, which alone
/// renames: it keeps `wrapMode` and `horizontalAlignment`, in a binding, a
/// handler and a script.
#[test]
fn a_label_keeps_qt_s_names_for_what_its_text_has() {
    let source = "import QtQuick\nimport QtQuick.Controls.Basic\nLabel {\n  id: l\n  wrapMode: Text.WordWrap; horizontalAlignment: Text.AlignRight\n  onWrapModeChanged: console.log(l.wrapMode)\n}\n";
    let Outcome::Lowered(done) = in_style(source, "Basic") else {
        panic!("not lowered");
    };
    assert_eq!(
        done.text,
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Basic\nLabel {\n  id: l\n  wrapMode: Text.WordWrap; horizontalAlignment: Text.AlignRight\n  onWrapModeChanged: console.log(l.wrapMode)\n}\n"
    );
}

/// Only a face renames: every style's Label is built on the toolkit's
/// Text, whether or not a module of Ljós's API exports it, and a type no
/// Ljós module exports (Material's Label) has Qt's names as Basic's does.
#[test]
fn only_a_face_has_the_renames_of_the_type_it_faces() {
    let renames = |uri: &str, name: &str| {
        let ty = qt_types::module(uri)
            .and_then(|m| m.type_named(name))
            .unwrap_or_else(|| panic!("{uri} {name} is in the table"));
        crate::renames_of(ty).is_some()
    };
    assert!(renames("QtQuick", "Text"));
    assert!(!renames("QtQuick.Controls.Basic", "Label"));
    assert!(!renames("QtQuick.Controls.Material", "Label"));
    assert!(!renames("QtQuick.Controls.Universal", "Label"));
}

#[test]
fn the_basic_style_is_lowered_whatever_style_the_program_starts_with() {
    let source = "import QtQuick\nimport QtQuick.Controls.Basic\nLabel { }\n";
    assert!(matches!(in_style(source, "Fusion"), Outcome::Lowered(_)));
    assert!(matches!(lower(source, &no_locals), Outcome::Lowered(_)));
}

#[test]
fn the_controls_of_another_style_or_of_one_not_known_keep_the_file() {
    let source = "import QtQuick\nimport QtQuick.Controls\nLabel { }\n";
    let Outcome::Kept(kept) = in_style(source, "Fusion") else {
        panic!("lowered in Fusion");
    };
    assert_eq!(
        kept.to_string(),
        "it imports `QtQuick.Controls`, which is the Fusion style where it runs, and Ljos.Controls.Basic is Basic"
    );
    assert_eq!(kept.at, "import QtQuick\n".len());
    assert_eq!(
        kept_for(source),
        "it imports `QtQuick.Controls`, whose style is chosen as the program starts"
    );
}

#[test]
fn both_imports_of_qt_controls_are_one_of_ljos_controls() {
    let Outcome::Lowered(done) = in_style(
        "import QtQuick\nimport QtQuick.Controls\nimport QtQuick.Controls.Basic\nLabel { }\n",
        "Basic",
    ) else {
        panic!("not lowered");
    };
    assert_eq!(
        done.text,
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Basic\n\nLabel { }\n"
    );
}

#[test]
fn a_file_of_the_controls_alone_has_the_line_on_their_import() {
    for uri in QT_CONTROLS {
        let source = format!("import {uri}\nLabel {{ text: \"Ready\" }}\n");
        let done = match in_style(&source, "Basic") {
            Outcome::Lowered(done) => done,
            Outcome::Kept(kept) => panic!("{uri} alone is kept: {kept}"),
            _ => panic!("{uri} alone is left as it is"),
        };
        assert_eq!(
            done.text,
            "pragma Scripts: JavaScript; import Ljos.Controls.Basic\nLabel { text: \"Ready\" }\n",
            "{uri}"
        );
    }
}

/// The controls of Qt's Basic style that Ljós's has not yet, each with
/// the issue that adds it. A file that makes one is kept, so it is not
/// lowered onto a module without it, where Qt's type table describes the
/// control: built without it (`LJOS_QT_TYPES=none`), the pass knows no
/// such type and lowers the file unchecked.
const QT_BASIC_CONTROLS_LJOS_LACKS: &[(&str, &str)] = &[
    // Qt 6.10's; hal-c2/ljos-ui#1383.
    ("SearchField", "#1383"),
];

/// Every control Qt's Basic style has is in Ljós's but those
/// `QT_BASIC_CONTROLS_LJOS_LACKS` names, so no file is kept for making
/// one; a control on that list keeps the file, and leaves the list once
/// Ljós has it. Without Qt's type table the list's controls are not among
/// the names read here, so what keeps a file is only checked with it.
#[test]
fn every_control_of_qt_s_basic_style_is_in_ljos_controls() {
    let controls = qt_types::module(CONTROLS).expect("Ljos.Controls.Basic is described");
    for (name, issue) in QT_BASIC_CONTROLS_LJOS_LACKS {
        assert!(
            controls.type_named(name).is_none(),
            "`{name}` is in {CONTROLS} now: take it off the list ({issue})"
        );
    }
    // Qt's `QtQuick.Controls` has no types of its own, only the style it
    // imports, so the controls are those of both modules together: Basic's,
    // as a program started with Basic gets through either import.
    let mut names = Vec::new();
    for uri in QT_BASIC_IMPORTS {
        names.extend(qt_types::native_types(uri).expect("Qt's controls are described"));
        names.extend(qt_types::written_types(uri).expect("Qt's controls are described"));
    }
    names.sort_unstable();
    names.dedup();
    assert!(names.contains(&"TreeViewDelegate"), "{names:?}");
    if qt_types::has_qt_table() {
        assert!(names.contains(&"SearchField"), "{names:?}");
    }
    for name in names {
        let lacked = QT_BASIC_CONTROLS_LJOS_LACKS
            .iter()
            .any(|(lacked, _)| *lacked == name);
        if !lacked {
            assert!(
                controls.type_named(name).is_some(),
                "`{name}` is not in {CONTROLS}"
            );
        }
        for uri in QT_BASIC_IMPORTS {
            let source = format!("import QtQuick\nimport {uri}\nItem {{ {name} {{ }} }}\n");
            let not_in_module = matches!(
                in_style(&source, "Basic"),
                Outcome::Kept(kept) if matches!(kept.cause, Cause::NotInModule { .. })
            );
            assert_eq!(
                not_in_module, lacked,
                "{uri}: `{name}` keeps the file for not being in {CONTROLS}: {not_in_module}"
            );
        }
    }
}

/// The imports through which a program started with Basic has its
/// controls (`import QtQuick.Controls` is Basic only in such a program).
const QT_BASIC_IMPORTS: [&str; 2] = ["QtQuick.Controls", "QtQuick.Controls.Basic"];

/// A `Dial` is the Basic style's, as the other controls are, and so are
/// its enums.
#[test]
fn a_dial_is_lowered_with_its_enums() {
    lowered_unchanged(
        "import QtQuick\nimport QtQuick.Controls.Basic\nDial { snapMode: Dial.SnapAlways; inputMode: Dial.Circular }\n",
    );
}

#[test]
fn the_controls_under_a_name_lower_and_a_style_of_their_own_keeps_the_file() {
    assert_eq!(
        lowered("import QtQuick\nimport QtQuick.Controls.Basic as C\nC.Button { }\n"),
        lowered("import QtQuick\nimport QtQuick.Controls.Basic\nButton { }\n")
            .replace("Basic\n", "Basic as C\n")
            .replace("Button", "C.Button")
    );
    assert_eq!(
        kept_for("import QtQuick\nimport QtQuick.Controls.Imagine\nButton { }\n"),
        "it imports `QtQuick.Controls.Imagine`, which is not lowered yet"
    );
}

#[test]
fn a_rectangle_a_control_is_given_is_still_a_fill() {
    assert_eq!(
        lowered(
            "import QtQuick\nimport QtQuick.Controls.Basic\nButton { background: Rectangle { color: \"red\" } }\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Basic\nButton { background: Rectangle { fill: \"red\" } }\n"
    );
    // What the style gave is an Item: it may be a Rectangle.
    assert_eq!(
        kept_for(
            "import QtQuick\nimport QtQuick.Controls.Basic\nButton { id: b; onClicked: b.background.color = \"red\" }\n"
        ),
        "`.color` is read off something whose type is not known"
    );
}

/// Every control a lowered file may name is one `Ljos.Controls.Basic` has, as
/// Qt's controls describe it.
#[test]
fn ljos_controls_has_what_qt_controls_have() {
    let ljos = qt_types::module(CONTROLS).expect("Ljos.Controls.Basic is described");
    let qt = qt_types::module("QtQuick.Controls.Basic").expect("described");
    for name in [
        "AbstractButton",
        "Button",
        "CheckBox",
        "ComboBox",
        "Dialog",
        "ItemDelegate",
        "Label",
        "Menu",
        "MenuItem",
        "MenuSeparator",
        "Popup",
        "ScrollBar",
        "ScrollView",
        "Slider",
        "SpinBox",
        "Switch",
        "TextArea",
        "TextField",
        "ToolTip",
        "ApplicationWindow",
        "Control",
        "Pane",
        "Frame",
        "GroupBox",
        "Page",
        "ToolBar",
        "ToolButton",
        "RoundButton",
        "DelayButton",
        "ProgressBar",
        "BusyIndicator",
        "TabBar",
        "TabButton",
        "SwipeView",
        "ButtonGroup",
        "RadioButton",
    ] {
        assert!(ljos.type_named(name).is_some(), "{name}");
        assert!(qt.type_named(name).is_some(), "{name}");
    }
}

/// What a lowered file of the controls is: the Basic imports become
/// Ljós's, and every line under them stays as written.
fn lowered_unchanged(source: &str) {
    let Outcome::Lowered(done) = in_style(source, "Basic") else {
        panic!("not lowered: {:?}", in_style(source, "Basic"));
    };
    let body = source
        .split_once("import QtQuick.Controls")
        .map(|(_, rest)| rest);
    let body = body
        .and_then(|rest| rest.split_once('\n'))
        .map(|(_, rest)| rest);
    assert_eq!(
        done.text,
        format!(
            "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Basic\n{}",
            body.expect("a controls import")
        )
    );
}

/// A window's `color` is what is behind its items, whatever Ljós builds a
/// window from, so an application window keeps it as a window does.
#[test]
fn an_application_window_is_lowered_with_its_bars() {
    lowered_unchanged(
        "import QtQuick\nimport QtQuick.Controls\nApplicationWindow {\n    \
         visible: true; width: 320; height: 200; title: \"Notes\"; color: \"#202020\"\n    \
         header: ToolBar { ToolButton { text: \"Open\" } }\n    \
         footer: Label { text: \"Ready\" }\n    \
         Label { text: \"Content between the bars\" }\n}\n",
    );
}

#[test]
fn panes_frames_pages_and_bare_controls_are_lowered() {
    // The `Rectangle` a control is given is still a fill.
    assert_eq!(
        lowered(
            "import QtQuick\nimport QtQuick.Controls.Basic\nPage {\n  title: \"Notes\"\n  \
             header: Label { text: title }\n  \
             Pane { padding: 12; Frame { GroupBox { title: \"Size\" } } }\n  \
             Control { contentItem: Rectangle { color: \"red\" } }\n}\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Basic\nPage {\n  title: \"Notes\"\n  \
         header: Label { text: title }\n  \
         Pane { padding: 12; Frame { GroupBox { title: \"Size\" } } }\n  \
         Control { contentItem: Rectangle { fill: \"red\" } }\n}\n"
    );
}

#[test]
fn tool_round_and_delay_buttons_are_lowered() {
    lowered_unchanged(
        "import QtQuick\nimport QtQuick.Controls.Basic\nItem {\n  \
         ToolButton { text: \"Close\"; display: AbstractButton.IconOnly; icon.name: \"window-close\" }\n  \
         RoundButton { text: \"+\"; radius: 8 }\n  \
         DelayButton { text: \"Hold\"; delay: 800; onActivated: text = \"Done\" }\n}\n",
    );
}

#[test]
fn progress_bars_and_busy_indicators_are_lowered() {
    lowered_unchanged(
        "import QtQuick\nimport QtQuick.Controls.Basic\nItem {\n  \
         ProgressBar { from: 0; to: 100; value: 40 }\n  \
         ProgressBar { indeterminate: true }\n  \
         BusyIndicator { running: true }\n}\n",
    );
}

#[test]
fn tab_bars_and_swipe_views_are_lowered() {
    lowered_unchanged(
        "import QtQuick\nimport QtQuick.Controls.Basic\nItem {\n  \
         TabBar { id: bar; currentIndex: swipe.currentIndex\n    \
         TabButton { text: \"Inbox\" }\n    TabButton { text: \"Sent\" }\n  }\n  \
         SwipeView { id: swipe; currentIndex: bar.currentIndex\n    \
         Pane { Label { text: \"Inbox page\" } }\n  }\n}\n",
    );
}

/// A button group draws nothing, so it is the same type in every style.
#[test]
fn button_groups_and_radio_buttons_are_lowered() {
    lowered_unchanged(
        "import QtQuick\nimport QtQuick.Controls\nItem {\n  \
         ButtonGroup { id: size }\n  \
         RadioButton { text: \"Small\"; ButtonGroup.group: size }\n  \
         RadioButton { text: \"Large\"; checked: true; ButtonGroup.group: size }\n  \
         Label { text: size.checkedButton ? size.checkedButton.text : \"none\" }\n}\n",
    );
}

/// A popup's usual parent is its window's overlay, which every style has.
#[test]
fn a_popup_on_the_window_s_overlay_is_lowered() {
    lowered_unchanged(
        "import QtQuick\nimport QtQuick.Controls.Basic\nItem {\n  \
         Popup { parent: Overlay.overlay; modal: true\n    \
         Overlay.modal: Item { }\n    Label { text: \"Find\" }\n  }\n}\n",
    );
}

/// `Button.ClickFocus` is not a key of `Button`: Qt's QML reads it as
/// `undefined` (ClickFocus is `Qt`'s), so the file is kept saying so
/// rather than lowered to a key that would make the binding work (#1094).
#[test]
fn a_key_a_control_has_not_keeps_the_file_saying_whose_it_is() {
    assert_eq!(
        cause_of(
            "import QtQuick\nimport QtQuick.Controls.Basic\nItem {\n  \
             Button { text: \"Apply\"; focusPolicy: Button.ClickFocus }\n}\n"
        ),
        Cause::NotAKey {
            ty: "Button".into(),
            key: "ClickFocus".into(),
        }
    );
    assert_eq!(
        kept_for(
            "import QtQuick\nimport QtQuick.Controls.Basic\nItem { property int k: Switch.AlignTop }\n"
        ),
        "it reads `Switch.AlignTop`, and `AlignTop` is a key of `Qt`, not of `Switch`: \
         Qt reads it as `undefined`"
    );
    // Its own keys, and `Qt`'s, are lowered.
    lowered(
        "import QtQuick\nimport QtQuick.Controls.Basic\nItem {\n  \
             Button { display: Button.TextOnly; focusPolicy: Qt.ClickFocus }\n}\n",
    );
    // In brackets it is read the same.
    assert_eq!(
        cause_of(
            "import QtQuick\nimport QtQuick.Controls.Basic\nItem { property int k: (Button).ClickFocus }\n"
        ),
        Cause::NotAKey {
            ty: "Button".into(),
            key: "ClickFocus".into(),
        }
    );
}

/// A control lowers to `Ljos.Controls.Basic`'s, built on Ljós's `Item`,
/// whose final members it has: a file declaring one is kept.
#[test]
fn a_control_declaring_a_final_member_keeps_the_file() {
    for body in [
        "Button { property int x: 0 }",
        "Item {\n  Slider { property real width: 4 }\n}",
    ] {
        let source = format!("import QtQuick\nimport QtQuick.Controls.Basic\n{body}\n");
        let Outcome::Kept(kept) = in_style(&source, "Basic") else {
            panic!("lowered: {body}");
        };
        assert!(
            kept.to_string()
                .ends_with("which Ljós's `Item` has as a final member: give it another name"),
            "{body}: {kept}"
        );
        assert_eq!(kept.at, source.find("property").unwrap(), "{body}");
    }
    let Outcome::Lowered(_) = in_style(
        "import QtQuick\nimport QtQuick.Controls.Basic\nButton { property int inset: 0 }\n",
        "Basic",
    ) else {
        panic!("kept");
    };
}

/// A file of the project built on a control is so though the file that
/// uses it imports only `QtQuick`.
#[test]
fn a_file_of_the_project_built_on_a_control_keeps_its_final_members() {
    for kept in [false, true] {
        let locals = |name: &str| {
            (name == "Fancy").then(|| Root {
                kept,
                imports: vec!["QtQuick".to_owned(), "QtQuick.Controls.Basic".to_owned()],
                ..root_of("Button", &[])
            })
        };
        let source = "import QtQuick\nItem {\n  Fancy { property int x: 0 }\n}\n";
        let Outcome::Kept(found) = lower(source, &locals) else {
            panic!("lowered, kept {kept}");
        };
        assert_eq!(
            found.to_string(),
            "it declares `x`, which Ljós's `Item` has as a final member: give it another name",
            "kept {kept}"
        );
    }
}

/// Qt's Material style by name is Ljós's Material controls, and its
/// attached theme the appearance an item sets for what is in it (#1216,
/// #1260).
#[test]
fn the_material_style_by_name_is_ljos_s_material() {
    assert_eq!(
        lowered(
            "import QtQuick\nimport QtQuick.Controls.Material\nPane {\n  Material.theme: Material.Dark\n  Material.accent: Material.Teal\n  Button { text: \"Go\"; highlighted: true }\n}\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Material\nPane {\n  Appearance.dark: true\n  Appearance.accent: \"#009688\"\n  Button { text: \"Go\"; primary: true }\n}\n"
    );
    assert_eq!(
        lowered(
            "import QtQuick\nimport QtQuick.Controls.Material\nPane {\n  property bool night\n  Material.theme: night ? Material.Dark : Material.Light\n  Material.primary: \"#123456\"\n  Material.foreground: \"#234567\"\n  Material.background: Material.BlueGrey\n}\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Material\nPane {\n  property bool night\n  Appearance.dark: night ? true : false\n  Material.surfaceContainer: \"#123456\"\n  Appearance.onSurface: \"#234567\"\n  Appearance.surface: \"#607d8b\"\n}\n"
    );
    // Ljós's Material has Qt's elevation, which an item stands as high as.
    assert_eq!(
        lowered(
            "import QtQuick\nimport QtQuick.Controls.Material\nPane { Material.elevation: 6 }\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Material\nPane { Material.elevation: 6 }\n"
    );
}

/// Qt's Universal style by name is Ljós's Universal controls, and its
/// attached theme the appearance an item sets for what is in it (#1260).
/// What is Universal's alone, its read-only colours, is read where it is.
#[test]
fn the_universal_style_by_name_is_ljos_s_universal() {
    assert_eq!(
        lowered(
            "import QtQuick\nimport QtQuick.Controls.Universal\nPane {\n  Universal.theme: Universal.Dark\n  Universal.accent: Universal.Cobalt\n  Button { text: \"Go\" }\n}\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Universal\nPane {\n  Appearance.dark: true\n  Appearance.accent: \"#3e65ff\"\n  Button { text: \"Go\" }\n}\n"
    );
    assert_eq!(
        lowered(
            "import QtQuick\nimport QtQuick.Controls.Universal\nPane {\n  property bool night\n  Universal.theme: night ? Universal.Dark : Universal.Light\n  Universal.foreground: \"#234567\"\n  Universal.background: Universal.Steel\n}\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Universal\nPane {\n  property bool night\n  Appearance.dark: night ? true : false\n  Appearance.onSurface: \"#234567\"\n  Appearance.surface: \"#647687\"\n}\n"
    );
}

/// Qt's Fusion, macOS, iOS, Windows and FluentWinUI3 styles by name are
/// Ljós's looks of the same name (#1273). None has an attached theme of
/// its own, so only the import changes; the `Column` brings `Ljos.Layout`
/// in, as it does under any style.
#[test]
fn the_other_styles_by_name_are_ljos_s_looks() {
    for (qt, ljos) in [
        ("QtQuick.Controls.Fusion", "Ljos.Controls.Fusion"),
        ("QtQuick.Controls.macOS", "Ljos.Controls.macOS"),
        ("QtQuick.Controls.iOS", "Ljos.Controls.iOS"),
        ("QtQuick.Controls.Windows", "Ljos.Controls.Windows"),
        ("QtQuick.Controls.FluentWinUI3", "Ljos.Controls.Fluent"),
    ] {
        assert_eq!(
            lowered(&format!(
                "import QtQuick\nimport {qt}\nPane {{\n  Column {{\n    Button {{ text: \"Go\" }}\n    Label {{ text: \"Ag\" }}\n  }}\n}}\n"
            )),
            format!(
                "pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Layout\nimport {ljos}\nPane {{\n  Column {{\n    Button {{ text: \"Go\" }}\n    Label {{ text: \"Ag\" }}\n  }}\n}}\n"
            ),
            "{qt}"
        );
    }
}

/// What Ljós's appearance has nothing like of Universal's keeps the file,
/// saying so, as Material's does.
#[test]
fn what_ljos_s_universal_lacks_keeps_the_file() {
    let file = |body: &str| format!("import QtQuick\nimport QtQuick.Controls.Universal\n{body}\n");
    assert_eq!(
        kept_for(&file("Pane { Universal.theme: Universal.System }")),
        "it reads `Universal.System`, which Ljos.Controls.Universal's theme has nothing like yet"
    );
    assert_eq!(
        kept_for(&file(
            "Pane { id: app; property int theme; Universal.theme: app.theme }"
        )),
        "it sets `Universal.theme` to a value that is not `Universal.Dark` or \
         `Universal.Light`: it may be `Universal.System`, which Ljos.Controls.Universal's \
         theme has nothing like yet"
    );
    assert_eq!(
        kept_for(&file("Pane { id: p; Label { color: p.Universal.accent } }")),
        "it reads `Universal.accent`, which Ljos.Controls.Universal's theme has nothing like yet"
    );
}

/// Universal's read-only colours are read where they are written:
/// `Ljos.Controls.Universal` has Universal's attached type for them.
#[test]
fn universal_s_colours_are_read_as_written() {
    assert_eq!(
        lowered(
            "import QtQuick\nimport QtQuick.Controls.Universal\nPane {\n  id: p\n  Label { color: Universal.baseHighColor }\n  Label { color: p.Universal.altHighColor }\n}\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Universal\nPane {\n  id: p\n  Label { color: Universal.baseHighColor }\n  Label { color: p.Universal.altHighColor }\n}\n"
    );
}

/// Only what a theme can be is written as Ljós's `dark`: a key the choice
/// tests is compared as the style's number still, which a bool is not, and
/// keeps the file (#1267).
#[test]
fn a_theme_key_a_choice_tests_keeps_the_file() {
    for look in ["Material", "Universal"] {
        let source = format!(
            "import QtQuick\nimport QtQuick.Controls.{look}\nPane {{\n  property int mode\n  \
             {look}.theme: mode === {look}.Dark ? {look}.Dark : {look}.Light\n}}\n"
        );
        assert_eq!(
            kept_for(&source),
            format!(
                "it reads `{look}.Dark`, which Ljos.Controls.{look}'s theme has nothing like yet"
            ),
            "{look}"
        );
    }
}

/// The item a Universal colour is read off is lowered as any script is:
/// `r.color` there is Ljós's `r.fill` (#1267).
#[test]
fn the_item_a_universal_colour_is_read_off_is_lowered() {
    assert_eq!(
        lowered(
            "import QtQuick\nimport QtQuick.Controls.Universal\nPane {\n  Rectangle { id: r }\n  Label { color: (r.color.r > 0.5 ? r : r).Universal.baseHighColor }\n}\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Universal\nPane {\n  Rectangle { id: r }\n  Label { color: (r.fill.r > 0.5 ? r : r).Universal.baseHighColor }\n}\n"
    );
}

/// What Ljós's Material theme has nothing like keeps the file, saying so.
#[test]
fn what_ljos_s_material_theme_lacks_keeps_the_file() {
    let file = |body: &str| format!("import QtQuick\nimport QtQuick.Controls.Material\n{body}\n");
    assert_eq!(
        kept_for(&file("Pane { Material.roundedScale: Material.NotRounded }")),
        "it sets `Material.roundedScale`, which Ljos.Controls.Material's theme has nothing like yet"
    );
    assert_eq!(
        kept_for(&file("Pane { Material.theme: Material.System }")),
        "it reads `Material.System`, which Ljos.Controls.Material's theme has nothing like yet"
    );
    // A theme held elsewhere may be `Material.System` at run time, which
    // Ljós's `dark`, a bool, has nothing like.
    for value in ["app.theme", "night ? Material.Dark : app.theme"] {
        assert_eq!(
            kept_for(&file(&format!(
                "Pane {{ id: app; property int theme; property bool night; Material.theme: {value} }}"
            ))),
            "it sets `Material.theme` to a value that is not `Material.Dark` or `Material.Light`: \
             it may be `Material.System`, which Ljos.Controls.Material's theme has nothing like yet",
            "{value}"
        );
    }
    assert_eq!(
        kept_for(&file(
            "Pane { Label { color: Material.theme === Material.Dark ? \"white\" : \"black\" } }"
        )),
        "it reads `Material.theme`, which Ljos.Controls.Material's theme has nothing like yet"
    );
    assert_eq!(
        kept_for(&file("Pane { id: p; Label { color: p.Material.accent } }")),
        "it reads `Material.accent`, which Ljos.Controls.Material's theme has nothing like yet"
    );
    assert_eq!(
        kept_for(&file(
            "Pane { Material.accent: Material.color(Material.Teal) }"
        )),
        "it reads `Material.color`, which Ljos.Controls.Material's theme has nothing like yet"
    );
    // `Appearance` would be the file's own component, not the attached type.
    assert_eq!(
        kept_for(&file(
            "Pane { component Appearance: Item {}\n Material.theme: Material.Dark }"
        )),
        "it sets a member of `Material` that is `Appearance`'s in Ljós, and `Appearance` is \
         another name of the file"
    );
}

/// `import QtQuick.Controls` is Material's controls where Material's
/// import follows it, or where the program starts with Material (#1292):
/// either way the file imports Ljós's Material once, whatever Qt module
/// brought it in, and what Ljós's Material theme lacks still keeps it.
#[test]
fn plain_controls_are_material_s_where_material_is_the_style() {
    let body = "Pane {\n  Material.theme: Material.Dark\n  Button { text: \"Go\" }\n}\n";
    // Material's import after the plain one: one import of Ljós's
    // Material, on the first one's line; the second line is emptied, so
    // every line stays where it was.
    let beside = format!(
        "import QtQuick\nimport QtQuick.Controls\nimport QtQuick.Controls.Material\n{body}"
    );
    let material = "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Material\n\nPane {\n  Appearance.dark: true\n  Button { text: \"Go\" }\n}\n";
    assert_eq!(lowered(&beside), material);
    // Both at once are still one import.
    let Outcome::Lowered(done) = in_style(&beside, "Material") else {
        panic!("not lowered beside Material in Material");
    };
    assert_eq!(done.text, material);
    // The program starts with Material: the plain import alone is it.
    let Outcome::Lowered(done) = in_style(
        "import QtQuick\nimport QtQuick.Controls\nPane {\n  Button { text: \"Go\" }\n}\n",
        "Material",
    ) else {
        panic!("not lowered in Material");
    };
    assert_eq!(
        done.text,
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Material\nPane {\n  Button { text: \"Go\" }\n}\n"
    );
    // What the theme lacks keeps the file.
    assert_eq!(
        kept_for(
            "import QtQuick\nimport QtQuick.Controls\nimport QtQuick.Controls.Material\nPane { Material.roundedScale: Material.NotRounded }\n"
        ),
        "it sets `Material.roundedScale`, which Ljos.Controls.Material's theme has nothing like yet"
    );
    // As in Qt, Material's attached theme is named only through Material's
    // own import, whatever style the program starts with.
    assert!(matches!(
        in_style(
            "import QtQuick\nimport QtQuick.Controls\nPane { Material.theme: Material.Dark }\n",
            "Material"
        ),
        Outcome::Kept(_)
    ));
}

/// Material's import before the plain one does not make it Material's:
/// in another style, or one not known, the plain import keeps the file.
#[test]
fn plain_controls_after_material_s_keep_the_file_in_another_style() {
    let source = "import QtQuick\nimport QtQuick.Controls.Material\nimport QtQuick.Controls\nPane { Button { text: \"Go\" } }\n";
    for outcome in [lower(source, &no_locals), in_style(source, "Fusion")] {
        assert!(matches!(outcome, Outcome::Kept(_)), "{outcome:?}");
    }
}

/// A plain import that is Material's names Material's controls: one
/// Basic lacks lowers, and a Material control's own names are renamed
/// (#1292).
#[test]
fn plain_controls_in_material_name_material_s_controls() {
    let Outcome::Lowered(done) = in_style(
        "import QtQuick\nimport QtQuick.Controls\nPane {\n  Button { text: \"Go\"; highlighted: true }\n}\n",
        "Material",
    ) else {
        panic!("not lowered");
    };
    assert_eq!(
        done.text,
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Controls.Material\nPane {\n  Button { text: \"Go\"; primary: true }\n}\n"
    );
}

/// Basic's controls beside a plain import that is Material's would be two
/// Ljós modules for one name: the file is kept.
#[test]
fn basic_s_controls_beside_material_s_keep_the_file() {
    let source = "import QtQuick\nimport QtQuick.Controls.Basic\nimport QtQuick.Controls\nPane { Button { text: \"Go\" } }\n";
    assert!(matches!(in_style(source, "Material"), Outcome::Kept(_)));
}
