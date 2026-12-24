//! A file that gives a read-only property a value is refused where it is
//! written, also through an id in a PropertyChanges or a Binding; a group
//! written on any other object is the object's own, whatever ids are in
//! sight.

use crate::oracle;

use ljos_compiler::{Diagnostic, Project, Severity, compile_file};
use oracle::Runtime;

fn diagnostics(source: &str) -> Vec<String> {
    let mut project = Project::new(Runtime::new());
    project.add("Page", source);
    let compiled = compile_file(&project, "Page").expect("compiles");
    compiled.diagnostics.iter().map(place).collect()
}

fn place(d: &Diagnostic) -> String {
    format!("{}:{} {}", d.span.line, d.span.column, d.message)
}

fn refused(found: &[String]) -> bool {
    found
        .iter()
        .any(|d| d.contains("\"implicitWidth\" is a read-only property"))
}

#[test]
fn a_read_only_property_given_in_its_own_object_is_refused() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    Sized { implicitWidth: 3 }
}
"#,
    );
    assert!(refused(&found), "{found:?}");
}

#[test]
fn a_read_only_property_given_through_an_id_in_a_property_changes_is_refused() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    Sized { id: sized }
    states: State { PropertyChanges { sized.implicitWidth: 3 } }
}
"#,
    );
    assert!(refused(&found), "{found:?}");
}

#[test]
fn a_read_only_property_given_through_an_id_in_a_binding_is_refused() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    Sized { id: sized }
    Binding { sized.implicitWidth: 3 }
}
"#,
    );
    assert!(refused(&found), "{found:?}");
}

/// `font.implicitWidth` on an object whose members are not all known is a
/// group of its own, as qml6 reads it, though an id `font` is in sight
/// whose object's implicit width is read-only.
#[test]
fn a_group_on_an_object_of_unlisted_members_is_not_taken_for_an_id_of_the_same_name() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    Sized { id: font }
    Loose { font.implicitWidth: 3 }
}
"#,
    );
    assert!(!refused(&found), "{found:?}");
}

/// What is set on a property (`Behavior on`, `NumberAnimation on`) writes
/// it, so one set on a read-only property refuses the file there, as qml6
/// refuses it.
#[test]
fn a_behavior_on_a_read_only_property_is_refused() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    Sized { Behavior on implicitWidth { NumberAnimation { duration: 100 } } }
}
"#,
    );
    assert!(refused(&found), "{found:?}");
}

#[test]
fn an_animation_on_a_read_only_property_is_refused() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    Sized { NumberAnimation on implicitWidth { to: 3 } }
}
"#,
    );
    assert!(refused(&found), "{found:?}");
}

/// The object's own read-only declaration counts here, though it gives the
/// property its value: a Behavior on it would write it again.
#[test]
fn a_behavior_on_a_read_only_property_the_object_declares_is_refused() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    Item { id: inner }
    readonly property alias size: inner.width
    Behavior on size { NumberAnimation { duration: 100 } }
}
"#,
    );
    assert!(
        found
            .iter()
            .any(|d| d.contains("\"size\" is a read-only property")),
        "{found:?}"
    );
}

#[test]
fn a_behavior_on_a_property_the_file_may_write_is_not_refused() {
    let found = diagnostics(
        r#"import QtQuick
Item {
    property real size: 3
    Behavior on size { NumberAnimation { duration: 100 } }
    Behavior on width { NumberAnimation { duration: 100 } }
}
"#,
    );
    assert!(
        !found.iter().any(|d| d.contains("read-only property")),
        "{found:?}"
    );
}

/// Whether the page `source`, beside the file `Held.qml`, is refused for
/// giving the read-only `name` a value.
fn refuses(held: &str, source: &str, name: &str) -> bool {
    let said = format!("Invalid property assignment: \"{name}\" is a read-only property");
    refusals(held, source).iter().any(|d| d.starts_with(&said))
}

