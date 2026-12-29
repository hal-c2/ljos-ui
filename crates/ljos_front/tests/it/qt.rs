//! The oracle over the table of types this build has: Qt's where one was
//! generated (`mise run types`), Ljós's own description of its types where
//! not. What holds of both is asserted of both; what the two say
//! differently (a class name, a number for an enum key) is asserted of each.

use ljos_front::{QtTypeOracle, Special, TypeOracle};

#[test]
fn the_table_says_what_its_types_have() {
    let qt = QtTypeOracle;
    let rectangle = qt
        .module_type("QtQuick", "Rectangle")
        .expect("QtQuick has a Rectangle");
    assert_eq!(qt.name(rectangle), "Rectangle");
    assert!(qt.property(rectangle, "color").is_some());
    // What every Item has, through the prototype chain.
    assert!(qt.property(rectangle, "width").is_some());
    assert_eq!(qt.default_property(rectangle), Some("data"));
    assert!(qt.property(rectangle, "nothing").is_none());
    assert_eq!(qt.special(rectangle), None);

    let component = qt
        .module_type("QtQml", "Component")
        .expect("QtQml has a Component");
    assert_eq!(qt.special(component), Some(Special::Component));
    // Ljós's own table has `PropertyChanges` once Ljós has states.
    if let Some(changes) = qt.module_type("QtQuick", "PropertyChanges") {
        assert_eq!(qt.special(changes), Some(Special::PropertyChanges));
    }

    let mouse = qt
        .module_type("QtQuick", "MouseArea")
        .expect("QtQuick has a MouseArea");
    assert!(qt.signal(mouse, "clicked").is_some());
    let keys = qt.module_type("QtQuick", "Keys").expect("QtQuick has Keys");
    assert!(qt.attached(keys).is_some());
    let text = qt
        .module_type("QtQuick", "Text")
        .expect("QtQuick has a Text");
    assert!(qt.has_enum_key(text, None, "AlignHCenter"));
    assert!(!qt.has_module("No.Such.Module"));
}

#[test]
fn a_scoped_key_is_the_key_of_that_enum() {
    let qt = QtTypeOracle;
    // Both of its enums have an `Unknown`; Ljós's own table has the type.
    let network = qt
        .module_type("QtNetwork", "NetworkInformation")
        .expect("QtNetwork has a NetworkInformation");
    assert!(qt.has_enum_key(network, Some("TransportMedium"), "Unknown"));
    assert!(qt.has_enum_key(network, Some("Reachability"), "Unknown"));
    assert_eq!(
        qt.enum_value(network, Some("TransportMedium"), "WiFi"),
        Some(3)
    );
    assert_eq!(
        qt.enum_value(network, Some("Reachability"), "Online"),
        Some(4)
    );
    assert!(!qt.has_enum_key(network, Some("Reachability"), "WiFi"));
}

/// Qt's table has no numbers, and the number is in a file's IR: it is
/// Ljós's with either table, also where Ljós has the key on a base with no
/// name of its own or in an enum it calls otherwise.
#[test]
fn a_key_has_its_number_with_either_table() {
    let qt = QtTypeOracle;
    let number = |uri: &str, name: &str, key: &str| {
        let ty = qt.module_type(uri, name).expect(name);
        qt.enum_value(ty, None, key)
    };
    assert_eq!(number("QtQuick", "ListView", "Contain"), Some(4));
    assert_eq!(number("QtQuick", "Image", "Ready"), Some(1));
    assert_eq!(number("QtQuick", "TextInput", "AlignRight"), Some(2));
    assert_eq!(
        number("QtQuick.Controls", "TextField", "AlignRight"),
        Some(2)
    );
    assert_eq!(number("QtQuick", "Text", "AlignRight"), Some(2));
    assert_eq!(number("QtQml", "Binding", "RestoreNone"), Some(0));
    assert_eq!(number("QtQml", "Qt", "Key_Escape"), Some(16_777_216));
}

