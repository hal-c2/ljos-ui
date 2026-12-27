//! Facts the front end leans on, read back from the table.
//!
//! Three kinds of test: of Qt's own description (they are ignored, with the
//! reason, in a build that has no table of Qt's types), of Ljós's own table
//! read alone (the same in every build), and of the reader itself on small
//! tables written here.

use super::*;

/// False, having said so on the terminal, when the local Qt the table came
/// from was installed without one of `modules`.
fn installed(test: &str, modules: &[&str]) -> bool {
    let missing = modules.iter().find(|uri| module(uri).is_none());
    if let Some(uri) = missing {
        use std::io::Write as _;
        // Past what the harness captures of a passing test.
        let _ = writeln!(
            std::io::stderr(),
            "SKIPPED {test}: {uri} is not installed where the table of Qt's types came from"
        );
    }
    missing.is_none()
}

fn ty(module: &str, name: &str) -> &'static Type {
    super::module(module)
        .unwrap_or_else(|| panic!("no module {module}"))
        .type_named(name)
        .unwrap_or_else(|| panic!("no {name} in {module}"))
}

fn property(module: &str, name: &str, property: &str) -> &'static Property {
    ty(module, name)
        .property(property)
        .unwrap_or_else(|| panic!("no {name}.{property}"))
}

#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn a_module_has_its_own_types() {
    let rectangle = ty("QtQuick", "Rectangle");
    assert_eq!(
        (rectangle.name, rectangle.class, rectangle.module),
        ("Rectangle", "QQuickRectangle", "QtQuick")
    );
    assert!(rectangle.is_creatable && !rectangle.is_singleton && rectangle.qml_file.is_none());
    assert!(
        super::module("QtQuick")
            .unwrap()
            .type_named("Button")
            .is_none()
    );
    assert!(super::module("QtQuick.NoSuchModule").is_none());
    // A module of Qt.labs is a module like any other.
    if !installed("a_module_has_its_own_types", &["Qt.labs.qmlmodels"]) {
        return;
    }
    let model = ty("Qt.labs.qmlmodels", "TableModel");
    assert_eq!(
        (model.class, model.module),
        ("QQmlTableModel", "Qt.labs.qmlmodels")
    );
    assert!(model.property("rows").is_some() && model.property("columnCount").is_some());
    assert!(
        ty("Qt.labs.qmlmodels", "TableModelColumn")
            .property("display")
            .is_some()
    );
}

/// What a runtime has to have of a module, and what is QML of Qt's own.
#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn a_module_has_types_in_cpp_and_types_in_qml() {
    if !installed(
        "a_module_has_types_in_cpp_and_types_in_qml",
        &["QtQuick3D.Helpers"],
    ) {
        return;
    }
    let native = native_types("QtQuick3D.Helpers").unwrap();
    let written = written_types("QtQuick3D.Helpers").unwrap();
    assert!(native.contains(&"ProceduralMesh") && !native.contains(&"OrbitCameraController"));
    assert!(written.contains(&"OrbitCameraController") && !written.contains(&"ProceduralMesh"));
    assert_eq!(written_types("QtQuick.Layouts"), Some(vec![]));
    assert_eq!(
        (
            native_types("QtQuick.NoSuchModule"),
            written_types("QtQuick.NoSuchModule")
        ),
        (None, None)
    );
}

/// Whose a type is, by what an import gives a file, is the same with either
/// table, though Qt's describes the builtins and `DelegateChooser` in other
/// modules than Ljós's does.
#[test]
fn a_module_has_what_it_and_its_imports_describe() {
    let qml = super::module("QtQml").expect("QtQml");
    for name in [
        "QtObject",
        "Component",
        "Qt",
        "Timer",
        "ListModel",
        "DelegateChooser",
    ] {
        assert!(qml.has(ty("QtQuick", name)), "{name}");
    }
    let item = ty("QtQuick", "Item");
    assert!(!qml.has(item));
    assert!(super::module("QtQuick").expect("QtQuick").has(item));
}

#[test]
fn a_module_names_each_type_a_file_that_imports_it_has() {
    let ui = super::module("Ljos.Ui").expect("Ljós's own module");
    let names = ui.type_names();
    assert!(
        names.is_sorted() && names.contains(&"ListView"),
        "{names:?}"
    );
    for name in &names {
        assert!(ui.type_named(name).is_some(), "{name}");
    }
    let mut once = names.clone();
    once.dedup();
    assert_eq!(names, once);
    // A module that comes with it has its types named too.
    let quick = super::module("QtQuick").expect("QtQuick").type_names();
    assert!(quick.contains(&"Timer") && quick.contains(&"ListView"));
}

/// Which of a module's types are its own is Qt's to say, and both tables
/// say it alike, though Ljós's lists some of them under another module.
#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn both_tables_say_alike_what_a_module_only_brings() {
    let (qt, own) = (table(), own());
    for (uri, theirs) in &qt.modules {
        let Some(ours) = own.modules.get(uri).filter(|_| !theirs.is_own) else {
            continue;
        };
        for name in qt.types.iter().chain(&own.types).map(|ty| ty.name) {
            let has = |table: &Table| table.type_named(uri, name, &mut Vec::new()).is_some();
            if !has(qt) {
                continue;
            }
            let brings = !theirs.exports.contains_key(name);
            assert_eq!(theirs.only_brings(name), brings, "{uri} {name}, Qt's table");
            if has(own) {
                assert_eq!(ours.only_brings(name), brings, "{uri} {name}, Ljós's");
            }
        }
    }
}

#[test]
fn a_module_only_brings_what_comes_with_it() {
    for (uri, name, brings) in [
        ("QtQuick", "Rectangle", false),
        ("QtQuick", "Timer", true),
        ("QtQml", "Timer", false),
        ("QtQml", "ListModel", true),
        ("QtQml", "QtObject", true),
        ("QtQml", "Easing", true),
        ("QtQuick", "Easing", true),
        ("QtQuick.Window", "Window", true),
        ("QtQuick.Templates", "Button", false),
        ("QtQuick.Controls", "Button", true),
        ("QtQuick.Controls.Basic", "Button", false),
        ("QtQuick.Controls.Fusion", "Label", false),
        ("QtQuick.Controls.Fusion", "Action", true),
        ("QtQuick.Controls.macOS", "Button", false),
        ("QtQuick.Controls.macOS", "Overlay", true),
        // A module of Ljós's own has each of its types itself, its
        // `ListModel` too, which the table reads from another module.
        ("Ljos.Ui", "Rectangle", false),
        ("Ljos.Core", "ListModel", false),
    ] {
        let module = own().modules.get(uri).unwrap_or_else(|| panic!("{uri}"));
        assert_eq!(module.only_brings(name), brings, "{uri} {name}");
        assert_eq!(
            super::module(uri).unwrap().only_brings(name),
            brings,
            "{uri} {name}"
        );
    }
}

/// `import QtQuick` is also `QtQml`, `QtQml.Models` and the builtins.
#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn a_module_has_the_types_of_the_modules_it_imports() {
    for (name, module) in [
        ("Timer", "QtQml"),
        ("Connections", "QtQml"),
        ("Binding", "QtQml"),
        ("ListModel", "QtQml.Models"),
        ("ListElement", "QtQml.Models"),
        ("QtObject", "QML"),
        ("Component", "QML"),
    ] {
        assert_eq!(ty("QtQuick", name).module, module, "{name}");
    }
    // The import is `QtQuick`'s, not the other way around.
    assert!(
        super::module("QtQml")
            .unwrap()
            .type_named("Rectangle")
            .is_none()
    );
    assert_eq!(ty("QtQuick.Window", "Window").class, "QQuickWindowQmlImpl");
}

#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn members_are_found_up_the_prototype_chain() {
    let rectangle = ty("QtQuick", "Rectangle");
    assert_eq!(rectangle.property("color").unwrap().type_name, "QColor");
    assert!(
        rectangle
            .properties
            .iter()
            .all(|property| property.name != "width")
    );
    assert_eq!(rectangle.property("width").unwrap().type_name, "double");
    assert_eq!(rectangle.prototype().unwrap().name, "Item");
    assert_eq!(
        rectangle.prototype().unwrap().prototype().unwrap().name,
        "QtObject"
    );
    assert!(rectangle.property("objectName").is_some());
    assert!(rectangle.property("colour").is_none());
    assert!(rectangle.has_method("forceActiveFocus") && !rectangle.has_method("start"));
    assert!(ty("QtQuick", "Timer").has_method("restart"));
}

#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn a_property_knows_what_it_holds() {
    let delegate = property("QtQuick", "ListView", "delegate");
    assert!(delegate.is_component && delegate.is_pointer && !delegate.is_list);
    assert!(property("QtQuick", "Loader", "sourceComponent").is_component);
    assert!(!property("QtQuick", "ListView", "model").is_component);

    let data = property("QtQuick", "Item", "data");
    assert!(data.is_list && data.is_readonly);
    assert_eq!(data.value_type().unwrap().name, "QtObject");
    let states = property("QtQuick", "Item", "states");
    assert!(states.is_list);
    assert_eq!(states.value_type().unwrap().name, "State");
    assert!(!property("QtQuick", "Item", "width").is_readonly);
}

/// What Qt answers: with `QtQuick.VectorImage` imported `ItemSpy` is a type
/// and `Shape` is not, though its qmldir names both modules.
#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn a_default_import_is_followed_where_there_is_a_choice() {
    let module = |uri| super::module(uri).unwrap();
    assert_eq!(
        ty("QtQuick.Controls", "Button").module,
        "QtQuick.Controls.Basic"
    );
    assert_eq!(
        ty("QtQuick.VectorImage", "ItemSpy").module,
        "QtQuick.VectorImage.Helpers"
    );
    assert!(module("QtQuick.VectorImage").type_named("Shape").is_none());
    assert!(
        module("QtQuick.VectorImage")
            .type_named("MultiEffect")
            .is_none()
    );
}

/// QtCharts and QtGraphs each have a `QAbstractAxis`, and they are not one
/// class: an axis of a graph has a delegate for its labels, one of a chart
/// has a font for them.
#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn classes_of_one_name_are_each_their_modules() {
    if !installed(
        "classes_of_one_name_are_each_their_modules",
        &["QtGraphs", "QtCharts"],
    ) {
        return;
    }
    assert!(property("QtGraphs", "ValueAxis", "labelDelegate").is_component);
    assert!(ty("QtGraphs", "ValueAxis").property("labelsFont").is_none());
    assert_eq!(
        property("QtCharts", "ValueAxis", "labelsFont").type_name,
        "QFont"
    );
    assert!(
        ty("QtCharts", "ValueAxis")
            .property("labelDelegate")
            .is_none()
    );
    assert_eq!(
        property("QtGraphs", "GraphsView", "axisX").type_name,
        "QAbstractAxis@QtGraphs"
    );
    assert_eq!(
        property("QtCharts", "LineSeries", "axisX").type_name,
        "QAbstractAxis@QtCharts"
    );
}

