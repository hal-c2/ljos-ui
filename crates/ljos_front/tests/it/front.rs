//! What a project's files mean: which type a name is, what an object of it
//! has, and what a free name in a script is bound to.

use crate::oracle;

use ljos_front::{
    Code, Error, Span, TypeOracle,
    discover::qmldir_types,
    names::{Global, Names, Target},
    paths::{Lack, Missing},
    project::{BoundValue, Key, Project, Source, join, relative},
    scope::{Declared, Member, Own, Tree, classify, handled},
    types::{Kind, Lookup, Member as TypeMember, Origin, Types},
};
use ljos_syntax::Allocator;
use oracle::Runtime;

fn project(files: &[(&str, &str)]) -> Project {
    let mut project = Project::new();
    for (file, source) in files {
        project
            .add(file, source)
            .unwrap_or_else(|errors| panic!("{file}: {errors:?}"));
    }
    project
}

/// Reads `name` of the project made of `files` and hands its tree to `check`.
fn analyzed<R>(
    files: &[(&str, &str)],
    name: &str,
    check: impl FnOnce(&Tree<'_, usize>, Types<'_, Runtime>, &[Error]) -> R,
) -> R {
    let project = project(files);
    let runtime = Runtime::new();
    let types = Types::new(&project, &runtime, name);
    let source = files
        .iter()
        .find(|(file, _)| *file == name)
        .expect("a file of the project")
        .1;
    let allocator = Allocator::default();
    let parsed = ljos_syntax::parse(&allocator, source);
    assert!(parsed.is_ok(), "{:?}", parsed.diagnostics);
    let mut errors = Vec::new();
    let tree = Tree::analyze(&parsed.document, types, &mut errors);
    check(&tree, types, &errors)
}

/// The object's id, or the type it is written as.
fn label(tree: &Tree<'_, usize>, object: usize) -> String {
    let object = &tree.objects[object];
    object
        .id
        .map_or_else(|| object.name.clone(), str::to_string)
}

/// What each `(name, written)` is: the free name `name` at the first place
/// `written` is in the file `Sample`, said in a few words.
fn lookups(source: &str, queries: &[(&str, &str)]) -> Vec<String> {
    analyzed(&[("Sample", source)], "Sample", |tree, types, _| {
        let names = Names { tree, types };
        queries
            .iter()
            .map(|(name, written)| {
                let offset = source
                    .find(written)
                    .unwrap_or_else(|| panic!("`{written}` is not in the file"))
                    as u32;
                let Some(resolution) = names.lookup(name, offset) else {
                    return "undefined".to_string();
                };
                let mut said = String::new();
                if let Some(owner) = resolution.aimed {
                    said.push_str(&format!("target of {}? ", label(tree, owner)));
                }
                for context in &resolution.roles {
                    said.push_str(&format!(
                        "role of {}? ",
                        label(tree, tree.contexts[*context].root)
                    ));
                }
                said.push_str(&match resolution.target {
                    None => "nothing".to_string(),
                    Some(Target::Id(object)) => format!("id {}", label(tree, object)),
                    Some(Target::Property { object, name }) => {
                        format!("{}.{name}", label(tree, object))
                    }
                    Some(Target::Context { context, name }) => {
                        format!(
                            "given {name} of {}",
                            label(tree, tree.contexts[context].root)
                        )
                    }
                    Some(Target::Type(found)) => format!("type {:?}", found.origin),
                    Some(Target::Namespace(source)) => format!("namespace {source:?}"),
                    Some(Target::Global(Global::Qml)) => "QML global".to_string(),
                    Some(Target::Global(Global::Js)) => "JS global".to_string(),
                    Some(Target::Global(Global::Core)) => "Ljos.Core global".to_string(),
                    Some(Target::Imported { specifier, name }) => {
                        format!("{name} of {specifier}")
                    }
                });
                said
            })
            .collect()
    })
}

#[test]
fn a_type_is_found_where_qml_looks_for_it() {
    let mut project = project(&[
        (
            "app/Main",
            r#"import QtQuick
import QtQuick as Q
import "widgets"
Item {
    component Badge: Rectangle {}
}"#,
        ),
        ("app/Button", "import QtQuick\nItem {}"),
        ("app/Label", "import QtQuick\nItem {}"),
        ("app/widgets/Button", "import QtQuick\nItem {}"),
        ("app/Screen.ui", "import QtQuick\nItem {}"),
        ("lib/Knob", "import QtQuick\nItem {}"),
    ]);
    project.add_type("Controls", "Main", "app/Main");
    project.add_type("Controls", "Knob", "lib/Knob");
    let runtime = Runtime::new();
    let types = Types::new(&project, &runtime, "app/Main");
    let origin = |name: &str| {
        types
            .find(&name.split('.').collect::<Vec<_>>())
            .map(|found| found.origin)
    };

    // An inline component first.
    assert_eq!(origin("Badge"), Some(Origin::Inline));
    // Then the imports, from the last: the directory the file imports
    // before the directory it is in.
    assert_eq!(
        origin("Button"),
        Some(Origin::File("app/widgets/Button".to_string()))
    );
    assert_eq!(
        origin("Rectangle"),
        Some(Origin::Module("QtQuick".to_string()))
    );
    // What QtQuick comes with.
    assert_eq!(origin("Timer"), Some(Origin::Module("QtQuick".to_string())));
    assert_eq!(origin("Q.Text"), Some(Origin::Namespace));
    // Then its own directory, where Qt Design Studio's files count too.
    assert_eq!(origin("Label"), Some(Origin::File("app/Label".to_string())));
    assert_eq!(
        origin("Screen"),
        Some(Origin::File("app/Screen.ui".to_string()))
    );
    // Then the modules the file is a type of, wherever their files are.
    assert_eq!(origin("Knob"), Some(Origin::File("lib/Knob".to_string())));
    assert_eq!(origin("Nothing"), None);
    assert_eq!(origin("Q.Button"), None);
    assert_eq!(
        types.namespace("Q"),
        Some(&Source::Module("QtQuick".to_string()))
    );
}

/// Qt finds a type in the imports that have it themselves, from the last,
/// then in those that only bring it (`QtQuick` `QtQml`'s `Timer`), and then
/// beside the file. A file in Ljós's API finds it in the last that has it,
/// whichever way.
#[test]
fn an_import_that_only_brings_a_type_gives_way_to_one_that_has_it() {
    let kit = "import \"kit\"";
    let file = |key: &str| Some(Origin::File(key.to_string()));
    let module = |uri: &str| Some(Origin::Module(uri.to_string()));
    for (imports, name, found) in [
        (format!("import QtQuick\n{kit}"), "Timer", file("kit/Timer")),
        (format!("{kit}\nimport QtQuick"), "Timer", file("kit/Timer")),
        (
            format!("{kit}\nimport QtQuick 2.15"),
            "Timer",
            file("kit/Timer"),
        ),
        (format!("import QtQml\n{kit}"), "Timer", file("kit/Timer")),
        (format!("{kit}\nimport QtQml"), "Timer", module("QtQml")),
        (
            format!("import QtQuick\n{kit}"),
            "Rectangle",
            file("kit/Rectangle"),
        ),
        (
            format!("{kit}\nimport QtQuick"),
            "Rectangle",
            module("QtQuick"),
        ),
        // What is only brought still comes before what is beside the file.
        ("import QtQuick".to_string(), "Timer", module("QtQuick")),
        ("import QtQuick".to_string(), "Rectangle", module("QtQuick")),
    ] {
        let source = format!("{imports}\nItem {{}}");
        let item = "import QtQuick\nItem {}";
        let project = project(&[
            ("Main", &source),
            ("Timer", item),
            ("Rectangle", item),
            ("kit/Timer", item),
            ("kit/Rectangle", item),
        ]);
        let runtime = Runtime::new();
        let types = Types::new(&project, &runtime, "Main");
        let origin = types
            .find(&name.split('.').collect::<Vec<_>>())
            .map(|found| found.origin);
        assert_eq!(origin, found, "{name} in {imports:?}");
    }
    // Under one alias the rule is the same.
    let source = "import \"kit\" as K\nimport QtQuick as K\nItem {}";
    let item = "import QtQuick\nItem {}";
    let project = project(&[
        ("Main", source),
        ("kit/Timer", item),
        ("kit/Rectangle", item),
    ]);
    let runtime = Runtime::new();
    let types = Types::new(&project, &runtime, "Main");
    let kind = |name: &str| types.find(&["K", name]).map(|found| found.kind);
    let timer = Key {
        file: "kit/Timer".to_string(),
        inline: None,
    };
    assert_eq!(kind("Timer"), Some(Kind::Component(timer)));
    assert!(matches!(kind("Rectangle"), Some(Kind::Builtin(_))));
}

