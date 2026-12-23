//! The QML mode of the parser: the tree it builds and what it rejects.
//! Ported from qml-solid's `tests/parse.rs`.

use ljos_syntax::{
    Allocator, GetSpan, Span,
    ast::{LjosBindingValue, LjosDocument, LjosImportSource, LjosMember, LjosObject},
    js::{Expression, Statement},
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

fn text(source: &str, span: Span) -> &str {
    ljos_syntax::text(source, span)
}

/// The members of `object` as `kind name` lines.
fn members(object: &LjosObject<'_>) -> Vec<String> {
    object
        .members
        .iter()
        .map(|member| match member {
            LjosMember::Object(object) => format!("object {}", object.type_name),
            LjosMember::Binding(binding) => format!("binding {}", binding.name),
            LjosMember::Property(property) => format!("property {}", property.name.name),
            LjosMember::Signal(signal) => format!("signal {}", signal.name.name),
            LjosMember::Function(function) => {
                format!(
                    "function {}",
                    function.id.as_ref().map_or("", |id| id.name.as_str())
                )
            }
            LjosMember::InlineComponent(inline) => format!("component {}", inline.name.name),
            LjosMember::Enum(declaration) => {
                let keys: Vec<_> = declaration
                    .members
                    .iter()
                    .map(|member| format!("{}={}", member.name.name, member.value))
                    .collect();
                format!("enum {} {}", declaration.name.name, keys.join(" "))
            }
        })
        .collect()
}

/// A string is a value as a name is. Its quotes are no part of what it says,
/// and its span has them.
#[test]
fn a_pragmas_values_are_names_and_strings() {
    let allocator = Allocator::default();
    for (list, value, values) in [
        ("Bound", "Bound", &[("Bound", "Bound")][..]),
        (
            r#""My Context""#,
            "My Context",
            &[(r#""My Context""#, "My Context")],
        ),
        (
            "'My  Context'",
            "My  Context",
            &[("'My  Context'", "My  Context")],
        ),
        (
            r#""My\u0020\"Own\"";"#,
            r#"My "Own""#,
            &[(r#""My\u0020\"Own\"""#, r#"My "Own""#)],
        ),
        (r#""""#, "", &[(r#""""#, "")]),
        // One value, not two.
        (r#""a, b""#, "a, b", &[(r#""a, b""#, "a, b")]),
        (
            r#""it's; //1""#,
            "it's; //1",
            &[(r#""it's; //1""#, "it's; //1")],
        ),
        (
            "\"A b\" ,'c',\n  D",
            "A b, c, D",
            &[("\"A b\"", "A b"), ("'c'", "c"), ("D", "D")],
        ),
        ("\n  \"A\"", "A", &[("\"A\"", "A")]),
    ] {
        let source = format!("pragma Translator: {list}\nimport QtQuick\nItem {{}}\n");
        let document = parse(&allocator, &source);
        let pragma = &document.pragmas[0];
        assert_eq!(pragma.value, Some(value), "{list}");
        let found: Vec<_> = pragma
            .values
            .iter()
            .map(|v| (text(&source, v.span), v.text))
            .collect();
        assert_eq!(found, values, "{list}");
        assert_eq!(document.imports.len(), 1, "{list}");
    }
    for refused in [
        "Translator: \"A\" \"B\"",
        "Translator: `A`",
        "\"Singleton\"",
    ] {
        assert!(
            !diagnostics(&format!("pragma {refused}\nItem {{}}\n")).is_empty(),
            "{refused}"
        );
    }
}

/// The spans of the values are the source's, in a document whose `match` or
/// `is` was written away too.
#[test]
fn a_pragmas_values_keep_their_place_beside_match() {
    let allocator = Allocator::default();
    let source = "// `is` below.\npragma Translator: \"My Context\"\nItem { visible: x is 1 }\n";
    let document = parse(&allocator, source);
    assert_eq!(
        text(source, document.pragmas[0].values[0].span),
        "\"My Context\""
    );
}

/// What the pragmas say to the tools that act on them, as measured on Qt.
#[test]
fn what_the_pragmas_say() {
    let allocator = Allocator::default();
    for (pragmas, context) in [
        ("pragma Singleton", None),
        ("pragma Translator: Shared", Some("Shared")),
        ("pragma Translator: \" My Context \"", Some(" My Context ")),
        ("pragma Translator: \"A b\", C", Some("A b")),
        ("pragma Translator: A\npragma Translator: B, C", Some("B")),
        ("pragma Translator: \"\", B", None),
        ("pragma Translator: A\npragma Translator: \"\"", None),
    ] {
        let source = format!("{pragmas}\nItem {{}}\n");
        let document = parse(&allocator, &source);
        assert_eq!(ljos_syntax::translator(&document), context, "{pragmas}");
    }
    for (value, bound) in [
        ("Bound", true),
        ("\"Bound\"", true),
        ("Unbound, 'Bound'", true),
        ("Bound, Unbound", false),
        ("Unbound", false),
        ("\"Unbound, Bound\"", false),
    ] {
        let source = format!("pragma ComponentBehavior: {value}\nItem {{}}\n");
        let document = parse(&allocator, &source);
        assert_eq!(
            ljos_syntax::pragma_says(&document, "ComponentBehavior", "Bound"),
            bound,
            "{value}"
        );
    }
}

#[test]
fn a_string_of_a_pragma_over_two_lines_is_a_literal() {
    let allocator = Allocator::default();
    let source = "pragma Translator: \"My\n  Context\"\nItem { a: `b\nc` }\n";
    let parsed = ljos_syntax::parse(&allocator, source);
    let found: Vec<_> = ljos_syntax::multiline_literals(source, &parsed)
        .into_iter()
        .map(|span| text(source, span))
        .collect();
    assert_eq!(found, ["\"My\n  Context\"", "`b\nc`"]);
}

#[test]
fn header() {
    let allocator = Allocator::default();
    let document = parse(
        &allocator,
        "pragma Singleton\npragma ComponentBehavior: Bound\nimport QtQuick 2.15\nimport QtQuick.Controls as Controls\nimport \"../parts\"\nItem {}\n",
    );
    let pragmas: Vec<_> = document.pragmas.iter().map(|p| (p.name, p.value)).collect();
    assert_eq!(
        pragmas,
        [("Singleton", None), ("ComponentBehavior", Some("Bound"))]
    );
    // A list, which may go on to the next line.
    for list in [
        "Addressable, Assertable",
        "Addressable,Assertable;",
        "Addressable\n  , Assertable",
    ] {
        let source = format!("pragma ValueTypeBehavior: {list}\nimport QtQuick\nItem {{}}\n");
        let document = parse(&allocator, &source);
        let pragmas: Vec<_> = document.pragmas.iter().map(|p| (p.name, p.value)).collect();
        assert_eq!(
            pragmas,
            [("ValueTypeBehavior", Some("Addressable, Assertable"))],
            "{list}"
        );
        assert_eq!(document.imports.len(), 1, "{list}");
    }

    let imports: Vec<_> = document
        .imports
        .iter()
        .map(|import| {
            let source = match &import.source {
                LjosImportSource::Module(name) => name.to_string(),
                LjosImportSource::Path(path) => format!("path {path}"),
            };
            (
                source,
                import.version,
                import.alias.as_ref().map(|alias| alias.name.as_str()),
            )
        })
        .collect();
    assert_eq!(
        imports,
        [
            ("QtQuick".to_string(), Some("2.15"), None),
            ("QtQuick.Controls".to_string(), None, Some("Controls")),
            ("path ../parts".to_string(), None, None),
        ]
    );
    assert_eq!(document.root.type_name.as_simple(), Some("Item"));
}

/// An import goes on over lines and comments until it is done.
#[test]
fn an_import_goes_on_over_lines() {
    let allocator = Allocator::default();
    for (import, module, version, alias) in [
        ("import QtQuick\n2.15", "QtQuick", Some("2.15"), None),
        ("import\n  QtQuick", "QtQuick", None, None),
        (
            "import QtQuick.\n  Controls",
            "QtQuick.Controls",
            None,
            None,
        ),
        ("import QtQuick 2 . 15", "QtQuick", Some("2.15"), None),
        ("import QtQuick 2.\n15", "QtQuick", Some("2.15"), None),
        ("import QtQuick 2 .15", "QtQuick", Some("2.15"), None),
        ("import QtQuick 2", "QtQuick", Some("2"), None),
        ("import QtQuick 254.254", "QtQuick", Some("254.254"), None),
        ("import QtQuick\nas\nQ", "QtQuick", None, Some("Q")),
        (
            "import QtQuick // c\n/* d\n*/ 2.15\nas Q",
            "QtQuick",
            Some("2.15"),
            Some("Q"),
        ),
    ] {
        for end in [
            "\n",
            ";\n",
            "\n;",
            "; ",
            " // e\n",
            " /* e\n */\n",
            "\r",
            "\u{2028}",
        ] {
            let source = format!("{import}{end}Item {{}}\n");
            let document = parse(&allocator, &source);
            let [read] = document.imports.as_slice() else {
                panic!("{source}");
            };
            let LjosImportSource::Module(name) = &read.source else {
                panic!("{source}");
            };
            assert_eq!(name.to_string(), module, "{source}");
            assert_eq!(read.version, version, "{source}");
            let name = read.alias.as_ref().map(|alias| alias.name.as_str());
            assert_eq!(name, alias, "{source}");
            assert_eq!(document.root.type_name.as_simple(), Some("Item"));
        }
    }
}

#[test]
fn a_version_is_one_number_or_two_below_255() {
    for version in [
        "2.15.1", "2.15.", "2.", ".15", "2.015", "2.00", "02", "0x2", "1e1", "2.1_5", "2n", "2 2",
        "2,15", "+2", "255", "2.255", "1000",
    ] {
        let found = diagnostics(&format!("import QtQuick {version}\nItem {{}}\n"));
        assert!(!found.is_empty(), "{version}");
    }
}

#[test]
fn members_of_an_object() {
    let allocator = Allocator::default();
    let source = r#"Item {
    id: root
    property int count: 0
    readonly property string label: "n"
    required property var entry
    default property alias content: body.data
    property list<Item> rows
    signal picked(int index, name: string)
    function bump(by) { count += by }
    component Badge: Text { color: "red" }
    anchors.fill: parent
    font { bold: true }
    Text { text: label }
    Behavior on width { }
}"#;
    let document = parse(&allocator, source);
    assert_eq!(
        members(&document.root),
        [
            "binding id",
            "property count",
            "property label",
            "property entry",
            "property content",
            "property rows",
            "signal picked",
            "function bump",
            "component Badge",
            "binding anchors.fill",
            "object font",
            "object Text",
            "object Behavior",
        ]
    );

    let property = |name: &str| {
        document
            .root
            .members
            .iter()
            .find_map(|member| match member {
                LjosMember::Property(property) if property.name.name == name => Some(property),
                _ => None,
            })
            .unwrap()
    };
    assert!(property("label").is_readonly);
    assert!(property("entry").is_required && property("entry").value.is_none());
    assert!(property("content").is_default);
    let rows = property("rows").type_name.as_ref().unwrap();
    assert!(rows.is_list && rows.name.as_simple() == Some("Item"));

    let LjosMember::Signal(signal) = &document.root.members[6] else {
        panic!()
    };
    let parameters: Vec<_> = signal.params.iter().map(|p| p.name.name.as_str()).collect();
    assert_eq!(parameters, ["index", "name"]);

    let LjosMember::Object(behavior) = &document.root.members[12] else {
        panic!()
    };
    assert_eq!(behavior.on.as_ref().unwrap().to_string(), "width");
}

#[test]
fn final_marks_a_declared_property_that_no_subtype_may_override() {
    let allocator = Allocator::default();
    let document = parse(
        &allocator,
        "Item {\n    final property int a: 1\n    readonly final property int b\n    final readonly property int c\n    required final property int d\n    default final property Item e\n    property int final: 2\n    final property int f\n    final: 3\n}\n",
    );
    let properties: Vec<_> = document
        .root
        .members
        .iter()
        .filter_map(|member| match member {
            LjosMember::Property(p) => Some((
                p.name.name.as_str(),
                p.is_final,
                p.is_readonly,
                p.is_required,
                p.is_default,
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        properties,
        [
            ("a", true, false, false, false),
            ("b", true, true, false, false),
            ("c", true, true, false, false),
            ("d", true, false, true, false),
            ("e", true, false, false, true),
            ("final", false, false, false, false),
            ("f", true, false, false, false),
        ]
    );
    // `final: 3` is a binding of a property called final.
    assert!(matches!(
        document.root.members.last(),
        Some(LjosMember::Binding(binding)) if binding.name.as_simple() == Some("final")
    ));
}

#[test]
fn final_is_said_only_of_a_declared_property() {
    assert!(!diagnostics("Item { final foo }").is_empty());
    assert!(!diagnostics("Item { required final foo }").is_empty());
    assert!(!diagnostics("Item { final property: 1 }").is_empty());
    assert!(diagnostics("Item { property: 1; final: 2 }").is_empty());
    assert!(diagnostics("Item { final property int foo }").is_empty());
    assert!(diagnostics("Item { required foo }").is_empty());
}

#[test]
fn an_enum_counts_from_where_it_is_told() {
    let allocator = Allocator::default();
    let document = parse(
        &allocator,
        "Item {\n    enum Theme { Light, Dark }\n    enum Flag {\n        None = -1,\n        Bold = 0x10,\n        Italic\n    }\n    property int enum: 1\n}\n",
    );
    assert_eq!(
        members(&document.root),
        [
            "enum Theme Light=0 Dark=1",
            "enum Flag None=-1 Bold=16 Italic=17",
            "property enum"
        ]
    );
    assert_eq!(
        diagnostics("Item { enum Theme { Light = 1.5 } }"),
        ["An enum's value is a whole number"]
    );
}

#[test]
fn binding_values() {
    let allocator = Allocator::default();
    let source = r#"Item {
    width: parent.width - 2 * margin
    text: `${count} items`
    cast: (entry as Entry).name
    onPressed: count += 1
    onReleased: { count = 0; done() }
    onMoved: if (active) move()
    onPicked: (index) => select(index)
    delegate: Text { text: modelData }
    states: [ State { name: "a" }, State { name: "b" } ]
    model: [1, 2, 3]
    range: ({ from: 0, to: 9 })
    limits: { "from": 0, "to": 9 }
    onMoved: { count = 0 }
    height: { width }
    onChosen: { if (active) { move() } }
    onLeft: { while (busy) { step() } }
}"#;
    let document = parse(&allocator, source);
    let value = |index: usize| {
        let LjosMember::Binding(binding) = &document.root.members[index] else {
            panic!()
        };
        &binding.value
    };

    // Values are Oxc's own nodes, with spans into the QML file.
    let LjosBindingValue::Expression(width) = value(0) else {
        panic!()
    };
    assert!(matches!(width, Expression::BinaryExpression(_)));
    assert_eq!(text(source, width.span()), "parent.width - 2 * margin");
    let Expression::BinaryExpression(binary) = width else {
        panic!()
    };
    assert_eq!(text(source, binary.left.span()), "parent.width");

    assert!(matches!(
        value(1),
        LjosBindingValue::Expression(Expression::TemplateLiteral(_))
    ));
    assert!(matches!(
        value(2),
        LjosBindingValue::Expression(Expression::StaticMemberExpression(_))
    ));
    assert!(matches!(
        value(3),
        LjosBindingValue::Expression(Expression::AssignmentExpression(_))
    ));
    assert!(matches!(
        value(4),
        LjosBindingValue::Statement(Statement::BlockStatement(_))
    ));
    assert!(matches!(
        value(5),
        LjosBindingValue::Statement(Statement::IfStatement(_))
    ));
    assert!(matches!(
        value(6),
        LjosBindingValue::Expression(Expression::ArrowFunctionExpression(_))
    ));
    let LjosBindingValue::Object(delegate) = value(7) else {
        panic!()
    };
    assert_eq!(members(delegate), ["binding text"]);
    let LjosBindingValue::Objects(states) = value(8) else {
        panic!()
    };
    assert_eq!(states.len(), 2);
    assert!(matches!(
        value(9),
        LjosBindingValue::Expression(Expression::ArrayExpression(_))
    ));
    assert!(matches!(
        value(10),
        LjosBindingValue::Expression(Expression::ParenthesizedExpression(_))
    ));
    // Braces are an object when they start as JSON does, with a string key.
    assert!(matches!(
        value(11),
        LjosBindingValue::Expression(Expression::ObjectExpression(_))
    ));
    assert!(matches!(
        value(12),
        LjosBindingValue::Statement(Statement::BlockStatement(_))
    ));
    assert!(matches!(
        value(13),
        LjosBindingValue::Statement(Statement::BlockStatement(_))
    ));
    // A statement written as a call and a block is no method of that name.
    assert!(matches!(
        value(14),
        LjosBindingValue::Statement(Statement::BlockStatement(_))
    ));
    assert!(matches!(
        value(15),
        LjosBindingValue::Statement(Statement::BlockStatement(_))
    ));
}

#[test]
fn separators_and_comments() {
    let allocator = Allocator::default();
    let source =
        "Item { width: 1; height: 2 // trailing\n /* block */ Text { text: \"a\"; color: \"b\" } }";
    let document = parse(&allocator, source);
    assert_eq!(
        members(&document.root),
        ["binding width", "binding height", "object Text"]
    );
    assert_eq!(text(source, document.root.span), source);
}

#[test]
fn syntax_errors() {
    assert!(!diagnostics("Item { width: }").is_empty());
    assert!(!diagnostics("Item { width: 1").is_empty());
    assert!(!diagnostics("import\nItem {}").is_empty());
    assert!(!diagnostics("Item {} Item {}").is_empty());
    assert!(!diagnostics("").is_empty());
    // Braces that start as JSON does take strings and numbers as keys only;
    // any other braces are a block, where a call and a block need a `;`.
    assert!(!diagnostics("Item { limits: { \"from\": 0, to: 9 } }").is_empty());
    assert!(!diagnostics("Item { tools: { pick(item) { return item } } }").is_empty());
}

#[test]
fn strings_may_span_lines() {
    let allocator = Allocator::default();
    let source = "Item { text: \"one\ntwo\"; other: 'a\\tb\nc' }";
    let document = parse(&allocator, source);
    let value = |index: usize| {
        let LjosMember::Binding(binding) = &document.root.members[index] else {
            panic!()
        };
        let LjosBindingValue::Expression(Expression::StringLiteral(string)) = &binding.value else {
            panic!()
        };
        string.value.as_str()
    };
    assert_eq!(value(0), "one\ntwo");
    assert_eq!(value(1), "a\tb\nc");
}

// What Qt's engine gives for a file saved with other line ends: one line
// feed for each break, as in a template literal.
#[test]
fn a_break_in_a_string_is_one_line_feed() {
    let allocator = Allocator::default();
    let source = "Item { a: \"one\r\ntwo\"; b: 'a\\tb\r\nc\rd'; c: \"x\ry\"; d: \"p\\\r\nq\" }";
    let document = parse(&allocator, source);
    let value = |index: usize| {
        let LjosMember::Binding(binding) = &document.root.members[index] else {
            panic!()
        };
        let LjosBindingValue::Expression(Expression::StringLiteral(string)) = &binding.value else {
            panic!()
        };
        string.value.as_str()
    };
    assert_eq!(value(0), "one\ntwo");
    assert_eq!(value(1), "a\tb\nc\nd");
    assert_eq!(value(2), "x\ny");
    // A backslash before the break joins the lines, as in JavaScript.
    assert_eq!(value(3), "pq");
}

#[test]
fn diagnostics_point_into_the_source() {
    let source = "Item {\n    width: \n}";
    let allocator = Allocator::default();
    let parsed = ljos_syntax::parse(&allocator, source);
    assert!(!parsed.is_ok());
    let first = &parsed.diagnostics[0];
    assert_eq!(first.position(source).0, 3);
    assert_eq!(ljos_syntax::position("ab\ncd", 4), (2, 2));
    // An offset inside a multi-byte character does not split it.
    assert_eq!(ljos_syntax::position("é", 1), (1, 1));
}
