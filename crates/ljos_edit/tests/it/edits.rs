//! Each edit on a small file, with the exact text it must give.

use ljos_edit::{BadPath, Edit, Error, NodePath, Scripts, Step, apply, find_id};

const PAGE: &str = r#"import QtQuick

// The page a designer opens.
Item {
    id: page
    width: 640 // wide enough for two columns
    height: 480

    /* The header: its colour
       comes from the theme. */
    Rectangle {
        id: header
        color: "steelblue"
        Text { text: "Title"; color: "white" }
    }

    // Footer, kept short.
    Rectangle {
        id: footer
        height: 40
    }

    function reset() { width = 640 }
}
"#;

fn edit(edit: Edit) -> String {
    apply(PAGE, Scripts::Qml, &edit)
        .expect("the edit applies")
        .text
}

fn root() -> NodePath {
    NodePath::root()
}

#[test]
fn changing_a_value_touches_only_the_value() {
    let out = edit(Edit::SetBinding {
        object: root(),
        name: "width".into(),
        value: "800".into(),
    });
    assert_eq!(out, PAGE.replace("width: 640 //", "width: 800 //"));
}

#[test]
fn a_new_binding_goes_after_the_last_binding_before_the_children() {
    let out = edit(Edit::SetBinding {
        object: root(),
        name: "clip".into(),
        value: "true".into(),
    });
    assert_eq!(
        out,
        PAGE.replace("    height: 480\n", "    height: 480\n    clip: true\n")
    );
}

#[test]
fn a_binding_on_a_line_shared_with_others_is_added_inside_the_line() {
    let out = edit(Edit::SetBinding {
        object: root().child(0).child(0),
        name: "font.bold".into(),
        value: "true".into(),
    });
    assert_eq!(
        out,
        PAGE.replace(
            r#"color: "white" }"#,
            r#"color: "white"; font.bold: true }"#
        )
    );
}

#[test]
fn removing_a_binding_takes_its_trailing_comment_and_its_line() {
    let out = edit(Edit::RemoveBinding {
        object: root(),
        name: "width".into(),
    });
    assert_eq!(
        out,
        PAGE.replace("    width: 640 // wide enough for two columns\n", "")
    );
}

