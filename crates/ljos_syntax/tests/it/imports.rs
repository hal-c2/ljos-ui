//! TC39's imports and `export component` (docs/DIALECT.md §4.25): the tree
//! they parse to, a file of components with no root, and the QML imports a
//! script import is lowered to.

use ljos_syntax::{
    Allocator,
    ast::{LjosDocument, LjosImportSource, LjosMember},
};

fn parse<'a>(allocator: &'a Allocator, source: &'a str) -> LjosDocument<'a> {
    let parsed = ljos_syntax::parse(allocator, source);
    let messages: Vec<_> = parsed
        .diagnostics
        .iter()
        .map(|d| d.message.clone())
        .collect();
    assert!(messages.is_empty(), "{messages:?}");
    assert!(!parsed.panicked);
    parsed.document
}

fn diagnostics(source: &str) -> Vec<String> {
    let allocator = Allocator::default();
    let parsed = ljos_syntax::parse(&allocator, source);
    parsed.diagnostics.into_iter().map(|d| d.message).collect()
}

/// Each TC39 import as `type? {names} from spec` or `* as M from spec`.
fn module_imports(document: &LjosDocument<'_>) -> Vec<String> {
    document
        .module_imports
        .iter()
        .map(|import| {
            let what = match &import.namespace {
                Some(namespace) => format!("* as {}", namespace.name),
                None => {
                    let names: Vec<String> = import
                        .names
                        .iter()
                        .map(|name| {
                            let ty = if name.type_only { "type " } else { "" };
                            match &name.local {
                                Some(local) => {
                                    format!("{ty}{} as {}", name.imported.name, local.name)
                                }
                                None => format!("{ty}{}", name.imported.name),
                            }
                        })
                        .collect();
                    format!("{{{}}}", names.join(","))
                }
            };
            let ty = if import.type_only { "type " } else { "" };
            format!("{ty}{what} from {}", import.specifier)
        })
        .collect()
}

/// Each QML import as `path alias lowered`.
fn imports(document: &LjosDocument<'_>) -> Vec<String> {
    document
        .imports
        .iter()
        .map(|import| {
            let source = match &import.source {
                LjosImportSource::Module(name) => name.to_string(),
                LjosImportSource::Path(path) => format!("path {path}"),
            };
            let alias = import.alias.as_ref().map_or("-", |a| a.name.as_str());
            format!("{source} {alias} {}", import.lowered)
        })
        .collect()
}

#[test]
fn named_namespace_and_type_imports_parse_as_written() {
    let allocator = Allocator::default();
    let source = "import Ljos.Controls\n\
                  import { type Filter, none, count as tally } from \"./logic.lts\"\n\
                  import type { Row } from \"./rows.ts\"\n\
                  import * as Parts from \"./parts/\"\n\
                  import { Gauge } from \"./gauges/\"\n\
                  import { Badge, Chip } from \"./Kit.ljos\"\n\
                  Item {}\n";
    let document = parse(&allocator, source);
    assert_eq!(
        module_imports(&document),
        [
            "{type Filter,none,count as tally} from ./logic.lts",
            "type {Row} from ./rows.ts",
            "* as Parts from ./parts/",
            "{Gauge} from ./gauges/",
            "{Badge,Chip} from ./Kit.ljos",
        ]
    );
    // The scripts are read as QML's script imports are, and a namespace of
    // a directory is QML's qualified directory import; a component by name
    // is a type, which the front end resolves.
    assert_eq!(
        imports(&document),
        [
            "Ljos.Controls - false",
            "path ./logic.lts - true",
            "path ./rows.ts - true",
            "path ./parts/ Parts true",
        ]
    );
    let first = &document.module_imports[0];
    assert_eq!(
        &source[first.specifier_span.start as usize..first.specifier_span.end as usize],
        "\"./logic.lts\""
    );
    assert_eq!(first.names[2].local_name(), "tally");
    assert_eq!(first.names[1].local_name(), "none");
}

#[test]
fn a_script_imported_twice_is_read_once() {
    let allocator = Allocator::default();
    let document = parse(
        &allocator,
        "import { a } from \"./m.ts\"\nimport { b } from \"./m.ts\"\nimport * as M from \"./m.ts\"\nItem {}\n",
    );
    assert_eq!(
        imports(&document),
        ["path ./m.ts - true", "path ./m.ts M true"]
    );
}

#[test]
fn type_is_a_name_unless_another_follows() {
    let allocator = Allocator::default();
    let document = parse(
        &allocator,
        "import { type, type as kind, type T } from \"./m.ts\"\nItem {}\n",
    );
    assert_eq!(
        module_imports(&document),
        ["{type,type as kind,type T} from ./m.ts"]
    );
}

#[test]
fn qml_imports_are_not_taken_for_tc39_ones() {
    let allocator = Allocator::default();
    let document = parse(
        &allocator,
        "import QtQuick 2.15\nimport \"logic.js\" as Logic\nItem {}\n",
    );
    assert!(document.module_imports.is_empty());
    assert_eq!(
        imports(&document),
        ["QtQuick - false", "path logic.js Logic false"]
    );
}