/// What the page `source` is refused for, beside `Held.qml`.
fn refusals(held: &str, source: &str) -> Vec<String> {
    let mut project = Project::new(Runtime::new());
    project.add("Held", held);
    project.add(
        "Template",
        "import QtQuick\nItem { default property Component made }\n",
    );
    project.add(
        "Named",
        "import QtQuick\nItem { property Component made }\n",
    );
    project.add("Page", source);
    let compiled = compile_file(&project, "Page").expect("compiles");
    compiled
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.message.clone())
        .collect()
}

/// An object whose own properties stand for others', as qml6 6.12.1 takes
/// them: what each leads to says whether it may be written.
const HELD: &str = r#"import QtQuick
Item {
    id: root
    property real free: 1
    required property real asked
    readonly property real fixed: 2
    property real implicitWidth: 3
    property alias toFree: inner.open
    property alias toFixed: inner.shut
    property alias toNative: sized.implicitWidth
    property alias toHidden: hiding.implicitWidth
    property alias toOwnFixed: root.fixed
    property alias toWhole: inner
    property alias overToFree: chain.open
    property alias overToFixed: chain.shut
    property alias overToNative: chain.native
    Sized { id: sized }
    Sized { id: hiding; property real implicitWidth: 4 }
    Item {
        id: chain
        property alias open: inner.open
        property alias shut: inner.shut
        property alias native: sized.implicitWidth
    }
    Item { id: inner; property real open: 5; readonly property real shut: 6 }
}
"#;

const OPEN: [&str; 6] = [
    "free",
    "asked",
    "implicitWidth",
    "toFree",
    "toHidden",
    "overToFree",
];
const SHUT: [&str; 7] = [
    "fixed",
    "toWhole",
    "toFixed",
    "toNative",
    "toOwnFixed",
    "overToFixed",
    "overToNative",
];

/// The ways a file writes the property `name` of an object of `Held`.
fn writes(name: &str) -> [String; 4] {
    [
        format!("Held {{ {name}: 9 }}"),
        format!("Held {{ Behavior on {name} {{ NumberAnimation {{ duration: 100 }} }} }}"),
        format!("Held {{ id: held }}\nBinding {{ held.{name}: 9 }}"),
        format!("Held {{ id: held }}\nstates: State {{ PropertyChanges {{ held.{name}: 9 }} }}"),
    ]
    .map(|objects| format!("import QtQuick\nItem {{\n{objects}\n}}\n"))
}

#[test]
fn a_components_property_is_read_only_as_what_it_leads_to_is() {
    for name in SHUT {
        for source in writes(name) {
            assert!(refuses(HELD, &source, name), "let by: {source}");
        }
    }
    for name in OPEN {
        for source in writes(name) {
            assert!(!refuses(HELD, &source, name), "refused: {source}");
        }
    }
}

/// The same properties, written from the file that declares them.
#[test]
fn an_objects_own_property_is_read_only_as_what_it_leads_to_is() {
    let within = |object: &str| {
        let end = HELD.rfind('}').expect("the root object ends");
        format!("{}{object}\n}}\n", &HELD[..end])
    };
    for (names, expected) in [(&SHUT[..], true), (&OPEN[..], false)] {
        for name in names {
            for object in [
                format!("Behavior on {name} {{ NumberAnimation {{ duration: 100 }} }}"),
                format!("NumberAnimation on {name} {{ to: 9 }}"),
                format!("Binding {{ root.{name}: 9 }}"),
                format!("states: State {{ PropertyChanges {{ root.{name}: 9 }} }}"),
            ] {
                let source = within(&object);
                assert_eq!(refuses("Item {}", &source, name), expected, "{object}");
            }
        }
    }
    // An alias is given a value where it is declared too, which is what it
    // leads to that takes it.
    assert!(refuses("Item {}", &within("toNative: 9"), "toNative"));
    assert!(!refuses("Item {}", &within("toFree: 9"), "toFree"));
}

