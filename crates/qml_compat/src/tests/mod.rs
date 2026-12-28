use super::*;

mod aliased;
mod built;
mod controls;
mod core;
mod dialogs;
mod effects;
mod gestures;
mod groups;
mod handlers;
mod layout;
mod loader;
mod local_storage;
mod lottie;
mod media;
mod models;
mod natives;
mod network;
mod particles;
mod pdf;
mod platform;
mod positioning;
mod scene3d;
mod sensors;
mod shapes;
mod states;
mod taken;
mod text;
mod timeline;
mod tools;
mod types;
mod ui;
mod unnamed;
mod window;

fn root_of(type_name: &str, bindings: &[&str]) -> Root {
    Root {
        type_name: type_name.to_string(),
        bindings: bindings.iter().map(ToString::to_string).collect(),
        // A file of the project imports the module its root's type is of.
        imports: vec!["QtQuick".to_owned()],
        ..Root::default()
    }
}

fn lowered(source: &str) -> String {
    match lower(source, &no_locals) {
        Outcome::Lowered(lowered) => lowered.text,
        other => panic!("not lowered: {other:?}"),
    }
}

fn kept_for(source: &str) -> String {
    match lower(source, &no_locals) {
        Outcome::Kept(kept) => kept.to_string(),
        other => panic!("lowered: {other:?}"),
    }
}

/// A reason said twice at one place is said once, even when another
/// reason of that place stands between the two.
#[test]
fn a_reason_said_twice_at_a_place_is_said_once() {
    let at = |cause: Cause| Kept { cause, at: 7 };
    let mut every = vec![
        at(Cause::TestStaysQml),
        at(Cause::Unparsed),
        at(Cause::TestStaysQml),
    ];
    ordered(&mut every);
    assert_eq!(every, vec![at(Cause::TestStaysQml), at(Cause::Unparsed)]);
}

// Asked for every reason a file is kept ([`reasons`]), the pass reads on
// past each one, an import it cannot read included, so that no reason
// hides another that does not depend on it (#1373).

/// Each reason `source` is kept for, written out, in the order they stand.
fn said(source: &str) -> Vec<String> {
    reasons(source, None, &no_locals)
        .iter()
        .map(|kept| format!("{}: {kept}", kept.at))
        .collect()
}

const LOADER: &str = "a `Loader`'s `source` is made as it runs, so what it loads is not known";

/// The issue's own file: the import of a module Ljós has nothing of is a
/// reason, and the `Loader` after it is another.
#[test]
fn an_import_ljos_cannot_lower_does_not_hide_the_reasons_after_it() {
    let source = "import QtQuick\nimport QtLocation\nItem {\n    property string page: \"Page\"\n    Map { anchors.fill: parent }\n    Loader { source: page + \".qml\" }\n}\n";
    let loader = source.find("source:").unwrap();
    assert_eq!(
        said(source),
        vec![
            "15: it imports `QtLocation`, which is not lowered yet: Ljós's API has no module for maps yet".to_owned(),
            format!("{loader}: {LOADER}"),
        ]
    );
}

/// Lowered on its own, the file is still kept for the import alone: only
/// the pass asked for every reason reads on.
#[test]
fn lowering_stops_at_the_import() {
    let source = "import QtQuick\nimport QtLocation\nItem {\n    property string page: \"Page\"\n    Loader { source: page + \".qml\" }\n}\n";
    assert_eq!(
        kept_for(source),
        "it imports `QtLocation`, which is not lowered yet: Ljós's API has no module for maps yet"
    );
}

/// A module of the program's own that nothing describes is a reason, and
/// a type the file names that may be that module's is read as unknown,
/// not as another reason.
#[test]
fn a_module_of_the_program_s_own_does_not_hide_the_reasons_after_it() {
    let source = "import QtQuick\nimport Example.Gauges\nItem {\n    property string page: \"Page\"\n    Gauge { value: 3 }\n    Loader { source: page + \".qml\" }\n}\n";
    let reasons = reasons(source, None, &no_locals);
    let loader = source.find("source:").unwrap();
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    assert!(
        matches!(&reasons[0].cause, Cause::ProgramModule { uri } if uri == "Example.Gauges"),
        "{reasons:?}"
    );
    assert_eq!(reasons[1].at, loader);
    assert_eq!(reasons[1].to_string(), LOADER);
}