#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn the_default_property_is_inherited() {
    assert_eq!(ty("QtQuick", "Item").default_property(), Some("data"));
    assert_eq!(ty("QtQuick", "Rectangle").default_property(), Some("data"));
    assert_eq!(ty("QtQuick", "QtObject").default_property(), None);
    assert_eq!(
        ty("QtQuick.Controls", "ApplicationWindow").default_property(),
        Some("contentData")
    );
}

#[test]
fn a_signal_says_the_type_of_each_parameter() {
    let table = read(
        "",
        "module M\n\tT M.T\n\ttype M.T T\n\t\tsignal done a:real _:Qt::Key c\n",
    );
    let index = table.modules["M"].exports["T"];
    let signal = &table.types[index].signals[0];
    assert_eq!(signal.parameters, ["a", "", "c"]);
    assert_eq!(signal.parameter_types, ["real", "Qt::Key", ""]);
}

#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn a_signal_names_its_parameters() {
    let mouse_area = ty("QtQuick", "MouseArea");
    assert_eq!(mouse_area.signal("clicked").unwrap().parameters, ["mouse"]);
    assert_eq!(mouse_area.signal("wheel").unwrap().parameters, ["wheel"]);
    assert!(
        mouse_area
            .signal("widthChanged")
            .unwrap()
            .parameters
            .is_empty()
    );
    assert!(mouse_area.signal("tapped").is_none());
    assert!(ty("QtQuick", "Timer").signal("triggered").is_some());
    // Qt's header leaves this one unnamed.
    assert_eq!(
        ty("QtQuick", "Item")
            .signal("childrenRectChanged")
            .unwrap()
            .parameters,
        [""]
    );
}

/// Qt 6 describes an enum by its keys alone, so there is no number to give.
#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn an_enum_key_is_found_on_the_type() {
    let raised = ty("QtQuick", "Text").enum_value("Raised").unwrap();
    assert_eq!(
        (raised.enumeration.name, raised.key, raised.number),
        ("TextStyle", "Raised", None)
    );
    assert_eq!(
        ty("QtQuick", "ListView")
            .enum_value("Horizontal")
            .unwrap()
            .enumeration
            .name,
        "Orientation"
    );
    assert_eq!(
        ty("QtQuick", "Image")
            .enum_value("PreserveAspectFit")
            .unwrap()
            .enumeration
            .name,
        "FillMode"
    );
    assert!(ty("QtQuick", "Text").enum_value("Sideways").is_none());
}

/// `Qt.AlignLeft`: the singleton has its enums from a namespace extension.
#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn the_qt_singleton_has_the_qt_namespace() {
    let qt = ty("QtQuick", "Qt");
    assert!(qt.is_singleton && !qt.is_creatable);
    let left = qt.enum_value("AlignLeft").unwrap();
    assert!(left.enumeration.is_flag);
    assert_eq!(
        (left.enumeration.name, left.enumeration.alias),
        ("Alignment", Some("AlignmentFlag"))
    );
    assert!(qt.enum_value("Key_Return").is_some());
    assert!(qt.has_method("rgba") && qt.has_method("openUrlExternally"));
}

/// A property declared `Qt::Alignment` holds several keys; one declared
/// with the enum the flags are made of, or with a plain enum, holds one.
#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn flags_are_told_from_the_enum_of_one_key() {
    let qt = ty("QtQuick", "Qt");
    assert_eq!(qt.enum_is_flags("Alignment"), Some(true));
    assert_eq!(qt.enum_is_flags("AlignmentFlag"), Some(false));
    assert_eq!(qt.enum_is_flags("MouseButtons"), Some(true));
    assert_eq!(qt.enum_is_flags("Orientation"), Some(false));
    assert_eq!(qt.enum_is_flags("Nowhere"), None);
    let text = ty("QtQuick", "Text");
    assert_eq!(text.enum_is_flags("HAlignment"), Some(false));
    // Inherited from Item.
    assert_eq!(text.enum_is_flags("TransformOrigin"), Some(false));
    let popup = ty("QtQuick.Controls", "Popup");
    assert_eq!(popup.enum_is_flags("ClosePolicy"), Some(true));
}

#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn an_attached_type_has_its_own_members() {
    let layout = ty("QtQuick.Layouts", "Layout");
    assert!(!layout.is_creatable);
    let attached = layout.attached().unwrap();
    assert_eq!(attached.class, "QQuickLayoutAttached");
    assert_eq!(attached.property("fillWidth").unwrap().type_name, "bool");
    assert!(ty("QtQuick", "Item").attached().is_none());

    let keys = ty("QtQuick", "Keys").attached().unwrap();
    assert_eq!(keys.signal("pressed").unwrap().parameters, ["event"]);
    assert!(
        ty("QtQuick", "Component")
            .attached()
            .unwrap()
            .signal("completed")
            .is_some()
    );
    assert!(
        ty("QtQuick", "ListView")
            .attached()
            .unwrap()
            .property("isCurrentItem")
            .is_some()
    );
}

/// `RowLayout` is a `Layout`, and `RowLayout.fillWidth` is undefined in Qt.
/// A style's `ScrollBar` is a QML file written on the type that attaches,
/// and attaches what that does.
#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn what_a_type_attaches_is_not_inherited_but_by_a_file() {
    for (uri, name) in [
        ("QtQuick.Layouts", "RowLayout"),
        ("QtQuick.Layouts", "GridLayout"),
        ("QtQuick", "Row"),
        ("QtQuick", "TreeView"),
        ("QtQml.Models", "DelegateChooser"),
        ("QtQuick.Templates", "HorizontalHeaderView"),
        ("QtQuick.Controls.Basic", "HorizontalHeaderView"),
    ] {
        let named = ty(uri, name);
        let mut bases = std::iter::successors(named.prototype(), |ty| ty.prototype());
        assert!(bases.any(|ty| ty.attached().is_some()), "{name}");
        assert!(named.attached().is_none(), "{name}");
        assert!(named.built_attached().is_none(), "{name}");
    }
    // One that declares its own beside its base's has its own.
    let stack = ty("QtQuick.Layouts", "StackLayout").attached().unwrap();
    assert!(stack.property("isCurrentItem").is_some());
    assert!(stack.property("fillWidth").is_none());
    for name in ["ScrollBar", "ToolTip"] {
        let file = ty("QtQuick.Controls.Basic", name);
        assert!(file.qml_file.is_some(), "{name}");
        let attached = file.attached().unwrap().class;
        let template = ty("QtQuick.Templates", name).attached().unwrap().class;
        assert_eq!(attached, template);
    }
}

/// The same of Ljós's own table, which every build has.
#[test]
fn an_own_type_attaches_what_it_declares_itself() {
    let attached = |uri, name| own_type(uri, name).attached_in(own()).map(|ty| ty.class);
    let layout = attached("QtQuick.Layouts", "Layout");
    assert!(layout.is_some());
    assert_eq!(attached("QtQuick.Layouts", "RowLayout"), None);
    assert_eq!(attached("QtQuick", "TreeView"), None);
    let bar = attached("QtQuick.Templates", "ScrollBar");
    assert!(bar.is_some());
    assert_eq!(attached("QtQuick.Controls", "ScrollBar"), bar);
}

/// `font.bold`, `anchors.fill`, `border.color`.
#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn a_grouped_property_is_walked_through_its_type() {
    let font = property("QtQuick", "Text", "font").value_type().unwrap();
    assert!(font.is_value && !font.is_creatable);
    assert_eq!((font.name, font.class), ("font", "QFont"));
    assert_eq!(font.property("bold").unwrap().type_name, "bool");
    assert_eq!(font.property("pixelSize").unwrap().type_name, "int");

    let anchors = property("QtQuick", "Item", "anchors").value_type().unwrap();
    assert_eq!(
        anchors.property("fill").unwrap().value_type().unwrap().name,
        "Item"
    );
    let border = property("QtQuick", "Rectangle", "border")
        .value_type()
        .unwrap();
    assert_eq!(
        border.property("color").unwrap().value_type().unwrap().name,
        "color"
    );
}

/// `QtQuick.Controls` has no types of its own: its qmldir says
/// `default import QtQuick.Controls.Basic` and `optional import` for the
/// other styles, one of which takes Basic's place when chosen at run time.
#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn controls_are_those_of_the_default_style() {
    let controls = super::module("QtQuick.Controls").unwrap();
    let kind = |uri| {
        controls
            .imports
            .iter()
            .find(|import| import.module == uri)
            .map(|import| import.kind)
    };
    assert_eq!(kind("QtQuick.Controls.Basic"), Some(ImportKind::Default));
    assert_eq!(
        kind("QtQuick.Controls.Material"),
        Some(ImportKind::Optional)
    );
    assert_eq!(kind("QtQuick.Controls.Fusion"), Some(ImportKind::Optional));

    let button = ty("QtQuick.Controls", "Button");
    assert_eq!(button.qml_file, Some("QtQuick/Controls/Basic/Button.qml"));
    assert_eq!(
        (button.name, button.module),
        ("Button", "QtQuick.Controls.Basic")
    );
    assert!(button.is_creatable);
    // The file's root is the template, which is where the members are.
    assert_eq!(button.prototype().unwrap().class, "QQuickButton");
    assert_eq!(button.property("text").unwrap().type_name, "QString");
    assert_eq!(
        button
            .property("background")
            .unwrap()
            .value_type()
            .unwrap()
            .name,
        "Item"
    );
    assert!(button.signal("clicked").is_some());
    assert_eq!(button.default_property(), Some("data"));

    // A style named outright is that style.
    let material = ty("QtQuick.Controls.Material", "Button");
    assert_eq!(
        material.qml_file,
        Some("QtQuick/Controls/Material/Button.qml")
    );
    assert_eq!(material.prototype().unwrap().class, "QQuickButton");
    // What a style does not write in QML is C++ and the same in every style.
    assert_eq!(ty("QtQuick.Controls", "Overlay").class, "QQuickOverlay");
    assert!(ty("QtQuick.Controls", "Overlay").qml_file.is_none());
}

#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn every_link_in_the_table_is_to_a_type() {
    let table = table();
    assert!(table.modules.len() > 20 && table.types.len() > 500);
    for uri in table.modules.keys() {
        let module = super::module(uri).unwrap();
        for import in &module.imports {
            // An optional style may not be in the table; any other must be.
            assert!(
                import.kind == ImportKind::Optional || super::module(import.module).is_some(),
                "{uri} imports {}",
                import.module
            );
        }
    }
}

/// Which description a module is read from is one answer per build.
#[test]
fn a_module_is_described_by_one_table() {
    for (uri, module) in &table().modules {
        // Qt has no `Ljos`; everything else is Qt's wherever Qt's table is.
        let own = !has_qt_table() || *uri == "Ljos";
        assert!(!own || module.is_own, "{uri}");
    }
    for ty in &table().types {
        // An own module has only its own types; one of Qt's may have a
        // type only Ljós has (`BackdropEffect` in `QtQuick.Effects`).
        assert!(
            ty.is_own || !module(ty.module).unwrap().is_own,
            "{}",
            ty.class
        );
    }
    assert!(module("QtQuick").is_some(), "in either table");
    assert_eq!(module("QtQuick").unwrap().is_own, !has_qt_table());
    assert!(module("QtQuick.NoSuchModule").is_none());
}