#[test]
fn removing_a_binding_inside_a_line_keeps_the_line() {
    let out = edit(Edit::RemoveBinding {
        object: root().child(0).child(0),
        name: "text".into(),
    });
    assert_eq!(out, PAGE.replace(r#"text: "Title"; "#, ""));
}

#[test]
fn a_child_is_inserted_at_its_siblings_indentation_and_grouping() {
    let out = edit(Edit::InsertObject {
        parent: root(),
        index: 1,
        text: "Rectangle {\n    height: 2\n    color: \"gray\"\n}".into(),
    });
    assert_eq!(
        out,
        PAGE.replace(
            "    // Footer, kept short.\n",
            "    Rectangle {\n        height: 2\n        color: \"gray\"\n    }\n\n    // Footer, kept short.\n"
        )
    );
}

#[test]
fn a_child_added_last_goes_after_the_last_member_in_its_own_group() {
    let out = edit(Edit::InsertObject {
        parent: root(),
        index: 2,
        text: "Item {}".into(),
    });
    assert_eq!(
        out,
        PAGE.replace(
            "    function reset() { width = 640 }\n",
            "    function reset() { width = 640 }\n\n    Item {}\n"
        )
    );
}

#[test]
fn a_child_put_in_an_empty_object_opens_it() {
    let source = "Item {\n    Item {}\n}\n";
    let out = apply(
        source,
        Scripts::Qml,
        &Edit::InsertObject {
            parent: NodePath::root().child(0),
            index: 0,
            text: "Rectangle {\n    width: 1\n}".into(),
        },
    )
    .unwrap()
    .text;
    assert_eq!(
        out,
        "Item {\n    Item {\n        Rectangle {\n            width: 1\n        }\n    }\n}\n"
    );
}

#[test]
fn removing_the_last_child_of_an_object_closes_it() {
    let source =
        "Item {\n    Item {\n        Rectangle {\n            width: 1\n        }\n    }\n}\n";
    let out = apply(
        source,
        Scripts::Qml,
        &Edit::RemoveObject {
            object: NodePath::root().child(0).child(0),
        },
    )
    .unwrap()
    .text;
    assert_eq!(out, "Item {\n    Item {}\n}\n");
}

#[test]
fn a_removed_child_takes_the_comment_above_it() {
    let out = edit(Edit::RemoveObject {
        object: root().child(1),
    });
    assert_eq!(
        out,
        PAGE.replace("    // Footer, kept short.\n    Rectangle {\n        id: footer\n        height: 40\n    }\n\n", "")
    );
}

#[test]
fn a_moved_child_keeps_its_comment_its_inside_and_the_empty_line_above_it() {
    let out = edit(Edit::MoveObject {
        object: root().child(0),
        parent: root().child(1),
        index: 0,
    });
    let expected = r#"import QtQuick

// The page a designer opens.
Item {
    id: page
    width: 640 // wide enough for two columns
    height: 480

    // Footer, kept short.
    Rectangle {
        id: footer
        height: 40

        /* The header: its colour
           comes from the theme. */
        Rectangle {
            id: header
            color: "steelblue"
            Text { text: "Title"; color: "white" }
        }
    }

    function reset() { width = 640 }
}
"#;
    assert_eq!(out, expected);
}

#[test]
fn moving_a_child_back_gives_the_file_back() {
    let moved = edit(Edit::MoveObject {
        object: root().child(0),
        parent: root(),
        index: 1,
    });
    let back = apply(
        &moved,
        Scripts::Qml,
        &Edit::MoveObject {
            object: root().child(1),
            parent: root(),
            index: 0,
        },
    )
    .unwrap()
    .text;
    assert_eq!(back, PAGE);
}

#[test]
fn a_child_moved_out_of_an_object_and_back_stands_on_its_own_line_again() {
    // Moving the only child out leaves `Behavior on width {}`. A one-line
    // child that stood on a line of its own goes back on one, not inside
    // the braces, so that the move back gives the file back.
    let source = "Item {\n    Behavior on width {\n        NumberAnimation { duration: 250 }\n    }\n    Item {}\n}\n";
    let moved = apply(
        source,
        Scripts::Qml,
        &Edit::MoveObject {
            object: root().child(0).child(0),
            parent: root(),
            index: 2,
        },
    )
    .unwrap()
    .text;
    assert_eq!(
        moved,
        "Item {\n    Behavior on width {}\n    Item {}\n    NumberAnimation { duration: 250 }\n}\n"
    );
    let back = apply(
        &moved,
        Scripts::Qml,
        &Edit::MoveObject {
            object: root().child(2),
            parent: root().child(0),
            index: 0,
        },
    )
    .unwrap()
    .text;
    assert_eq!(back, source);
}

#[test]
fn a_child_moved_back_under_bindings_that_share_a_line_leaves_them_on_it() {
    // Opening the object up would put `y` and `width` on lines of their
    // own; the child goes on the line under them instead, where it was.
    let source = "Item {\n    Bar {\n        y: 80; width: 10\n        Button {\n            text: \"a\"\n        }\n    }\n}\n";
    let moved = apply(
        source,
        Scripts::Qml,
        &Edit::MoveObject {
            object: root().child(0).child(0),
            parent: root(),
            index: 1,
        },
    )
    .unwrap()
    .text;
    let back = apply(
        &moved,
        Scripts::Qml,
        &Edit::MoveObject {
            object: root().child(1),
            parent: root().child(0),
            index: 0,
        },
    )
    .unwrap()
    .text;
    assert_eq!(back, source);
}

#[test]
fn an_object_with_a_member_beside_its_brace_is_opened_up_for_a_child() {
    let source = "Item { width: 100\n    x: 1; y: 2\n}\n";
    assert_eq!(
        applied(
            source,
            Edit::InsertObject {
                parent: root(),
                index: 0,
                text: "Item {\n    width: 1\n}".into(),
            }
        ),
        "Item {\n    width: 100\n    x: 1\n    y: 2\n    Item {\n        width: 1\n    }\n}\n"
    );
}

#[test]
fn comments_after_the_brace_leave_a_line_of_members_as_it_is() {
    let source = "Item { /* a */ /* b */\n    x: 1; y: 2\n}\n";
    assert_eq!(
        applied(
            source,
            Edit::InsertObject {
                parent: root(),
                index: 0,
                text: "Item {\n    width: 1\n}".into(),
            }
        ),
        "Item { /* a */ /* b */\n    x: 1; y: 2\n    Item {\n        width: 1\n    }\n}\n"
    );
}

#[test]
fn crlf_files_stay_crlf() {
    let source = PAGE.replace('\n', "\r\n");
    let out = apply(
        &source,
        Scripts::Qml,
        &Edit::InsertObject {
            parent: NodePath::root(),
            index: 0,
            text: "Item {\n    width: 1\n}".into(),
        },
    )
    .unwrap()
    .text;
    assert!(!out.replace("\r\n", "").contains('\n'), "{out:?}");
}

#[test]
fn an_object_cannot_move_into_itself() {
    assert_eq!(
        apply(
            PAGE,
            Scripts::Qml,
            &Edit::MoveObject {
                object: root().child(0),
                parent: root().child(0).child(0),
                index: 0,
            }
        ),
        Err(Error::IntoItself)
    );
}

#[test]
fn an_edit_that_would_break_the_file_changes_nothing() {
    let result = apply(
        PAGE,
        Scripts::Qml,
        &Edit::SetBinding {
            object: root(),
            name: "width".into(),
            value: "(640".into(),
        },
    );
    assert!(matches!(result, Err(Error::WouldBreak(_))), "{result:?}");
}

#[test]
fn a_file_that_does_not_parse_is_refused() {
    let result = apply(
        "Item { width: }",
        Scripts::Qml,
        &Edit::RemoveObject {
            object: root().child(0),
        },
    );
    assert!(matches!(result, Err(Error::Syntax(_))), "{result:?}");
}

#[test]
fn objects_are_found_by_id_and_through_values() {
    assert_eq!(
        find_id(PAGE, Scripts::Qml, "footer").unwrap(),
        Some(root().child(1))
    );
    let source = "Button {\n    background: Rectangle {\n        Text {}\n    }\n}\n";
    let path = NodePath(vec![Step::Value("background".into()), Step::Child(0)]);
    let out = apply(
        source,
        Scripts::Qml,
        &Edit::SetBinding {
            object: path,
            name: "text".into(),
            value: "\"Go\"".into(),
        },
    )
    .unwrap()
    .text;
    assert_eq!(
        out,
        "Button {\n    background: Rectangle {\n        Text { text: \"Go\" }\n    }\n}\n"
    );
}

#[test]
fn an_object_written_on_one_line_opens_up_for_a_child_of_several_lines() {
    let source = "Item {\n    Rectangle { width: 10; height: 10 }\n}\n";
    let out = apply(
        source,
        Scripts::Qml,
        &Edit::InsertObject {
            parent: NodePath::root().child(0),
            index: 0,
            text: "Text {\n    text: \"hi\"\n}".into(),
        },
    )
    .unwrap()
    .text;
    assert_eq!(
        out,
        "Item {\n    Rectangle {\n        width: 10\n        height: 10\n        Text {\n            text: \"hi\"\n        }\n    }\n}\n"
    );
}

fn applied(source: &str, edit: Edit) -> String {
    apply(source, Scripts::Qml, &edit)
        .expect("the edit applies")
        .text
}

/// An object opened up is laid out as the formatter lays it out.
fn formatted(text: String) -> String {
    assert_eq!(ljos_fmt::format(&text).unwrap(), text);
    text
}

fn set(object: NodePath, name: &str, value: &str) -> Edit {
    Edit::SetBinding {
        object,
        name: name.into(),
        value: value.into(),
    }
}

fn remove(object: NodePath, name: &str) -> Edit {
    Edit::RemoveBinding {
        object,
        name: name.into(),
    }
}

#[test]
fn a_dotted_name_finds_its_binding_in_a_group() {
    let source = "Text {\n    font { family: \"Sans\"; bold: false }\n}\n";
    assert_eq!(
        applied(source, set(root(), "font.bold", "true")),
        "Text {\n    font { family: \"Sans\"; bold: true }\n}\n"
    );
}

#[test]
fn a_dotted_name_finds_its_binding_written_dotted() {
    let source = "Text {\n    font.bold: false\n}\n";
    assert_eq!(
        applied(source, set(root(), "font.bold", "true")),
        "Text {\n    font.bold: true\n}\n"
    );
}

#[test]
fn a_name_of_three_parts_finds_its_binding_through_nested_groups() {
    let source = "Item {\n    a {\n        b.c: 1\n    }\n    d { e { f: 2 } }\n}\n";
    let out = applied(source, set(root(), "a.b.c", "10"));
    assert_eq!(out, source.replace("b.c: 1", "b.c: 10"));
    let out = applied(source, set(root(), "d.e.f", "20"));
    assert_eq!(out, source.replace("f: 2", "f: 20"));
}

#[test]
fn a_new_binding_goes_into_the_group_the_object_has() {
    let source = "Item {\n    anchors {\n        left: parent.left\n    }\n    width: 10\n}\n";
    assert_eq!(
        applied(source, set(root(), "anchors.right", "parent.right")),
        "Item {\n    anchors {\n        left: parent.left\n        right: parent.right\n    }\n    width: 10\n}\n"
    );
}

#[test]
fn a_new_binding_goes_into_an_empty_group() {
    let source = "Text {\n    font {}\n}\n";
    assert_eq!(
        applied(source, set(root(), "font.bold", "true")),
        "Text {\n    font { bold: true }\n}\n"
    );
}

#[test]
fn a_new_dotted_binding_goes_next_to_the_ones_dotted_the_same_way() {
    let source = "Text {\n    font.pixelSize: 12\n    color: \"red\"\n    text: \"hi\"\n}\n";
    assert_eq!(
        applied(source, set(root(), "font.bold", "true")),
        "Text {\n    font.pixelSize: 12\n    font.bold: true\n    color: \"red\"\n    text: \"hi\"\n}\n"
    );
}

/// The file groups the bindings of `font` and `anchors` elsewhere.
const GROUPED: &str = r#"Item {
    Text {
        font {
            family: "Sans"
            pixelSize: 12
        }
        anchors {
            left: parent.left
            right: parent.right
        }
    }
    Text {
        text: "two"

        Rectangle {}
    }
}
"#;

#[test]
fn a_file_that_writes_groups_gets_a_new_group() {
    assert_eq!(
        applied(GROUPED, set(root().child(1), "font.bold", "true")),
        GROUPED.replace(
            "        text: \"two\"\n",
            "        text: \"two\"\n        font {\n            bold: true\n        }\n"
        )
    );
}

#[test]
fn an_attached_property_is_never_grouped() {
    assert_eq!(
        applied(GROUPED, set(root().child(1), "Layout.fillWidth", "true")),
        GROUPED.replace(
            "        text: \"two\"\n",
            "        text: \"two\"\n        Layout.fillWidth: true\n"
        )
    );
}

#[test]
fn a_file_that_writes_dotted_names_gets_a_dotted_one() {
    let source = "Item {\n    Text { font.family: \"Sans\"; font.pixelSize: 12 }\n    Text {\n        text: \"two\"\n    }\n}\n";
    assert_eq!(
        applied(source, set(root().child(1), "font.bold", "true")),
        source.replace(
            "        text: \"two\"\n",
            "        text: \"two\"\n        font.bold: true\n"
        )
    );
}

#[test]
fn removing_a_binding_from_a_group_keeps_the_others() {
    assert_eq!(
        applied(GROUPED, remove(root().child(0), "font.pixelSize")),
        GROUPED.replace("            pixelSize: 12\n", "")
    );
}

#[test]
fn removing_the_last_binding_of_a_group_removes_the_group() {
    let source = "Text {\n    font {\n        bold: true\n    }\n    text: \"hi\"\n}\n";
    assert_eq!(
        applied(source, remove(root(), "font.bold")),
        "Text {\n    text: \"hi\"\n}\n"
    );
    let nested = "Item {\n    a { b { c: 1 } }\n    width: 1\n}\n";
    assert_eq!(
        applied(nested, remove(root(), "a.b.c")),
        "Item {\n    width: 1\n}\n"
    );
}

#[test]
fn a_group_with_a_comment_of_its_own_stays() {
    let source = "Text {\n    font {\n        bold: true\n        // more to come\n    }\n}\n";
    assert_eq!(
        applied(source, remove(root(), "font.bold")),
        "Text {\n    font {\n        // more to come\n    }\n}\n"
    );
}

#[test]
fn groups_are_not_children() {
    let source = "Item {\n    font { bold: true }\n    Rectangle { id: a }\n    layer { effect: ShaderEffect { id: b } }\n}\n";
    let all: Vec<String> = ljos_edit::objects(source, Scripts::Qml)
        .unwrap()
        .into_iter()
        .map(|(path, name)| format!("{path} {name}"))
        .collect();
    assert_eq!(
        all,
        [
            "root Item",
            "root/0 Rectangle",
            "root/layer.effect: ShaderEffect"
        ]
    );
    assert_eq!(
        find_id(source, Scripts::Qml, "b")
            .unwrap()
            .unwrap()
            .to_string(),
        "root/layer.effect:"
    );
    assert_eq!(
        applied(
            source,
            Edit::RemoveObject {
                object: root().child(0)
            }
        ),
        source.replace("    Rectangle { id: a }\n", "")
    );
    assert_eq!(
        apply(
            source,
            Scripts::Qml,
            &Edit::RemoveObject {
                object: root().child(1)
            }
        ),
        Err(Error::NotFound(root().child(1)))
    );
}

#[test]
fn members_that_share_lines_are_laid_out_one_a_line_to_take_several_lines() {
    let source =
        "Item {\n    Rectangle {\n        width: 1; height: 2\n        color: \"red\" }\n}\n";
    assert_eq!(
        formatted(applied(
            source,
            Edit::InsertObject {
                parent: root().child(0),
                index: 0,
                text: "Text {\n    text: \"hi\"\n}".into(),
            }
        )),
        "Item {\n    Rectangle {\n        width: 1\n        height: 2\n        color: \"red\"\n        Text {\n            text: \"hi\"\n        }\n    }\n}\n"
    );
}

#[test]
fn comments_stay_with_their_members_when_an_object_is_opened_up() {
    let source =
        "Row { // tools\n    spacing: 2; /* gap */ Button {} // first\n\n    Button {} }\n";
    assert_eq!(
        formatted(applied(
            source,
            Edit::InsertObject {
                parent: root(),
                index: 1,
                text: "Item {\n    width: 1\n}".into(),
            }
        )),
        // As `ljos_fmt` has it, a comment on the line of a member trails it.
        "Row { // tools\n    spacing: 2 /* gap */\n    Button {} // first\n\n    Item {\n        width: 1\n    }\n\n    Button {}\n}\n"
    );
}

#[test]
fn a_new_binding_of_several_lines_opens_an_object_up() {
    let source = "Item { width: 1; height: 2 }\n";
    assert_eq!(
        formatted(applied(
            source,
            set(root(), "onWidthChanged", "{\n    log()\n}")
        )),
        "Item {\n    width: 1\n    height: 2\n    onWidthChanged: {\n        log()\n    }\n}\n"
    );
}

#[test]
fn an_empty_object_with_a_comment_keeps_it() {
    let source = "Item { /* nothing yet */ }\n";
    assert_eq!(
        formatted(applied(
            source,
            Edit::InsertObject {
                parent: root(),
                index: 0,
                text: "Item {}".into(),
            }
        )),
        "Item { /* nothing yet */\n    Item {}\n}\n"
    );
}

#[test]
fn a_child_moved_within_an_object_that_opens_up_is_not_left_behind() {
    let source = "Column {\n    Text { text: \"a\" } Text { text: \"b\" }\n    Item {\n        width: 1\n    } }\n";
    assert_eq!(
        applied(
            source,
            Edit::MoveObject {
                object: root().child(2),
                parent: root(),
                index: 0,
            }
        ),
        "Column {\n    Item {\n        width: 1\n    }\n    Text { text: \"a\" }\n    Text { text: \"b\" }\n}\n"
    );
}

#[test]
fn a_path_reads_back_what_it_writes() {
    let paths = [
        NodePath::root(),
        NodePath(vec![Step::Child(0), Step::Child(12)]),
        NodePath(vec![
            Step::Value("contentItem".into()),
            Step::Child(2),
            Step::Value("layer.effect".into()),
        ]),
        NodePath(vec![Step::Component("Badge".into()), Step::Child(1)]),
    ];
    for path in paths {
        let text = path.to_string();
        assert_eq!(text.parse::<NodePath>(), Ok(path), "{text}");
    }
}

#[test]
fn a_path_that_is_not_one_is_refused() {
    for text in [
        "",
        "0/1",
        "root/",
        "root/x",
        "root/-1",
        "root/component ",
        "root/a b:",
        "root//0",
    ] {
        assert_eq!(
            text.parse::<NodePath>(),
            Err(BadPath(text.into())),
            "{text}"
        );
    }
}

const TIGHT: &str = "Item {\n    width: 200\n\n    Rectangle {}\n    Text {}\n}\n";

#[test]
fn the_blank_line_ending_the_bindings_is_not_spacing_among_children() {
    let first = apply(
        TIGHT,
        Scripts::Qml,
        &Edit::InsertObject {
            parent: root(),
            index: 0,
            text: "Item {}".into(),
        },
    )
    .unwrap();
    assert_eq!(
        first.text,
        "Item {\n    width: 200\n\n    Item {}\n    Rectangle {}\n    Text {}\n}\n"
    );
}

#[test]
fn a_child_put_first_among_spaced_children_is_spaced() {
    let spaced = TIGHT.replace("{}\n    Text", "{}\n\n    Text");
    let first = apply(
        &spaced,
        Scripts::Qml,
        &Edit::InsertObject {
            parent: root(),
            index: 0,
            text: "Item {}".into(),
        },
    )
    .unwrap();
    assert_eq!(
        first.text,
        "Item {\n    width: 200\n\n    Item {}\n\n    Rectangle {}\n\n    Text {}\n}\n"
    );
}

#[test]
fn a_second_child_after_the_bindings_blank_line_is_not_spaced() {
    let one = "Item {\n    width: 200\n\n    Rectangle {}\n}\n";
    let second = apply(
        one,
        Scripts::Qml,
        &Edit::InsertObject {
            parent: root(),
            index: 1,
            text: "Item {}".into(),
        },
    )
    .unwrap();
    assert_eq!(
        second.text,
        "Item {\n    width: 200\n\n    Rectangle {}\n    Item {}\n}\n"
    );
}

const SNUG: &str = "Item {\n    A {\n        x: 1\n    }\n    B {\n        x: 2\n    }\n}\n";

fn put(source: &str, index: usize, apart: bool) -> String {
    let (parent, text) = (root(), "N {\n    x: 3\n}".to_owned());
    let edit = if apart {
        Edit::InsertObjectApart {
            parent,
            index,
            text,
        }
    } else {
        Edit::InsertObject {
            parent,
            index,
            text,
        }
    };
    apply(source, Scripts::Qml, &edit)
        .expect("the edit applies")
        .text
}

#[test]
fn an_object_between_tight_siblings_gets_empty_lines_only_when_asked() {
    assert_eq!(
        put(SNUG, 1, false),
        "Item {\n    A {\n        x: 1\n    }\n    N {\n        x: 3\n    }\n    B {\n        x: 2\n    }\n}\n"
    );
    assert_eq!(
        put(SNUG, 1, true),
        "Item {\n    A {\n        x: 1\n    }\n\n    N {\n        x: 3\n    }\n\n    B {\n        x: 2\n    }\n}\n"
    );
}

#[test]
fn an_object_first_or_last_is_apart_from_its_one_neighbour() {
    assert_eq!(
        put(SNUG, 0, true),
        "Item {\n    N {\n        x: 3\n    }\n\n    A {\n        x: 1\n    }\n    B {\n        x: 2\n    }\n}\n"
    );
    assert_eq!(
        put(SNUG, 2, true),
        "Item {\n    A {\n        x: 1\n    }\n    B {\n        x: 2\n    }\n\n    N {\n        x: 3\n    }\n}\n"
    );
}

#[test]
fn an_empty_line_already_there_is_not_doubled() {
    let spaced = "Item {\n    A {\n        x: 1\n    }\n\n    B {\n        x: 2\n    }\n}\n";
    let out = put(spaced, 1, true);
    assert_eq!(
        out,
        "Item {\n    A {\n        x: 1\n    }\n\n    N {\n        x: 3\n    }\n\n    B {\n        x: 2\n    }\n}\n"
    );
    assert!(!out.contains("\n\n\n"));
    // Where the file already had the lines, asking changes nothing.
    assert_eq!(out, put(spaced, 1, false));
    let one_gap = put(SNUG, 1, true);
    assert!(!one_gap.contains("\n\n\n"));
}

#[test]
fn an_object_apart_is_taken_out_to_give_the_file_back_with_its_lines() {
    let with = put(SNUG, 1, true);
    let removed = apply(
        &with,
        Scripts::Qml,
        &Edit::RemoveObject {
            object: root().child(1),
        },
    )
    .expect("the edit applies")
    .text;
    // The text is the file with one empty line between A and B; nothing else
    // of the file changed.
    assert_eq!(
        removed.replace("\n\n", "\n"),
        SNUG,
        "only the empty line is left"
    );
}

#[test]
fn an_object_apart_in_an_empty_object_is_put_as_it_always_was() {
    let source = "Item {\n}\n";
    assert_eq!(put(source, 0, true), put(source, 0, false));
}

fn set_in(source: &str, name: &str, value: &str) -> Result<String, Error> {
    apply(
        source,
        Scripts::Qml,
        &Edit::SetBinding {
            object: NodePath::root(),
            name: name.into(),
            value: value.into(),
        },
    )
    .map(|applied| applied.text)
}

#[test]
fn a_declared_value_is_replaced_and_kept_in_its_declaration() {
    for (before, after) in [
        (
            "Item {\n    property int a: 1\n}\n",
            "Item {\n    property int a: 5\n}\n",
        ),
        (
            "Item {\n    property int a\n}\n",
            "Item {\n    property int a: 5\n}\n",
        ),
        (
            "Item { property int a: 1; x: 2 }\n",
            "Item { property int a: 5; x: 2 }\n",
        ),
        (
            "Item {\n    property int a\n    a: 1\n}\n",
            "Item {\n    property int a\n    a: 5\n}\n",
        ),
    ] {
        assert_eq!(set_in(before, "a", "5").unwrap(), after);
    }
}

#[test]
fn the_whole_takes_the_place_of_its_parts_wherever_they_are() {
    for (before, name, after) in [
        ("Item {\n    a { b: 1 }\n}\n", "a", "Item {\n    a: 5\n}\n"),
        (
            "Item {\n    a.b { c: 1 }\n}\n",
            "a",
            "Item {\n    a: 5\n}\n",
        ),
        (
            "Item {\n    a { b { c: 1 } }\n}\n",
            "a.b",
            "Item {\n    a { b: 5 }\n}\n",
        ),
        (
            "Item {\n    a.b.c: 1\n}\n",
            "a.b",
            "Item {\n    a.b: 5\n}\n",
        ),
        (
            "Item { a.b: 1; a.c: 2; x: 3 }\n",
            "a",
            "Item { a: 5; x: 3 }\n",
        ),
        (
            "Item {\n    a { b: 1 }\n    x: 2\n    a.c: 3\n}\n",
            "a",
            "Item {\n    a: 5\n    x: 2\n}\n",
        ),
    ] {
        assert_eq!(set_in(before, name, "5").unwrap(), after, "{before}");
    }
}

/// `ab` is no part of `a`, and `Behavior on x` is no value of `x`.
#[test]
fn what_only_looks_like_the_name_is_left_alone() {
    assert_eq!(
        set_in("Item {\n    ab.c: 1\n    a: 2\n}\n", "a", "5").unwrap(),
        "Item {\n    ab.c: 1\n    a: 5\n}\n"
    );
    assert_eq!(
        set_in("Item {\n    ab.c: 1\n}\n", "a", "5").unwrap(),
        "Item {\n    ab.c: 1\n    a: 5\n}\n"
    );
    assert_eq!(
        set_in("Item {\n    Behavior on x { }\n    x: 1\n}\n", "x", "5").unwrap(),
        "Item {\n    Behavior on x { }\n    x: 5\n}\n"
    );
}

#[test]
fn a_part_goes_into_the_object_that_is_the_value() {
    assert_eq!(
        set_in("Item {\n    a { b: X { c: 1 } }\n}\n", "a.b.c", "5").unwrap(),
        "Item {\n    a { b: X { c: 5 } }\n}\n"
    );
    assert_eq!(
        set_in("Item {\n    a: X { }\n}\n", "a.b", "5").unwrap(),
        set_in("Item {\n    a: X { }\n}\n", "a", "X { b: 5 }").unwrap()
    );
    assert!(matches!(
        set_in("Item {\n    a: [ X { } ]\n}\n", "a.b", "5"),
        Err(Error::BoundWhole { .. })
    ));
    assert!(matches!(
        set_in("Item {\n    property var a: 1\n}\n", "a.b", "5"),
        Err(Error::BoundWhole { .. })
    ));
    // An alias's target is no value: a part of it is set beside it.
    assert_eq!(
        set_in("Item {\n    property alias a: t.font\n}\n", "a.bold", "5").unwrap(),
        "Item {\n    property alias a: t.font\n    a.bold: 5\n}\n"
    );
}

#[test]
fn removing_is_found_as_setting_is() {
    let remove = |source: &str, name: &str| {
        apply(
            source,
            Scripts::Qml,
            &Edit::RemoveBinding {
                object: NodePath::root(),
                name: name.into(),
            },
        )
        .map(|applied| applied.text)
    };
    assert_eq!(
        remove("Item {\n    property int a: 1 + 2;\n}\n", "a").unwrap(),
        "Item {\n    property int a;\n}\n"
    );
    assert_eq!(
        remove("Item {\n    a: X { b: 1 }\n}\n", "a.b").unwrap(),
        "Item {\n    a: X {}\n}\n"
    );
    assert_eq!(
        remove("Item {\n    a.b: 1\n    a { c: 2 }\n    x: 3\n}\n", "a").unwrap(),
        "Item {\n    x: 3\n}\n"
    );
    assert!(matches!(
        remove("Item {\n    property alias a: b.c\n}\n", "a"),
        Err(Error::NoBinding { .. })
    ));
}

/// An edit beside a `match`, or one that writes a `match`, leaves the
/// script syntax as written: Studio's edits round-trip it.
#[test]
fn a_match_is_kept_beside_an_edit_and_written_by_one() {
    let source = "import Ljos.Ui\n\nItem {\n    width: 640\n    property string look: match (width) {\n        when 640: \"wide\";\n        default: \"narrow\";\n    }\n}\n";
    let out = apply(
        source,
        Scripts::Qml,
        &Edit::SetBinding {
            object: root(),
            name: "width".into(),
            value: "800".into(),
        },
    )
    .expect("the edit applies")
    .text;
    assert_eq!(out, source.replace("width: 640", "width: 800"));
    let out = apply(
        source,
        Scripts::Qml,
        &Edit::SetBinding {
            object: root(),
            name: "height".into(),
            value: "match (width) { when 640: 480; default: 600; }".into(),
        },
    )
    .expect("the edit applies")
    .text;
    assert!(
        out.contains("height: match (width) { when 640: 480; default: 600; }"),
        "{out}"
    );
}

#[test]
fn a_pipe_is_kept_beside_an_edit_and_written_by_one() {
    let source = "import Ljos.Ui\n\nItem {\n    width: 640\n    property int half: width |> % / 2 |> Math.round(%)\n}\n";
    let out = apply(
        source,
        Scripts::Qml,
        &Edit::SetBinding {
            object: root(),
            name: "width".into(),
            value: "800".into(),
        },
    )
    .expect("the edit applies")
    .text;
    assert_eq!(out, source.replace("width: 640", "width: 800"));
    let out = apply(
        source,
        Scripts::Qml,
        &Edit::SetBinding {
            object: root(),
            name: "height".into(),
            value: "width |> % * 3 / 4".into(),
        },
    )
    .expect("the edit applies")
    .text;
    assert!(out.contains("height: width |> % * 3 / 4"), "{out}");
}

#[test]
fn a_written_value_leaves_the_lines_inside_its_literals_as_given() {
    let source = "Item {\n    MouseArea {\n        onClicked: {}\n    }\n}\n";
    // Code lines take the member's indent; a line that starts inside a
    // string or a template (nested `${…}` included) is the literal's text,
    // trailing spaces and empty lines too.
    let value =
        "{\n    let t = `a  \n\n  b ${`c\n d`} e\n`\n    let s = \"x \n  y\"\n    print(t, s)\n}";
    let out = apply(
        source,
        Scripts::Qml,
        &Edit::SetBinding {
            object: root().child(0),
            name: "onClicked".into(),
            value: value.into(),
        },
    )
    .expect("the edit applies")
    .text;
    assert_eq!(
        out,
        "Item {\n    MouseArea {\n        onClicked: {\n            let t = `a  \n\n  b ${`c\n d`} e\n`\n            let s = \"x \n  y\"\n            print(t, s)\n        }\n    }\n}\n"
    );
}

#[test]
fn a_new_value_put_in_a_group_leaves_the_lines_inside_its_literals_as_given() {
    // The file writes groups, so `font.family` goes into a new `font { }`.
    let source = "Text {\n    anchors { fill: parent; margins: 2 }\n}\n";
    let out = apply(
        source,
        Scripts::Qml,
        &Edit::SetBinding {
            object: root(),
            name: "font.family".into(),
            value: "`a\nb`".into(),
        },
    )
    .expect("the edit applies")
    .text;
    assert_eq!(
        out,
        "Text {\n    anchors { fill: parent; margins: 2 }\n    font {\n        family: `a\nb`\n    }\n}\n"
    );
}

#[test]
fn a_moved_object_leaves_the_lines_inside_its_literals_as_given() {
    // The template's second line starts with the indent the object had, so
    // only knowing it is a literal's keeps it from being moved left.
    let source = "Item {\n    Item {\n        Text {\n            text: `a\n            b`\n        }\n    }\n}\n";
    let out = apply(
        source,
        Scripts::Qml,
        &Edit::MoveObject {
            object: root().child(0).child(0),
            parent: root(),
            index: 0,
        },
    )
    .expect("the edit applies")
    .text;
    assert!(
        out.contains("text: `a\n            b`\n"),
        "the template's second line moved with its text as it was:\n{out}"
    );
}

#[test]
fn in_a_crlf_file_a_moved_literal_keeps_its_own_line_breaks_and_code_takes_the_files() {
    let source = "Item {\r\n    Item {\r\n        Text {\r\n            text: `a\r\n            b`\r\n        }\r\n    }\r\n}\r\n";
    let out = apply(
        source,
        Scripts::Qml,
        &Edit::MoveObject {
            object: root().child(0).child(0),
            parent: root(),
            index: 0,
        },
    )
    .expect("the edit applies")
    .text;
    assert!(
        out.contains("text: `a\r\n            b`\r\n"),
        "the template moved with its text and its break as they were:\n{out:?}"
    );
    assert!(
        !out.replace("\r\n", "").contains('\n'),
        "every break is the file's:\n{out:?}"
    );
}

#[test]
fn in_a_crlf_file_a_written_value_breaks_its_code_lines_as_the_file_and_its_literals_as_given() {
    let source = "Item {\r\n    MouseArea {\r\n        onClicked: {}\r\n    }\r\n}\r\n";
    let out = apply(
        source,
        Scripts::Qml,
        &Edit::SetBinding {
            object: root().child(0),
            name: "onClicked".into(),
            value: "{\n    print(`a\n  b`)\n}".into(),
        },
    )
    .expect("the edit applies")
    .text;
    assert_eq!(
        out,
        "Item {\r\n    MouseArea {\r\n        onClicked: {\r\n            print(`a\n  b`)\r\n        }\r\n    }\r\n}\r\n"
    );
}

/// Two statements in a `.ljos` file. In a `.qml` one the second line goes on
/// with the first as a cast, and what follows it is no script.
const TYPED: &str = "import Ljos.UI\n\nItem {\n    id: root\n    function f(): void {\n        let first = 1\n        as(first)!.toString()\n    }\n    Text { id: label }\n}\n";

#[test]
fn a_file_is_edited_as_its_scripts_are_read() {
    let edit = Edit::SetBinding {
        object: root(),
        name: "width".into(),
        value: "40".into(),
    };
    let out = apply(TYPED, Scripts::Typed, &edit).unwrap().text;
    assert_eq!(
        out,
        TYPED.replace("    id: root\n", "    id: root\n    width: 40\n")
    );
    assert_eq!(
        find_id(TYPED, Scripts::Typed, "label").unwrap(),
        Some(root().child(0))
    );
    assert_eq!(ljos_edit::objects(TYPED, Scripts::Typed).unwrap().len(), 2);
    for refused in [
        apply(TYPED, Scripts::Qml, &edit).err(),
        find_id(TYPED, Scripts::Qml, "label").err(),
        ljos_edit::objects(TYPED, Scripts::Qml).err(),
    ] {
        assert!(matches!(refused, Some(Error::Syntax(_))), "{refused:?}");
    }
}

#[test]
fn a_value_that_only_the_other_kind_of_file_can_hold_is_refused() {
    let source = "Item {\n    id: root\n}\n";
    let handler = |line: &str| Edit::SetBinding {
        object: root(),
        name: "onWidthChanged".into(),
        value: format!("{{\n    const it = root\n        {line}\n}}"),
    };
    // A cast that starts a line, and a call of a function named `as`.
    for (line, scripts, other) in [
        ("as Item", Scripts::Qml, Scripts::Typed),
        ("as(it)!.toString()", Scripts::Typed, Scripts::Qml),
    ] {
        let applied = apply(source, scripts, &handler(line)).unwrap();
        assert!(applied.text.contains(line), "{}", applied.text);
        let refused = apply(source, other, &handler(line));
        assert!(matches!(refused, Err(Error::WouldBreak(_))), "{refused:?}");
    }
    // The pragma makes a `.ljos` file's scripts QML's.
    let javascript = format!("pragma Scripts: JavaScript\n{source}");
    apply(&javascript, Scripts::Typed, &handler("as Item")).unwrap();
}

#[test]
fn a_literal_is_found_in_a_value_as_its_file_reads_it() {
    // Whether the template's second line is the literal's own is known only
    // by reading the value, and only a `.ljos` file can read this one.
    let source = "Item {\r\n    MouseArea {\r\n        onClicked: {}\r\n    }\r\n}\r\n";
    let value = "{\n    let first = 1\n    as(first)!.toString()\n    print(`a\n  b`)\n}";
    let clicked = |source: &str, value: &str| {
        apply(
            source,
            Scripts::Typed,
            &Edit::SetBinding {
                object: root().child(0),
                name: "onClicked".into(),
                value: value.into(),
            },
        )
        .expect("the edit applies")
        .text
    };
    let out = clicked(source, value);
    assert!(out.contains("print(`a\n  b`)\r\n"), "{out:?}");
    // One that says `pragma Scripts: JavaScript` reads a cast there.
    let cast = "{\n    let first = root\n        as Item\n    print(`a\n  b`)\n}";
    let out = clicked(&format!("pragma Scripts: JavaScript\r\n{source}"), cast);
    assert!(out.contains("print(`a\n  b`)\r\n"), "{out:?}");
}