/// A name a later import of Qt's has is Qt's, whatever the import the pass
/// could not read before it holds: the `Loader` is QtQuick's, and so what
/// is wrong with it is said. Read as the unread module's, it would be of a
/// type not known, and say nothing.
#[test]
fn a_type_of_an_import_after_the_unread_one_is_still_read() {
    let source = "import Example.Gauges\nimport QtQuick\nLoader {\n    property string page: \"Page\"\n    source: page + \".qml\"\n}\n";
    let reasons = reasons(source, None, &no_locals);
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    assert!(
        matches!(&reasons[0].cause, Cause::ProgramModule { uri } if uri == "Example.Gauges"),
        "{reasons:?}"
    );
    assert_eq!(reasons[1].at, source.find("source:").unwrap());
    assert_eq!(reasons[1].to_string(), LOADER);
}

/// A type the pass cannot read is a reason, and what is inside it is read
/// on, as an object of a type not known.
#[test]
fn a_type_the_pass_cannot_read_does_not_hide_the_reasons_inside_it() {
    let source = "import QtQuick\nimport \"shapes.js\" as Shapes\nItem {\n    property string page: \"Page\"\n    Shapes.Star {\n        Loader { source: page + \".qml\" }\n    }\n}\n";
    let star = source.find("Shapes.Star").unwrap();
    let loader = source.find("source:").unwrap();
    assert_eq!(
        said(source),
        vec![
            format!("{star}: `Shapes.Star` is a type of a module named in the file"),
            format!("{loader}: {LOADER}"),
        ]
    );
}

/// The root's type is read the same way: a reason, and its members are
/// still read.
#[test]
fn a_root_the_pass_cannot_read_does_not_hide_the_reasons_inside_it() {
    let source = "import QtQuick\nimport \"shapes.js\" as Shapes\nShapes.Star {\n    property string page: \"Page\"\n    Loader { source: page + \".qml\" }\n}\n";
    let star = source.find("Shapes.Star").unwrap();
    let loader = source.find("source:").unwrap();
    assert_eq!(
        said(source),
        vec![
            format!("{star}: `Shapes.Star` is a type of a module named in the file"),
            format!("{loader}: {LOADER}"),
        ]
    );
}

/// An import the pass cannot read under a name makes that name a module's
/// it does not know: a type under it is a reason of its own, and the
/// `Loader` after it is still read.
#[test]
fn an_import_ljos_cannot_lower_under_a_name_does_not_hide_the_reasons_after_it() {
    let source = "import QtQuick\nimport QtLocation as Maps\nItem {\n    property string page: \"Page\"\n    Maps.Map { }\n    Loader { source: page + \".qml\" }\n}\n";
    let map = source.find("Maps.Map").unwrap();
    let loader = source.find("source:").unwrap();
    assert_eq!(
        said(source),
        vec![
            "15: it imports `QtLocation`, which is not lowered yet: Ljós's API has no module for maps yet".to_owned(),
            format!("{map}: `Maps.Map` is a type of a module named in the file"),
            format!("{loader}: {LOADER}"),
        ]
    );
}

/// A name written without the qualifier its import is under is a reason,
/// in the file's objects and in its scripts alike, and the walk that takes
/// the qualifiers away reads on past each one: the `Loader` after them is
/// still read.
#[test]
fn a_name_without_its_qualifier_does_not_hide_the_reasons_after_it() {
    let source = "import QtQuick as Q\nQ.Item {\n    property string page: \"Page\"\n    property int align: Text.AlignLeft\n    Item { }\n    Q.Loader { source: page + \".qml\" }\n}\n";
    let text = source.find("Text.").unwrap();
    let item = source.find("Item { }").unwrap();
    let loader = source.find("source:").unwrap();
    let bare = |name: &str| {
        format!(
            "it names `{name}` without `Q.`, which Qt does not find: written without its name, the import would give it"
        )
    };
    assert_eq!(
        said(source),
        vec![
            format!("{text}: {}", bare("Text")),
            format!("{item}: {}", bare("Item")),
            format!("{loader}: {LOADER}"),
        ]
    );
    // Lowered on its own, the file is kept for the first name alone.
    assert_eq!(kept_for(source), bare("Text"));
}

/// Each member of `Qt` that keeps the file is a reason of its own, not
/// only the first.
#[test]
fn a_member_of_qt_does_not_hide_another() {
    let source = "import QtQuick\nItem {\n    property url b: Qt.resolvedUrl(\"b.png\", this)\n    property var a: Qt.application\n}\n";
    let reasons = reasons(source, None, &no_locals);
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    assert!(
        matches!(reasons[0].cause, Cause::QtResolvedAgainst),
        "{reasons:?}"
    );
    assert_eq!(reasons[0].at, source.find("Qt.resolvedUrl").unwrap());
    assert!(
        matches!(reasons[1].cause, Cause::QtApplicationWhole),
        "{reasons:?}"
    );
    assert_eq!(reasons[1].at, source.find("Qt.application").unwrap());
}