/// What the runtime adds to one of Qt's types is known by name where Qt's
/// table describes the type; without it, Ljós's own table lists it.
#[test]
fn ljos_adds_members_to_qt_types() {
    let quick = module("QtQuick").unwrap();
    let font = quick.type_named("font").unwrap();
    let area = quick.type_named("MouseArea").unwrap();
    let accessible = quick.type_named("Accessible").unwrap().attached().unwrap();
    let component = module("QtQml").unwrap().type_named("Component").unwrap();
    let component = component.attached().unwrap();
    for (ty, name) in [
        (font, "scaleWithSystem"),
        (font, "families"),
        (accessible, "showOnScreenAction"),
        (component, "reloaded"),
    ] {
        let listed = ty.property(name).is_some() || ty.signal(name).is_some();
        assert_eq!(
            ty.adds(name),
            has_qt_table() && !listed,
            "{}.{name}",
            ty.name
        );
        assert!(listed || ty.adds(name), "{}.{name}", ty.name);
    }
    // Inherited, as what Ljós adds to `Item` is a `MouseArea`'s too.
    assert!(!area.adds("widht"));
    assert!(!font.adds("sparkle"));
}

/// What Ljós adds to one of Qt's types holds what Ljós's own table says it
/// does, so a script that reads it is typed beside Qt's table as it is
/// without it: `font.size` is an `int`, `Screen.points` gives a `real`
/// (`features/text/ljos-text-names.feature`,
/// `features/language/ljos-ui-items.feature`).
#[test]
fn what_ljos_adds_holds_what_its_table_says() {
    let quick = module("QtQuick").unwrap();
    let font = quick.type_named("font").unwrap();
    let screen = quick.type_named("Screen").unwrap().attached().unwrap();
    if !has_qt_table() {
        assert!(font.additions().is_empty() && screen.additions().is_empty());
        assert!(font.property("size").is_some());
        assert_eq!(screen.method_returns("points"), Some("real"));
        return;
    }
    assert!(font.property("size").is_none() && font.adds("size"));
    let size = font
        .additions()
        .into_iter()
        .find_map(|ty| ty.property("size"));
    assert_eq!(size.map(|size| size.type_name), Some("int"));
    assert!(!screen.has_method("points") && screen.adds("points"));
    let points = (screen.additions().into_iter()).find_map(|ty| ty.method_returns("points"));
    assert_eq!(points, Some("real"));
    // What Qt has stays Qt's: the additions are looked in only after it.
    assert!(!font.adds("pixelSize"));
}

/// A style's part that Qt's table names but does not describe has what the
/// type Ljós's own file builds it on has: a `CheckIndicator` is a
/// `Rectangle`, so `height` is its own.
#[test]
fn an_undescribed_qml_file_has_what_ljos_builds_it_on() {
    let indicator = ty("QtQuick.Controls.Fusion.impl", "CheckIndicator");
    if indicator.is_own {
        assert!(indicator.property("height").is_some());
        return;
    }
    if indicator.prototype().is_some() {
        // Described by this Qt; nothing stands in.
        return;
    }
    for name in ["height", "color", "control", "childrenRectChanged"] {
        assert!(indicator.adds(name), "{name}");
    }
    assert!(!indicator.adds("widht"));
}

/// A part Ljós's own table lists is not unlisted; one only Qt's table
/// names (`CopyAction`, a file of Qt's Fusion that Ljós does not have) is.
#[test]
fn a_part_only_qt_names_is_unlisted() {
    assert!(!ty("QtQuick.Controls.Fusion.impl", "CheckIndicator").is_unlisted);
    let copy = module("QtQuick.Controls.Fusion.impl").and_then(|m| m.type_named("CopyAction"));
    assert_eq!(copy.is_some(), has_qt_table());
    if let Some(copy) = copy
        && copy.prototype().is_none()
    {
        assert!(copy.is_unlisted);
    }
    // Nor is anything of a module Ljós's own table does not describe.
    if let Some(charts) = module("QtCharts") {
        assert!(
            !charts
                .type_named("ChartView")
                .is_some_and(|ty| ty.is_unlisted)
        );
    }
}

/// The listing is every module `module` finds, once, in order.
#[test]
fn modules_lists_every_module_in_order() {
    let all = modules();
    assert!(
        all.windows(2).all(|pair| pair[0] < pair[1]),
        "sorted, unique"
    );
    assert!(all.contains(&"QtQuick") && all.contains(&"Ljos"));
    assert!(all.iter().all(|uri| module(uri).is_some()));
}

#[test]
fn a_name_some_module_has_is_a_type_name() {
    assert!(is_type_name("Rectangle") && is_type_name("ErrorBoundary"));
    assert!(!is_type_name("NoSuchType") && !is_type_name("width"));
    assert!(is_member_name("width") && !is_member_name("noSuchMember"));
}

/// Ljós's own module is in the table of either build: its types are
/// `Item`s, whichever table says what an `Item` is.
#[test]
fn the_ljos_module_is_in_the_table() {
    let boundary = ty("Ljos", "ErrorBoundary");
    assert!(boundary.is_creatable && boundary.is_own);
    assert_eq!(boundary.default_property(), Some("content"));
    assert!(boundary.property("content").unwrap().is_component);
    assert!(boundary.property("fallback").unwrap().is_component);
    assert!(boundary.property("width").is_some(), "an Item");
    assert_eq!(boundary.prototype().map(|item| item.name), Some("Item"));
    assert_eq!(
        boundary.prototype().map(|item| item.is_own),
        Some(!has_qt_table())
    );
    assert!(boundary.has_method("retry"));
    let fault = boundary.property("fault").unwrap();
    assert!(fault.is_readonly);
    let fault = fault.value_type().expect("the fault's members");
    assert!(fault.property("kind").is_some() && fault.property("line").is_some());
    assert!(
        module("QtQuick")
            .unwrap()
            .type_named("ErrorBoundary")
            .is_none()
    );
}

/// `QtTest` is a module of native types too. Qt's table describes it only
/// where the local Qt has it, and then Qt's description is the one read.
#[test]
fn the_qttest_module_is_in_the_table() {
    let case = ty("QtTest", "TestCase");
    assert!(case.is_creatable);
    assert_eq!((case.name, case.module), ("TestCase", "QtTest"));
    assert!(case.property("width").is_some(), "an Item");
    assert_eq!(case.default_property(), Some("data"), "an Item's");
    assert!(case.has_method("compare") && !case.has_method("clear"));
    assert!(class::STRING.contains(&property("QtTest", "TestCase", "name").type_name));
    assert!(case.signal("whenChanged").is_some());
    let spy = ty("QtTest", "SignalSpy");
    assert!(spy.has_method("clear") && spy.signal("countChanged").is_some());
    assert!(property("QtTest", "SignalSpy", "count").is_readonly);
    let target = property("QtTest", "SignalSpy", "target");
    assert!(target.is_pointer && !target.is_readonly);
    assert_eq!(
        target.value_type().map(|object| object.name),
        Some("QtObject")
    );
    // What the module's types are written with is not the module's.
    assert!(module("QtTest").unwrap().type_named("Item").is_none());
    assert!(module("QtQuick").unwrap().type_named("TestCase").is_none());
}

/// Ljós's own table read with no other, as a build without Qt's has it:
/// the same in every build, so a machine that has Qt's table sees here what
/// one without it is given.
fn own() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| read("", OWN))
}

#[test]
fn the_table_keeps_no_room_it_grew_while_read() {
    let own = own();
    assert_eq!(own.types.capacity(), own.types.len());
    for ty in &own.types {
        assert_eq!(
            ty.properties.capacity(),
            ty.properties.len(),
            "{}",
            ty.class
        );
        assert_eq!(ty.enums.capacity(), ty.enums.len(), "{}", ty.class);
        assert_eq!(ty.signals.capacity(), ty.signals.len(), "{}", ty.class);
        assert_eq!(ty.methods.capacity(), ty.methods.len(), "{}", ty.class);
    }
}

fn own_type(uri: &str, name: &str) -> &'static Type {
    let own = own();
    let index = own
        .type_named(uri, name, &mut Vec::new())
        .unwrap_or_else(|| panic!("no {name} in {uri} of Ljós's own table"));
    &own.types[index]
}

/// The classes from a type up what it inherits, in a table read here (the
/// lookups of [`Type`] are of the build's table).
fn chain(table: &'static Table, ty: &'static Type) -> Vec<&'static Type> {
    let mut chain = vec![ty];
    while let Some(index) = chain.last().unwrap().prototype {
        chain.push(&table.types[index]);
    }
    chain
}