#[test]
fn a_type_import_is_tc39_across_a_line_break() {
    // QML's import of a module has nothing but a version or `as` after
    // its name, so `type {` and `type *` are TC39's wherever the line
    // breaks.
    let allocator = Allocator::default();
    let document = parse(
        &allocator,
        "import\n    type { Filter } from \"./m.ts\"\nimport\n    type * as M from \"./m.ts\"\nItem {}\n",
    );
    assert_eq!(
        module_imports(&document),
        ["type {Filter} from ./m.ts", "type * as M from ./m.ts"]
    );
}

/// TC39's import ends as TC39 has it, where a line break inside a comment
/// ends a line, and does not share one with what follows without a `;`.
#[test]
fn a_tc39_import_ends_with_its_line() {
    let import = "import { a } from \"./m.ts\"";
    for end in ["\n", ";", "\n;", " // c\n", " /* c\n */ "] {
        let found = diagnostics(&format!("{import}{end}Item {{}}\n"));
        assert!(found.is_empty(), "{end:?}: {found:?}");
    }
    for more in ["Item {}", "/* c */ Item {}", "import QtQuick\nItem {}"] {
        let found = diagnostics(&format!("{import} {more}\n"));
        assert_eq!(found.len(), 1, "{more}: {found:?}");
        assert!(found[0].contains("Expected `;`"), "{found:?}");
    }
}

#[test]
fn a_default_import_is_refused() {
    let found = diagnostics("import Kit from \"./Kit.ljos\"\nItem {}\n");
    assert!(
        found.iter().any(|m| m.contains("no default import")),
        "{found:?}"
    );
    assert!(!diagnostics("import { a } from logic\nItem {}\n").is_empty());
    assert!(!diagnostics("import { a }\nItem {}\n").is_empty());
}

#[test]
fn a_file_of_components_has_no_root() {
    let allocator = Allocator::default();
    let source = "/// A small round count.\n\
                  export component Badge: Rectangle {\n    required property int count\n}\n\
                  export component Chip: Row { Badge { count: 1 } }\n\
                  component Spacer: Item { width: 4 }\n";
    let document = parse(&allocator, source);
    assert!(document.rootless);
    assert_eq!(document.root.type_name.as_simple(), Some(""));
    let components: Vec<(String, bool)> = document
        .root
        .members
        .iter()
        .map(|member| match member {
            LjosMember::InlineComponent(c) => (c.name.name.to_string(), c.export.is_some()),
            _ => panic!("only components"),
        })
        .collect();
    assert_eq!(
        components,
        [
            ("Badge".to_string(), true),
            ("Chip".to_string(), true),
            ("Spacer".to_string(), false)
        ]
    );
    let LjosMember::InlineComponent(badge) = &document.root.members[0] else {
        unreachable!()
    };
    let export = badge.export.unwrap();
    assert_eq!(
        &source[export.start as usize..export.end as usize],
        "export"
    );
    assert!(source[badge.span.start as usize..].starts_with("export component Badge"));
}

#[test]
fn an_exported_component_inside_a_root() {
    let allocator = Allocator::default();
    let document = parse(
        &allocator,
        "Item {\n    export component Badge: Rectangle { }\n    component Spacer: Item { }\n}\n",
    );
    assert!(!document.rootless);
    let exported: Vec<bool> = document
        .root
        .members
        .iter()
        .map(|member| match member {
            LjosMember::InlineComponent(c) => c.export.is_some(),
            _ => panic!("only components"),
        })
        .collect();
    assert_eq!(exported, [true, false]);
}

#[test]
fn a_file_of_components_holds_components_only_and_exports_one() {
    let found = diagnostics("component Spacer: Item { }\n");
    assert!(
        found
            .iter()
            .any(|m| m.contains("exports at least one component")),
        "{found:?}"
    );
    let found = diagnostics("export component Badge: Rectangle { }\nItem { }\n");
    assert!(
        found.iter().any(|m| m.contains("holds only components")),
        "{found:?}"
    );
    let found = diagnostics("Item {\n    export property int x\n}\n");
    assert!(
        found
            .iter()
            .any(|m| m.contains("stands only before a component")),
        "{found:?}"
    );
}

#[test]
fn spans_survive_the_desugar() {
    // `match` in a binding moves the text the tree is parsed from; every
    // span of an import and an export is the source's again.
    let allocator = Allocator::default();
    let source = "import { a } from \"./m.ts\"\nexport component C: Item {\n    property int n: match (a) { when 1: 2; default: 3 }\n}\n";
    let document = parse(&allocator, source);
    let import = &document.module_imports[0];
    assert_eq!(
        &source[import.specifier_span.start as usize..import.specifier_span.end as usize],
        "\"./m.ts\""
    );
    let LjosMember::InlineComponent(c) = &document.root.members[0] else {
        unreachable!()
    };
    let export = c.export.unwrap();
    assert_eq!(
        &source[export.start as usize..export.end as usize],
        "export"
    );
}