/// What a file gives members through is in its IR where it may hold no
/// object, so Ljós's own description says which do with either table. Qt's
/// has values in `easing` and `icon` and a final `currentItem`.
#[test]
fn a_property_always_holds_something_or_not_with_either_table() {
    let qt = QtTypeOracle;
    let always = |uri: &str, name: &str, property: &str| {
        let ty = qt.module_type(uri, name).expect(name);
        qt.always_holds(ty, property)
    };
    for (uri, name, property) in [
        ("QtQuick", "Rectangle", "anchors"),
        ("QtQuick", "Rectangle", "layer"),
        ("QtQuick", "Text", "font"),
        // Of a type that is built otherwise in Ljós.
        ("QtQuick", "Window", "color"),
        ("QtQuick.Controls", "Button", "font"),
    ] {
        assert!(always(uri, name, property), "{name}.{property}");
    }
    for (uri, name, property) in [
        ("QtQuick", "NumberAnimation", "easing"),
        ("QtQuick", "Rectangle", "border"),
        ("QtQuick", "ListView", "currentItem"),
        ("QtQuick.Controls", "Button", "icon"),
        ("QtQuick.Controls", "Button", "contentItem"),
        ("QtQuick.Controls", "Popup", "anchors"),
        // A value, which has no members, and what is not there.
        ("QtQuick", "Rectangle", "width"),
        ("QtQuick", "Rectangle", "nothing"),
    ] {
        assert!(!always(uri, name, property), "{name}.{property}");
    }
}

/// Qt's `TextEdit` declares an `HAlignment` that justifies and Qt's
/// `TextInput` one that does not. Ljós's editors share a base whose
/// `HAlignment` does not, which `TextEdit` declares again: the enum is
/// still `TextEdit`'s, and `TextInput`'s is not.
#[test]
fn an_enum_is_named_by_the_nearest_type_that_declares_it() {
    let qt = QtTypeOracle;
    let edit = qt
        .module_type("QtQuick", "TextEdit")
        .expect("QtQuick has a TextEdit");
    let input = qt
        .module_type("QtQuick", "TextInput")
        .expect("QtQuick has a TextInput");
    assert_eq!(qt.enum_home(edit, "HAlignment"), Some(edit));
    let home = qt
        .enum_home(input, "HAlignment")
        .expect("a TextInput has an HAlignment");
    assert!(!qt.has_enum_key(home, Some("HAlignment"), "AlignJustify"));
    assert!(qt.has_enum_key(edit, Some("HAlignment"), "AlignJustify"));
    assert_eq!(qt.enum_home(edit, "Nothing"), None);
}

#[test]
fn the_table_names_the_type_of_a_property_and_the_module_of_a_type() {
    let qt = QtTypeOracle;
    let rectangle = qt.module_type("QtQuick", "Rectangle").unwrap();
    // Qt's table names a value by its class, Ljós's own by its QML name.
    let color = if qt_types::has_qt_table() {
        "QColor"
    } else {
        "color"
    };
    assert_eq!(qt.property_type(rectangle, "color").as_deref(), Some(color));
    assert_eq!(qt.property_type(rectangle, "nothing"), None);
    // A list property keeps its element type; that it is a list is the property's.
    let item = qt.module_type("QtQuick", "Item").unwrap();
    let children = qt.property(item, "children").expect("an Item has children");
    assert!(children.is_list);
    assert!(qt.property_type(item, "children").is_some());
    // `Timer` is QtQml's, whichever module a file imports it by.
    let timer = qt.module_type("QtQuick", "Timer").unwrap();
    assert_eq!(qt.module(timer).as_deref(), Some("QtQml"));
    assert_eq!(qt.module(rectangle).as_deref(), Some("QtQuick"));
    // What every file has is QtQml's in both tables: Qt's has it in a
    // pseudo-module of its own, and a file's IR, the key of the code
    // compiled ahead of time from it, would differ between the builds.
    for name in ["Component", "Qt", "QtObject"] {
        let ty = qt.module_type("QtQml", name).unwrap();
        assert_eq!(qt.module(ty).as_deref(), Some("QtQml"), "{name}");
    }
    // Where the two put a type in different modules, it is named by Ljós's:
    // `Easing` is in Qt's pseudo-module, and `QtQuick`'s in Ljós's own.
    let easing = qt.module_type("QtQuick", "Easing").unwrap();
    assert_eq!(qt.module(easing).as_deref(), Some("QtQuick"));
}