/// `rect` is a type to the scripts of such a file, and a function of
/// Ljós's API in any other: what keeps the file is the name, where a script
/// reads it.
#[test]
fn a_file_whose_scripts_name_the_value_types_is_kept() {
    for (member, name) in [
        ("property var a: 1 as rect", "rect"),
        ("property var a: 1 as (string)", "string"),
        ("property var a: parent instanceof point", "point"),
        ("property var a: typeof color", "color"),
        ("property var a: ({ size })", "size"),
        ("property int size; function f() { size += 1 }", "size += 1"),
        ("property int size; function f() { size++ }", "size++"),
        ("function f(v) { [v = date] = []; return v }", "date"),
        (
            "Component.onCompleted: { const v = 1 as int; use(v) }",
            "int;",
        ),
        ("Item { property Item b: Item { x: 1 as int } }", "int }"),
        ("component Big: Item { x: 1 as real }", "real"),
        (
            "signal picked(string color); onPicked: () => { use(color) }",
            "color) }",
        ),
        ("signal picked(string color); x: color ? 1 : 2", "color ?"),
        // The signal of another object names nothing here.
        (
            "signal picked(string color); Item { signal picked(string hue); onPicked: use(color) }",
            "color) }",
        ),
        (
            "signal picked(string hue); onPicked: use(color); Item { signal picked(string color) }",
            "color); Item",
        ),
        (
            "Item { signal picked(string color) } Item { onPicked: use(color) }",
            "color) } }",
        ),
        (
            "component Picker: Item { signal picked(string color) }
             Picker { signal picked(string hue); onPicked: use(color) }",
            "color) } }",
        ),
        (
            "signal picked(string color)
             Item { id: other; signal picked(string hue) }
             Connections { target: other; onPicked: use(color) }",
            "color) } }",
        ),
        // Nor does one with the target's id in another component.
        (
            "component Big: Item { Item { signal picked(string color); id: other } }
             Item { id: other; signal picked(string hue) }
             Connections { target: other; onPicked: use(color) }",
            "color) } }",
        ),
        (
            "Component { Item {
                 Item { id: other; signal picked(string hue) }
                 Connections { target: other; onPicked: use(color) }
             } }
             Component { Item { id: other; signal picked(string color) } }",
            "color) }
             } }",
        ),
    ] {
        let source =
            format!("pragma ValueTypeBehavior: Addressable\nimport QtQuick\nItem {{ {member} }}\n");
        let reasons = reasons(&source, None, &no_locals);
        let named = reasons
            .iter()
            .find(|reason| matches!(reason.cause, Cause::ValueTypeNamed { .. }));
        assert_eq!(
            named.map(|reason| reason.at),
            source.find(name),
            "{member}: {reasons:?}"
        );
    }
}

/// The reason a kept file gives is its first, whether the value type its
/// scripts name comes after another reason or before it.
#[test]
fn a_file_that_names_a_value_type_gives_its_first_reason() {
    const NAMED: &str = "property var a: 1 as rect";
    const LOADED: &str = "Loader { source: page + \".qml\" }";
    let named = |source: &str| Kept {
        cause: Cause::ValueTypeNamed {
            name: "rect".to_owned(),
        },
        at: source.find("rect").unwrap(),
    };
    let loaded = |source: &str| Kept {
        cause: Cause::Loader(crate::cause::Loader::SourceMade),
        at: source.find("source:").unwrap(),
    };
    for members in [[LOADED, NAMED], [NAMED, LOADED]] {
        let [one, other] = members;
        let source = format!(
            "pragma ValueTypeBehavior: Addressable\nimport QtQuick\nItem {{\n    property string page\n    {one}\n    {other}\n}}\n"
        );
        let mut both = vec![named(&source), loaded(&source)];
        both.sort_by_key(|reason| reason.at);
        assert_eq!(reasons(&source, None, &no_locals), both, "{source}");
        let Outcome::Kept(kept) = lower_as(&source, "Main", &no_locals) else {
            panic!("{source} is not kept");
        };
        assert_eq!(kept, both[0], "{source}");
    }
}

