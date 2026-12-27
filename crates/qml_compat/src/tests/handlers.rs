//! The names a handler's script has from the signal it handles, which stay
//! as written whatever member of the name Ljós renames (#2080).

use super::*;

/// The lowered text of a `Rectangle` with a `shown` and `members`.
fn rectangle(members: &str) -> String {
    lowered(&source(members))
}

fn source(members: &str) -> String {
    format!(
        "import QtQuick\nRectangle {{\n    id: root\n    property string shown\n    {members}\n}}\n"
    )
}

/// The first reason a file with `members` is kept for.
fn kept(members: &str, locals: &dyn Fn(&str) -> Option<Root>) -> Cause {
    match lower(&source(members), &locals) {
        Outcome::Kept(kept) => kept.cause,
        other => panic!("lowered: {other:?}"),
    }
}

fn lowered_beside(members: &str, locals: &dyn Fn(&str) -> Option<Root>) -> String {
    match lower(&source(members), &locals) {
        Outcome::Lowered(lowered) => lowered.text,
        other => panic!("not lowered: {other:?}"),
    }
}

/// The issue's own file, and every way a handler finds its signal in the
/// file it is written in.
#[test]
fn a_signal_s_parameter_named_as_a_renamed_member_is_read_as_it() {
    for members in [
        "signal picked(string color); onPicked: shown = color",
        "signal picked(string color); onPicked: { if (color) shown = color }",
        "signal picked(string color); Connections { onPicked: shown = color }",
        "signal picked(string color); Connections { target: root; onPicked: shown = color }",
        "component Picker: Item { signal picked(string color) }\n    Picker { onPicked: shown = color }",
        "component Picker: Item { signal picked(string color) }\n    component Own: Picker { }\n    \
         Own { onPicked: root.shown = color }",
        "Item { id: other; signal picked(string color) }\n    \
         Connections { target: other; onPicked: shown = color }",
        // The name begins with an underscore, and the letter after it is
        // the one a handler has in capitals.
        "signal _picked(string color); on_Picked: shown = color",
    ] {
        let text = rectangle(members);
        assert!(text.contains("shown = color"), "{members}: {text}");
    }
}

/// The same script where the signal has no such parameter reads the
/// object's member, which has Ljós's name.
#[test]
fn a_member_a_handler_reads_is_still_renamed() {
    for members in [
        "Component.onCompleted: shown = color",
        "signal picked(string hue); onPicked: shown = color",
        "property int count; onCountChanged: shown = color",
        "onWidthChanged: shown = color",
        "signal picked(string color); onPicked: () => { shown = color }",
        "signal picked(string color); function f() { shown = color }",
    ] {
        let text = rectangle(members);
        assert!(text.contains("shown = fill"), "{members}: {text}");
    }
}

/// A handler that is a function names its parameters itself, and they are
/// as any other local called as a renamed member.
#[test]
fn a_handler_that_is_a_function_declares_its_own() {
    assert_eq!(
        kept(
            "signal picked(string color); onPicked: (color) => { shown = color }",
            &no_locals
        ),
        Cause::LocalCalledRenamed {
            name: "color".into()
        }
    );
}

/// A file of the project beside this one, whose root declares
/// `picked(string color)` or is built on one that does.
fn beside(name: &str) -> Option<Root> {
    match name {
        "Picker" => Some(Root {
            declares: vec!["picked".to_owned()],
            signals: vec![("picked".to_owned(), vec!["color".to_owned()])],
            ..root_of("Item", &[])
        }),
        "Chooser" => Some(root_of("Picker", &[])),
        // Has no signal of the name, and is built on a type nothing says
        // anything of.
        "Odd" => Some(root_of("Nowhere", &[])),
        _ => None,
    }
}

#[test]
fn a_signal_another_file_declares_gives_its_names() {
    for members in [
        "Picker { onPicked: shown = color }",
        "Chooser { onPicked: shown = color }",
        "Picker { id: other }\n    Connections { target: other; onPicked: shown = color }",
        "component Own: Picker { }\n    Own { onPicked: root.shown = color }",
    ] {
        let text = lowered_beside(members, &beside);
        assert!(text.contains("shown = color"), "{members}: {text}");
    }
}

/// What declares the signal is not known, so the name may be either: the
/// file is kept, and only where the script reads such a name.
#[test]
fn a_signal_nothing_seen_declares_keeps_a_file_that_reads_a_renamed_name() {
    let maybe = Cause::MaybeParameter {
        name: "color".into(),
        handler: "onPicked".into(),
    };
    let handled = |script: &str| {
        format!(
            "property var other\n    Connections {{ target: root.other; onPicked: shown = {script} }}"
        )
    };
    assert_eq!(kept(&handled("color"), &no_locals), maybe);
    assert_eq!(
        maybe.to_string(),
        "`color` may be a parameter of the signal `onPicked` handles, and what declares that signal \
         is not known: write the handler as a function that names its parameters"
    );
    let text = rectangle(&handled("root.color"));
    assert!(text.contains("shown = root.fill"), "{text}");
}

/// Qt gives the change signal of some properties the value, under the
/// property's name. On the object itself the name is the property's, which
/// the lowered file has under Ljós's; in a `Connections` it is the signal's
/// alone, where the table says that the signal gives it. Ljós's own does
/// not: its `Text` gives the handler nothing, and what is read is the
/// property.
#[test]
fn a_change_signal_given_its_property_reads_as_the_property_on_the_object() {
    let own =
        lowered("import QtQuick\nText { property int f; onTextFormatChanged: f = textFormat }\n");
    assert!(own.contains("f = format"), "{own}");
    let connected = lowered(
        "import QtQuick\nText {\n    id: root\n    property int f\n    \
         Connections { target: root; onTextFormatChanged: f = textFormat }\n}\n",
    );
    let given = qt_types::module("QtQuick").is_some_and(|m| !m.is_own);
    let read = if given {
        "f = textFormat"
    } else {
        "f = format"
    };
    assert!(connected.contains(read), "{connected}");
}

/// `model` as a signal's parameter is that, and not the row's.
#[test]
fn a_parameter_called_model_is_no_row() {
    let text = lowered(
        "import QtQuick\nItem {\n    ListModel { id: zones; ListElement { city: \"a\" } }\n    \
         Repeater {\n        model: zones\n        Item {\n            property string shown\n            \
         signal picked(var model)\n            onPicked: shown = model.city\n        }\n    }\n}\n",
    );
    assert!(text.contains("shown = model.city"), "{text}");
}

/// The other way about: Ljós's name for a member the script reads is a
/// variable, an id, or a nearer object's member there, and would be read as
/// that.
#[test]
fn a_member_whose_new_name_is_something_else_s_there_keeps_the_file() {
    let taken = |by| Cause::NameTaken {
        name: "fill".into(),
        by,
    };
    for (members, by) in [
        ("function f(fill) { return color }", Taker::Local),
        (
            "function f() { let fill = 1; return color + fill }",
            Taker::Local,
        ),
        (
            "signal picked(string fill); onPicked: shown = color + fill",
            Taker::Local,
        ),
        ("Item { id: fill } function f() { return color }", Taker::Id),
        (
            "Item { property string fill; function f() { return color } }",
            Taker::Member,
        ),
    ] {
        assert_eq!(kept(members, &no_locals), taken(by), "{members}");
    }
    // In another function, or read as what it is, it takes nothing.
    for members in [
        "function f() { return color } function g(fill) { return fill }",
        "Item { property string fill; function f() { return root.color + fill } }",
    ] {
        let text = rectangle(members);
        assert!(text.contains("fill"), "{members}: {text}");
    }
}
