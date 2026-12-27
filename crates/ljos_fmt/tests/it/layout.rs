//! The layout rules, one case each. Every case is also checked for what the
//! formatter promises of all its output: the same document, and nothing
//! left to do on a second pass.

use ljos_fmt::{Error, Kind, format, format_as, same_tree};
use ljos_syntax::Scripts;

#[track_caller]
fn fmt(source: &str) -> String {
    let out = format(source).unwrap_or_else(|e| panic!("{e}\n{source}"));
    same_tree(source, &out, Scripts::Qml).unwrap_or_else(|e| panic!("{e}\n{out}"));
    assert_eq!(
        format(&out).as_deref(),
        Ok(out.as_str()),
        "a second pass changed it"
    );
    out
}

#[test]
fn one_member_a_line_four_spaces_a_level() {
    let out = fmt("import QtQuick\nItem { width: 10; height: 20\n  Text{text:\"hi\"}\n}\n");
    assert_eq!(
        out,
        "import QtQuick\n\nItem {\n    width: 10\n    height: 20\n    Text {\n        text: \"hi\"\n    }\n}\n"
    );
}

#[test]
fn an_empty_object_is_one_line_unless_a_comment_is_in_it() {
    assert_eq!(
        fmt("Item {\n    Rectangle {\n    }\n}"),
        "Item {\n    Rectangle {}\n}\n"
    );
    assert_eq!(
        fmt("Item {\n    Rectangle {\n   // todo\n    }\n}"),
        "Item {\n    Rectangle {\n        // todo\n    }\n}\n"
    );
    assert_eq!(fmt("Item { /* empty */ }"), "Item { /* empty */\n}\n");
}

#[test]
fn the_brace_comes_up_to_the_type() {
    assert_eq!(
        fmt("Item\n{\n    Text\n    {\n    }\n}\n"),
        "Item {\n    Text {}\n}\n"
    );
}

#[test]
fn one_empty_line_is_kept_between_members_and_none_at_an_edge() {
    let out = fmt("Item {\n\n    width: 1\n\n\n\n    height: 2\n    x: 3\n\n}\n");
    assert_eq!(out, "Item {\n    width: 1\n\n    height: 2\n    x: 3\n}\n");
}

#[test]
fn an_empty_line_follows_the_imports_and_none_is_added_between_them() {
    let out = fmt("pragma Singleton\nimport QtQuick\n\nimport QtQuick.Controls\nItem {}\n");
    assert_eq!(
        out,
        "pragma Singleton\nimport QtQuick\n\nimport QtQuick.Controls\n\nItem {}\n"
    );
    // Nothing to separate: no line is invented.
    assert_eq!(fmt("\n\nItem {}\n\n\n"), "Item {}\n");
}

#[test]
fn pragmas_and_imports_are_spaced_and_not_sorted() {
    let source = "pragma ComponentBehavior:Bound;\npragma ValueTypeBehavior:Addressable ,Assertable\nimport  QtQuick.Controls   as   C ;\nimport QtQuick  2.15\nimport 'parts'  as  P\nimport \"a b/c.js\" as Lib\nItem {}\n";
    assert_eq!(
        fmt(source),
        "pragma ComponentBehavior: Bound\npragma ValueTypeBehavior: Addressable, Assertable\nimport QtQuick.Controls as C\nimport QtQuick 2.15\nimport 'parts' as P\nimport \"a b/c.js\" as Lib\n\nItem {}\n"
    );
}

#[test]
fn a_statement_over_several_lines_goes_on_one() {
    let source = "pragma\n  Strict\nimport QtQuick\n  2 . 15\nimport QtQuick.\n  Controls\n  as\n  C; Item {}\n";
    assert_eq!(
        fmt(source),
        "pragma Strict\nimport QtQuick 2.15\nimport QtQuick.Controls as C\n\nItem {}\n"
    );
    // A comment inside keeps it as it was written.
    let commented = "import QtQuick // for the item\n  2.15\n\nItem {}\n";
    assert_eq!(fmt(commented), commented);
}