/// The pragma alone keeps no file, nor does a name of a value type's that is
/// not read as the type.
#[test]
fn a_file_that_names_no_value_type_is_lowered_under_any_pragma() {
    for (pragma, import, root) in [
        ("Addressable", "QtQuick", "Item {}"),
        ("Addressable, Assertable", "QtQuick", "Item { width: 3 }"),
        (
            "Addressable, Inaddressable",
            "QtQuick",
            "Item { property var a: typeof size }",
        ),
        (
            "Addressable",
            "QtQuick",
            "Item { function f(a: rect): size { return null } }",
        ),
        (
            "Addressable",
            "QtQuick",
            "Item { property int size; function f() { size = 3 } }",
        ),
        (
            "Addressable",
            "QtQuick",
            "Item { property int size; function f(v) { [size] = v; ({ size } = v) } }",
        ),
        (
            "Addressable",
            "QtQuick",
            "Item { function f(size) { const date = size; return date } }",
        ),
        (
            "Addressable",
            "QtQuick",
            "Item { property string shown; signal picked(string color); onPicked: shown = color }",
        ),
        // The signal is the one of the handler's object: its own, its inline
        // component's or its target's.
        (
            "Addressable",
            "QtQuick",
            "Item {
                 property string shown
                 signal picked(string hue)
                 Item { signal picked(string color); onPicked: shown = color }
             }",
        ),
        (
            "Addressable",
            "QtQuick",
            "Item {
                 property string shown
                 component Picker: Item { signal picked(string point) }
                 component Wide: Picker { width: 3 }
                 Wide { onPicked: shown = point }
             }",
        ),
        (
            "Addressable",
            "QtQuick",
            "Item {
                 property string shown
                 signal picked(string hue)
                 Item { id: other; signal picked(string color) }
                 Connections { target: other; onPicked: shown = color }
             }",
        ),
        ("Addressable", "QtQuick", "Item { id: point }"),
        // `color` is QtQuick's.
        (
            "Addressable",
            "QtQml",
            "QtObject { property int color; property int a: color }",
        ),
    ] {
        let source = format!("pragma ValueTypeBehavior: {pragma}\nimport {import}\n{root}\n");
        let reasons = reasons(&source, None, &no_locals);
        assert!(reasons.is_empty(), "{pragma}, {root}: {reasons:?}");
    }
}

/// An inline component, an object a property holds and the objects of a
/// list are read as the other objects are: a type the pass cannot read is
/// a reason, and what is inside it is read on.
#[test]
fn a_type_the_pass_cannot_read_hides_nothing_wherever_the_object_stands() {
    for (shape, object) in [
        (
            "an inline component",
            "component Big: Shapes.Star { Loader { source: page + \".qml\" } }",
        ),
        (
            "a property's object",
            "property Item big: Shapes.Star { Loader { source: page + \".qml\" } }",
        ),
        (
            "a list of objects",
            "property list<Item> big: [Shapes.Star { Loader { source: page + \".qml\" } }]",
        ),
    ] {
        let source = format!(
            "import QtQuick\nimport \"shapes.js\" as Shapes\nItem {{\n    property string page: \"Page\"\n    {object}\n}}\n"
        );
        let star = source.find("Shapes.Star").unwrap();
        let loader = source.find("source:").unwrap();
        assert_eq!(
            said(&source),
            vec![
                format!("{star}: `Shapes.Star` is a type of a module named in the file"),
                format!("{loader}: {LOADER}"),
            ],
            "{shape}"
        );
    }
}

/// A plain `QtQuick.Controls`, whose style is not known, is a reason, and
/// the file is read on past it.
#[test]
fn an_import_of_controls_of_no_style_does_not_hide_the_reasons_after_it() {
    let source = "import QtQuick\nimport QtQuick.Controls\nItem {\n    property string page: \"Page\"\n    Loader { source: page + \".qml\" }\n}\n";
    let reasons = reasons(source, None, &no_locals);
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    assert_eq!(reasons[0].cause, Cause::ControlsStyle { style: None });
    assert_eq!(reasons[1].at, source.find("source:").unwrap());
    assert_eq!(reasons[1].to_string(), LOADER);
}

/// When the members of `Qt` cannot all be lowered, nothing is written, but
/// the names `Ljos.Core` would find first are still looked at again: the
/// project's `Clock`, read before the `Timer` that brings Core in, is a
/// reason too.
#[test]
fn a_member_of_qt_the_pass_cannot_lower_does_not_hide_what_core_finds_first() {
    let clocks = |name: &str| (name == "Clock").then(|| root_of("Item", &[]));
    let source = "import QtQuick\nItem {\n    property url b: Qt.resolvedUrl(\"b.png\", this)\n    Clock { }\n    Timer { }\n}\n";
    let reasons = reasons(source, None, &clocks);
    assert_eq!(reasons.len(), 2, "{reasons:?}");
    assert_eq!(
        reasons[0],
        Kept {
            cause: Cause::QtResolvedAgainst,
            at: source.find("Qt.resolvedUrl").unwrap()
        }
    );
    assert_eq!(
        reasons[1],
        Kept {
            cause: Cause::FoundFirst {
                name: "Clock".into(),
                is: Some(Owner::Project),
                module: "Ljos.Core"
            },
            at: source.find("Clock").unwrap()
        }
    );
}