fn own_property(ty: &'static Type, name: &str) -> Option<&'static Property> {
    chain(own(), ty)
        .into_iter()
        .find_map(|ty| ty.properties.iter().find(|property| property.name == name))
}

#[test]
fn the_own_table_alone_has_the_modules_ljos_implements() {
    let own = own();
    for uri in [
        "Ljos",
        "QtQml",
        "QtQml.Models",
        "QtQuick",
        "QtQuick.Window",
        "QtQuick.Layouts",
        "QtQuick.Templates",
        "QtQuick.Controls",
        "QtQuick.Controls.Basic",
        "QtTest",
    ] {
        let module = own.modules.get(uri).unwrap_or_else(|| panic!("{uri}"));
        // A module may have all its types through an import, as Qt's
        // QtQuick.Window has QtQuick's.
        assert!(
            module.is_own && !(module.exports.is_empty() && module.imports.is_empty()),
            "{uri}"
        );
    }
    assert!(
        own.type_named("QtQuick.Window", "Window", &mut Vec::new())
            .is_some()
    );
    assert!(own.types.iter().all(|ty| ty.is_own));
}

/// A singleton named as a type of a module a file imports with it hides the
/// type, or is hidden by it, by the order of the imports alone: `Shape`
/// once hid the `Shape` item from files that imported `Ljos.Design` after
/// `QtQuick.Shapes` or `Ljos.Ui` (#991).
#[test]
fn no_singleton_of_ljos_design_takes_the_name_of_another_modules_type() {
    let own = own();
    let design = own.modules.get("Ljos.Design").expect("Ljos.Design");
    let mut singletons: Vec<&str> = design
        .exports
        .iter()
        .filter(|(_, index)| own.types[**index].is_singleton)
        .map(|(name, _)| *name)
        .collect();
    singletons.sort_unstable();
    let mut clashes: Vec<String> = own
        .modules
        .iter()
        .filter(|(uri, _)| **uri != "Ljos.Design")
        .flat_map(|(uri, module)| {
            singletons
                .iter()
                .filter(|name| module.exports.contains_key(*name))
                .map(move |name| format!("{name} of {uri}"))
        })
        .collect();
    clashes.sort_unstable();
    assert!(
        clashes.is_empty(),
        "Ljos.Design has singletons named as these types: {clashes:?}"
    );
    assert_eq!(
        singletons,
        [
            "Colors",
            "Corners",
            "Materials",
            "Motion",
            "Spacing",
            "Typography"
        ]
    );
}

#[test]
fn the_own_table_alone_says_what_a_rectangle_is() {
    let rectangle = own_type("QtQuick", "Rectangle");
    assert_eq!(
        (rectangle.name, rectangle.class, rectangle.module),
        ("Rectangle", "QtQuick.Rectangle", "QtQuick")
    );
    assert!(rectangle.is_creatable && !rectangle.is_singleton && rectangle.qml_file.is_none());
    let classes: Vec<&str> = chain(own(), rectangle).iter().map(|ty| ty.class).collect();
    assert_eq!(
        classes,
        ["QtQuick.Rectangle", "QtQuick.Item", "QtQml.QtObject"]
    );
    let color = own_property(rectangle, "color").unwrap();
    assert_eq!(color.type_name, "QtQuick.color");
    assert!(own().types[own().classes[color.type_name]].is_value);
    assert!(own_property(rectangle, "width").is_some(), "an Item's");
    assert!(own_property(rectangle, "objectName").is_some());
    assert!(own_property(rectangle, "colour").is_none());
    let item = own_type("QtQuick", "Item");
    assert_eq!(item.default_property, Some("data"));
    assert!(item.enums.iter().any(|e| e.name == "TransformOrigin"));
    // A number for every key: Ljós's types say theirs.
    assert!(
        item.enums
            .iter()
            .all(|e| e.keys.iter().all(|(_, n)| n.is_some()))
    );
}

/// `import QtQuick` is also `QtQml` and its models; not the other way.
#[test]
fn the_own_table_alone_follows_what_a_module_comes_with() {
    for (name, module) in [
        ("Timer", "QtQml"),
        ("QtObject", "QtQml"),
        ("Component", "QtQml"),
        ("Connections", "QtQml"),
        ("ListModel", "QtQml.Models"),
    ] {
        assert_eq!(own_type("QtQuick", name).module, module, "{name}");
        assert_eq!(own_type("QtQuick.Window", name).module, module, "{name}");
    }
    let find = |uri: &str, name: &str| own().type_named(uri, name, &mut Vec::new());
    assert!(find("QtQml", "Item").is_none());
    assert!(find("QtQuick", "Button").is_none());
    assert!(find("QtQuick.Controls", "Item").is_none());
    assert!(find("QtQuick.Layouts", "Item").is_none());
}

/// A control is the QML file of the style, over the template that has the
/// members.
#[test]
fn the_own_table_alone_has_the_style_s_files() {
    let button = own_type("QtQuick.Controls", "Button");
    assert_eq!(button.qml_file, Some("QtQuick/Controls/Basic/Button.qml"));
    assert_eq!(button.module, "QtQuick.Controls.Basic");
    assert!(button.is_creatable);
    let classes: Vec<&str> = chain(own(), button).iter().map(|ty| ty.class).collect();
    assert_eq!(classes[1], "QtQuick.Templates.Button");
    assert!(classes.contains(&"QtQuick.Templates.AbstractButton"));
    assert!(classes.contains(&"QtQuick.Item"));
    assert!(own_property(button, "text").is_some());
    assert_eq!(
        own_type("QtQuick.Controls.Basic", "Button").class,
        button.class,
        "one type in both modules"
    );
}

/// Basic as Qt's table describes it where it is there, with a control
/// Ljós's own Basic has not: a made-up one, as Ljós's Basic has every
/// control Qt's has.
const QT_BASIC: &str = "\
module QtQuick.Controls.Basic
\tOnlyInQt QtQuick/Controls/Basic/OnlyInQt.qml
\ttype QtQuick/Controls/Basic/OnlyInQt.qml OnlyInQt
";

/// A style of Ljós's own table imports Basic, as Qt's qmldir of it does,
/// so beside a table that describes Basic it has that table's Basic, not
/// a copy of Ljós's: a control only Qt's Basic has is the style's too.
#[test]
fn a_style_has_basic_from_the_table_that_describes_it() {
    let beside: &'static Table = Box::leak(Box::new(read(QT_BASIC, OWN)));
    // Each with a control it leaves to Basic; which those are moves as
    // the native styles draw more of their own. macOS's is the one
    // `features/tooling/check-own-types.feature` misspells a member of, in a
    // scenario only a build with Qt's table runs, so not a pull request's
    // checks: when macOS draws it, move both to another.
    for (style, undrawn) in [
        ("QtQuick.Controls.Fusion", "ScrollView"),
        ("QtQuick.Controls.Material", "WeekNumberColumn"),
        ("QtQuick.Controls.Universal", "ScrollView"),
        ("QtQuick.Controls.macOS", "Tumbler"),
    ] {
        let find = |table: &Table, name: &str| {
            class_of(table, table.type_named(style, name, &mut Vec::new()))
        };
        assert_eq!(
            find(beside, "OnlyInQt"),
            Some("QtQuick/Controls/Basic/OnlyInQt.qml"),
            "{style}"
        );
        assert_eq!(
            find(own(), "Button").map(|class| class.starts_with(&style.replace('.', "/"))),
            Some(true),
            "{style} draws its own button"
        );
        assert_eq!(
            find(own(), undrawn),
            Some(format!("QtQuick/Controls/Basic/{undrawn}.qml").as_str()),
            "{style} has Basic's {undrawn} where it draws none of its own"
        );
        assert!(find(own(), "OnlyInQt").is_none(), "{style}");
    }
}

/// Basic's `AbstractButton` as Qt's table describes it, beside the
/// template it is built on.
const QT_ABSTRACT_BUTTON: &str = "\
module QtQuick.Templates
\tAbstractButton QQuickAbstractButton
\ttype QQuickAbstractButton AbstractButton
module QtQuick.Controls.Basic
\tAbstractButton QtQuick/Controls/Basic/AbstractButton.qml
\ttype QtQuick/Controls/Basic/AbstractButton.qml AbstractButton
\t\tprototype QQuickAbstractButton
";

/// A style's `AbstractButton` and `Container` files only size the
/// templates, so as types they are those; beside Qt's table too, which
/// says nothing of it. A `Control` file is a type of its own.
#[test]
fn a_file_that_only_sizes_its_template_is_that_type() {
    let template = |table: &'static Table, uri: &str, name: &str| {
        let at = table.type_named(uri, name, &mut Vec::new());
        let ty = &table.types[at.unwrap_or_else(|| panic!("no {name} in {uri}"))];
        ty.is_template
    };
    for uri in [
        "QtQuick.Controls",
        "QtQuick.Controls.Material",
        "Ljos.Controls",
    ] {
        for name in ["AbstractButton", "Container"] {
            assert!(template(own(), uri, name), "{uri} {name}");
        }
        for name in ["Control", "Button", "TabBar"] {
            assert!(!template(own(), uri, name), "{uri} {name}");
        }
    }
    let beside: &'static Table = Box::leak(Box::new(read(QT_ABSTRACT_BUTTON, OWN)));
    assert!(template(beside, "QtQuick.Controls.Basic", "AbstractButton"));
    assert!(!template(beside, "QtQuick.Templates", "AbstractButton"));
}

/// Qt's 3D modules as its table describes them: `RuntimeLoader` is
/// `QtQuick3D.AssetUtils`' alone.
const QT_3D: &str = "\
module QtQuick3D
\tView3D QQuick3DViewport
\ttype QQuick3DViewport View3D
module QtQuick3D.AssetUtils
\tRuntimeLoader QQuick3DRuntimeLoader
\ttype QQuick3DRuntimeLoader RuntimeLoader
";

/// `RuntimeLoader` is `QtQuick3D.AssetUtils`' and `Ljos.Scene3D`'s, and not
/// `QtQuick3D`'s, with either table (#1916).
#[test]
fn a_runtime_loader_is_of_the_module_qt_has_it_in() {
    let beside: &'static Table = Box::leak(Box::new(read(QT_3D, OWN)));
    for table in [own(), beside] {
        let find = |uri: &str| table.type_named(uri, "RuntimeLoader", &mut Vec::new());
        assert_eq!(find("QtQuick3D"), None);
        let loader = find("QtQuick3D.AssetUtils").expect("a RuntimeLoader");
        assert!(table.types[loader].is_built);
        assert_eq!(find("Ljos.Scene3D"), Some(loader));
        assert!(!table.built_names("QtQuick3D").contains("RuntimeLoader"));
        for uri in ["QtQuick3D.AssetUtils", "Ljos.Scene3D"] {
            assert!(table.built_names(uri).contains("RuntimeLoader"), "{uri}");
        }
    }
    let loader = beside.type_named("Ljos.Scene3D", "RuntimeLoader", &mut Vec::new());
    assert_eq!(beside.types[loader.unwrap()].class, "QQuick3DRuntimeLoader");
}

/// What a file has behind the name of an import of `uri`, as its IR says it:
/// each name, the module and name of its type, and what the name is (`S` an
/// object there is one of, `A` a type that attaches, `T` a type).
fn behind(table: &'static Table, uri: &str) -> Vec<String> {
    let names = table.built_names(uri).into_iter();
    // A value type (`color`) is no name a script can ask for.
    let names = names.filter(|name| name.starts_with(|c: char| c.is_ascii_uppercase()));
    names
        .map(|name| {
            let Some(index) = table.type_named(uri, name, &mut Vec::new()) else {
                return format!("{name}: no type");
            };
            let ty = &table.types[index];
            let kind = if ty.is_built_singleton() {
                'S'
            } else if ty.built_attached_in(table).is_some() {
                'A'
            } else {
                'T'
            };
            let module = match ty.own().map_or(ty.module, |own| own.module) {
                "QML" => "QtQml",
                module => module,
            };
            format!("{name}: {module}.{} {kind} built {}", ty.name, ty.is_built)
        })
        .collect()
}

/// The types behind an import's name are in the IR of a file that asks for
/// one with a key it works out (`Q[name]`), and the IR is what code compiled
/// ahead of time is found by: a build with Qt's table has to list what one
/// without it lists, of every module (#1898).
#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn both_tables_have_the_same_types_behind_an_import() {
    let own = own();
    let mut uris: Vec<_> = own.modules.keys().copied().collect();
    uris.sort_unstable();
    let mut differ = Vec::new();
    for uri in uris {
        let (here, beside) = (behind(own, uri), behind(table(), uri));
        let only = |these: &[String], those: &[String], whose: &str| -> Vec<String> {
            let these = these.iter().filter(|line| !those.contains(line));
            these
                .map(|line| format!("{uri}, {whose}: {line}"))
                .collect()
        };
        differ.extend(only(&here, &beside, "Ljós's table"));
        differ.extend(only(&beside, &here, "beside Qt's"));
    }
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