/// An alias is of the component's object with the id, not of one in a
/// template of it: that has its ids to itself.
#[test]
fn an_alias_has_the_type_of_the_components_object_and_not_of_a_templates() {
    let own = "Text { id: label }";
    for template in [
        "Component { Timer { id: label } }",
        "ListView { delegate: Timer { id: label } }",
        "Repeater { Timer { id: label } }",
        "property Component made: Timer { id: label }",
        "Template { Timer { id: label } }",
        "Named { made: Timer { id: label } }",
        // Of types the runtime does not know, whose names have to do.
        "Instantiator { Timer { id: label } }",
        "DelegateModel { Timer { id: label } }",
        "DelegateChoice { Timer { id: label } }",
        "TreeRepeater { Timer { id: label } }",
    ] {
        for (one, two) in [(own, template), (template, own)] {
            let source = format!(
                "import QtQuick\nItem {{ {one}\n{two}\nproperty alias caption: label.text }}"
            );
            let project = project(&[
                ("Card", &source),
                ("Panel", "import QtQuick\nCard {}"),
                (
                    "Template",
                    "import QtQuick\nItem { default property Component made }",
                ),
                ("Named", "import QtQuick\nItem { property Component made }"),
            ]);
            let runtime = Runtime::new();
            let types = Types::new(&project, &runtime, "Panel");
            let card = types.find(&["Card"]).unwrap().kind;
            assert!(
                matches!(
                    types.member(&card, "caption"),
                    Some(TypeMember::Property(property)) if property.is_text
                ),
                "{source}"
            );
        }
    }
}

#[test]
fn a_component_has_what_the_type_of_its_root_has() {
    let project = project(&[
        (
            "Card",
            r#"import QtQuick
Rectangle {
    required property string title
    property url icon
    signal picked(int index, string why)
    function open() {}
    Text { id: label }
    property alias caption: label.text
    enum Theme { Light, Dark }
}"#,
        ),
        (
            "Panel",
            "import QtQuick\nCard { required property int depth }",
        ),
        ("Loop", "import QtQuick\nLoop {}"),
    ]);
    let runtime = Runtime::new();
    let types = Types::new(&project, &runtime, "Panel");
    let panel = types.find(&["Panel"]).unwrap().kind;
    let card = types.find(&["Card"]).unwrap().kind;
    let member = |kind: &Kind<usize>, name: &str| types.member(kind, name);

    // Its own, and its root type's, however many components down.
    assert!(
        matches!(member(&panel, "title"), Some(TypeMember::Property(property)) if property.is_text)
    );
    assert!(
        matches!(member(&panel, "icon"), Some(TypeMember::Property(property)) if property.is_url)
    );
    assert!(matches!(
        member(&panel, "color"),
        Some(TypeMember::Property(_))
    ));
    assert!(matches!(
        member(&panel, "width"),
        Some(TypeMember::Property(_))
    ));
    assert_eq!(member(&panel, "picked"), Some(TypeMember::Signal));
    assert_eq!(member(&panel, "titleChanged"), Some(TypeMember::Signal));
    assert_eq!(member(&panel, "open"), Some(TypeMember::Method));
    assert_eq!(member(&panel, "forceActiveFocus"), Some(TypeMember::Method));
    assert_eq!(member(&panel, "nothing"), None);
    assert_eq!(
        types.signal(&panel, "picked"),
        Some(vec!["index".to_string(), "why".to_string()])
    );
    assert_eq!(
        types.base(&panel),
        types
            .find(&["Rectangle"])
            .and_then(|found| types.base(&found.kind))
    );
    assert_eq!(types.required(&panel), ["depth", "title"]);

    // An alias is the property it names: `label.text` is text.
    assert!(
        matches!(member(&card, "caption"), Some(TypeMember::Property(property)) if property.is_text)
    );
    // A path given to a property a component declares is taken from its file.
    assert_eq!(types.home(&panel, "icon"), Some("Card".to_string()));
    assert_eq!(types.home(&panel, "color"), None);

    // Its enums, and the ones of its root's type.
    assert_eq!(types.declared_enum(&panel, "Theme"), Some(true));
    assert_eq!(types.declared_enum(&panel, "Dark"), Some(false));
    assert!(types.is_key(&panel, Some("Theme"), "Dark"));
    assert!(types.is_key(&panel, None, "TopLeft"));
    assert!(!types.is_key(&panel, Some("Theme"), "TopLeft"));

    // A change signal of Qt's carries its value only where Qt says it does.
    let text = types.find(&["Text"]).unwrap().kind;
    assert_eq!(types.carried(&text, "textChanged"), Some("text"));
    assert_eq!(types.carried(&text, "widthChanged"), None);
    assert_eq!(types.carried(&card, "titleChanged"), None);

    // A component built on itself has nothing, and does not loop.
    let looped = Types::new(&project, &runtime, "Loop");
    assert_eq!(
        looped.member(&looped.find(&["Loop"]).unwrap().kind, "width"),
        None
    );
}

#[test]
fn a_singleton_is_one_object() {
    let project = project(&[
        (
            "Style",
            "pragma Singleton\nimport QtQuick\nQtObject { property color accent }",
        ),
        ("Main", "import QtQuick\nimport Styles\nItem {}"),
    ]);
    let runtime = Runtime::new();
    let types = Types::new(&project, &runtime, "Main");
    assert!(types.is_singleton(&types.find(&["Style"]).unwrap().kind));
    assert!(types.is_singleton(&types.find(&["Theme"]).unwrap().kind));
    assert!(!types.is_singleton(&types.find(&["Item"]).unwrap().kind));
    assert!(project.summary("Style").unwrap().is_singleton);
}

#[test]
fn a_name_is_an_id_before_it_is_a_property() {
    let source = r#"import QtQuick
Rectangle {
    id: root
    property int count: 0
    Text {
        id: label
        property int caption: 1
        text: count + width + caption + label + root + radius
    }
}"#;
    assert_eq!(
        lookups(
            source,
            &[
                // What the root declares, and what its type has.
                ("count", "count +"),
                ("radius", "radius"),
                // The object the binding is written on comes before the root.
                ("width", "width +"),
                ("caption", "caption +"),
                // An id comes before any property.
                ("label", "label +"),
                ("root", "root +"),
                ("nothing", "count +"),
            ]
        ),
        [
            "root.count",
            "root.radius",
            "label.width",
            "label.caption",
            "id label",
            "id root",
            "undefined"
        ]
    );
}