/// Values and objects a file writes a member of, under names of its own and
/// by aliases of every length.
const MEMBERS: &str = r#"import QtQuick
Item {
    id: root
    readonly property rect area: Qt.rect(1, 2, 3, 4)
    readonly property font title: caption.font
    property rect open
    property font label
    readonly property Text caption: Text { }
    property alias toArea: root.area
    property alias toAreaX: root.area.x
    property alias toChildren: inner.childrenRect
    property alias toChildrenX: inner.childrenRect.x
    property alias toTitleSize: root.title.pixelSize
    property alias toOpen: root.open
    property alias toOpenX: root.open.x
    property alias toOpenLeft: root.open.left
    property alias toLabel: root.label
    property alias toCaption: root.caption
    property alias toCaptionSize: root.caption.font.pixelSize
    property alias toMargins: inner.anchors.margins
    readonly property alias shutLabel: root.label
    readonly property alias shutInner: inner
    Item { id: inner }
}
"#;

/// A value is a copy, so giving its member writes the property that holds
/// it, and that one is named. An object on the way is reached, whoever may
/// write the property that holds it. As qml6 6.12.1 takes each.
#[test]
fn a_member_of_a_read_only_value_is_refused_and_one_of_a_read_only_object_is_not() {
    for (path, name) in [
        ("area.x", "area"),
        ("title.pixelSize", "title"),
        ("childrenRect.x", "childrenRect"),
        ("open.left", "left"),
        ("caption", "caption"),
        ("caption.childrenRect", "childrenRect"),
        ("caption.childrenRect.x", "childrenRect"),
        ("toArea", "toArea"),
        ("toArea.x", "toArea"),
        ("toAreaX", "toAreaX"),
        ("toChildren.x", "toChildren"),
        ("toChildrenX", "toChildrenX"),
        ("toTitleSize", "toTitleSize"),
        ("toOpen.left", "left"),
        ("toOpenLeft", "toOpenLeft"),
        ("toCaption", "toCaption"),
        ("toCaption.childrenRect.x", "childrenRect"),
        ("shutLabel.pixelSize", "shutLabel"),
        ("shutInner.childrenRect.x", "childrenRect"),
        ("ListView.isCurrentItem", "isCurrentItem"),
    ] {
        for source in writes(path) {
            assert!(refuses(MEMBERS, &source, name), "let by: {source}");
        }
    }
    for path in [
        "open.x",
        "label.pixelSize",
        "caption.width",
        "caption.font.pixelSize",
        "toOpen.x",
        "toOpenX",
        "toLabel.pixelSize",
        "toCaption.width",
        "toCaption.font.pixelSize",
        "toCaptionSize",
        "toMargins",
        "shutInner.width",
        "anchors.margins",
    ] {
        for source in writes(path) {
            let found = refusals(MEMBERS, &source);
            assert_eq!(found, Vec::<String>::new(), "{source}");
        }
    }
}

/// The group a value's member is written in says the same as the dots.
#[test]
fn a_group_writes_the_value_it_is_of() {
    for (group, name) in [
        ("area { x: 9 }", Some("area")),
        (
            "area { Behavior on x { NumberAnimation { duration: 100 } } }",
            Some("area"),
        ),
        ("caption { childrenRect { x: 9 } }", Some("childrenRect")),
        ("caption { childrenRect.x: 9 }", Some("childrenRect")),
        ("open { left: 9 }", Some("left")),
        ("open { x: 9 }", None),
        ("caption { font { pixelSize: 9 } }", None),
    ] {
        for source in [
            format!("Held {{ {group} }}"),
            format!(
                "Held {{ id: held }}\nstates: State {{ PropertyChanges {{ held {{ {group} }} }} }}"
            ),
        ] {
            // Nothing is set on a property from a PropertyChanges.
            if source.contains("PropertyChanges") && group.contains("Behavior") {
                continue;
            }
            let source = format!("import QtQuick\nItem {{\n{source}\n}}\n");
            match name {
                Some(name) => assert!(refuses(MEMBERS, &source, name), "let by: {source}"),
                None => assert_eq!(refusals(MEMBERS, &source), Vec::<String>::new(), "{source}"),
            }
        }
    }
}