/// Every rename in the table says what `Ljos.Ui` has: the new name is
/// there (or in `Ljos.Core`, as `QtObject`'s `Object` is) and the old one is
/// not, so the table and the runtime cannot drift.
#[test]
fn the_renames_are_what_ljos_ui_has() {
    let ui = qt_types::module(MODULE).expect("Ljos.Ui is described");
    let core = qt_types::module("Ljos.Core").expect("Ljos.Core is described");
    for (old, new) in type_renames() {
        assert!(
            ui.type_named(new)
                .or_else(|| core.type_named(new))
                .is_some(),
            "{new}"
        );
        // An old name is gone, unless another type now has it: Qt's
        // `DragHandler` is `Drag`, and Qt's `Drag` `DragSource`.
        assert!(
            ui.type_named(old).is_none() || type_renames().any(|(_, n)| n == old),
            "{old}"
        );
    }
    // Each type Ljos.Ui has of a Qt type that renames members, by the name
    // it has there; every entry of the table is some such type's.
    let quick = qt_types::module("QtQuick").expect("QtQuick is described");
    let names = member_renames().map(|(name, _)| (name, name));
    let mut seen = Vec::new();
    for (qt, name) in type_renames().copied().chain(names) {
        let (Some(qt), Some(ty)) = (quick.type_named(qt), ui.type_named(name)) else {
            continue;
        };
        let Some(renames) = renames_of(qt) else {
            continue;
        };
        // The entry that renames for it: its own, or its nearest ancestor's.
        let mut at = Some(qt);
        while let Some(ty) = at {
            if member_renames().any(|(name, _)| name == ty.name) {
                seen.push(ty.name);
                break;
            }
            at = ty.prototype();
        }
        for (old, new) in renames {
            assert!(ty.property(new).is_some(), "{}.{new}", ty.name);
            assert!(ty.property(old).is_none(), "{}.{old}", ty.name);
            assert!(
                ty.signal(&format!("{new}Changed")).is_some(),
                "{new}Changed"
            );
        }
    }
    for (name, _) in member_renames() {
        assert!(seen.contains(&name), "no type of Ljos.Ui is a {name}");
    }
}

#[test]
fn a_file_without_qt_imports_is_unchanged() {
    assert_eq!(lower("Item { }\n", &no_locals), Outcome::Unchanged);
}

/// A Qt module imported twice is one Ljós module's line, the last import's,
/// and the other import is emptied: the lowered file imports nothing of Qt.
#[test]
fn a_module_imported_twice_is_lowered_once() {
    assert_eq!(
        lowered("import QtQuick\nimport QtQuick\nItem { }\n"),
        "\npragma Scripts: JavaScript; import Ljos.Ui\nItem { }\n"
    );
    assert_eq!(
        lowered(
            "import QtQuick\nimport QtQuick.Layouts\nimport QtQuick.Layouts\n\
             Item { RowLayout { } }\n"
        ),
        "pragma Scripts: JavaScript; import Ljos.Ui\n\nimport Ljos.Layout\n\
         Item { Row { spacing: 5; } }\n"
    );
}

/// The corpus is a submodule, not this repository's (CLEAN_ROOM.md): the
/// file is read where it is checked out, and the test says so where it is not.
fn corpus_file(path: &str) -> Option<String> {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../corpus/qtdoc")
        .join(path);
    let text = std::fs::read_to_string(&at).ok();
    if text.is_none() {
        eprintln!(
            "SKIPPED: no corpus at {} (`git submodule update --init --checkout corpus/qtdoc`)",
            at.display()
        );
    }
    text
}

/// The corpus button sizes its text in points through an alias that a script
/// reads and writes `.pointSize` of, which `Screen.points` cannot stand for;
/// the file is kept, and says where.
#[test]
fn the_corpus_button_is_kept_for_the_alias_of_its_point_size() {
    let Some(source) = corpus_file("examples/demos/hangman/qml/SimpleButton.qml") else {
        return;
    };
    assert_eq!(
        kept_for(&source),
        "`.pointSize` of a font is read or written, and Ljós's font has only a `size` in pixels"
    );
}

#[test]
fn var_is_unknown() {
    let text =
        lowered("import QtQuick\nItem {\n    property var model\n    property variant old: 1\n}\n");
    assert!(text.contains("property unknown model"));
    assert!(text.contains("property unknown old: 1"));
}

/// Qt's touch areas and what a state changes besides properties are
/// `Ljos.Ui`'s as they are (docs/DIALECT.md §4.9, §4.14), so a file that
/// has them loses only its import of `QtQuick`.
#[test]
fn the_touch_areas_and_what_a_state_changes_lower_as_they_are() {
    for ty in [
        "PinchArea",
        "MultiPointTouchArea",
        "TouchPoint",
        "StateGroup",
        "AnchorChanges",
        "ParentChange",
        "StateChangeScript",
        "AnchorAnimation",
        "ParentAnimation",
    ] {
        let text = lowered(&format!("import QtQuick\nItem {{ {ty} {{ }} }}\n"));
        assert!(text.contains("import Ljos.Ui\n"), "{ty}: {text}");
        assert!(
            text.ends_with(&format!("\nItem {{ {ty} {{ }} }}\n")),
            "{ty}: {text}"
        );
    }
}

