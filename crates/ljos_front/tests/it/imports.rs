//! What a `.ljos` file's TC39 imports and its prelude lead to, and what is
//! said when they lead nowhere or to two things (docs/DIALECT.md §4.24,
//! §4.25).

use crate::oracle;

use ljos_front::{
    Code, Error,
    names::{Names, Target},
    project::{Project, Source},
    scope::Tree,
    types::{Kind, Origin, Types},
};
use ljos_syntax::Allocator;
use oracle::Runtime;

/// A project of `files`, each `.ljos` one unless its key ends in `.qml`
/// (the key itself has no extension, as a file's key never does).
fn project(files: &[(&str, &str)]) -> Project {
    let mut project = Project::new();
    for (file, source) in files {
        let added = match file.strip_suffix(".qml") {
            Some(key) => project.add(key, source),
            None => project.add_ljos(file, source),
        };
        added.unwrap_or_else(|errors| panic!("{file}: {errors:?}"));
    }
    project
}

fn key(file: &str) -> &str {
    file.strip_suffix(".qml").unwrap_or(file)
}

/// Where the type `written` of the file `name` comes from, and which
/// component it is if it is one.
fn found(files: &[(&str, &str)], name: &str, written: &str) -> Option<(Origin, Option<String>)> {
    let project = project(files);
    let runtime = Runtime::new();
    let types = Types::new(&project, &runtime, key(name));
    let parts: Vec<&str> = written.split('.').collect();
    types.find(&parts).map(|found| {
        let component = match found.kind {
            Kind::Component(key) => Some(match key.inline {
                Some(inline) => format!("{}/{inline}", key.file),
                None => key.file,
            }),
            Kind::Builtin(_) => None,
        };
        (found.origin, component)
    })
}

/// What is said of the file `name`, as `code: message`.
fn messages(files: &[(&str, &str)], name: &str) -> Vec<String> {
    analyzed(files, name, |_, _, errors| {
        errors
            .iter()
            .map(|error| format!("{}: {}", error.code.as_str(), error.message))
            .collect()
    })
}