/// `onAreaChanged` hears of the property and writes nothing.
#[test]
fn a_handler_of_a_read_only_property_is_not_refused() {
    let source = "import QtQuick\nItem {\nHeld {\nonAreaChanged: {}\n\
                  caption.onWidthChanged: {}\n}\n}\n";
    assert_eq!(refusals(MEMBERS, source), Vec::<String>::new());
}

/// The declaration of `examples/car-cockpit`'s media panel that was refused:
/// it gives the property its value, and a Behavior would write it again.
#[test]
fn a_behavior_on_a_read_only_property_of_a_value_is_refused_and_on_a_plain_one_is_not() {
    let panel = |kind: &str| {
        format!(
            "import QtQuick\nItem {{\n    property bool playing\n    {kind} real energy: playing ? 1 : 0.18\n    \
             Behavior on energy {{ NumberAnimation {{ duration: 350 }} }}\n}}\n"
        )
    };
    assert!(refuses("Item {}", &panel("readonly property"), "energy"));
    assert!(!refuses("Item {}", &panel("property"), "energy"));
}

/// `font { Behavior on pixelSize { } }` is set on the font's size, whatever
/// read-only property of the name the object itself declares.
#[test]
fn a_behavior_in_a_group_is_on_the_groups_property() {
    let source = "import QtQuick\nText {\n    readonly property real pixelSize: 3\n    \
                  font { Behavior on pixelSize { NumberAnimation { duration: 100 } } }\n}\n";
    assert!(!refuses("Item {}", source, "pixelSize"));
}

/// The object `id: target` of a component and that of a template in it,
/// one of them with a read-only `level`.
fn with_a_template(own: &str, inner: &str, template: &str, first: bool) -> String {
    let own = format!("Item {{ id: target; {own} real level: 1 }}");
    let inner = format!("Item {{ id: target; {inner} real level: 1 }}");
    let template = template.replace("ITEM", &inner);
    let (one, two) = if first {
        (template, own)
    } else {
        (own, template)
    };
    format!(
        "import QtQuick\nItem {{\n    id: root\n    property alias level: target.level\n    \
         {one}\n    {two}\n}}\n"
    )
}

/// A template's ids are its own: an alias of the component is of the
/// component's object, wherever a template with an object of the same id
/// is written.
#[test]
fn an_alias_is_read_only_as_the_components_object_and_not_a_templates() {
    for template in [
        "Component { ITEM }",
        "Component { Item { ITEM } }",
        "ListView { delegate: ITEM }",
        "ListView { delegate: Component { ITEM } }",
        "ListView { delegate: Item { ITEM } }",
        "property Component made: ITEM",
        "property Component made: Component { ITEM }",
        "Template { ITEM }",
        "Template { Item { ITEM } }",
        "Named { made: ITEM }",
        "Named { made: Item { ITEM } }",
    ] {
        for first in [false, true] {
            for (own, inner, expected) in [
                ("property", "readonly property", false),
                ("readonly property", "property", true),
            ] {
                let held = with_a_template(own, inner, template, first);
                for source in writes("level") {
                    assert_eq!(
                        refuses(&held, &source, "level"),
                        expected,
                        "{source}\nbeside\n{held}"
                    );
                }
                let end = held.rfind('}').expect("the root object ends");
                let within = format!("{}Binding {{ root.level: 9 }}\n}}\n", &held[..end]);
                assert_eq!(refuses("Item {}", &within, "level"), expected, "{within}");
            }
        }
    }
}