/// The Animators are `Ljos.Ui`'s as they are (docs/DIALECT.md §4.9), as
/// objects and as value sources: a `NumberAnimation` in their place would
/// write the property at every step.
#[test]
fn the_animators_lower_as_they_are() {
    for animator in [
        "OpacityAnimator on opacity { from: 0; to: 1; duration: 200 }",
        "XAnimator on x { to: 1 }",
        "YAnimator on y { to: 1 }",
        "ScaleAnimator on scale { to: 1 }",
        "RotationAnimator on rotation { to: 1; direction: RotationAnimator.Shortest }",
        "Behavior on opacity { OpacityAnimator { duration: 250 } }",
        "transitions: Transition { OpacityAnimator { easing.type: Easing.InQuad } }",
        "SequentialAnimation { XAnimator { to: 1 } YAnimator { to: 1 } }",
    ] {
        let text = lowered(&format!("import QtQuick\nItem {{ {animator} }}\n"));
        assert!(text.contains("import Ljos.Ui\n"), "{animator}: {text}");
        assert!(
            text.ends_with(&format!("\nItem {{ {animator} }}\n")),
            "{animator}: {text}"
        );
    }
}

/// A type Ljós's API has no name for keeps the file, though what it is written
/// on is a member Ljós renames.
#[test]
fn a_type_outside_the_slice_keeps_the_file_whatever_it_is_on() {
    assert!(
        kept_for("import QtQuick\nRectangle {\n    WorkerScript on color { }\n}\n")
            .contains("`WorkerScript` has no name in Ljós's API")
    );
}

#[test]
fn what_the_pass_cannot_type_keeps_the_file() {
    assert!(kept_for("import QtQuick\nItem { width: parent.color.r }\n").contains("`.color`"));
    assert!(
        kept_for("import QtQuick\nItem { WorkerScript { } }\n")
            .contains("`WorkerScript` has no name in Ljós's API")
    );
    assert!(
        kept_for("import QtQuick\nItem { MyThing { color: \"red\" } }\n")
            .contains("whose type is not known")
    );
    assert!(
        kept_for("import QtQuick\nimport QtQuick.Controls\nItem { }\n")
            .contains("QtQuick.Controls")
    );
    assert!(kept_for("import QtQuick as Q\nQ.Item { Item { } }\n").contains("without `Q.`"));
    assert!(
        kept_for("import QtQuick\nRectangle { function f() { let color = 1; return color } }\n")
            .contains("a local is called `color`")
    );
}

fn alone(source: &str) -> Alone {
    let locals = |name: &str| (name == "Button").then(|| root_of("Rectangle", &["color"]));
    alone_in(source, &locals)
}

/// What the project's loader reads of `source` alone, with the files
/// beside it `locals`: as `ljos migrate` does, every reason a kept file is
/// kept for is read too.
fn alone_in(source: &str, locals: &dyn Locals) -> Alone {
    let mut references = references(source);
    references.reasons = reasons(source, None, locals);
    references.fills = fills(source, locals);
    Alone {
        outcome: lower(source, locals),
        references,
        uses: Vec::new(),
        described: false,
        ljos: false,
    }
}

/// The arrangements of `locals` that lay out what `source` writes.
fn fills(source: &str, locals: &dyn Locals) -> Vec<Fills> {
    let allocator = Allocator::default();
    let parsed = ljos_syntax::parse(&allocator, source);
    let mut every = Vec::new();
    let named = BTreeSet::new();
    lower_parsed(source, &parsed, None, locals, &named, Some(&mut every)).1
}

/// What the pass makes of `source` in a program that starts with the
/// controls style `style`.
fn in_style(source: &str, style: &str) -> Outcome {
    lower(
        source,
        &Styled {
            locals: &no_locals,
            style,
            natives: None,
        },
    )
}

// What a kept file's cause is, as a value: a caller can tell one reason
// from another without reading its text.

fn cause_of(source: &str) -> Cause {
    match lower(source, &no_locals) {
        Outcome::Kept(kept) => kept.cause,
        other => panic!("lowered: {other:?}"),
    }
}