#[test]
fn a_member_the_runtime_adds_to_a_type_is_a_property_of_the_object() {
    let source = r#"import QtQuick
Rectangle {
    Text {
        text: sheen + gloss
    }
}"#;
    assert_eq!(
        lookups(source, &[("sheen", "sheen +"), ("gloss", "gloss")]),
        ["Rectangle.sheen", "undefined"]
    );
}

#[test]
fn a_delegate_is_given_what_its_model_has() {
    let source = r#"import QtQuick
Rectangle {
    id: root
    property int count: 0
    Repeater {
        model: 3
        Rectangle {
            id: cell
            property int label: 0
            width: index + modelData + name + count + label + color
        }
    }
}"#;
    assert_eq!(
        lookups(
            source,
            &[
                ("index", "index +"),
                ("modelData", "modelData +"),
                // A role, if the model has it: only the running model knows.
                ("name", "name +"),
                ("count", "count +"),
                ("label", "label +"),
                ("color", "color"),
            ]
        ),
        [
            "given index of cell",
            "given modelData of cell",
            "given name of cell",
            "role of cell? root.count",
            "cell.label",
            "cell.color",
        ]
    );
}

#[test]
fn a_bound_component_sees_ids_first_and_is_given_nothing() {
    let source = r#"pragma ComponentBehavior: Bound
import QtQuick
Rectangle {
    id: root
    property int count: 0
    Item { id: label }
    ListView {
        delegate: Rectangle {
            required property int index
            property int label: 0
            width: index + name + count + label
        }
    }
}"#;
    assert_eq!(
        lookups(
            source,
            &[
                ("index", "index +"),
                ("name", "name +"),
                ("count", "count +"),
                ("label", "label\n")
            ]
        ),
        // The ids of the components around come before the delegate's own
        // properties, and what the model has is a required property.
        ["Rectangle.index", "undefined", "root.count", "id label"]
    );
    // Unbound, the delegate's own property comes before an id further out.
    let unbound = source.replace("pragma ComponentBehavior: Bound\n", "");
    assert_eq!(
        lookups(&unbound, &[("label", "label\n")]),
        ["Rectangle.label"]
    );
}

#[test]
fn an_inline_component_sees_nothing_around_it() {
    let source = r#"import QtQuick
Item {
    id: root
    property int count: 0
    component Badge: Rectangle {
        width: count + root + radius
    }
}"#;
    assert_eq!(
        lookups(
            source,
            &[
                ("count", "count +"),
                ("root", "root +"),
                ("radius", "radius")
            ]
        ),
        ["undefined", "undefined", "Rectangle.radius"]
    );
}

#[test]
fn a_capitalised_name_is_a_type_a_namespace_or_a_global() {
    let source = r#"import QtQuick
import "lib.js" as Lib
Item {
    width: ListView.Horizontal + Lib.size + Math.max(1) + Qt.rgba(1) + qsTr("a") + undefined + Nothing
}"#;
    assert_eq!(
        lookups(
            source,
            &[
                ("ListView", "ListView"),
                ("Lib", "Lib"),
                ("Math", "Math"),
                ("Qt", "Qt"),
                ("qsTr", "qsTr"),
                ("undefined", "undefined"),
                ("Nothing", "Nothing"),
            ]
        ),
        [
            "type Module(\"QtQuick\")",
            "namespace Path(\"lib.js\")",
            "JS global",
            "QML global",
            "QML global",
            "JS global",
            "undefined",
        ]
    );
}

#[test]
fn what_ljos_core_gives_is_seen_only_by_a_file_that_imports_it() {
    let core = r#"import QtQuick
import Ljos.Core
Item {
    property int size: 3
    width: size + point(1, 2).x + App.platform.os.length + later
}"#;
    let quick = r#"import QtQuick
Item {
    width: point(1, 2).x + App.platform.os.length
}"#;
    assert_eq!(
        lookups(
            core,
            &[
                ("size", "size +"),
                ("point", "point("),
                ("App", "App"),
                ("later", "later")
            ]
        ),
        [
            "Item.size",
            "Ljos.Core global",
            "Ljos.Core global",
            "Ljos.Core global"
        ]
    );
    assert_eq!(
        lookups(quick, &[("point", "point("), ("App", "App")]),
        ["undefined", "undefined"]
    );
}

#[test]
fn what_a_state_changes_is_read_on_its_target() {
    let source = r#"import QtQuick
Item {
    id: root
    property int count: 0
    Rectangle { id: box }
    ListView { id: view }
    states: [
        State {
            PropertyChanges { target: box; color: radius > count ? "red" : "blue" }
        },
        State {
            PropertyChanges { target: view.currentItem; visible: shown }
        }
    ]
}"#;
    assert_eq!(
        lookups(
            source,
            &[
                ("radius", "radius >"),
                ("count", "count ?"),
                ("shown", "shown")
            ]
        ),
        // `radius` is the box's, and so is anything else it has; a target
        // that is not named by its id is known only as the program runs.
        [
            "box.radius",
            "root.count",
            "target of PropertyChanges? nothing"
        ]
    );
}

#[test]
fn a_template_is_a_component_of_its_own() {
    analyzed(
        &[(
            "Sample",
            r#"import QtQuick
Item {
    property Component card: Rectangle {}
    Component { id: maker; Text {} }
    ListView { delegate: Item {} }
    Rectangle {}
}"#,
        )],
        "Sample",
        |tree, _, errors| {
            assert!(errors.is_empty(), "{errors:?}");
            let contexts: Vec<(String, bool)> = tree
                .contexts
                .iter()
                .map(|context| (tree.objects[context.root].name.clone(), context.is_delegate))
                .collect();
            assert_eq!(
                contexts,
                [
                    ("Item".to_string(), false),
                    ("Rectangle".to_string(), true),
                    ("Text".to_string(), true),
                    ("Item".to_string(), true),
                ]
            );
            assert!(
                tree.objects
                    .iter()
                    .any(|object| object.is_template && object.id == Some("maker"))
            );
            // The last Rectangle is an object of the file's component.
            assert_eq!(tree.objects.last().unwrap().context, 0);
        },
    );
}

#[test]
fn a_declaration_says_how_it_holds_its_value() {
    analyzed(
        &[(
            "Sample",
            r#"import QtQuick
Item {
    id: root
    property int a: 1
    readonly property int b: 2
    property alias k: inner.k
    property alias lost: nobody.k
    signal picked(int index)
    function bump() { inner.d = 3; e++ }
    Item {
        id: inner
        property int k: 1
        property int l: 1
        property int m: l * 2
        property int d: 0
        property var e: 0
        readonly property int f: 0
        property Item g: Item {}
    }
}"#,
        )],
        "Sample",
        |tree, _, errors| {
            let member =
                |object: usize, name: &str| tree.objects[object].declared[name].member().clone();
            // Whoever makes the component may set what its root declares.
            assert_eq!(member(0, "a"), Member::Binding);
            assert_eq!(member(0, "b"), Member::Const);
            assert_eq!(member(0, "picked"), Member::Function);
            assert_eq!(member(0, "bump"), Member::Function);
            let inner = tree
                .objects
                .iter()
                .position(|object| object.id == Some("inner"))
                .unwrap();
            assert_eq!(member(inner, "l"), Member::Const);
            assert_eq!(member(inner, "m"), Member::Binding);
            // What a script assigns to is state.
            assert_eq!(member(inner, "d"), Member::Signal);
            assert_eq!(member(inner, "e"), Member::Signal);
            assert_eq!(member(inner, "f"), Member::Const);
            assert_eq!(member(inner, "g"), Member::Const);
            // An alias makes what it names settable from outside.
            assert_eq!(member(inner, "k"), Member::Binding);
            assert_eq!(member(0, "k"), Member::Binding);
            assert!(
                matches!(&tree.objects[0].declared["picked"], Declared::Signal(params) if params.len() == 1 && params[0].name == "index")
            );
            let messages: Vec<&str> = errors.iter().map(|error| error.message.as_str()).collect();
            assert_eq!(messages, ["`nobody` is not an id in this component"]);
        },
    );
}