#[test]
fn a_pragmas_strings_keep_their_quotes_and_escapes() {
    let source = "pragma Translator:\"My  Context\";\npragma Translator :  'a\\u0020;b' ,C\npragma Translator:\n  \"D\"\nItem {}\n";
    assert_eq!(
        fmt(source),
        "pragma Translator: \"My  Context\"\npragma Translator: 'a\\u0020;b', C\npragma Translator: \"D\"\n\nItem {}\n"
    );
    // A comment inside keeps the line as it was written.
    let commented = "pragma Translator:  \"A\", /* b */  \"C\"\n\nItem {}\n";
    assert_eq!(fmt(commented), commented);
    // The break is part of the string.
    let broken = "pragma Translator: \"My\n  Context\"\n\nItem {}\n";
    assert_eq!(fmt(broken), broken);
}

#[test]
fn comments_keep_their_place() {
    let source = "// A box.\nimport QtQuick // the module\n// The root.\nItem {\n  // how wide\n  width: 10   // in pixels\n  /* and\n     how tall */\n  height: 20\n} // done\n// bye\n";
    assert_eq!(
        fmt(source),
        "// A box.\nimport QtQuick // the module\n\n// The root.\nItem {\n    // how wide\n    width: 10 // in pixels\n    /* and\n       how tall */\n    height: 20\n} // done\n// bye\n"
    );
}

#[test]
fn a_comment_on_the_line_of_the_brace_stays_on_it() {
    let out = fmt("Item { // the root\n    width: 1\n    Text { /* t */ text: \"a\" }\n}\n");
    assert_eq!(
        out,
        "Item { // the root\n    width: 1\n    Text { /* t */\n        text: \"a\"\n    }\n}\n"
    );
}

#[test]
fn a_comment_before_a_member_on_its_line_stays_before_it() {
    assert_eq!(
        fmt("Item {\n    /* w */ width: 1; /* h */ height: 2\n}\n"),
        "Item {\n    /* w */ width: 1 /* h */\n    height: 2\n}\n"
    );
}

#[test]
fn a_comment_where_the_layout_would_write_keeps_the_member_as_written() {
    // Between a name and its value, a type and its brace, or the objects of
    // a list: nowhere to put it but where it is.
    let source = "Item {\n  width /* w */ :   10\n  Text /* t */ {\n      text: \"a\";  color: \"red\"\n  }\n  states: [ State {}, /* s */ State {} ]\n  property int /* p */ n: 1\n  height: 2 /* h */;\n}\n";
    assert_eq!(
        fmt(source),
        "Item {\n    width /* w */ :   10\n    Text /* t */ {\n        text: \"a\"\n        color: \"red\"\n    }\n    states: [ State {}, /* s */ State {} ]\n    property int /* p */ n: 1\n    height: 2 /* h */;\n}\n"
    );
}

#[test]
fn javascript_moves_with_its_member_and_is_not_rewritten() {
    let source = "Item {\n  property int taps;\n  signal tapped();\n  onTapped: {\n      if (taps>2)   taps = 0\n      else\n          taps += 1\n  }\n  function reset(to) { taps=to }\n  width: taps\n      + 1;\n}\n";
    assert_eq!(
        fmt(source),
        "Item {\n    property int taps\n    signal tapped()\n    onTapped: {\n        if (taps>2)   taps = 0\n        else\n            taps += 1\n    }\n    function reset(to) { taps=to }\n    width: taps\n        + 1\n}\n"
    );
}

#[test]
fn a_line_left_of_its_member_comes_to_the_member() {
    let source = "Item {\n        onTapped: {\n    a()\n            b()\n        }\n}\n";
    assert_eq!(
        fmt(source),
        "Item {\n    onTapped: {\n    a()\n        b()\n    }\n}\n"
    );
}

#[test]
fn tabs_before_a_line_count_four_columns() {
    let source = "Item {\n\tonTapped: {\n\t\ta()\n\t}\n}\n";
    assert_eq!(
        fmt(source),
        "Item {\n    onTapped: {\n        a()\n    }\n}\n"
    );
}