#[test]
fn a_file_is_kept_for_its_imports() {
    assert_eq!(cause_of("import QtQuick\nItem {\n"), Cause::Unparsed);
    assert_eq!(
        cause_of("import QtQuick as Q\nQ.Item { Item { } }\n"),
        Cause::Aliased(Aliased::Bare {
            name: "Item".into(),
            qualifier: "Q".into()
        })
    );
    assert_eq!(
        cause_of("import QtQuick\nimport QtQuick.Controls.Imagine\nButton { }\n"),
        Cause::ModuleNotLowered {
            uri: "QtQuick.Controls.Imagine".into()
        }
    );
    assert_eq!(
        cause_of("import QtQuick\nimport QtQuick.Controls\nItem { }\n"),
        Cause::ControlsStyle { style: None }
    );
}

/// A module whose name is not Qt's is the program's own: a file that
/// imports one with nothing describing it is kept saying so, never as
/// though it waited on Ljós. Qt's modules are told by their names, so the
/// answer is the same without Qt's type table.
#[test]
fn a_module_that_is_not_qts_is_the_programs_own() {
    for uri in ["Example 1.0", "io.qt.filenameprovider", "Qtopia"] {
        let name = uri.split(' ').next().unwrap();
        assert_eq!(
            cause_of(&format!("import QtQuick\nimport {uri}\nItem {{ }}\n")),
            Cause::ProgramModule { uri: name.into() },
            "{uri}"
        );
    }
    for uri in [
        "QtCharts",
        "Qt.labs.platform",
        "Qt5Compat.GraphicalEffects",
        "QtQuick.Controls.Material",
        "Ljos.Nowhere",
    ] {
        assert!(crate::modules::is_toolkit_s(uri), "{uri}");
    }
    for uri in ["Example", "io.qt.filenameprovider", "Qtopia", "QtyKit"] {
        assert!(!crate::modules::is_toolkit_s(uri), "{uri}");
    }
}

/// A module of Qt's whose API Ljós's has nothing of yet keeps the file,
/// saying what is missing, so a program knows what it waits for.
#[test]
fn a_module_ljos_has_no_api_for_says_what_is_missing() {
    assert_eq!(
        kept_for("import QtQuick\nimport QtLocation\nItem { }\n"),
        "it imports `QtLocation`, which is not lowered yet: Ljós's API has no module for maps yet"
    );
}

/// A file already in Ljós's API that also imports such a module has
/// nothing to lower: it is renamed `.ljos` with the import as it is, which
/// the checker lets a `.ljos` file have (#1006).
#[test]
fn a_file_in_ljos_api_beside_a_module_ljos_has_no_api_for_is_unchanged() {
    for source in [
        "import Ljos.Ui\nimport QtLocation\nItem { Map { } }\n",
        "import Ljos.Ui\nimport QtLocation as L\nItem { L.Map { } }\n",
    ] {
        assert_eq!(lower(source, &no_locals), Outcome::Unchanged, "{source}");
        // Asked for every reason, it has none either: the module's names
        // are read on as not known only there.
        assert!(reasons(source, None, &no_locals).is_empty(), "{source}");
    }
    // Alone, the module still says what is missing.
    assert_eq!(
        kept_for("import QtLocation\nMap { }\n"),
        "it imports `QtLocation`, which is not lowered yet: Ljós's API has no module for maps yet"
    );
}

/// A type Ljós has not built is one its module lacks yet. Only Qt's table
/// has such a type.
#[test]
fn a_file_is_kept_for_a_type_its_module_lacks() {
    if !qt_types::test_has_qt_table("a_file_is_kept_for_a_type_its_module_lacks") {
        return;
    }
    assert_eq!(
        cause_of("import QtQml\nLoggingCategory { name: \"a\" }\n"),
        Cause::NotInModule {
            name: "LoggingCategory".into(),
            module: CORE
        }
    );
}

#[test]
fn a_file_is_kept_for_what_its_scripts_read() {
    assert_eq!(
        cause_of("import QtQuick\nItem { function f(q) { q.createQmlObject(\"\", this) } }\n"),
        Cause::ComponentText
    );
    assert_eq!(
        cause_of("import QtQuick\nRectangle { function f() { let color = 1; return color } }\n"),
        Cause::LocalCalledRenamed {
            name: "color".into()
        }
    );
    assert_eq!(
        cause_of("import QtQuick\nItem { width: parent.color.r }\n"),
        Cause::ReadOffUnknown {
            name: "color".into()
        }
    );
}

