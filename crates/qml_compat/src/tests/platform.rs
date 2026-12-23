//! Tests of Qt's core, `QtCore`: settings, standard paths and permissions,
//! whose types `Ljos.Platform` has under their own names; and of the
//! system's menus, `Qt.labs.platform`, which `Ljos.Platform.Menus` has.

use super::*;

/// The import becomes `Ljos.Platform`', on a line of its own, and nothing of
/// its types changes.
#[test]
fn a_file_of_platform_lowers_with_its_types_as_they_are() {
    let body = "Item {\n\
    Settings { category: \"ui\"; property string theme: \"dark\" }\n\
    CameraPermission { id: camera }\n\
    property url home: StandardPaths.writableLocation(StandardPaths.HomeLocation)\n\
}\n";
    assert_eq!(
        lowered(&format!("import QtQuick\nimport QtCore\n{body}")),
        format!("pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Platform\n{body}")
    );
    assert_eq!(
        lowered("import QtQuick\nimport QtCore as A\nItem { A.Settings { } }\n"),
        lowered("import QtQuick\nimport QtCore\nItem { Settings { } }\n")
    );
}

/// Every type of `QtCore` the table describes is `Ljos.Platform`', or keeps a
/// file that makes one.
#[test]
fn a_type_of_qtcore_ljos_platform_has_not_keeps_the_file() {
    let ljos = qt_types::module(PLATFORM).expect("Ljos.Platform is described");
    let types = qt_types::native_types("QtCore").expect("QtCore is described");
    assert!(types.contains(&"Settings"), "{types:?}");
    // A value type's name starts in lower case, and is not written as an
    // object.
    for name in types
        .into_iter()
        .filter(|name| name.starts_with(char::is_uppercase))
    {
        let source = format!("import QtQuick\nimport QtCore\nItem {{ {name} {{ }} }}\n");
        match (ljos.type_named(name).is_some(), lower(&source, &no_locals)) {
            (true, Outcome::Lowered(_)) => {}
            (false, Outcome::Kept(kept)) => {
                assert_eq!(
                    kept.to_string(),
                    format!("`{name}` is not in {PLATFORM} yet")
                );
            }
            (has, other) => panic!("{name} (in Ljos.Platform: {has}): {other:?}"),
        }
    }
}

/// The checker's error for a `.ljos` file that imports `QtCore` names the
/// module that takes its place.
#[test]
fn ljos_platform_takes_the_place_of_qtcore() {
    assert_eq!(crate::ljos_module_for("QtCore"), Some(PLATFORM));
    assert_eq!(crate::ljos_module_as_is("QtCore"), Some(PLATFORM));
}

/// The system's menus are a module of their own: the import becomes its, on
/// a line of its own, and nothing of its types changes.
#[test]
fn a_file_of_the_system_s_menus_lowers_with_its_types_as_they_are() {
    let body = "Item {\n\
    MenuBar {\n\
        Menu {\n\
            title: \"File\"\n\
            MenuItem { text: \"Quit\"; role: MenuItem.QuitRole; shortcut: StandardKey.Quit }\n\
            MenuSeparator { }\n\
        }\n\
    }\n\
}\n";
    assert_eq!(
        lowered(&format!("import QtQuick\nimport Qt.labs.platform\n{body}")),
        format!("pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Platform.Menus\n{body}")
    );
    assert_eq!(
        lowered("import QtQuick\nimport Qt.labs.platform as P\nItem { P.MenuBar { } }\n"),
        lowered("import QtQuick\nimport Qt.labs.platform\nItem { MenuBar { } }\n")
    );
}

/// What Qt has in `Qt.labs.platform` beside the menus (its dialogs, its
/// tray icon) keeps a file that makes one.
#[test]
fn a_type_of_labs_platform_the_menus_have_not_keeps_the_file() {
    let ljos = qt_types::module(PLATFORM_MENUS).expect("Ljos.Platform.Menus is described");
    let types = qt_types::native_types("Qt.labs.platform").expect("Qt.labs.platform is described");
    assert!(types.contains(&"MenuBar"), "{types:?}");
    for name in types {
        let source = format!("import QtQuick\nimport Qt.labs.platform\nItem {{ {name} {{ }} }}\n");
        match (ljos.type_named(name).is_some(), lower(&source, &no_locals)) {
            (true, Outcome::Lowered(_)) => {}
            (false, Outcome::Kept(kept)) => {
                assert_eq!(
                    kept.to_string(),
                    format!("`{name}` is not in {PLATFORM_MENUS} yet")
                );
            }
            (has, other) => panic!("{name} (in Ljos.Platform.Menus: {has}): {other:?}"),
        }
    }
}