#[test]
fn text_over_several_lines_is_not_touched() {
    let source =
        "Text {\n  text: `one\n  two   \n\n      three`\n  property string s: \"a\\\n   b\"\n}\n";
    assert_eq!(
        fmt(source),
        "Text {\n    text: `one\n  two   \n\n      three`\n    property string s: \"a\\\n   b\"\n}\n"
    );
}

#[test]
fn white_space_at_a_line_end_goes() {
    let source = "Item {   \n    onTapped: {   \n        a()  \n   \n        b()\n    }  \n}  \n";
    assert_eq!(
        fmt(source),
        "Item {\n    onTapped: {\n        a()\n\n        b()\n    }\n}\n"
    );
}

#[test]
fn a_list_of_objects_has_a_line_for_each() {
    let source = "Item {\n    states: [ State { name: \"on\" }, State {}, ]\n    transitions: []\n    property list<Item> things: [Item {}]\n}\n";
    assert_eq!(
        fmt(source),
        "Item {\n    states: [\n        State {\n            name: \"on\"\n        },\n        State {}\n    ]\n    transitions: []\n    property list<Item> things: [\n        Item {}\n    ]\n}\n"
    );
}

#[test]
fn values_that_are_objects_are_laid_out_too() {
    let source = "Item {\n    background: Rectangle { color: \"red\" }\n    Behavior   on   x { NumberAnimation{} }\n    font { bold: true; pixelSize: 12 }\n    property Item mark: Item{}\n    component Dot : Rectangle { radius: 2 }\n}\n";
    assert_eq!(
        fmt(source),
        "Item {\n    background: Rectangle {\n        color: \"red\"\n    }\n    Behavior on x {\n        NumberAnimation {}\n    }\n    font {\n        bold: true\n        pixelSize: 12\n    }\n    property Item mark: Item {}\n    component Dot: Rectangle {\n        radius: 2\n    }\n}\n"
    );
}

#[test]
fn declarations_keep_their_words() {
    let source = "Item {\n    default   property alias content: inner.data;\n    required property string title\n    readonly property var o: ({ a: 1 })\n    required   name;\n    signal picked(int index,\n                  name: string);\n    enum Mode { Off, On = 4 }\n    Item { id: inner }\n}\n";
    assert_eq!(
        fmt(source),
        "Item {\n    default property alias content: inner.data\n    required property string title\n    readonly property var o: ({ a: 1 })\n    required name\n    signal picked(int index,\n                  name: string)\n    enum Mode { Off, On = 4 }\n    Item {\n        id: inner\n    }\n}\n"
    );
}

#[test]
fn a_semicolon_stays_where_the_next_line_would_carry_the_expression_on() {
    // `b` and then `in: 1` on the next line is `b in: 1`, which is no QML.
    assert!(format("QtObject {\n    property var a: b\n    in: 1\n}\n").is_err());
    let source = "QtObject { property var a: b; in: 1; x: c; instanceof: 2; inner: 3; }";
    assert_eq!(
        fmt(source),
        "QtObject {\n    property var a: b;\n    in: 1\n    x: c;\n    instanceof: 2\n    inner: 3\n}\n"
    );
}

#[test]
fn windows_line_ends_and_a_byte_order_mark_are_normalised() {
    let out = fmt("\u{feff}import QtQuick\r\nItem {\r\n    width: 1\r\n}\r\n");
    assert_eq!(out, "import QtQuick\n\nItem {\n    width: 1\n}\n");
}

#[test]
fn a_text_that_does_not_parse_is_refused_with_where() {
    let Err(Error::Syntax(errors)) = format("import QtQuick\nItem {\n    width: 10 +\n}\n") else {
        panic!("it was formatted");
    };
    assert!(!errors.is_empty());
    assert_eq!(errors[0].line, 4);
    assert!(!errors[0].message.is_empty());
    assert!(matches!(format(""), Err(Error::Syntax(_))));
    assert!(matches!(format("Item {"), Err(Error::Syntax(_))));
}