#[test]
fn a_file_is_kept_for_its_fonts_loaders_rows_and_layouts() {
    assert_eq!(
        cause_of("import QtQuick\nText { font.pointSize: 12; font.pixelSize: 9 }\n"),
        Cause::Font(Font::PointAndPixelSize)
    );
    assert_eq!(
        cause_of("import QtQuick\nLoader { source: \"Pa\" + \"ge.qml\" }\n"),
        Cause::Loader(Loader::SourceMade)
    );
    assert_eq!(
        cause_of(
            "import QtQuick\nItem {\n  ListModel { id: zones; ListElement { city: \"a\" } }\n  \
             Repeater { model: zones; Text { text: { var model = 1; return model.city } } }\n}\n"
        ),
        Cause::Row(Row::LocalModel)
    );
    assert_eq!(
        cause_of("import QtQuick\nColumn { Rectangle { Layout.fillWidth: true } }\n"),
        Cause::Layout(Layout::Ignored {
            name: "Layout.fillWidth".into(),
            root: None,
            qt: "Column"
        })
    );
}

#[test]
fn a_file_of_a_kept_group_says_which_file_keeps_it() {
    let files = std::collections::BTreeMap::from([
        (
            "app/Button".to_string(),
            alone("import QtQuick\nRectangle { color: \"red\" }\n"),
        ),
        (
            "app/Main".to_string(),
            alone(
                "import QtQuick\nItem {\n    function f(q) { q.createQmlObject(\"\", this) }\n    Button { }\n}\n",
            ),
        ),
    ]);
    let outcomes = group(&files);
    let Outcome::Kept(kept) = &outcomes["app/Button"] else {
        panic!("{:?}", outcomes["app/Button"]);
    };
    assert_eq!(
        kept.cause,
        Cause::Group {
            with: "Main.qml".into(),
            cause: Box::new(Cause::ComponentText)
        }
    );
}

/// A file kept for a type Ljós's API has no name for keeps only the files it binds a
/// renamed name on: the others are lowered, and it names them as `.ljos`
/// files (#1377).
#[test]
fn a_kept_file_keeps_only_the_files_it_binds_a_renamed_name_on() {
    let files = std::collections::BTreeMap::from([
        (
            "app/Badge".to_string(),
            alone("import QtQuick\nRectangle { color: \"red\" }\n"),
        ),
        (
            "app/Swatch".to_string(),
            alone("import QtQuick\nRectangle { color: \"red\" }\n"),
        ),
        (
            "app/Main".to_string(),
            alone(
                "import QtQuick\nItem {\n    WorkerScript { }\n    Badge { }\n    Swatch { color: \"blue\" }\n}\n",
            ),
        ),
    ]);
    let outcomes = group(&files);
    assert!(
        matches!(outcomes["app/Badge"], Outcome::Lowered(_)),
        "{:?}",
        outcomes["app/Badge"]
    );
    let Outcome::Kept(kept) = &outcomes["app/Swatch"] else {
        panic!("{:?}", outcomes["app/Swatch"]);
    };
    assert!(
        matches!(&kept.cause, Cause::BoundAsQt { by, name, .. } if by == "Main.qml" && name == "color"),
        "{:?}",
        kept.cause
    );
}

#[test]
fn a_file_is_kept_for_a_name_the_lowered_file_finds_first() {
    // Nothing the file imports, nor the project, has the name: Qt finds it
    // in the context, and the lowered file in one of Ljós's modules.
    assert_eq!(
        cause_of("import QtQuick\nItem { property var d: PointerArea }\n"),
        Cause::FoundFirst {
            name: "PointerArea".into(),
            is: None,
            module: MODULE
        }
    );
    let boxed = |name: &str| (name == "Box").then(|| root_of("Rectangle", &[]));
    match lower("import QtQuick\nItem { Box { } }\n", &boxed) {
        Outcome::Kept(kept) => assert_eq!(
            kept.cause,
            Cause::FoundFirst {
                name: "Box".into(),
                is: Some(Owner::Project),
                module: LAYOUT
            }
        ),
        other => panic!("lowered: {other:?}"),
    }
}

/// A `FontLoader` is `Ljos.Ui`'s as it is (#1295).
#[test]
fn a_font_loader_lowers_as_it_is() {
    let text = lowered(
        "import QtQuick\nText { FontLoader { id: face; source: \"Face.ttf\" }\n    font.family: face.name }\n",
    );
    assert!(
        text.starts_with("pragma Scripts: JavaScript; import Ljos.Ui\n"),
        "{text}"
    );
    assert!(
        text.contains("FontLoader { id: face; source: \"Face.ttf\" }"),
        "{text}"
    );
}

/// A test is kept by design: it stays `.qml`, and `ljos test` runs it as
/// written, so its reason says that rather than wait on Ljós (#1293).
#[test]
fn a_test_stays_qml() {
    let source = "import QtQuick\nimport QtTest\nTestCase { name: \"T\"; function test_a() { compare(1, 1) } }\n";
    assert_eq!(cause_of(source), Cause::TestStaysQml);
    assert!(kept_for(source).contains("tests stay `.qml`"));
}