/// The number of an enum's key is in the IR of a file that names one, and
/// Qt's table has none: every key Ljós describes has the number it has
/// without that table, asked with its enum's name and without (#1898). A key
/// Qt's type lacks is none beside its table: Ljós's `Window` is an `Item`,
/// so it alone has `Window.TopLeft`.
#[test]
#[cfg_attr(
    not(qt_types_table),
    ignore = "about Qt's own description of its types, and this build has no table of them"
)]
fn both_tables_have_the_same_numbers_for_the_keys_of_enums() {
    let own = own();
    let mut uris: Vec<_> = own.modules.keys().copied().collect();
    uris.sort_unstable();
    let (mut differ, mut asked) = (Vec::new(), 0);
    for uri in uris {
        for name in own.built_names(uri) {
            let named = |table: &'static Table| {
                let index = table.type_named(uri, name, &mut Vec::new())?;
                Some(&table.types[index])
            };
            let (Some(here), Some(beside)) = (named(own), named(table())) else {
                continue;
            };
            let chain = std::iter::successors(Some(here), |ty| Some(&own.types[ty.prototype?]));
            for of in chain.flat_map(|ty| &ty.enums) {
                for ((key, _), scope) in of
                    .keys
                    .iter()
                    .flat_map(|key| [None, Some(of.name), of.alias].map(|scope| (key, scope)))
                {
                    if beside.enum_value_in(table(), scope, key).is_none() {
                        continue;
                    }
                    asked += 1;
                    let without = here.enum_number_in(own, scope, key);
                    let with = beside.enum_number_in(table(), scope, key);
                    if with != without {
                        differ.push(format!(
                            "{uri}.{name} {scope:?} {key}: {without:?}, {with:?}"
                        ));
                    }
                }
            }
        }
    }
    assert!(asked > 10_000, "{asked}");
    assert!(differ.is_empty(), "{}", differ.join("\n"));
}

/// Three enums whose keys' numbers Ljós's table has elsewhere than Qt's has
/// the keys: on a base Ljós names no type for (`ItemView`), in an enum
/// called otherwise (`RestorationMode`), and in one with no name at all.
const QT_KEYS: &str = "\
module QtQml
\tBinding QQmlBind
\tQt QtObject
\ttype QQmlBind Binding
\t\tenum RestorationMode RestoreNone RestoreBinding RestoreValue
\ttype Qt
\t\tenum Key Key_Escape
\ttype QtObject Qt
\t\textension Qt namespace
\t\tis singleton uncreatable
module QtQuick
\timport QtQml
\tItemView QQuickItemView
\tListView QQuickListView
\ttype QQuickItemView ItemView
\t\tis uncreatable
\t\tenum PositionMode Beginning Center End Visible Contain
\ttype QQuickListView ListView
\t\tprototype QQuickItemView
";

/// The same in a build that has no table of Qt's, on the lines above.
#[test]
fn a_key_has_ljos_s_number_beside_qt_s_table() {
    let beside: &'static Table = Box::leak(Box::new(read(QT_KEYS, OWN)));
    for table in [own(), beside] {
        let number = |uri: &str, name: &str, scope: Option<&str>, key: &str| {
            let index = table.type_named(uri, name, &mut Vec::new()).expect(name);
            table.types[index].enum_number_in(table, scope, key)
        };
        assert_eq!(number("QtQuick", "ListView", None, "Contain"), Some(4));
        let mode = Some("PositionMode");
        assert_eq!(number("QtQuick", "ListView", mode, "End"), Some(2));
        assert_eq!(number("QtQuick", "ListView", None, "Nowhere"), None);
        assert_eq!(number("QtQml", "Binding", None, "RestoreValue"), Some(2));
        let escape = number("QtQml", "Qt", None, "Key_Escape");
        assert_eq!(escape, Some(16_777_216));
    }
}

/// Four ways Qt's table says otherwise than Ljós's what is behind an
/// import: a type brought by another import (`Easing`, of the builtins), an
/// object for the keys of an enum (`Easing` again), a type that attaches
/// what Ljós does not build (`StackLayout`, beside [`OWN_BARE_STACK`]), and
/// a style's own file where Ljós's style has Basic's. `Row` is told alike:
/// neither attaches what the type it is built on does.
const QT_BEHIND: &str = "\
module QML
\tEasing QQmlEasing
\ttype QQmlEasing Easing
\t\tis singleton uncreatable
module QtQml
\timport QML
\timport QtQml.Models
module QtQml.Models
module QtQuick
\timport QtQml
\tPositioner QQuickBasePositioner
\tRow QQuickRow
\ttype QQuickBasePositioner Positioner
\t\tattached QQuickPositionerAttached
\t\tis uncreatable
\ttype QQuickPositionerAttached
\ttype QQuickRow Row
\t\tprototype QQuickBasePositioner
module QtQuick.Layouts
\tStackLayout QQuickStackLayout
\ttype QQuickStackLayout StackLayout
\t\tattached QQuickStackLayoutAttached
\ttype QQuickStackLayoutAttached
module QtQuick.Controls.Basic
\tBusyIndicator QtQuick/Controls/Basic/BusyIndicator.qml
\ttype QtQuick/Controls/Basic/BusyIndicator.qml BusyIndicator
module QtQuick.Controls.Universal
\timport QtQuick.Controls.Basic
\tBusyIndicator QtQuick/Controls/Universal/BusyIndicator.qml
\ttype QtQuick/Controls/Universal/BusyIndicator.qml BusyIndicator
";

/// A `StackLayout` of Ljós's that attaches nothing. No type Ljós has is so
/// now: each that attaches in Qt attaches in Ljós, or is not there at all.
const OWN_BARE_STACK: &str = "\
module QtQuick.Layouts
\tStackLayout QtQuick.Layouts.StackLayout
\ttype QtQuick.Layouts.StackLayout StackLayout
";

/// The same in a build that has no table of Qt's, on the lines above.
#[test]
fn what_is_behind_an_import_is_ljos_s_to_say_beside_qt_s_table() {
    let beside: &'static Table = Box::leak(Box::new(read(QT_BEHIND, OWN)));
    let line = |uri: &str, name: &str| {
        let start = format!("{name}: ");
        let mut lines = behind(beside, uri).into_iter();
        lines.find(|line| line.starts_with(&start))
    };
    let is = |uri: &str, name: &str, what: &str| {
        assert_eq!(line(uri, name).as_deref(), Some(what), "{uri}");
    };
    is("QtQuick", "Row", "Row: QtQuick.Row T built true");
    let positioner = "Positioner: QtQuick.Positioner A built true";
    is("QtQuick", "Positioner", positioner);
    // Qt has it in its builtins, so a file that imports either has it.
    for uri in ["QtQuick", "QtQml"] {
        is(uri, "Easing", "Easing: QtQuick.Easing T built true");
    }
    for uri in ["QtQml", "QtQuick", "QtQuick.Controls.Universal"] {
        assert_eq!(beside.built_names(uri), own().built_names(uri), "{uri}");
    }
    // What Qt says of its own types is still there to be asked.
    let named_in = |table: &'static Table, uri: &str, name: &str| {
        let index = table.type_named(uri, name, &mut Vec::new());
        &table.types[index.unwrap_or_else(|| panic!("no {name} in {uri}"))]
    };
    let named = |uri: &str, name: &str| named_in(beside, uri, name);
    assert!(named("QtQml", "Easing").is_singleton);
    assert!(named("QtQuick", "Row").attached_in(beside).is_none());
    let stack = named("QtQuick.Layouts", "StackLayout");
    assert!(stack.attached_in(beside).is_some());
    assert!(stack.built_attached_in(beside).is_some());
    let bare: &'static Table = Box::leak(Box::new(read(QT_BEHIND, OWN_BARE_STACK)));
    let stack = named_in(bare, "QtQuick.Layouts", "StackLayout");
    assert!(stack.is_built);
    assert!(stack.attached_in(bare).is_some());
    assert!(stack.built_attached_in(bare).is_none());
    let busy = named("QtQuick.Controls.Universal", "BusyIndicator");
    assert_eq!(busy.class, "QtQuick/Controls/Universal/BusyIndicator.qml");
    assert!(busy.is_built && !busy.is_unlisted);
}

#[test]
fn the_own_table_alone_has_the_values_and_the_namespace() {
    let font = own_type("QtQuick", "font");
    assert!(font.is_value && !font.is_creatable);
    assert_eq!(
        own_property(font, "bold").map(|p| p.type_name),
        Some("QtQml.bool")
    );
    let text = own_type("QtQuick", "Text");
    assert_eq!(
        own_property(text, "font").map(|p| p.type_name),
        Some("QtQuick.font")
    );
    let qt = own_type("QtQml", "Qt");
    assert!(qt.is_singleton && !qt.is_creatable);
    let alignment = qt.enums.iter().find(|e| e.name == "Alignment").unwrap();
    assert!(alignment.is_flag);
    assert_eq!(alignment.alias, Some("AlignmentFlag"));
    assert!(alignment.keys.iter().any(|(key, _)| *key == "AlignLeft"));
    let has_key = |key: &str| {
        qt.enums
            .iter()
            .any(|e| e.keys.iter().any(|(known, _)| *known == key))
    };
    assert!(has_key("Key_Return") && has_key("LeftButton") && !has_key("NoSuchKey"));
}

/// The reader drops what it cannot place without a word, which is right for
/// a table of another Qt and wrong for one written here: every line of
/// Ljós's own table has to say something the table then has.
#[test]
fn every_line_of_the_own_table_is_understood() {
    let own = own();
    let is_enum = |name: &str| {
        let name = name.rsplit("::").next().unwrap_or(name);
        own.types.iter().any(|ty| {
            ty.enums
                .iter()
                .any(|e| e.name == name || e.alias == Some(name))
        })
    };
    let mut module = "";
    let mut class = "";
    for (number, line) in OWN.lines().enumerate() {
        let at = || format!("ljos.txt:{}: {line}", number + 1);
        let depth = line.len() - line.trim_start_matches('\t').len();
        let words: Vec<&str> = line.split_ascii_whitespace().collect();
        match (depth, words.as_slice()) {
            (0, ["module", uri]) => module = uri,
            (0, _) => assert!(line.is_empty() || line.starts_with('#'), "{}", at()),
            (1, ["import", uri, ..]) => assert!(own.modules.contains_key(uri), "{}", at()),
            (1, ["type", name, ..]) => class = name,
            (1, [name, class]) => {
                assert_eq!(
                    own.modules[module].exports.get(name),
                    own.classes.get(class),
                    "{}",
                    at()
                );
                assert!(own.classes.contains_key(class), "{}", at());
            }
            (2, ["prototype" | "attached", to, rest @ ..]) => {
                let found = if rest.contains(&"named") {
                    own.type_meant(to)
                } else {
                    own.classes.get(to).copied()
                };
                assert!(found.is_some(), "{}", at());
            }
            (2, ["prop", _, of, rest @ ..]) => {
                let found = if rest.contains(&"named") {
                    own.type_meant(of).is_some()
                } else {
                    own.classes.contains_key(of) || is_enum(of)
                };
                assert!(found, "{}", at());
            }
            (2, ["default", name]) => {
                let ty = &own.types[own.classes[class]];
                assert!(own_property(ty, name).is_some(), "{}", at());
            }
            // What a handler is given has a type, or a script reads anything
            // off it: one a module exports, by its name, else by its class.
            (2, ["signal", _, arguments @ ..]) => {
                for argument in arguments {
                    let ty = argument.split_once(':').map_or("", |(_, ty)| ty);
                    let ty = ty
                        .strip_prefix("list<")
                        .and_then(|ty| ty.strip_suffix('>'))
                        .unwrap_or(ty);
                    let exported = |uri| own.type_named(uri, ty, &mut Vec::new()).is_some();
                    let found = if ty.contains('.') {
                        own.classes.contains_key(ty)
                    } else {
                        [module, "QtQuick", "QtQml"].into_iter().any(exported)
                    };
                    assert!(found, "no type `{ty}`: {}", at());
                }
            }
            (2, ["is" | "enum" | "flags" | "method", ..]) => {}
            _ => panic!("{}", at()),
        }
    }
}