/// The controls have a `Menu` too: a file that imports both names the one
/// it imports last, before and after.
#[test]
fn the_system_s_menu_and_the_controls_keep_the_order_of_their_imports() {
    let body = "Item { Menu { } }\n";
    for (first, second, ours, theirs) in [
        (
            "QtQuick.Controls.Basic",
            "Qt.labs.platform",
            CONTROLS,
            PLATFORM_MENUS,
        ),
        (
            "Qt.labs.platform",
            "QtQuick.Controls.Basic",
            PLATFORM_MENUS,
            CONTROLS,
        ),
    ] {
        assert_eq!(
            lowered(&format!(
                "import QtQuick\nimport {first}\nimport {second}\n{body}"
            )),
            format!(
                "pragma Scripts: JavaScript; import Ljos.Ui\nimport {ours}\nimport {theirs}\n{body}"
            )
        );
    }
}

/// Two imports of the controls, or one of theirs and the dialogs', are one
/// line of the lowered file: where the system's menus are between them, the
/// `Menu` the lowered file would name is not always Qt's, and the file is
/// kept then. `QtQuick.Controls` with no style named comes before every
/// other import of Qt's, wherever it is written.
#[test]
fn a_menu_the_lowered_file_would_find_elsewhere_keeps_the_file() {
    const PLAIN: &str = "QtQuick.Controls";
    const BASIC: &str = "QtQuick.Controls.Basic";
    const SYSTEM: &str = "Qt.labs.platform";
    let the_controls = |qt: &str| {
        Some(format!(
            "`Menu` is `{qt}`'s, but {PLATFORM_MENUS}, which the lowered file imports later, has a `Menu` that would be found first"
        ))
    };
    let the_system_s = Some(format!(
        "`Menu` is `{SYSTEM}`'s, but {CONTROLS}, which the lowered file imports later, has a `Menu` that would be found first"
    ));
    for (imports, kept) in [
        (vec![PLAIN, SYSTEM], None),
        (vec![SYSTEM, PLAIN], the_system_s),
        (vec![PLAIN, SYSTEM, BASIC], the_controls(PLAIN)),
        (vec![BASIC, SYSTEM, BASIC], the_controls(PLAIN)),
        (vec![BASIC, SYSTEM, PLAIN], None),
        (vec![PLAIN, SYSTEM, PLAIN], None),
        (vec![BASIC, SYSTEM, QT_DIALOGS], None),
        (vec![SYSTEM, BASIC, SYSTEM], None),
    ] {
        let written: String = imports.iter().map(|i| format!("import {i}\n")).collect();
        let source = format!("import QtQuick\n{written}Item {{ Menu {{ }} }}\n");
        match (in_style(&source, "Basic"), kept) {
            (Outcome::Lowered(done), None) => {
                let at = |uri: &str| done.text.find(&format!("import {uri}\n"));
                assert!(at(CONTROLS) < at(PLATFORM_MENUS), "{}", done.text);
            }
            (Outcome::Kept(why), Some(kept)) => assert_eq!(why.to_string(), kept, "{source}"),
            (other, kept) => panic!("{source}: {other:?}, not {kept:?}"),
        }
        // What only one of them has is that one's in any order.
        let source = source.replace("Menu {", "Button {");
        assert!(
            matches!(in_style(&source, "Basic"), Outcome::Lowered(_)),
            "{source}"
        );
    }
}

/// The checker's error for a `.ljos` file that imports `Qt.labs.platform`
/// names the module that takes its place.
#[test]
fn the_system_s_menus_take_the_place_of_labs_platform() {
    let qt = "Qt.labs.platform";
    assert_eq!(crate::ljos_module_for(qt), Some(PLATFORM_MENUS));
    assert_eq!(crate::ljos_module_as_is(qt), Some(PLATFORM_MENUS));
}