#[test]
fn what_is_wrong_is_said_where_it_is_written() {
    let source = "import QtQuick\nItem {\n    Item { id: twice }\n    Nothing { id: twice }\n}";
    analyzed(&[("Sample", source)], "Sample", |tree, _, errors| {
        let messages: Vec<(&str, &str)> = errors
            .iter()
            .map(|error| {
                (
                    error.message.as_str(),
                    ljos_syntax::text(source, error.span),
                )
            })
            .collect();
        assert_eq!(
            messages[0],
            (
                "`Nothing` is not a type of anything the file imports",
                "Nothing"
            )
        );
        assert_eq!(messages[1].0, "id `twice` is not unique");
        // An object whose type is unknown is still there, with no type.
        assert!(tree.objects[2].kind.is_none());
    });
}

/// An object of an inline component based on itself would be made of
/// itself with no end, whether anything makes one yet or not (#1660).
#[test]
fn an_inline_component_based_on_itself_is_refused() {
    for (components, expected) in [
        (
            "component Tile: Tile { }\n    Tile { }",
            &[("`Tile` is based on itself", "Tile")][..],
        ),
        (
            "component A: B { }\n    component B: A { }",
            &[
                ("`A` is based on itself, through `B`", "B"),
                ("`B` is based on itself, through `A`", "A"),
            ],
        ),
        (
            "component A: B { }\n    component B: C { }\n    component C: A { }",
            &[
                ("`A` is based on itself, through `B` and `C`", "B"),
                ("`B` is based on itself, through `C` and `A`", "C"),
                ("`C` is based on itself, through `A` and `B`", "A"),
            ],
        ),
        // One based on a cycle is not part of it.
        (
            "component Tile: Tile { }\n    component Wide: Tile { }",
            &[("`Tile` is based on itself", "Tile")],
        ),
        // Nor is one that holds itself, or is named as an import's type.
        ("component Tile: Item { Tile { } }", &[]),
        ("component Rectangle: Item { }\n    Rectangle { }", &[]),
    ] {
        let source = format!("import QtQuick\nItem {{\n    {components}\n}}");
        analyzed(&[("Sample", &source)], "Sample", |_, _, errors| {
            let said: Vec<(&str, &str)> = errors
                .iter()
                .map(|error| {
                    let message = error.message.strip_prefix("the inline component ");
                    (
                        message.unwrap_or(&error.message),
                        ljos_syntax::text(&source, error.span),
                    )
                })
                .collect();
            assert_eq!(said, expected, "{source}");
        });
    }
}

#[test]
fn errors_say_what_kind_of_error_they_are() {
    let source = "import QtQuick\nItem {\n    Item { id: twice }\n    Nothing { id: twice }\n    property alias a: nobody.x\n}";
    analyzed(&[("Sample", source)], "Sample", |_, _, errors| {
        let codes: Vec<&str> = errors.iter().map(|error| error.code.as_str()).collect();
        assert_eq!(
            codes,
            ["unknown-type", "duplicate-id", "unknown-alias-target"]
        );
    });
    let names: Vec<&str> = [
        Code::Syntax,
        Code::UnknownModule,
        Code::UnknownType,
        Code::UnknownProperty,
        Code::UnknownSignal,
        Code::DuplicateId,
        Code::DuplicateName,
        Code::UnknownAliasTarget,
        Code::UnresolvedName,
        Code::Other,
    ]
    .iter()
    .map(|code| code.as_str())
    .collect();
    assert_eq!(
        names,
        [
            "syntax",
            "unknown-module",
            "unknown-type",
            "unknown-property",
            "unknown-signal",
            "duplicate-id",
            "duplicate-name",
            "unknown-alias-target",
            "unresolved-name",
            "semantic",
        ]
    );
    assert_eq!(Error::new("x", Span::default()).code, Code::Other);
}

#[test]
fn a_file_with_syntax_errors_is_kept_for_what_parsed() {
    let mut project = Project::new();
    // The binding after the broken one still parses.
    let source = "import QtQuick\nItem {\n    property int a: 1 +\n    property int b: 2\n    signal done()\n}";
    let errors = project.add("Broken", source).unwrap_err();
    assert!(!errors.is_empty());
    assert!(errors.iter().all(|error| error.code == Code::Syntax));
    assert!(project.has("Broken"));
    assert!(project.is_partial("Broken"));
    assert_eq!(project.diagnostics("Broken"), errors.as_slice());
    let shape = &project.summary("Broken").unwrap().shapes[0];
    assert!(shape.properties.contains_key("b") && shape.signals.contains_key("done"));

    // Adding it again whole forgets what was wrong.
    project.add("Broken", "import QtQuick\nItem {}").unwrap();
    assert!(!project.is_partial("Broken") && project.diagnostics("Broken").is_empty());

    // A file with no root object has nothing to keep.
    project.add("Empty", "import QtQuick\n").unwrap_err();
    assert!(!project.has("Empty") && !project.is_partial("Empty"));
    assert!(!project.diagnostics("Empty").is_empty());
}

#[test]
fn a_name_is_missing_when_every_member_is_known_and_undecided_when_not() {
    let mut project = project(&[
        ("Card", "import QtQuick\nRectangle { property int a: 1 }"),
        ("OnLoose", "import QtQuick\nLoose {}"),
        ("OnCard", "import QtQuick\nCard {}"),
        ("Orphan", "import QtQuick\nNowhere {}"),
    ]);
    // A file the parser kept in part may have declared the name.
    let _ = project.add(
        "Damaged",
        "import QtQuick\nRectangle {\n    property int a: 1 +\n    property int b: 2\n}",
    );
    let _ = project.add("OnDamaged", "import QtQuick\nDamaged {}");
    let runtime = Runtime::new();
    let types = Types::new(&project, &runtime, "OnCard");
    let card = types.find(&["Card"]).unwrap().kind;
    assert!(matches!(types.lookup(&card, "a"), Lookup::Found(_)));
    assert!(matches!(types.lookup(&card, "color"), Lookup::Found(_)));
    assert_eq!(types.lookup(&card, "colr"), Lookup::Missing);
    assert!(types.lookup(&card, "colr").is_missing());
    assert_eq!(types.lookup_signal(&card, "nothing"), Lookup::Missing);
    assert!(matches!(
        types.lookup_signal(&card, "aChanged"),
        Lookup::Found(_)
    ));

    // The runtime does not list all of a type's members.
    let loose = types.find(&["Loose"]).unwrap().kind;
    assert!(matches!(types.lookup(&loose, "known"), Lookup::Found(_)));
    assert_eq!(types.lookup(&loose, "style"), Lookup::Undecided);
    assert_eq!(types.lookup_signal(&loose, "style"), Lookup::Undecided);
    let on_loose = Kind::Component(ljos_front::project::Key {
        file: "OnLoose".into(),
        inline: None,
    });
    assert_eq!(types.lookup(&on_loose, "style"), Lookup::Undecided);

    // A component whose root is not a type is not known either.
    let orphan = Kind::Component(ljos_front::project::Key {
        file: "Orphan".into(),
        inline: None,
    });
    assert_eq!(types.lookup(&orphan, "x"), Lookup::Undecided);

    // A file kept in part: what it kept is found, the rest is undecided.
    assert!(project.is_partial("Damaged"));
    let damaged = Kind::Component(ljos_front::project::Key {
        file: "Damaged".into(),
        inline: None,
    });
    assert!(matches!(types.lookup(&damaged, "b"), Lookup::Found(_)));
    assert_eq!(types.lookup(&damaged, "c"), Lookup::Undecided);
    assert_eq!(types.lookup(&damaged, "colr"), Lookup::Undecided);
    assert!(types.through_partial(&damaged));
    let on_damaged = Kind::Component(ljos_front::project::Key {
        file: "OnDamaged".into(),
        inline: None,
    });
    assert!(types.through_partial(&on_damaged));
    assert!(!types.through_partial(&card));
    assert!(!types.through_partial(&loose));
}