#[test]
fn the_same_text_always_gives_the_same_layout() {
    let source = "import QtQuick\nItem { width: 10; Text { text: \"hi\" } // greeting\n}\n";
    let first = fmt(source);
    for _ in 0..3 {
        assert_eq!(fmt(source), first);
    }
    assert_eq!(
        first,
        "import QtQuick\n\nItem {\n    width: 10\n    Text {\n        text: \"hi\"\n    } // greeting\n}\n"
    );
}

#[test]
fn same_tree_tells_a_changed_token_from_changed_spacing() {
    assert!(
        same_tree(
            "Item { width: 1+2 }",
            "Item {\n    width: 1 + 2\n}\n",
            Scripts::Qml
        )
        .is_ok()
    );
    assert!(same_tree("Item { width: 1+2 }", "Item { width: 1+3 }", Scripts::Qml).is_err());
    assert!(same_tree("Item { width: 1 }", "Item { height: 1 }", Scripts::Qml).is_err());
    assert!(same_tree("Item { /* a */ }", "Item { /* b */ }", Scripts::Qml).is_err());
    assert!(
        same_tree(
            "Item { function f() { return 1 } }",
            "Item { function f() { return 2 } }",
            Scripts::Qml
        )
        .is_err()
    );
    assert!(same_tree("import A\nItem {}", "import B\nItem {}", Scripts::Qml).is_err());
    assert!(same_tree("Item {}", "Item {", Scripts::Qml).is_err());
}

/// `match` and `is` are Ljós's script syntax: the formatter keeps them as
/// written, as it keeps every script, and its own check reads them.
#[test]
fn a_match_and_an_is_are_kept_as_written() {
    let laid_out = "import Ljos.Ui\n\nItem {\n    property real gap: 12\n    property string look: match (gap) {\n        when 12: \"wide\";\n        when let n and if (n > 20): \"huge\";\n        default: \"narrow\";\n    }\n    function ok(r: { status: number }): boolean {\n        return r is { status: 200 }\n    }\n}\n";
    assert_eq!(fmt(laid_out), laid_out);
    let squeezed = laid_out.replace("    property string look", "  property string look");
    assert_eq!(fmt(&squeezed).matches("match (gap) {").count(), 1);
}

#[test]
fn a_pipe_is_kept_as_written() {
    let laid_out = "import Ljos.Ui\n\nItem {\n    property real oldPrice: 40\n    property real newPrice: 30\n    readonly property real discountPercent: oldPrice - newPrice |> Math.max(%, 0) / oldPrice * 100 |> Math.round(%)\n    readonly property int left: oldPrice |> % % 3\n    function shown(n: number): string {\n        return n |> (% + 1 |> `${%}`) + \"!\"\n    }\n}\n";
    assert_eq!(fmt(laid_out), laid_out);
    let squeezed = laid_out.replace(
        "    readonly property int left",
        "  readonly property int left",
    );
    assert_eq!(fmt(&squeezed), laid_out);
    let squeezed = laid_out.replace("    function shown", "  function shown");
    assert_eq!(
        fmt(&squeezed)
            .matches("return n |> (% + 1 |> `${%}`) + \"!\"")
            .count(),
        1
    );
}

#[test]
fn tc39_imports_are_one_canonical_line_each() {
    assert_eq!(
        fmt(
            "import Ljos.Controls\nimport {a,type T,  b as c} from \"./m.lts\";\nimport   *  as  P from './parts/'\nItem {}\n"
        ),
        "import Ljos.Controls\nimport { a, type T, b as c } from \"./m.lts\"\nimport * as P from './parts/'\n\nItem {}\n"
    );
    assert_eq!(
        fmt("import type {Row} from \"./rows.ts\"\nItem {}\n"),
        "import type { Row } from \"./rows.ts\"\n\nItem {}\n"
    );
}

#[test]
fn a_file_of_components_keeps_them_at_the_top() {
    assert_eq!(
        fmt(
            "import { gap } from \"./logic.lts\"\n/// A count.\nexport component Badge: Rectangle { width: gap }\n\ncomponent Spacer: Item {}\n"
        ),
        "import { gap } from \"./logic.lts\"\n\n/// A count.\nexport component Badge: Rectangle {\n    width: gap\n}\n\ncomponent Spacer: Item {}\n"
    );
    assert_eq!(
        fmt("Item {\n    export   component Badge: Rectangle {}\n}\n"),
        "Item {\n    export component Badge: Rectangle {}\n}\n"
    );
}