fn analyzed<R>(
    files: &[(&str, &str)],
    name: &str,
    check: impl FnOnce(&Tree<'_, usize>, Types<'_, Runtime>, &[Error]) -> R,
) -> R {
    let project = project(files);
    let runtime = Runtime::new();
    let types = Types::new(&project, &runtime, key(name));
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

const KIT: &str = "/// Parts of a shop.\n\
                   export component Badge: Rectangle {\n    property int count\n}\n\
                   export component Chip: Item {}\n\
                   component Spacer: Item {}\n";

fn component(file: &str) -> Option<(Origin, Option<String>)> {
    Some((Origin::File(key(file).to_string()), Some(file.to_string())))
}

#[test]
fn the_types_behind_an_import_name_are_those_it_finds_by_name() {
    let files = [
        (
            "app/Main.qml",
            "import QtQuick as Q\nimport \"parts\" as Parts\nimport Nowhere as N\n\
             Q.Item { }\n",
        ),
        ("app/parts/Dial.qml", "import QtQuick\nItem { }\n"),
        ("app/parts/Badge.qml", "import QtQuick\nItem { }\n"),
        ("app/Other.qml", "import QtQuick\nItem { }\n"),
    ];
    let project = project(&files);
    let runtime = Runtime::new();
    let types = Types::new(&project, &runtime, "app/Main");
    let names = |alias: &str| -> Vec<String> {
        let behind = types.types_behind(alias).into_iter();
        behind.map(|(name, _)| name).collect()
    };
    assert_eq!(names("Parts"), ["Badge", "Dial"]);
    let native = names("Q");
    assert!(native.contains(&"ListView".to_string()), "{native:?}");
    assert!(native.is_sorted(), "{native:?}");
    for name in &native {
        assert!(types.find(&["Q", name]).is_some(), "{name}");
    }
    assert!(names("N").is_empty() && names("Missing").is_empty());
}

#[test]
fn a_component_imported_by_name_is_the_one_its_file_exports() {
    let files = [
        (
            "app/Main",
            "import { Badge } from \"./Kit.ljos\"\nItem { Badge {} }\n",
        ),
        ("app/Kit", KIT),
    ];
    assert_eq!(
        found(&files, "app/Main", "Badge"),
        Some((Origin::File("app/Kit".into()), Some("app/Kit/Badge".into())))
    );
    assert!(
        messages(&files, "app/Main").is_empty(),
        "{:?}",
        messages(&files, "app/Main")
    );
}

#[test]
fn a_name_imported_as_another_is_found_by_the_other() {
    let files = [
        (
            "Main",
            "import { Badge as ShopBadge } from \"./Kit.ljos\"\nItem { ShopBadge {} }\n",
        ),
        ("Kit", KIT),
    ];
    assert_eq!(
        found(&files, "Main", "ShopBadge"),
        Some((Origin::File("Kit".into()), Some("Kit/Badge".into())))
    );
    assert_eq!(found(&files, "Main", "Badge"), None);
}

#[test]
fn a_file_imported_by_name_is_its_own_component() {
    let files = [
        (
            "app/Main",
            "import { Card } from \"./ui/Card.ljos\"\nItem { Card {} }\n",
        ),
        ("app/ui/Card", "Rectangle {}\n"),
        ("app/ui/Old.qml", "import QtQuick\nItem {}\n"),
    ];
    assert_eq!(found(&files, "app/Main", "Card"), component("app/ui/Card"));
    let files = [
        (
            "app/Main",
            "import { Old } from \"./ui/Old.qml\"\nItem { Old {} }\n",
        ),
        ("app/ui/Old.qml", "import QtQuick\nItem {}\n"),
    ];
    assert_eq!(found(&files, "app/Main", "Old"), component("app/ui/Old"));
}

#[test]
fn a_directory_gives_its_files_by_name_and_a_star_reaches_its_exports() {
    let files = [
        (
            "app/Main",
            "import { Card } from \"./parts/\"\nimport * as Kit from \"./Kit.ljos\"\n\
             Item { Card {} Kit.Chip {} }\n",
        ),
        ("app/parts/Card", "Rectangle {}\n"),
        ("app/Kit", KIT),
    ];
    assert_eq!(
        found(&files, "app/Main", "Card"),
        component("app/parts/Card")
    );
    let (origin, chip) = found(&files, "app/Main", "Kit.Chip").expect("Kit.Chip");
    assert_eq!(origin, Origin::Namespace);
    assert_eq!(chip.as_deref(), Some("app/Kit/Chip"));
    // A component that is not exported is the file's own.
    assert_eq!(found(&files, "app/Main", "Kit.Spacer"), None);
    assert!(
        messages(&files, "app/Main").is_empty(),
        "{:?}",
        messages(&files, "app/Main")
    );
}

#[test]
fn a_component_a_file_does_not_export_is_said_with_what_it_does() {
    let files = [
        (
            "Main",
            "import * as Kit from \"./Kit.ljos\"\nItem { Kit.Spacer {} }\n",
        ),
        ("Kit", KIT),
    ];
    let said = messages(&files, "Main");
    assert!(
        said.iter().any(|said| said
            == "unknown-type: `Kit.Spacer` is not exported by `Kit.ljos`, which exports `Badge` and `Chip`"),
        "{said:?}"
    );
    let files = [
        (
            "Main",
            "import { Spacer } from \"./Kit.ljos\"\nItem { Spacer {} }\n",
        ),
        ("Kit", KIT),
    ];
    let said = messages(&files, "Main");
    assert!(
        said.iter()
            .any(|said| said.contains("`Spacer` is not exported by `Kit.ljos`")),
        "{said:?}"
    );
}

#[test]
fn a_file_of_components_is_no_type() {
    let files = [("Main", "Item { Kit {} }\n"), ("Kit", KIT)];
    assert_eq!(found(&files, "Main", "Kit"), None);
    let said = messages(&files, "Main");
    assert!(
        said.iter().any(|said| said
            == "unknown-type: `Kit` is `Kit.ljos`, a file of components and no type: it exports `Badge` and `Chip`"),
        "{said:?}"
    );
    // Its root holds its components and is typed as what holds them.
    let (origin, component) = found(&files, "Kit", "").expect("the holder");
    assert!(matches!(origin, Origin::Module(_)), "{origin:?}");
    assert_eq!(component, None);
}

#[test]
fn the_prelude_is_seen_without_an_import_unless_the_file_says_none() {
    let files = [("Main", "Rectangle { Timer {} }\n")];
    assert_eq!(
        found(&files, "Main", "Rectangle"),
        Some((Origin::Module("Ljos.Ui".into()), None))
    );
    assert_eq!(
        found(&files, "Main", "Timer"),
        Some((Origin::Module("Ljos.Core".into()), None))
    );
    assert!(
        messages(&files, "Main").is_empty(),
        "{:?}",
        messages(&files, "Main")
    );

    let files = [("Main", "pragma Prelude: none\nRectangle {}\n")];
    assert_eq!(found(&files, "Main", "Rectangle"), None);
    let said = messages(&files, "Main");
    assert!(
        said.iter().any(|said| said.starts_with("unknown-type: ")),
        "{said:?}"
    );

    // A `.qml` file has no prelude.
    let files = [("Main.qml", "Rectangle {}\n")];
    assert_eq!(found(&files, "Main.qml", "Rectangle"), None);
}

#[test]
fn a_file_beside_another_comes_before_the_prelude_and_says_so() {
    let files = [("Main", "Item { Text {} }\n"), ("Text", "Rectangle {}\n")];
    assert_eq!(found(&files, "Main", "Text"), component("Text"));
    let said = messages(&files, "Main");
    assert_eq!(
        said,
        [
            "prelude-shadow: `Text` is `Text.ljos` beside this file, which hides the prelude's `Text`; import it by name to say so"
        ]
    );

    // Imported by name, it is what the file means.
    let files = [
        (
            "Main",
            "import { Text } from \"./Text.ljos\"\nItem { Text {} }\n",
        ),
        ("Text", "Rectangle {}\n"),
    ];
    assert_eq!(found(&files, "Main", "Text"), component("Text"));
    assert!(
        messages(&files, "Main").is_empty(),
        "{:?}",
        messages(&files, "Main")
    );
}

#[test]
fn two_imports_that_give_one_name_clash_at_the_second() {
    let files = [
        (
            "Main",
            "import { Badge } from \"./Kit.ljos\"\nimport { Badge } from \"./Shop.ljos\"\nItem {}\n",
        ),
        ("Kit", KIT),
        ("Shop", "export component Badge: Item {}\n"),
    ];
    let said = messages(&files, "Main");
    assert_eq!(
        said,
        [
            "import-clash: `./Kit.ljos` and `./Shop.ljos` both give `Badge`; import one of them under another name (`import { Badge as ShopBadge }`)"
        ]
    );
    let errors = analyzed(&files, "Main", |_, _, errors| errors.to_vec());
    let source = files[0].1;
    let span = errors[0].span;
    assert_eq!(&source[span.start as usize..span.end as usize], "Badge");
    // The second import's name, not the first's.
    assert!(span.start as usize > source.find('\n').unwrap());
}

#[test]
fn a_name_imported_that_the_file_declares_is_said() {
    let files = [(
        "Main",
        "import { total } from \"./shop.ts\"\nItem {\n    property int total\n}\n",
    )];
    let said = messages(&files, "Main");
    assert_eq!(
        said,
        ["import-shadow: `total` is imported, and is also a property of the file"]
    );
}

#[test]
fn a_value_imported_from_a_script_is_that_scripts() {
    let source = "import { total, type Order } from \"./shop.ts\"\nItem {\n    width: total\n}\n";
    let files = [("Main", source)];
    analyzed(&files, "Main", |tree, types, errors| {
        assert!(errors.is_empty(), "{errors:?}");
        let names = Names { tree, types };
        let offset = source.find("width").unwrap() as u32;
        let resolution = names.lookup("total", offset).expect("total");
        match resolution.target {
            Some(Target::Imported { specifier, name }) => {
                assert_eq!((specifier.as_str(), name.as_str()), ("./shop.ts", "total"));
            }
            other => panic!("{other:?}"),
        }
        // A type is no value.
        let order = names.lookup("Order", offset).map(|found| found.target);
        assert!(
            !matches!(order, Some(Some(Target::Imported { .. }))),
            "{order:?}"
        );
    });
}

/// A type a file exports is qualified by the file's name, or by the name it
/// is imported whole under, where a member it attaches is written too.
#[test]
fn what_an_exported_type_attaches_is_of_that_type() {
    let kit = "export component View: ListView {}\n";
    let beside = [("Main.qml", "import QtQuick\nItem {}\n"), ("Kit", kit)];
    let whole = [
        (
            "app/Main",
            "import * as Kit from \"../parts/Kit.ljos\"\nItem {}\n",
        ),
        ("parts/Kit", kit),
    ];
    for (files, name) in [(&beside, "Main.qml"), (&whole, "app/Main")] {
        analyzed(files, name, |tree, types, _| {
            let of = |path: &[&str]| types.attached_path(path).map(|(of, _)| of.join("."));
            let lacks = |path: &[&str]| tree.missing(types, 0, path).map(|missing| missing.at);
            assert_eq!(
                of(&["Kit", "View", "isCurrentItem"]).as_deref(),
                Some("Kit.View"),
                "{name}"
            );
            assert_eq!(lacks(&["Kit", "View", "isCurrentItem"]), None, "{name}");
            assert_eq!(lacks(&["Kit", "View", "nowhere"]), Some(2), "{name}");
        });
    }
    // One that is not exported is told as that where the name can be
    // nothing but what holds types.
    analyzed(&whole, "app/Main", |_, types, _| {
        let path = ["Kit", "Spacer", "isCurrentItem"];
        assert_eq!(types.attached_path(&path).unwrap().0, ["Kit", "Spacer"]);
    });
}

#[test]
fn a_qml_file_reaches_a_ljos_files_components_as_qt_reaches_its_own() {
    let files = [
        (
            "Main.qml",
            "import QtQuick\nItem { Kit.Badge {} Kit.Spacer {} }\n",
        ),
        ("Kit", KIT),
    ];
    // What a `.ljos` file does not export, no file reaches.
    let (origin, badge) = found(&files, "Main.qml", "Kit.Badge").expect("Kit.Badge");
    assert_eq!(origin, Origin::Namespace);
    assert_eq!(badge.as_deref(), Some("Kit/Badge"));
    assert_eq!(found(&files, "Main.qml", "Kit.Spacer"), None);
    let errors = analyzed(&files, "Main.qml", |_, _, errors| errors.to_vec());
    assert!(
        errors
            .iter()
            .any(|error| error.code == Code::UnknownType && error.message.contains("Spacer")),
        "{errors:?}"
    );
}

/// What is said of `source`, the file `name` of `project`, as `code:
/// message`.
fn said_in(project: &Project, name: &str, source: &str) -> Vec<String> {
    let runtime = Runtime::new();
    let types = Types::new(project, &runtime, name);
    let allocator = Allocator::default();
    let parsed = ljos_syntax::parse(&allocator, source);
    assert!(parsed.is_ok(), "{:?}", parsed.diagnostics);
    let mut errors = Vec::new();
    Tree::analyze(&parsed.document, types, &mut errors);
    errors
        .iter()
        .map(|error| format!("{}: {}", error.code.as_str(), error.message))
        .collect()
}

#[test]
fn a_component_of_another_s_name_inside_the_file_leaves_the_export_exported() {
    let files = [
        (
            "Main",
            "import { Badge } from \"./Kit.ljos\"\nItem { Badge {} }\n",
        ),
        (
            "Kit",
            "Item {\n    export component Badge: Rectangle {}\n    Item {\n        component Badge: Item {}\n    }\n}\n",
        ),
    ];
    assert_eq!(
        found(&files, "Main", "Badge"),
        Some((Origin::File("Kit".into()), Some("Kit/Badge".into())))
    );
}

#[test]
fn a_name_imported_from_a_file_that_does_not_export_it_is_not_the_prelude_s() {
    let files = [
        (
            "Main",
            "import { Text } from \"./Kit.ljos\"\nItem { Text {} }\n",
        ),
        ("Kit", KIT),
    ];
    assert_eq!(found(&files, "Main", "Text"), None);
    let said = messages(&files, "Main");
    assert!(
        said.iter()
            .any(|said| said.contains("`Text` is not exported by `Kit.ljos`")),
        "{said:?}"
    );
}

#[test]
fn a_star_import_of_a_directory_owns_its_name() {
    // `Kit` beside the file is not what `Kit.` means once the file says
    // what `Kit` is.
    let files = [
        (
            "app/Main",
            "import * as Kit from \"./parts/\"\nItem { Kit.Card {} }\n",
        ),
        ("app/parts/Card", "Rectangle {}\n"),
        ("app/Kit", KIT),
    ];
    assert_eq!(
        found(&files, "app/Main", "Kit.Card").map(|(_, component)| component),
        Some(Some("app/parts/Card".into()))
    );
    assert_eq!(found(&files, "app/Main", "Kit.Badge"), None);
}

#[test]
fn a_module_s_file_of_components_gives_them_under_its_name() {
    // A `qmldir` line `Widgets 1.0 Widgets.ljos` (docs/DIALECT.md §4.25).
    let main = "import Shop\nItem { Widgets.Badge {} }\n";
    let mut project = project(&[("app/Main", main), ("lib/Widgets", KIT)]);
    project.add_type("Shop", "Widgets", "lib/Widgets");
    let runtime = Runtime::new();
    let types = Types::new(&project, &runtime, "app/Main");
    let found = types.find(&["Widgets", "Badge"]).expect("Widgets.Badge");
    assert_eq!(found.origin, Origin::Namespace);
    match found.kind {
        Kind::Component(key) => assert_eq!(
            (key.file.as_str(), key.inline.as_deref()),
            ("lib/Widgets", Some("Badge"))
        ),
        Kind::Builtin(_) => panic!("a builtin"),
    }
    assert!(types.find(&["Widgets", "Spacer"]).is_none());
    assert_eq!(said_in(&project, "app/Main", main), Vec::<String>::new());
}

#[test]
fn a_module_the_file_imports_and_a_name_imported_clash() {
    let main = "import Shop\nimport { Badge } from \"./Kit.ljos\"\nItem { Badge {} }\n";
    let mut project = project(&[
        ("Main", main),
        ("Kit", KIT),
        ("lib/Badge", "Rectangle {}\n"),
    ]);
    project.add_type("Shop", "Badge", "lib/Badge");
    assert_eq!(
        said_in(&project, "Main", main),
        [
            "import-clash: `Shop` and `./Kit.ljos` both give `Badge`; import one of them under another name (`import { Badge as KitBadge }`)"
        ]
    );
    // A module of the runtime's the file writes clashes too; the prelude,
    // which it does not write, comes last and gives way (§4.24).
    let files = [
        (
            "Main",
            "import QtQuick\nimport { Text } from \"./ui/Text.ljos\"\nItem { Text {} }\n",
        ),
        ("ui/Text", "Item {}\n"),
    ];
    let said = messages(&files, "Main");
    assert!(
        said.len() == 1
            && said[0].starts_with("import-clash: `QtQuick` and `./ui/Text.ljos` both give `Text`"),
        "{said:?}"
    );
    let files = [
        (
            "Main",
            "import { Text } from \"./ui/Text.ljos\"\nItem { Text {} }\n",
        ),
        ("ui/Text", "Item {}\n"),
    ];
    assert_eq!(messages(&files, "Main"), Vec::<String>::new());
}

#[test]
fn a_namespace_may_be_named_in_lower_case() {
    let source = "import * as logic from \"./logic.ts\"\nItem {\n    width: logic.total\n}\n";
    let files = [("Main", source)];
    analyzed(&files, "Main", |tree, types, errors| {
        assert!(errors.is_empty(), "{errors:?}");
        let names = Names { tree, types };
        let offset = source.find("width").unwrap() as u32;
        let target = names.lookup("logic", offset).and_then(|found| found.target);
        assert!(
            matches!(&target, Some(Target::Namespace(Source::Path(path))) if path == "./logic.ts"),
            "{target:?}"
        );
    });
}