/// A type known by name alone hides one of the runtime's of that name where
/// its module is the one imported last, and nothing is known to be missing
/// from it; a type the module is known to have stays what it is.
#[test]
fn a_type_known_by_its_name_is_undecided_in_everything() {
    let mut project = project(&[
        ("Card", "import QtQuick\nRectangle { property int a: 1 }"),
        ("Bare", "import QtQuick\nItem {}"),
        ("Plain", "import QtQuick\nimport App\nRectangle {}"),
        ("Aliased", "import QtQuick\nimport App as A\nA.Rectangle {}"),
    ]);
    project.add_type("App", "Card", "Card");
    for name in ["Card", "Rectangle", "Dial"] {
        project.add_named_type("App", name);
    }
    let runtime = Runtime::new();

    let plain = Types::new(&project, &runtime, "Plain");
    for name in ["Rectangle", "Dial"] {
        let kind = plain.find(&[name]).unwrap().kind;
        assert!(plain.base(&kind).is_none(), "{name}");
        assert_eq!(plain.lookup(&kind, "colr"), Lookup::Undecided);
        assert_eq!(plain.lookup_signal(&kind, "poked"), Lookup::Undecided);
    }
    let card = plain.find(&["Card"]).unwrap().kind;
    assert!(matches!(plain.lookup(&card, "a"), Lookup::Found(_)));
    assert_eq!(plain.lookup(&card, "b"), Lookup::Missing);
    assert!(plain.find(&["Nothing"]).is_none());

    let aliased = Types::new(&project, &runtime, "Aliased");
    let own = aliased.find(&["A", "Rectangle"]).unwrap().kind;
    assert_eq!(aliased.lookup(&own, "colr"), Lookup::Undecided);
    let theirs = aliased.find(&["Rectangle"]).unwrap().kind;
    assert_eq!(aliased.lookup(&theirs, "colr"), Lookup::Missing);

    let bare = Types::new(&project, &runtime, "Bare");
    assert!(bare.find(&["Dial"]).is_none(), "it does not import App");
}

#[test]
fn the_tree_tells_missing_from_undecided_too() {
    let files = [(
        "Sample",
        "import QtQuick\nItem {\n    property int a\n    signal s()\n    Nope { id: n }\n    Loose { id: l }\n    Rectangle { id: r }\n}",
    )];
    analyzed(&files, "Sample", |tree, types, _| {
        let at = |id: &str| tree.objects.iter().position(|o| o.id == Some(id)).unwrap();
        assert!(matches!(tree.lookup(types, 0, "a"), Lookup::Found(_)));
        assert!(matches!(
            tree.lookup(types, 0, "aChanged"),
            Lookup::Found(_)
        ));
        assert_eq!(tree.lookup(types, 0, "b"), Lookup::Missing);
        assert_eq!(tree.lookup_signal(types, 0, "t"), Lookup::Missing);
        // A property of the same name is not a signal.
        assert_eq!(tree.lookup_signal(types, 0, "a"), Lookup::Missing);
        // Its type is unknown, which was reported: nothing is said of it.
        assert_eq!(tree.lookup(types, at("n"), "width"), Lookup::Undecided);
        assert_eq!(tree.lookup(types, at("l"), "style"), Lookup::Undecided);
        assert_eq!(tree.lookup(types, at("r"), "style"), Lookup::Missing);
        assert_eq!(tree.member(types, at("r"), "style"), None);
    });
}

#[test]
fn an_enum_key_has_the_number_it_is_declared_with() {
    let project = project(&[
        (
            "Theme",
            "import QtQuick\nItem {\n    enum Mode { Light, Dark = 5, Dim }\n    enum Size { Small = 2 }\n    component Inner: Item { enum Flag { On = 7 } }\n}",
        ),
        ("Dark", "import QtQuick\nTheme {}"),
    ]);
    let shape = &project.summary("Theme").unwrap().shapes[0];
    let mode = &shape.enums["Mode"];
    assert_eq!(
        mode.iter()
            .map(|k| (k.name.as_str(), k.value))
            .collect::<Vec<_>>(),
        [("Light", 0), ("Dark", 5), ("Dim", 6)]
    );

    let runtime = Runtime::new();
    // From another file, through a component built on it.
    let types = Types::new(&project, &runtime, "Dark");
    let theme = types.find(&["Theme"]).unwrap().kind;
    let dark = types.find(&["Dark"]).unwrap().kind;
    for kind in [&theme, &dark] {
        assert_eq!(types.enum_value(kind, None, "Dark"), Some(5));
        assert_eq!(types.enum_value(kind, Some("Mode"), "Dim"), Some(6));
        assert_eq!(types.enum_value(kind, Some("Size"), "Small"), Some(2));
        // The scope has to be the enum's own.
        assert_eq!(types.enum_value(kind, Some("Size"), "Dark"), None);
        assert_eq!(types.enum_value(kind, None, "Nobody"), None);
    }
    // An inline component's are its own.
    let inner = types
        .find(&["Theme"])
        .map(|_| {
            Kind::Component(ljos_front::project::Key {
                file: "Theme".into(),
                inline: Some("Inner".into()),
            })
        })
        .unwrap();
    assert_eq!(types.enum_value(&inner, None, "On"), Some(7));
    assert_eq!(types.enum_value(&inner, None, "Dark"), None);

    // A component built on a builtin type has that type's, if it gives them.
    let project = self::project(&[("Own", "import QtQuick\nItem {}")]);
    let types = Types::new(&project, &runtime, "Own");
    let own = types.find(&["Own"]).unwrap().kind;
    assert_eq!(types.enum_value(&own, None, "Center"), Some(1));
    assert_eq!(
        types.enum_value(&own, Some("TransformOrigin"), "TopLeft"),
        Some(0)
    );
    assert_eq!(types.enum_value(&own, Some("Orientation"), "TopLeft"), None);
}

#[test]
fn an_oracle_may_say_more_of_a_type() {
    let runtime = Runtime::new();
    let rectangle = runtime.module_type("QtQuick", "Rectangle").unwrap();
    assert_eq!(
        runtime.property_type(rectangle, "border").as_deref(),
        Some("Border")
    );
    assert_eq!(runtime.property_type(rectangle, "nope"), None);
    assert_eq!(runtime.module(rectangle).as_deref(), Some("QtQuick"));
    let timer = runtime.module_type("QtQuick", "Timer").unwrap();
    assert_eq!(runtime.module(timer).as_deref(), Some("QtQml"));
}