#[test]
fn a_description_stays_with_what_it_describes() {
    // docs/DIALECT.md §4.26: the run keeps its declaration, and the blank
    // line that keeps a run from one stays.
    assert_eq!(
        fmt(
            "/// A dial.\nItem {\n  /// How full.\n  ///\n  /// Clamped.\n  property real level: 0\n\n\n  /// Kept apart.\n\n  signal released()\n}\n"
        ),
        "/// A dial.\nItem {\n    /// How full.\n    ///\n    /// Clamped.\n    property real level: 0\n\n    /// Kept apart.\n\n    signal released()\n}\n"
    );
}

#[test]
fn a_description_that_moved_is_not_the_same_document() {
    let source = "Item {\n    /// How full.\n    property real level: 0\n}\n";
    let moved = "Item {\n    /// How full.\n\n    property real level: 0\n}\n";
    let said = same_tree(source, moved, Scripts::Qml).expect_err("the description moved");
    assert!(said.contains("`///`"), "{said}");
}

/// The mode says what a `<` after a name is, to the layout as to the
/// compiler: QML compares, and a typed file has type arguments.
#[test]
fn a_less_than_is_read_as_its_file_is() {
    let javascript = "pragma Scripts: JavaScript\nimport Ljos.Ui\n\n";
    for (kind, head, typed) in [
        (Kind::Ljos, "import Ljos.Ui\n\n", true),
        (Kind::Ljos, javascript, false),
        (Kind::Qml, "import QtQuick\n\n", false),
    ] {
        let either = format!("{head}Item {{\n    p: a < b > (c)\n}}\n");
        assert_eq!(format_as(kind, &either).as_deref(), Ok(either.as_str()));
        let arguments = format!("{head}Item {{\n    p: new Map<string, number>()\n}}\n");
        match format_as(kind, &arguments) {
            Ok(out) => assert!(typed && out == arguments, "{out}"),
            Err(e) => assert!(!typed && matches!(e, Error::Syntax(_)), "{e}"),
        }
    }
    // Two texts are compared as their file is read, too.
    let compares = "Item { p: a < b > (c) }\n";
    let in_parentheses = "Item { p: (a < b) > (c) }\n";
    assert_eq!(same_tree(compares, in_parentheses, Scripts::Qml), Ok(()));
    assert!(same_tree(compares, in_parentheses, Scripts::Typed).is_err());
}

/// The mode says what a line that starts with `as` is, to the layout as to
/// the compiler: QML's cast, or a statement of a typed file.
#[test]
fn a_line_that_starts_with_as_is_read_as_its_file_is() {
    let body = "Item {\n    function f() {\n        count()\n        as(value)\n    }\n}\n";
    for (kind, head) in [
        (Kind::Ljos, "import Ljos.Ui\n\n"),
        (Kind::Ljos, "pragma Scripts: JavaScript\nimport Ljos.Ui\n\n"),
        (Kind::Qml, "import QtQuick\n\n"),
    ] {
        let source = format!("{head}{body}");
        assert_eq!(format_as(kind, &source).as_deref(), Ok(source.as_str()));
    }
    let cast = "import Ljos.Ui\n\nItem {\n    function f() {\n        return held\n            as Item\n    }\n}\n";
    assert!(matches!(format_as(Kind::Ljos, cast), Err(Error::Syntax(_))));
    // Two texts are compared as their file is read, too.
    assert_eq!(same_tree(cast, cast, Scripts::Qml), Ok(()));
    assert!(same_tree(cast, cast, Scripts::Typed).is_err());
    assert_eq!(fmt(cast), cast);
    let javascript = format!("pragma Scripts: JavaScript\n{cast}");
    assert_eq!(
        format_as(Kind::Ljos, &javascript).as_deref(),
        Ok(javascript.as_str())
    );
}