/// What a type is behind an import's name is in a file's IR, so Ljós's own
/// description says it in both builds. Qt's table has an object for
/// `Easing`'s keys, and has a `BusyIndicator` of Universal's own.
#[test]
fn what_is_behind_an_import_is_the_same_with_either_table() {
    let qt = QtTypeOracle;
    let kind = |name: &str| {
        let ty = qt.module_type("QtQuick", name).unwrap();
        (qt.is_singleton(ty), qt.attached(ty).is_some())
    };
    for name in ["Row", "Column", "Grid", "Flow", "Easing"] {
        assert_eq!(kind(name), (false, false), "{name}");
    }
    for name in ["Positioner", "ListView", "Keys", "Component"] {
        assert_eq!(kind(name), (false, true), "{name}");
    }
    assert_eq!(kind("Qt"), (true, false));
    let has = |uri: &str, name: &str| qt.type_names(uri).iter().any(|listed| listed == name);
    assert!(has("QtQuick", "Easing") && has("QtQml", "Easing"));
    assert!(has("QtQuick.Controls.Universal", "BusyIndicator"));
    assert!(has("QtQuick.Controls.Universal", "Tumbler"));
}

/// `RowLayout` attaches nothing, and `StackLayout` what Ljós builds.
/// `FlexboxLayout` attaches too, and is not built: only Qt's table knows of
/// it, and does not say it attaches nothing.
#[test]
fn a_type_that_attaches_what_is_not_built_does_not_attach_nothing() {
    let qt = QtTypeOracle;
    let row = qt.module_type("QtQuick.Layouts", "RowLayout").unwrap();
    assert!(qt.attached(row).is_none());
    assert!(qt.attaches_nothing(row));
    let stack = qt.module_type("QtQuick.Layouts", "StackLayout").unwrap();
    assert!(qt.attached(stack).is_some());
    assert!(!qt.attaches_nothing(stack));
    let flexbox = qt.module_type("QtQuick.Layouts", "FlexboxLayout");
    assert_eq!(flexbox.is_some(), qt_types::has_qt_table());
    if let Some(flexbox) = flexbox {
        assert!(!qt.is_built(flexbox));
        assert!(!qt.attaches_nothing(flexbox));
    }
}

#[test]
fn the_table_says_when_it_does_not_list_all_the_members_of_a_type() {
    let qt = QtTypeOracle;
    let item = qt.module_type("QtQuick", "Item").unwrap();
    assert!(qt.members_known(item));
    // A row of a model has the roles it is given, whatever they are called.
    let element = qt.module_type("QtQuick", "ListElement").unwrap();
    assert!(!qt.members_known(element));
    let connections = qt.module_type("QtQuick", "Connections").unwrap();
    assert!(!qt.members_known(connections));
}

#[test]
fn an_enum_key_has_the_number_ljos_gives_it_with_either_table() {
    let qt = QtTypeOracle;
    let text = qt.module_type("QtQuick", "Text").unwrap();
    // The key is there, and a scope that is not its enum's is no key of
    // that enum at all.
    assert!(qt.has_enum_key(text, None, "AlignHCenter"));
    let number = qt.enum_value(text, None, "AlignHCenter");
    assert_eq!(
        qt.enum_value(text, Some("HAlignment"), "AlignHCenter"),
        number
    );
    assert_eq!(qt.enum_value(text, Some("NotAnEnum"), "AlignHCenter"), None);
    assert_eq!(qt.enum_value(text, None, "NotAKey"), None);
    // A Qt 6 description gives no number for a key; Ljós's own description
    // of the same type does, and that number is the key's with either
    // table: it is in a file's IR, and so in the key the code compiled
    // ahead of time from the file is matched by (#1579).
    assert_eq!(number, Some(4));
    let font = qt.module_type("QtQuick", "Font").unwrap();
    assert_eq!(qt.enum_value(font, None, "DemiBold"), Some(600));
    let animation = qt.module_type("QtQuick", "Animation").unwrap();
    assert_eq!(qt.enum_value(animation, None, "Infinite"), Some(-2));
    let easing = qt.module_type("QtQuick", "Easing").unwrap();
    assert_eq!(qt.enum_value(easing, Some("Type"), "OutCubic"), Some(6));
}

/// A name no module has is said to be unknown the same way in every build;
/// only a build without Qt's table adds that Qt may have it.
#[test]
fn an_unknown_type_says_what_the_build_cannot_know() {
    let qt = QtTypeOracle;
    let plain = "`NoSuchType` is not a type of anything the file imports";
    let said = ljos_front::unknown_type(&qt, "NoSuchType");
    if qt_types::has_qt_table() {
        assert_eq!(said, plain);
    } else {
        assert_eq!(said, format!("{plain} ({})", qt_types::WITHOUT_QT_TABLE));
    }
    // A type some module has is only not imported: nothing Qt's table
    // would add to that.
    assert_eq!(
        ljos_front::unknown_type(&qt, "T.Rectangle"),
        "`T.Rectangle` is not a type of anything the file imports"
    );
}