#[test]
fn a_handler_is_of_a_signal_or_of_a_change() {
    assert_eq!(handled("onClicked"), Some("clicked".to_string()));
    assert_eq!(handled("onX"), Some("x".to_string()));
    assert_eq!(handled("only"), None);
    assert_eq!(
        classify("Component.onCompleted", |_| false, |_| false),
        Some(Own::Completed)
    );
    assert_eq!(
        classify("onPicked", |name| name == "picked", |_| false),
        Some(Own::Signal("picked".to_string()))
    );
    assert_eq!(
        classify("onTitleChanged", |_| false, |name| name == "title"),
        Some(Own::Changed("title".to_string()))
    );
    assert_eq!(classify("onWidthChanged", |_| false, |_| false), None);

    analyzed(
        &[(
            "Sample",
            "import QtQuick\nMouseArea { signal picked(int index); property int count }",
        )],
        "Sample",
        |tree, types, _| {
            assert_eq!(
                tree.own(0, "onPicked"),
                Some(Own::Signal("picked".to_string()))
            );
            assert_eq!(
                tree.own(0, "onCountChanged"),
                Some(Own::Changed("count".to_string()))
            );
            assert_eq!(tree.own(0, "onClicked"), None);
            assert_eq!(
                tree.signal(types, 0, "clicked"),
                Some(vec!["mouse".to_string()])
            );
            assert_eq!(tree.signal(types, 0, "countChanged"), Some(vec![]));
            assert!(tree.property(types, 0, &["anchors", "fill"]).is_some());
            assert!(tree.property(types, 0, &["anchors", "nothing"]).is_none());
        },
    );
}

#[test]
fn the_files_a_project_imports_by_path_are_found() {
    let project = project(&[
        (
            "main",
            "import QtQuick\nimport \"content\"\nimport \"lib.js\" as Lib\nItem {}",
        ),
        (
            "content/Clock",
            "import QtQuick\nimport \"../shared\"\nItem {}",
        ),
    ]);
    assert_eq!(project.directories(), ["content", "shared"]);
    assert_eq!(join("content", "../shared/./x"), "shared/x");
    assert_eq!(join("", "../up"), "../up");
    assert_eq!(join("/abs", "x"), "/abs/x");
    assert_eq!(relative("content/Clock", "shared/Hand"), "../shared/Hand");
    assert_eq!(relative("Main", "content/Clock"), "./content/Clock");
}

#[test]
fn a_directory_imported_by_its_file_url_is_the_key_of_where_it_is() {
    let mut project = project(&[
        (
            "Main",
            "import QtQuick\nimport \"file:///app/plugin\"\nItem {}",
        ),
        (
            "parts/Panel",
            "import \"file:///app/odd%20%231%2525%3Fx/\"\nItem {}",
        ),
    ]);
    project.add_place("/app/", "");
    project.add_place("/home/me/notes", "notes");
    assert_eq!(project.directories(), ["odd #1%25?x", "plugin"]);
    // A path is from the file's own directory, as before.
    assert_eq!(project.import_dir("parts/Panel", "../plugin"), "plugin");
    assert_eq!(project.import_dir("x/Main", "file:///app"), "");
    assert_eq!(
        project.import_dir("Main", "file://localhost/app/a/b"),
        "a/b"
    );
    assert_eq!(
        project.import_dir("Main", "file:/home/me/notes/x"),
        "notes/x"
    );
    // Only a whole directory name is a place's.
    assert_eq!(
        project.import_dir("Main", "file:///application/x"),
        "/application/x"
    );
    assert_eq!(
        project.import_dir("Main", "file:///elsewhere"),
        "/elsewhere"
    );
    // The root of the disk is the place of a URL under no other, though
    // said first.
    let mut rooted = self::project(&[]);
    rooted.add_place("/", "");
    rooted.add_place("/app/", "app-key");
    assert_eq!(rooted.import_dir("Main", "file:///app/x"), "app-key/x");
    assert_eq!(
        rooted.import_dir("Main", "file:///elsewhere/x"),
        "elsewhere/x"
    );
    assert_eq!(rooted.import_dir("Main", "file:///C:/x"), "C:/x");
}

#[test]
fn a_name_one_component_has_may_be_used_by_another_as_it_runs() {
    let project = project(&[
        (
            "Main",
            "import QtQuick\nItem { id: window; property int secret; Loader {} }",
        ),
        (
            "Page",
            "import QtQuick\nItem { x: window.x + secret + width + own; property int own }",
        ),
    ]);
    let runtime = Runtime::new();
    let mut names: Vec<String> = project.dynamic_names(&runtime).into_iter().collect();
    names.sort();
    // `width` is what any Item has, and `own` is the file's own.
    assert_eq!(names, ["secret", "window"]);
    let mut mentions: Vec<&String> = project.mentions("Page").collect();
    mentions.sort();
    assert_eq!(mentions, ["secret", "width", "window"]);
}

#[test]
fn a_pragma_is_kept_in_the_summary() {
    let project = project(&[
        (
            "Bound",
            "pragma ComponentBehavior: Bound\nimport QtQuick\nItem {}",
        ),
        (
            "Unbound",
            "pragma ComponentBehavior: Unbound\nimport QtQuick\nItem {}",
        ),
        (
            "Quoted",
            "pragma ComponentBehavior: \"Bound\"\nimport QtQuick\nItem {}",
        ),
    ]);
    assert!(project.summary("Quoted").unwrap().is_bound);
    assert!(project.summary("Bound").unwrap().is_bound);
    assert!(!project.summary("Unbound").unwrap().is_bound);
}

#[test]
fn a_type_of_a_module_of_the_project_is_found_through_its_namespace() {
    let mut project = project(&[
        (
            "Main",
            "import QtQuick\nimport Kit as K\nItem { K.Badge {} }",
        ),
        ("kit/Badge", "import QtQuick\nItem {}"),
    ]);
    project.add_type("Kit", "Badge", "kit/Badge");
    assert!(project.has_module("Kit"));
    assert!(!project.has_module("QtQuick"));
    let runtime = Runtime::new();
    let types = Types::new(&project, &runtime, "Main");
    let found = types.find(&["K", "Badge"]).expect("K.Badge");
    assert_eq!(found.origin, Origin::Namespace);
    assert!(
        matches!(&found.kind, Kind::Component(key) if key.file == "kit/Badge"),
        "{:?}",
        found.kind
    );
    // The module was imported under a name only.
    assert!(types.find(&["Badge"]).is_none());
    assert!(types.find(&["K", "Nothing"]).is_none());
}

/// The file the type written as `path` in the file `from` is.
fn file_of(project: &Project, from: &str, path: &[&str]) -> Option<String> {
    let runtime = Runtime::new();
    let types = Types::new(project, &runtime, from);
    match types.find(path)?.kind {
        Kind::Component(key) => Some(key.file.to_string()),
        kind => panic!("{path:?} is {kind:?}"),
    }
}