/// The two tables are chosen between by module, never by type.
const QT: &str = "\
module Shared
\tThing QThing
\ttype QThing Thing
\t\tprop theirs int
";

const BESIDE: &str = "\
module Shared
\tThing Shared.Thing
\tOther Shared.Other
\ttype Shared.Thing Thing
\t\tprop ours int
\ttype Shared.Other Other
module Mine
\tWidget Mine.Widget
\ttype Mine.Widget Widget
\t\tprototype Shared.Thing named
\t\tprop other Shared.Other named pointer
";

fn class_of(table: &Table, index: Option<usize>) -> Option<&'static str> {
    index.map(|index| table.types[index].class)
}

/// What Ljós's own table lists of a type Qt's describes is its addition,
/// unless Qt's lists the member too: a Qt newer than the addition has it.
#[test]
fn a_member_qt_has_is_not_one_ljos_adds() {
    const ADDS: &str = "\
module Shared
\tThing Shared.Thing
\ttype Shared.Thing Thing
\t\tprop theirs int
\t\tprop ours int
";
    // `adds` answers for a type of the table it is in, which has to live
    // as long as the global one. `QThing` inherits nothing, so the
    // lookups never leave it.
    let table: &'static Table = Box::leak(Box::new(read(QT, ADDS)));
    let thing = &table.types[table.classes["QThing"]];
    assert!(thing.property("theirs").is_some() && thing.property("ours").is_none());
    assert!(!thing.adds("theirs"), "Qt's table has it");
    assert!(thing.adds("ours"), "only Ljós's has it");
    assert!(!thing.adds("neither"));
}

/// An object property Qt's table declares once on a base, and Ljós's own
/// description of a type built on it says again with a narrower class
/// (`Accelerometer.reading`, an `AccelerometerReading`, where Qt's table
/// has every sensor's `reading` a `SensorReading`), holds the narrower one
/// beside Qt's table too: the runtime puts that there, so its members are
/// read without a cast.
#[test]
fn an_inherited_object_property_ljos_narrows_holds_the_narrower_class() {
    const QT_SENSORS: &str = "\
module Shared
\tSensor QSensor
\tReading QReading
\tAcc QAcc
\tAccReading QAccReading
\ttype QSensor Sensor
\t\tprop reading QReading pointer readonly
\t\tprop rate int
\ttype QReading Reading
\t\tprop timestamp qulonglong readonly
\ttype QAcc Acc
\t\tprototype QSensor
\ttype QAccReading AccReading
\t\tprototype QReading
\t\tprop x double readonly
";
    const OWN_SENSORS: &str = "\
module Shared
\tSensor Shared.Sensor
\tReading Shared.Reading
\tAcc Shared.Acc
\tAccReading Shared.AccReading
\ttype Shared.Sensor Sensor
\t\tprop reading Shared.Reading named pointer readonly
\t\tprop rate int
\ttype Shared.Reading Reading
\t\tprop timestamp real named readonly
\ttype Shared.Acc Acc
\t\tprototype Shared.Sensor named
\t\tprop reading Shared.AccReading named pointer readonly
\t\tprop extra int
\ttype Shared.AccReading AccReading
\t\tprototype Shared.Reading named
\t\tprop x real named readonly
";
    // The lookups follow prototypes, so they are asked of this table.
    let table: &'static Table = Box::leak(Box::new(read(QT_SENSORS, OWN_SENSORS)));
    let property = |class: &str, name: &str| {
        let ty = &table.types[table.classes[class]];
        ty.property_in(table, name).map(|p| p.type_name)
    };
    assert_eq!(property("QAcc", "reading"), Some("QAccReading"));
    // The base keeps what Qt's table says, and so does a property Ljós's
    // description repeats unchanged; what only Ljós's has is an addition,
    // not a property.
    assert_eq!(property("QSensor", "reading"), Some("QReading"));
    assert_eq!(property("QAcc", "rate"), Some("int"));
    assert_eq!(property("QAcc", "extra"), None);
}

/// An enum, or a key of one, only Ljós's own description of a type Qt's
/// describes has is one the runtime adds (`Accessible.Banner`,
/// `Locale.Format`); Qt's still comes first.
#[test]
fn ljos_adds_enums_and_keys_to_qt_types() {
    const QT_ENUMS: &str = "\
module Shared
\tThing QThing
\ttype QThing Thing
\t\tenum Role Button=1
";
    const OWN_ENUMS: &str = "\
module Shared
\tThing Shared.Thing
\ttype Shared.Thing Thing
\t\tenum Role Button=7 Banner=61441
\t\tenum Format Long=0 Short=1
";
    // `QThing` inherits nothing, so the lookups never leave this table.
    let table: &'static Table = Box::leak(Box::new(read(QT_ENUMS, OWN_ENUMS)));
    let thing = &table.types[table.classes["QThing"]];
    let number = |key: &str| thing.enum_value(key).and_then(|value| value.number);
    assert_eq!(number("Button"), Some(1), "Qt's key is Qt's");
    assert_eq!(number("Banner"), Some(61441));
    assert_eq!(number("Short"), Some(1));
    let scoped = thing.scoped_enum_value("Format", "Long");
    assert_eq!(scoped.and_then(|value| value.number), Some(0));
    assert_eq!(thing.enum_is_flags("Format"), Some(false));
    assert_eq!(thing.enum_keys("Format"), Some(vec!["Long", "Short"]));
    // An enum both describe has every key: Qt's in Qt's order, then the
    // ones the runtime adds, so a match over them can be whole.
    assert_eq!(thing.enum_keys("Role"), Some(vec!["Button", "Banner"]));
    assert!(thing.adds_enum("Format"));
    assert!(!thing.adds_enum("Role"), "Qt's table has it");
    assert!(!thing.adds_enum("Neither"));
}

/// What a group property of one of Qt's types holds is described as
/// Ljós's own table describes the value it names (`border` holds Qt's
/// `QQuickPen`, Ljós's `QtQuick.RectangleBorder`): `border.dash`.
#[test]
fn ljos_adds_members_to_the_value_a_group_property_holds() {
    const QT_GROUP: &str = "\
module Shared
\tThing QThing
\ttype QThing Thing
\t\tprop pen QPen pointer readonly
\ttype QPen
\t\tprop width int
\t\tprop tip QTip pointer readonly
\ttype QTip
\t\tprop size int
";
    const OWN_GROUP: &str = "\
module Shared
\tThing Shared.Thing
\ttype Shared.Thing Thing
\t\tprop pen Shared.Pen pointer readonly
\ttype Shared.Pen
\t\tprop width int
\t\tprop dash int
\t\tprop tip Shared.Tip pointer readonly
\ttype Shared.Tip
\t\tprop round bool
";
    let table: &'static Table = Box::leak(Box::new(read(QT_GROUP, OWN_GROUP)));
    let pen = &table.types[table.classes["QPen"]];
    assert!(pen.adds("dash"));
    assert!(!pen.adds("width"), "Qt's table has it");
    let tip = &table.types[table.classes["QTip"]];
    assert!(tip.adds("round"), "a group in a group");
    assert!(!tip.adds("size"));
}

/// A group property may hold a value Ljós's own table names by a name Qt's
/// module has too (`MediaPlayer.metaData` holds `QtMultimedia.MediaMetaData`,
/// which Qt exports as a namespace over the value type `QMediaMetaData` the
/// property holds there): Ljós's description still reaches that value, so
/// `metaData.stringValue(…)` gives a string beside Qt's table as it does
/// without it.
#[test]
fn ljos_describes_the_value_a_group_holds_where_qt_names_it_too() {
    const QT_GROUP: &str = "\
module Shared
\tPlayer QPlayer
\tMeta QMetaDerived
\ttype QPlayer Player
\t\tprop meta QMeta readonly
\ttype QMeta meta
\t\tis uncreatable value
\t\tenum Key Title Author
\t\tmethod stringValue
\ttype QMetaDerived Meta
\t\tprototype QMeta
\t\tis uncreatable namespace
";
    const OWN_GROUP: &str = "\
module Shared
\tPlayer Shared.Player
\tMeta Shared.Meta
\ttype Shared.Player Player
\t\tprop meta Shared.Meta named pointer readonly
\ttype Shared.Meta Meta
\t\tis uncreatable
\t\tmethod stringValue returns:string
";
    let table: &'static Table = Box::leak(Box::new(read(QT_GROUP, OWN_GROUP)));
    let meta = &table.types[table.classes["QMeta"]];
    let returns =
        (meta.additions().into_iter()).find_map(|ty| ty.method_returns_in(table, "stringValue"));
    assert_eq!(returns, Some("string"));
}

/// Two own types that mean one Qt class (`Shared.Meta` and `Shared.Alias`
/// both name `QMetaDerived`): the class is no one own type's, so the group
/// that holds it gets neither description rather than whichever was read
/// first.
#[test]
fn a_qt_class_two_own_types_mean_describes_no_group() {
    const QT_GROUP: &str = "\
module Shared
\tPlayer QPlayer
\tMeta QMetaDerived
\tAlias QMetaDerived
\ttype QPlayer Player
\t\tprop meta QMeta readonly
\ttype QMeta meta
\t\tis uncreatable value
\t\tmethod stringValue
\ttype QMetaDerived Meta
\t\tprototype QMeta
\t\tis uncreatable namespace
";
    const OWN_GROUP: &str = "\
module Shared
\tPlayer Shared.Player
\tMeta Shared.Meta
\tAlias Shared.Alias
\ttype Shared.Player Player
\t\tprop meta Shared.Meta named pointer readonly
\t\tprop alias Shared.Alias named pointer readonly
\ttype Shared.Meta Meta
\t\tis uncreatable
\t\tmethod stringValue returns:string
\ttype Shared.Alias Alias
\t\tis uncreatable
\t\tmethod stringValue returns:int
";
    let table: &'static Table = Box::leak(Box::new(read(QT_GROUP, OWN_GROUP)));
    // Each own type still describes the class its own export names.
    let derived = &table.types[table.classes["QMetaDerived"]];
    assert_eq!(derived.added.len(), 2);
    let meta = &table.types[table.classes["QMeta"]];
    assert!(
        meta.added.is_empty(),
        "{:?}",
        meta.added.iter().map(|ty| ty.class).collect::<Vec<_>>()
    );
}