/// Qt 6.11.2 and 6.12.1: `features/language/qmldir-types.feature`.
#[test]
fn a_type_a_qmldir_lists_is_one_of_an_import_of_the_directory() {
    let part = "import QtQuick\nItem {}";
    let mut project = project(&[
        (
            "Main",
            "import QtQuick\nimport \"kit\"\nimport \"kit\" as K\nItem {}",
        ),
        (
            "Later",
            "import QtQuick\nimport \"kit\"\nimport \"other\"\nItem {}",
        ),
        ("Shadow", part),
        ("kit/Tag", part),
        ("kit/Taken", part),
        ("kit/Shadow", part),
        ("kit/HiddenFile", part),
        ("other/Thing", part),
        ("kit/deep/Down", part),
    ]);
    let lines = "Badge 1.0 Tag.qml\nTaken 1.0 Tag.qml\nFar 1.0 ../other/Thing.qml\n\
                 Gone 1.0 Gone.qml\ninternal Shadow Shadow.qml\ninternal Hidden HiddenFile.qml\n";
    assert!(project.set_directory_types("kit", qmldir_types(lines)));
    assert!(!project.set_directory_types("kit", qmldir_types(lines)));
    project.set_directory_types("other", qmldir_types("Badge 1.0 Thing.qml\n"));

    let main = |path: &[&str]| file_of(&project, "Main", path);
    for (name, file) in [
        ("Badge", "kit/Tag"),
        ("Tag", "kit/Tag"),
        // The line comes before the file of the name.
        ("Taken", "kit/Tag"),
        ("Far", "other/Thing"),
        ("HiddenFile", "kit/HiddenFile"),
    ] {
        assert_eq!(main(&[name]).as_deref(), Some(file), "{name}");
        assert_eq!(main(&["K", name]).as_deref(), Some(file), "K.{name}");
    }
    // An internal type is hidden, also where a file has the name, and the
    // look goes on to the importer's own.
    assert_eq!(main(&["Hidden"]), None);
    assert_eq!(main(&["K", "Hidden"]), None);
    assert_eq!(main(&["K", "Shadow"]), None);
    assert_eq!(main(&["Shadow"]).as_deref(), Some("Shadow"));
    // One that is not there is no type.
    assert_eq!(main(&["Gone"]), None);

    // The files beside the qmldir have all of them with no import, and
    // those of a directory below have none.
    let own = |name: &str| file_of(&project, "kit/Tag", &[name]);
    assert_eq!(own("Badge").as_deref(), Some("kit/Tag"));
    assert_eq!(own("Hidden").as_deref(), Some("kit/HiddenFile"));
    assert_eq!(own("Shadow").as_deref(), Some("kit/Shadow"));
    assert_eq!(file_of(&project, "kit/deep/Down", &["Badge"]), None);

    // Of two imports the later has the name.
    let later = file_of(&project, "Later", &["Badge"]);
    assert_eq!(later.as_deref(), Some("other/Thing"));
}

#[test]
fn an_internal_type_of_a_module_is_one_of_its_files_alone() {
    let part = "import QtQuick\nItem {}";
    let mut project = project(&[
        (
            "Main",
            "import QtQuick\nimport Kit\nimport Kit as K\nItem {}",
        ),
        ("kit/Outer", part),
        ("kit/Inner", part),
        (
            "kit/deep/Down",
            "import QtQuick\nimport Kit\nimport Kit as K\nItem {}",
        ),
    ]);
    project.add_type("Kit", "Outer", "kit/Outer");
    project.add_type("Kit", "Down", "kit/deep/Down");
    project.add_internal_type("Kit", "Inner", "kit/Inner");

    assert!(file_of(&project, "Main", &["Outer"]).is_some());
    assert_eq!(file_of(&project, "Main", &["Inner"]), None);
    assert_eq!(file_of(&project, "Main", &["K", "Inner"]), None);
    for from in [&["Inner"] as &[&str], &["K", "Inner"]] {
        let found = file_of(&project, "kit/deep/Down", from);
        assert_eq!(found.as_deref(), Some("kit/Inner"), "{from:?}");
    }
    // Said again without the word, it is everybody's.
    project.add_type("Kit", "Inner", "kit/Inner");
    assert!(file_of(&project, "Main", &["Inner"]).is_some());
}

#[test]
fn a_file_that_is_removed_is_forgotten_with_what_was_wrong_with_it() {
    let mut project = Project::new();
    project
        .add("Good", "import QtQuick\nItem {}")
        .expect("it parses");
    assert!(project.add("Bad", "import QtQuick\nItem { ").is_err());
    assert!(!project.diagnostics("Bad").is_empty());
    project.remove("Bad");
    project.remove("Good");
    assert!(project.diagnostics("Bad").is_empty());
    assert!(!project.has("Good"));
    assert!(!project.has("Bad"));
}

#[test]
fn a_property_that_holds_an_enum_takes_a_key() {
    let oracle = ljos_front::QtTypeOracle;
    let item = ljos_front::TypeOracle::module_type(&oracle, "QtQuick", "Item").expect("Item");
    let origin = ljos_front::TypeOracle::property(&oracle, item, "transformOrigin")
        .expect("transformOrigin");
    assert!(origin.takes_key);
    let width = ljos_front::TypeOracle::property(&oracle, item, "width").expect("width");
    assert!(!width.takes_key);
    assert!(ljos_front::Property::<usize>::declared("int", false, false).takes_key);
    assert!(!ljos_front::Property::<usize>::declared("int", true, false).takes_key);
}

/// A type written where a template goes is collected, for the compiler of
/// Ljós's API to write as an object of it; an id, a script and an unknown
/// name are not.
#[test]
fn a_type_named_where_a_template_goes_is_collected() {
    let source = r#"import QtQuick
Item {
    Component { id: card; Text {} }
    property Component named: Rectangle
    property Component byId: card
    ListView { delegate: Text }
    ListView { delegate: card }
    ListView { delegate: Missing }
    ListView { delegate: true ? card : card }
}"#;
    analyzed(&[("Sample", source)], "Sample", |tree, _, _| {
        let collected: Vec<&str> = tree
            .named_templates
            .iter()
            .map(|span| &source[span.start as usize..span.end as usize])
            .collect();
        assert_eq!(
            collected,
            ["property Component named: Rectangle", "delegate: Text"]
        );
    });
}