/// Qt's table may hold an object by a base its class stands on
/// (`GrabGestureEvent.touchPoints` is a list of `QObject`, where Ljós's own
/// says `TouchPoint`; a `target` may be any `QObject`): that base is every
/// object's, so the held object's description is not added to it. Were it,
/// every object would have a touch point's `x` and `pressed`, and a name
/// read bare in a delegate or a member a reading lacks would find them.
#[test]
fn an_object_held_by_its_base_does_not_describe_the_base() {
    const QT_BASE: &str = "\
module Shared
\tObject QObject
\tEvent QEvent
\tPoint QPoint
\tWatch QWatch
\ttype QObject Object
\ttype QEvent Event
\t\tprototype QObject
\t\tprop points QObject list readonly
\ttype QPoint Point
\t\tprototype QObject
\ttype QWatch Watch
\t\tprototype QObject
\t\tprop target QObject
";
    const OWN_BASE: &str = "\
module Shared
\tObject Shared.Object
\tEvent Shared.Event
\tPoint Shared.Point
\tWatch Shared.Watch
\ttype Shared.Object Object
\ttype Shared.Event Event
\t\tprototype Shared.Object named
\t\tprop points Shared.Point named list pointer readonly
\ttype Shared.Point Point
\t\tprototype Shared.Object named
\t\tprop x QtQml.real named
\t\tprop pressed QtQml.bool named
\ttype Shared.Watch Watch
\t\tprototype Shared.Object named
\t\tprop target Shared.Point named pointer
";
    let table: &'static Table = Box::leak(Box::new(read(QT_BASE, OWN_BASE)));
    let object = &table.types[table.classes["QObject"]];
    let classes = |ty: &Type| ty.added.iter().map(|ty| ty.class).collect::<Vec<_>>();
    assert_eq!(classes(object), ["Shared.Object"]);
    // The point is still described where Qt names it.
    let point = &table.types[table.classes["QPoint"]];
    assert_eq!(classes(point), ["Shared.Point"]);
}

/// The table compiled in, with or without Qt's: what `MediaPlayer.metaData`
/// holds gives a string from `stringValue`.
#[test]
fn a_player_s_meta_data_gives_a_string() {
    let player = module("QtMultimedia")
        .and_then(|m| m.type_named("MediaPlayer"))
        .unwrap();
    let held = player.property("metaData").unwrap().type_name;
    let meta = type_of_class(held).unwrap();
    let returns = std::iter::once(meta)
        .chain(meta.additions())
        .find_map(|ty| ty.method_returns("stringValue"));
    assert_eq!(returns, Some("string"), "{held}");
}

#[test]
fn a_module_both_tables_describe_is_read_from_qt_s() {
    let table = read(QT, BESIDE);
    let find =
        |uri: &str, name: &str| class_of(&table, table.type_named(uri, name, &mut Vec::new()));
    assert_eq!(find("Shared", "Thing"), Some("QThing"));
    // The type only the own description has is the own one: Qt's has
    // nothing of it to differ from.
    assert_eq!(find("Shared", "Other"), Some("Shared.Other"));
    assert!(!table.classes.contains_key("Shared.Thing"));
    assert!(!table.modules["Shared"].is_own && table.modules["Mine"].is_own);
    let thing = &table.types[table.classes["QThing"]];
    assert!(!thing.is_own);
    assert_eq!(thing.properties.len(), 1);
    assert_eq!(thing.properties[0].name, "theirs");
    // The module only the own table has is read, and what it names in the
    // other is what Qt's table says that is.
    let widget = &table.types[table.classes["Mine.Widget"]];
    assert!(widget.is_own);
    assert_eq!(class_of(&table, widget.prototype), Some("QThing"));
    // What it names that only the own table has is the own type.
    assert_eq!(widget.properties[0].type_name, "Shared.Other");
}

/// A module Qt's table describes, where Ljós's own has one type more: what
/// Qt's module gives, itself or through an import, is Qt's; the type it
/// has no name for is Ljós's.
const QT_IMPORTS: &str = "\
module Base
\tThing QThing
\ttype QThing Thing
module Shared
\timport Base
\tWidget QWidget
\ttype QWidget Widget
\t\tprop theirs int
";

const KEEPS: &str = "\
module Base
\tThing Base.Thing
\ttype Base.Thing Thing
module Shared
\tThing Base.Thing
\tWidget Shared.Widget
\tGlass Shared.Glass
\ttype Shared.Widget Widget
\t\tprop ours int
\ttype Shared.Glass Glass
\t\tprototype Base.Thing named
\t\tdefault content
\t\tprop tint Base.Thing named
\t\tprop content int
module Mine
\tGlass Shared.Glass
";

/// `BackdropEffect` is Ljós's, in `QtQuick.Effects`, which Qt's table
/// describes: a file that imports the module has it beside Qt's table too.
#[test]
fn a_type_qt_s_module_has_no_name_for_is_the_own_one() {
    // `adds` answers for a type of the table it is in, which has to live as
    // long as the global one. `QWidget` inherits nothing.
    let table: &'static Table = Box::leak(Box::new(read(QT_IMPORTS, KEEPS)));
    let find =
        |uri: &str, name: &str| class_of(table, table.type_named(uri, name, &mut Vec::new()));
    assert_eq!(find("Shared", "Glass"), Some("Shared.Glass"));
    assert_eq!(find("Mine", "Glass"), Some("Shared.Glass"));
    // What Qt's module has through an import is Qt's, not kept.
    assert_eq!(find("Shared", "Thing"), Some("QThing"));
    assert!(!table.classes.contains_key("Base.Thing"));
    assert_eq!(find("Shared", "Widget"), Some("QWidget"));
    let widget = &table.types[table.classes["QWidget"]];
    assert!(widget.adds("ours") && !widget.adds("theirs"));
    let glass = &table.types[table.classes["Shared.Glass"]];
    assert!(glass.is_own && glass.is_built && glass.is_creatable);
    assert_eq!(glass.module, "Shared");
    assert_eq!(class_of(table, glass.prototype), Some("QThing"));
    assert_eq!(glass.default_property, Some("content"));
    let tint = glass.properties.iter().find(|p| p.name == "tint").unwrap();
    assert_eq!(tint.type_name, "QThing", "named as Qt's table says");
}

#[test]
fn ljos_s_backdrop_types_are_in_qtquick_effects_in_either_build() {
    let effects = module("QtQuick.Effects").expect("QtQuick.Effects");
    for name in ["BackdropEffect", "BackdropGroup"] {
        let ty = effects.type_named(name).expect(name);
        assert!(ty.is_own && ty.is_built, "{name}");
        let ui = module("Ljos.Ui").unwrap().type_named(name);
        assert!(ui.is_some_and(|ui| std::ptr::eq(ui, ty)), "{name}");
    }
}

#[test]
fn without_qt_s_table_the_own_one_is_everything() {
    let table = read("", BESIDE);
    let find =
        |uri: &str, name: &str| class_of(&table, table.type_named(uri, name, &mut Vec::new()));
    assert_eq!(find("Shared", "Thing"), Some("Shared.Thing"));
    assert_eq!(find("Shared", "Other"), Some("Shared.Other"));
    assert!(table.modules.values().all(|module| module.is_own));
    let widget = &table.types[table.classes["Mine.Widget"]];
    assert_eq!(class_of(&table, widget.prototype), Some("Shared.Thing"));
    assert_eq!(widget.properties[0].type_name, "Shared.Other");
    // Neither table: nothing is known, and nothing panics.
    let empty = read("", "");
    assert!(empty.modules.is_empty() && empty.types.is_empty());
    assert_eq!(empty.type_named("Shared", "Thing", &mut Vec::new()), None);
}

/// An own module that exports, under its own name, a type of a module Qt's
/// table describes too: `Ljos.Ui`'s `Item` is `QtQuick.Item`.
const EXPORTS_ANOTHERS: &str = "\
module Shared
\tThing Shared.Thing
\tOther Shared.Other
\ttype Shared.Thing Thing
\ttype Shared.Other Other
module Mine
\tThing Shared.Thing
\tOther Shared.Other
";

#[test]
fn an_own_module_exports_what_the_type_it_names_is_in_either_build() {
    let find = |table: &Table, name: &str| {
        class_of(table, table.type_named("Mine", name, &mut Vec::new()))
    };
    let beside = read(QT, EXPORTS_ANOTHERS);
    // Beside Qt's table, the type Qt's has of that name.
    assert_eq!(find(&beside, "Thing"), Some("QThing"));
    // One Qt's module does not have is the own one.
    assert_eq!(find(&beside, "Other"), Some("Shared.Other"));
    let alone = read("", EXPORTS_ANOTHERS);
    assert_eq!(find(&alone, "Thing"), Some("Shared.Thing"));
    assert_eq!(find(&alone, "Other"), Some("Shared.Other"));
}

/// What the compat pass lowers a file to has its `Item` in either build:
/// beside Qt's table it is Qt's, so the file is read as Qt reads it.
#[test]
fn ljos_ui_has_an_item_in_either_build() {
    let item = module("Ljos.Ui").unwrap().type_named("Item").unwrap();
    let class = if has_qt_table() {
        "QQuickItem"
    } else {
        "QtQuick.Item"
    };
    assert_eq!(item.class, class);
    let button = module("Ljos.Controls")
        .unwrap()
        .type_named("AbstractButton");
    assert!(button.is_some());
}

/// A table in which a module describes its types by QML names.
const NAMED: &str = "\
module Deep
\tstring QString
\ttype QString string
module Base
\timport Deep
\tItem QItem
\tComponent QQmlComponent
\tPart QPart
\ttype QItem Item
\ttype QQmlComponent Component
\ttype QPart Part
module Own
\tThing Own.Thing
\tPart Own.Part
\ttype Own.Thing Thing
\t\tprototype Base.Item named
\t\tprop label Base.string named
\t\tprop template Base.Component named pointer
\t\tprop part Own.Part named pointer
\t\tprop theirs Base.Part named pointer
\t\tprop lost Base.Nothing named
\t\tprop plain QItem pointer
\ttype Own.Part Part
\t\tprototype Item
";

#[test]
fn a_named_type_is_what_a_file_that_imports_the_module_would_find() {
    let table = read(NAMED, "");
    let thing = &table.types[table.classes["Own.Thing"]];
    assert_eq!(class_of(&table, thing.prototype), Some("QItem"));
    let type_of = |name: &str| {
        let property = thing.properties.iter().find(|p| p.name == name).unwrap();
        (property.type_name, property.is_component)
    };
    // Through what the named module imports, as a file would find it.
    assert_eq!(type_of("label"), ("QString", false));
    assert_eq!(type_of("template"), ("QQmlComponent", true));
    // Two modules have a `Part`: the module named says which.
    assert_eq!(type_of("part"), ("Own.Part", false));
    assert_eq!(type_of("theirs"), ("QPart", false));
    // A name nothing has stays what was written.
    assert_eq!(type_of("lost"), ("Base.Nothing", false));
}

#[test]
fn a_type_that_is_not_named_is_a_class() {
    let table = read(NAMED, "");
    let thing = &table.types[table.classes["Own.Thing"]];
    let plain = thing.properties.iter().find(|p| p.name == "plain").unwrap();
    assert_eq!(plain.type_name, "QItem");
    // `Item` is a QML name: no class is called that.
    let part = &table.types[table.classes["Own.Part"]];
    assert_eq!(part.prototype, None);
}

#[test]
fn naming_a_type_of_another_module_gives_the_module_nothing() {
    let table = read(NAMED, "");
    let find =
        |uri: &str, name: &str| class_of(&table, table.type_named(uri, name, &mut Vec::new()));
    assert_eq!(find("Own", "Thing"), Some("Own.Thing"));
    assert_eq!(find("Own", "Item"), None);
    assert_eq!(find("Own", "string"), None);
    // An import does: Deep's `string` is Base's too.
    assert_eq!(find("Base", "string"), Some("QString"));
}

#[test]
fn the_own_table_says_the_class_of_a_part_a_control_holds() {
    // A member written through a part (`popup.scale`) is looked up on the
    // class the part's property says it holds: one that says only "an
    // object" has none of the part's members.
    let parts = [
        ("ComboBox", "popup", "QtQuick.Templates.Popup"),
        ("ComboBox", "indicator", "QtQuick.Item"),
        ("Control", "background", "QtQuick.Item"),
        ("Control", "contentItem", "QtQuick.Item"),
        ("AbstractButton", "indicator", "QtQuick.Item"),
        ("Popup", "background", "QtQuick.Item"),
        ("Popup", "contentItem", "QtQuick.Item"),
        ("Slider", "handle", "QtQuick.Item"),
        ("Dial", "handle", "QtQuick.Item"),
        ("Page", "header", "QtQuick.Item"),
        ("Page", "footer", "QtQuick.Item"),
        ("Dialog", "header", "QtQuick.Item"),
        ("Dialog", "footer", "QtQuick.Item"),
        ("ApplicationWindow", "background", "QtQuick.Item"),
        ("ApplicationWindow", "header", "QtQuick.Item"),
        ("ApplicationWindow", "footer", "QtQuick.Item"),
        ("ApplicationWindow", "menuBar", "QtQuick.Item"),
        ("GroupBox", "label", "QtQuick.Item"),
        ("MenuItem", "arrow", "QtQuick.Item"),
        ("TextField", "background", "QtQuick.Item"),
        ("TextArea", "background", "QtQuick.Item"),
        ("Label", "background", "QtQuick.Item"),
    ];
    for (name, part, class) in parts {
        let property = own_property(own_type("QtQuick.Templates", name), part)
            .unwrap_or_else(|| panic!("no {name}.{part}"));
        assert!(property.is_pointer, "{name}.{part}");
        assert_eq!(property.type_name, class, "{name}.{part}");
    }
}

#[test]
fn an_enums_name_is_an_enum_name() {
    // `Item.transformOrigin` is declared with the enum `TransformOrigin` in
    // either table; a property's type name that is no enum anywhere is not.
    assert!(is_enum_name("TransformOrigin"));
    assert!(!is_enum_name("NoSuchEnumOfAnyType"));
}

#[test]
fn a_module_ljos_builds_part_of_still_stands_in_for_the_rest() {
    // Of `QtQuick3D.Helpers` a type Ljós's own table has is itself
    // (`Type::is_built`); the module stands in for the others, as the
    // add-on modules beside it do.
    assert!(stands_in("QtQuick3D.Helpers"));
    assert!(stands_in("QtGraphs"));
    assert!(!stands_in("QtQuick3D"));
    assert!(!stands_in("QtQuick3D.Effects"));
    for (name, module) in [
        ("QtWebEngine.WebEngineView.url", Some("QtWebEngine")),
        ("QtQuick3D.Helpers.SceneGizmo", Some("QtQuick3D.Helpers")),
        (
            "QtQuick.Studio.Components.Zz",
            Some("QtQuick.Studio.Components"),
        ),
        ("Qt3D.Core.Entity", Some("Qt3D.Core")),
        ("QtWebEngine", None),
        ("QtWebEngineQuick.Zz", None),
        ("QtQuick3D.Model", None),
    ] {
        assert_eq!(standing_in_module(name), module, "{name}");
    }
}

/// A table whose types say what some of their methods give.
const RETURNS: &str = "\
module Gauges
\tGauge Gauges.Gauge
\tDial Gauges.Dial
\ttype Gauges.Gauge Gauge
\t\tmethod level returns:real
\t\tmethod label returns:string
\t\tmethod spin
\ttype Gauges.Dial Dial
\t\tprototype Gauges.Gauge named
\t\tmethod label
";

#[test]
fn a_method_gives_what_its_nearest_declaration_says() {
    static TABLE: OnceLock<Table> = OnceLock::new();
    let table = TABLE.get_or_init(|| read(RETURNS, ""));
    let ty = |class: &str| &table.types[table.classes[class]];
    let (gauge, dial) = (ty("Gauges.Gauge"), ty("Gauges.Dial"));
    assert_eq!(gauge.method_returns_in(table, "level"), Some("real"));
    assert_eq!(gauge.method_returns_in(table, "label"), Some("string"));
    assert_eq!(gauge.method_returns_in(table, "spin"), None);
    // Dial redeclares `label` and does not say: not Gauge's `string`.
    assert_eq!(dial.method_returns_in(table, "label"), None);
    // What it inherits as it is gives what the base says.
    assert_eq!(dial.method_returns_in(table, "level"), Some("real"));
    assert_eq!(dial.method_returns_in(table, "missing"), None);
}

/// A face of a type of Qt's, under other names.
const FACE: &str = "\
module Mine
\tLabel Mine.Label
\ttype Mine.Label Label
\t\tprop wrap int was=wrapMode
\t\tprop text QtQml.string named
";

#[test]
fn a_face_says_what_the_type_it_faces_calls_a_member() {
    let table = read("", FACE);
    let label = &table.types[table.classes["Mine.Label"]];
    let was: Vec<_> = label.properties.iter().map(|p| (p.name, p.was)).collect();
    assert_eq!(was, [("wrap", Some("wrapMode")), ("text", None)]);
}

/// What lowers a file written for Qt renames by what a face says, so each
/// rename has to be one the face makes: the new name is there and the old
/// one is not.
#[test]
fn every_rename_of_a_face_is_what_the_face_has() {
    let ui = module("Ljos.Ui").expect("Ljos.Ui is described");
    let mut renames = 0;
    for name in native_types("Ljos.Ui").expect("Ljos.Ui is described") {
        let ty = ui.type_named(name).expect("exported");
        for (old, new) in ty.renamed() {
            renames += 1;
            assert!(ty.property(new).is_some(), "{name}.{new}");
            assert!(ty.property(old).is_none(), "{name}.{old}");
        }
    }
    assert!(renames > 0, "no face of Ljos.Ui says what it renames");
}

#[test]
fn a_table_says_the_qt_it_describes() {
    let header = "# The QML types of Qt 6.12, as its qmldir and qmltypes files describe them.\n\
                  module QtQuick\n";
    assert_eq!(version_of(header), Some((6, 12)));
    assert_eq!(version_of(""), None);
    assert_eq!(version_of("module QtQuick\n"), None);
}

/// Qt's table lists `destroy` and `toString`, which every object has, and
/// Ljós's own does not: neither is a member of a type in either build, so
/// what reads the table answers alike in both.
#[test]
fn what_every_object_has_is_no_member_of_a_type() {
    let table = read(
        "\
module Shared
\tThing QThing
\ttype QObject QtObject
\t\tmethod toString
\t\tmethod destroy
\t\tmethod grow
\ttype QThing Thing
\t\tprototype QObject
\t\tmethod toString returns:string
\ttype QPointValue
\t\tis value
\t\tmethod toString
\t\tmethod valueOf
",
        "",
    );
    let methods = |class: &str| &table.types[table.classes[class]].methods;
    assert_eq!(*methods("QObject"), ["grow"]);
    // One that says what it gives is the type's own.
    assert_eq!(*methods("QThing"), ["toString"]);
    assert!(methods("QPointValue").is_empty());

    for name in OBJECT_METHODS.iter().chain([&DESTROY]) {
        assert!(!ty("QtQuick", "Item").has_method(name), "Item.{name}");
        assert!(!is_member_name(name), "{name}");
        let font = property("QtQuick", "Text", "font").value_type().unwrap();
        assert!(!font.has_method(name), "font.{name}");
    }
}

/// Measured on Qt 6.12 and on Ljós: a font and a locale have `toString` and
/// no `destroy`. `Qt` has one in Qt and none in Ljós.
#[test]
fn a_value_and_a_name_of_enums_alone_have_no_destroy() {
    let font = property("QtQuick", "Text", "font").value_type().unwrap();
    for (ty, destroy) in [
        (ty("QtQuick", "Item"), true),
        (ty("QtQuick", "Keys"), true),
        (ty("QtQuick", "StandardKey"), false),
        (ty("QtQml", "Locale"), false),
        (font, false),
    ] {
        assert_eq!(ty.has_unlisted_method(DESTROY), destroy, "{}", ty.class);
        assert!(ty.has_unlisted_method("toString"), "{}", ty.class);
        assert!(!ty.has_unlisted_method("toSting"), "{}", ty.class);
    }
    let qt = ty("QtQml", "Qt");
    assert_eq!(qt.has_unlisted_method(DESTROY), !qt.is_own);
}

/// A singleton's name stands for its one object, whatever the type declares.
/// Measured on Qt 6.12 and on Ljós: `typeof Kinds.destroy` is `function` for
/// a singleton that declares an enum alone, and `undefined` for a type that
/// is none.
#[test]
fn a_singleton_of_enums_alone_has_destroy() {
    let table: &'static Table = Box::leak(Box::new(read(
        "\
module Shared
\tKinds QKinds
\tCodec QCodec
\ttype QKinds Kinds
\t\tis singleton uncreatable
\t\tenum Kind Audio Video
\ttype QCodec Codec
\t\tis uncreatable
\t\tenum Kind Audio Video
",
        "",
    )));
    for (class, destroy) in [("QKinds", true), ("QCodec", false)] {
        let ty = &table.types[table.classes[class]];
        assert_eq!(ty.has_unlisted_method(DESTROY), destroy, "{class}");
    }
}