/// qml6 refuses an object that declares a member twice, at the declaration
/// it reads second: properties first, then signals, then functions.
#[test]
fn a_member_declared_twice_is_an_error_at_its_name() {
    let source = "import QtQuick\nItem {\n    function f() {}\n    property int p\n    signal f()\n    property real p\n    function pChanged() {}\n    function q() {}\n    property int q\n    Item { function f() {} }\n}";
    analyzed(&[("Sample", source)], "Sample", |_, _, errors| {
        let found: Vec<(&str, &str, &str)> = errors
            .iter()
            .map(|error| {
                (
                    error.code.as_str(),
                    &source[error.span.start as usize..error.span.end as usize],
                    error.message.as_str(),
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                (
                    "duplicate-name",
                    "p",
                    "Duplicate property name: the object declares `p` twice"
                ),
                (
                    "duplicate-name",
                    "f",
                    "Duplicate method name: the object declares `f` twice"
                ),
                (
                    "duplicate-name",
                    "pChanged",
                    "Duplicate method name: `pChanged` is the change signal of property `p`"
                ),
            ]
        );
        // The function reported is the one at line 3, not the signal.
        let f = errors.iter().find(|e| e.message.contains("`f`")).unwrap();
        assert_eq!(f.span.start as usize, source.find("f()").unwrap());
    });
}

#[test]
fn what_a_component_writes_on_its_root_is_read_where_it_is_used() {
    let project = project(&[
        (
            "Base",
            "import QtQuick\nNumberAnimation {\n    duration: 300\n    loops: -1\n    easing { type: Easing.OutCubic }\n}",
        ),
        (
            "Quick",
            "import QtQuick\nBase {\n    duration: 80\n    property: \"x\"\n    alwaysRunToEnd: true\n    running: visible && ready\n}",
        ),
    ]);
    let runtime = Runtime::new();
    let types = Types::new(&project, &runtime, "Quick");
    let quick = types.find(&["Quick"]).unwrap().kind;
    let written = |name: &str| types.written_by_components(&quick, name);
    // The nearest component's value is the one an instance has.
    assert_eq!(written("duration"), Some(&BoundValue::Number(80.0)));
    assert_eq!(written("loops"), Some(&BoundValue::Number(-1.0)));
    assert_eq!(
        written("easing.type"),
        Some(&BoundValue::Member("Easing".into(), "OutCubic".into()))
    );
    assert_eq!(written("property"), Some(&BoundValue::String("x".into())));
    assert_eq!(written("alwaysRunToEnd"), Some(&BoundValue::Boolean(true)));
    assert_eq!(written("running"), Some(&BoundValue::Other));
    assert_eq!(written("from"), None);
}

/// What reads the names knows the type that attaches one, not what the file
/// that wrote it imports its module `as`.
#[test]
fn what_a_type_attaches_is_read_by_the_type_s_own_name() {
    let project = project(&[
        (
            "Base",
            "import QtQuick as Q\nQ.Item {\n    Q.Accessible.name: \"Close\"\n    Q.Drag.hotSpot { x: 4 }\n}",
        ),
        ("Close", "import QtQuick\nBase { Keys.enabled: false }"),
    ]);
    let runtime = Runtime::new();
    let types = Types::new(&project, &runtime, "Close");
    let close = types.find(&["Close"]).unwrap().kind;
    let written = |name: &str| types.written_by_components(&close, name);
    assert_eq!(
        written("Accessible.name"),
        Some(&BoundValue::String("Close".into()))
    );
    assert_eq!(written("Drag.hotSpot.x"), Some(&BoundValue::Number(4.0)));
    assert_eq!(written("Keys.enabled"), Some(&BoundValue::Boolean(false)));
}

/// A path is walked name by name, from what a type attaches or from a
/// property of the object's, and the first name that is not there is told.
#[test]
fn a_path_is_followed_to_the_name_that_is_not_there() {
    let source = "import QtQuick as Q\nQ.ListView {\n    Q.Rectangle { }\n}";
    analyzed(&[("Sample", source)], "Sample", |tree, types, _| {
        let missing = |object: usize, path: &str| {
            let path: Vec<&str> = path.split('.').collect();
            let Missing { at, lack } = tree.missing(types, object, &path)?;
            Some(match lack {
                Lack::Member { of, signal: None } => {
                    format!("{} has no {}", types.oracle.name(of), path[at])
                }
                Lack::Member {
                    of,
                    signal: Some(signal),
                } => format!("{} has no signal {signal}", types.oracle.name(of)),
                Lack::Any { type_name, .. } => format!("{type_name} has no members"),
                Lack::Attached {
                    of,
                    signal,
                    instead,
                } => {
                    let of = types.oracle.name(of);
                    let what =
                        signal.map_or(String::new(), |signal| format!("signal {signal} of "));
                    let of = format!("{of} attaches nothing, so no {what}{}", path[at]);
                    instead.map_or(of.clone(), |instead| format!("{of}, but {instead}"))
                }
            })
        };
        for (object, path, said) in [
            (0, "Q.ListView.isCurrentItem", None),
            (0, "Q.ListView.onViewChanged", None),
            (
                0,
                "Q.ListView.nowhere",
                Some("ListViewAttached has no nowhere"),
            ),
            (
                0,
                "Q.ListView.onNowhere",
                Some("ListViewAttached has no signal nowhere"),
            ),
            (
                0,
                "Q.ListView.nowhere.x",
                Some("ListViewAttached has no nowhere"),
            ),
            (1, "border.width", None),
            (1, "border.wdth", Some("Border has no wdth")),
            (1, "anchors.fill.x", None),
            (1, "anchors.fill.nowhere", Some("Item has no nowhere")),
            (
                0,
                "Q.Rectangle.nowhere",
                Some("Rectangle attaches nothing, so no nowhere"),
            ),
            // What a type attaches, one built on it does not.
            (
                0,
                "Q.TreeView.isCurrentItem",
                Some(
                    "TreeView attaches nothing, so no isCurrentItem, but Q.ListView.isCurrentItem",
                ),
            ),
            (
                0,
                "Q.TreeView.onViewChanged",
                Some(
                    "TreeView attaches nothing, so no signal viewChanged of onViewChanged, \
                     but Q.ListView.onViewChanged",
                ),
            ),
            (
                0,
                "Q.TreeView.nowhere",
                Some("TreeView attaches nothing, so no nowhere"),
            ),
            // The first name is the one that is not there, and is no
            // handler with another after it, whatever the last one is.
            (
                0,
                "Q.TreeView.nowhere.onClicked",
                Some("TreeView attaches nothing, so no nowhere"),
            ),
            (
                0,
                "Q.TreeView.onClicked.nowhere",
                Some("TreeView attaches nothing, so no onClicked"),
            ),
            // It attaches what the runtime does not build, which is not
            // the same as nothing.
            (0, "Q.FlexboxLayout.alignSelf", None),
            (0, "Q.FlexboxLayout.onAlignSelfChanged", None),
            // Not all of what it has is described, so what it attaches is
            // not known to be nothing. Nothing was told of it either before
            // a type that attaches nothing was: this holds only that the
            // walk asks `members_known`.
            (0, "Q.Loose.nowhere", None),
        ] {
            assert_eq!(missing(object, path).as_deref(), said, "{path}");
        }
    });
}

/// A handler's arguments are those of the signal of what is before its last
/// name, whether that is a type that attaches, a group or nothing.
#[test]
fn a_handler_is_given_what_the_signal_at_the_end_of_its_path_has() {
    let source = "import QtQuick as Q\nQ.ListView {\n    Q.MouseArea { }\n}";
    analyzed(&[("Sample", source)], "Sample", |tree, types, _| {
        let arguments = |object: usize, path: &[&str], signal: &str| {
            tree.signal_along(types, object, path, signal)
        };
        let mouse = Some(vec!["mouse".to_string()]);
        assert_eq!(arguments(1, &["onClicked"], "clicked"), mouse);
        assert_eq!(
            arguments(0, &["anchors", "fill", "onWidthChanged"], "widthChanged"),
            Some(Vec::new())
        );
        assert_eq!(
            arguments(0, &["Q", "ListView", "onClicked"], "clicked"),
            None
        );
        assert_eq!(arguments(0, &["nowhere", "onClicked"], "clicked"), None);
    });
}

#[test]
fn the_objects_a_component_holds_in_its_root_are_its_instances_too() {
    let project = project(&[
        (
            "Base",
            "import QtQuick\nimport QtQuick.Controls\nToolButton {\n    ToolTip { text: \"Close\" }\n    Behavior on x { NumberAnimation { } }\n    anchors { fill: parent }\n}",
        ),
        (
            "Close",
            "import QtQuick\nBase {\n    Shortcut { sequence: \"Ctrl+W\" }\n}",
        ),
    ]);
    let runtime = Runtime::new();
    let types = Types::new(&project, &runtime, "Close");
    let close = types.find(&["Close"]).unwrap().kind;
    let mut children: Vec<&str> = types.children_by_components(&close).into_iter().collect();
    children.sort_unstable();
    // A `Behavior on x` acts on a property and a group is not an object.
    assert_eq!(children, ["Shortcut", "ToolTip"]);
}
