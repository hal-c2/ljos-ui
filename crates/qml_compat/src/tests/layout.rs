//! Tests of layout: `RowLayout`, `ColumnLayout` and the positioners.

use super::*;

const LAYOUTS: &str = "import QtQuick\nimport QtQuick.Layouts\n";

/// What a `RowLayout` does by default is written out: its spacing, and a
/// child centred across the row.
#[test]
fn a_row_layout_is_a_row_with_its_defaults_written_out() {
    let text = lowered(&format!(
        "{LAYOUTS}RowLayout {{\n    width: 200\n    Rectangle {{ implicitWidth: 20; implicitHeight: 10 }}\n    \
         Rectangle {{ Layout.fillWidth: true; Layout.alignment: Qt.AlignTop }}\n    \
         Item {{ Layout.preferredWidth: 30; Layout.alignment: Qt.AlignRight }}\n}}\n"
    ));
    assert_eq!(
        text,
        "pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Layout\nRow { spacing: 5;\n    width: 200\n    \
         Rectangle { Layout.alignment: Align.VCenter; implicitWidth: 20; implicitHeight: 10 }\n    \
         Rectangle { Layout.fillWidth: true; Layout.alignment: Align.Top }\n    \
         Item { Layout.preferredWidth: 30; Layout.alignment: Align.Right | Align.VCenter }\n}\n"
    );
}

#[test]
fn a_column_layout_counts_an_empty_child_and_keeps_its_spacing() {
    // Not the root: no file that uses this one can size it.
    let text = lowered(&format!(
        "{LAYOUTS}Item {{ ColumnLayout {{ spacing: 2; Item {{ width: 10 }} Rectangle {{ width: 10; height: 4 }} }} }}\n"
    ));
    assert!(
        text.ends_with(
            "Item { Column { spacing: 2; Item { Layout.fillWidth: false; width: 10 } Rectangle { width: 10; height: 4 } } }\n"
        ),
        "{text}"
    );
}

/// A size from a child's content is rounded up by Qt's layouts and by
/// Ljós's box once a child has a `Layout`: a `ColumnLayout`'s child is
/// given one where none says anything through it.
#[test]
fn a_size_from_the_content_is_rounded_by_both() {
    for (body, out) in [
        (
            "Item { RowLayout { Text { text: \"a\" } Item { implicitWidth: 2.5; implicitHeight: 3 } } }",
            "Item { Row { spacing: 5; Text { Layout.alignment: Align.VCenter; text: \"a\" } \
             Item { Layout.alignment: Align.VCenter; implicitWidth: 2.5; implicitHeight: 3 } } }\n",
        ),
        (
            "Item { ColumnLayout { Text { text: \"a\" } Rectangle { width: 4; height: 4 } } }",
            "Item { Column { spacing: 5; Text { Layout.fillWidth: false; text: \"a\" } \
             Rectangle { width: 4; height: 4 } } }\n",
        ),
    ] {
        let text = lowered(&format!("{LAYOUTS}{body}\n"));
        assert!(text.ends_with(out), "{body}: {text}");
    }
}

/// A `RowLayout` or `ColumnLayout` in a layout grows where a child of it
/// fills, and the pass says so; Ljós's box holds it to its children's
/// minimum, as Qt's does.
#[test]
fn a_layout_in_a_layout_is_told_to_fill_where_it_grows() {
    for (body, out) in [
        (
            "Item { ColumnLayout { RowLayout { Item { implicitWidth: 4; implicitHeight: 4; Layout.fillWidth: true } } } }",
            "Item { Column { spacing: 5; Row { Layout.fillWidth: true; spacing: 5; \
             Item { Layout.alignment: Align.VCenter; implicitWidth: 4; implicitHeight: 4; Layout.fillWidth: true } } } }\n",
        ),
        (
            "Item { RowLayout { ColumnLayout { Item { implicitWidth: 4; Layout.fillHeight: true } } } }",
            "Item { Row { spacing: 5; Column { Layout.fillHeight: true; Layout.alignment: Align.VCenter; spacing: 5; \
             Item { implicitWidth: 4; Layout.fillHeight: true } } } }\n",
        ),
        (
            "Item { ColumnLayout { RowLayout { Item { implicitWidth: 4; implicitHeight: 4 } } } }",
            "Item { Column { spacing: 5; Row { spacing: 5; \
             Item { Layout.alignment: Align.VCenter; implicitWidth: 4; implicitHeight: 4 } } } }\n",
        ),
        // A Repeater whose model has entries makes delegates that fill.
        (
            "Item { ColumnLayout { RowLayout { Repeater { model: 2; Item { implicitHeight: 4; Layout.fillWidth: true } } } } }",
            "Item { Column { spacing: 5; Row { Layout.fillWidth: true; spacing: 5; Repeater { model: 2; \
             Item { Layout.alignment: Align.VCenter; implicitHeight: 4; Layout.fillWidth: true } } } } }\n",
        ),
        // A hidden child that fills grows nothing.
        (
            "Item { ColumnLayout { RowLayout { Item { visible: false; implicitWidth: 4; Layout.fillWidth: true } } } }",
            "Item { Column { spacing: 5; Row { spacing: 5; \
             Item { Layout.alignment: Align.VCenter; visible: false; implicitWidth: 4; Layout.fillWidth: true } } } }\n",
        ),
    ] {
        let text = lowered(&format!("{LAYOUTS}{body}\n"));
        assert!(text.ends_with(out), "{body}: {text}");
    }
}

/// `Infinity` as a file may write it: the maximum of a child told none.
const NO_MAXIMUM: [&str; 9] = [
    "Infinity",
    "(Infinity)",
    "((Infinity))",
    "+Infinity",
    "Number.POSITIVE_INFINITY",
    "(Number.POSITIVE_INFINITY)",
    "(Number).POSITIVE_INFINITY",
    "Number[\"POSITIVE_INFINITY\"]",
    "1e999",
];

/// A maximum bounds only the child that has it: where another child of the
/// nested layout fills with none, the layout grows, in Qt's as in Ljós's
/// (#1646). Whichever layout is in whichever, on either axis.
#[test]
fn a_bounded_filler_beside_an_unbounded_one_lets_a_nested_layout_grow() {
    let layouts = ["RowLayout", "ColumnLayout", "GridLayout"];
    for (outer, inner) in layouts.iter().flat_map(|o| layouts.map(|i| (o, i))) {
        for axis in ["Width", "Height"] {
            let fills = format!("Layout.fill{axis}: true");
            for bounded in [
                format!("{fills}; Layout.maximum{axis}: 45"),
                format!("{fills}; Layout.minimum{axis}: 15; Layout.maximum{axis}: 45"),
                format!("{fills}; Layout.preferred{axis}: 30; Layout.maximum{axis}: 45"),
            ] {
                for unbounded in [
                    fills.clone(),
                    format!("{fills}; Layout.minimum{axis}: 25"),
                    format!("{fills}; Layout.preferred{axis}: 40"),
                    format!("{fills}; Layout.maximum{axis}: Infinity"),
                    format!("{fills}; Layout.maximum{axis}: (Number.POSITIVE_INFINITY)"),
                ] {
                    for (a, b) in [(&bounded, &unbounded), (&unbounded, &bounded)] {
                        for told in [String::new(), format!("{fills};")] {
                            let body = format!(
                                "Item {{ {outer} {{ {inner} {{ {told} Item {{ {a} }} Item {{ {b} }} }} }} }}"
                            );
                            let text = lowered(&format!("{LAYOUTS}{body}\n"));
                            let nested = inner.trim_end_matches("Layout");
                            // Written out where the file does not say it.
                            let said = if told.is_empty() {
                                format!("{nested} {{ {fills};")
                            } else {
                                format!("{fills}; Item {{")
                            };
                            assert!(text.contains(&said), "{body}: {text}");
                        }
                    }
                }
            }
        }
    }
}

/// A child of a nested `GridLayout` over two columns grows them only where
/// no other child is in one alone, so it grows the grid for certain only
/// where all span or another child fills.
#[test]
fn a_filler_over_several_columns_grows_a_nested_grid_only_where_it_is_certain() {
    let wide = "Item { Layout.fillWidth: true; Layout.columnSpan: 2 }";
    let grid = |rest: &str| {
        format!("{LAYOUTS}Item {{ RowLayout {{ GridLayout {{ columns: 2; {rest} }} }} }}\n")
    };
    for rest in [
        wide.to_owned(),
        format!("{wide} {wide}"),
        format!("{wide} Item {{ Layout.fillWidth: true }}"),
        "Item { } Item { Layout.fillWidth: true; Layout.columnSpan: 1 }".to_owned(),
        // The rows it covers say nothing of its columns.
        "Item { } Item { Layout.fillWidth: true; Layout.rowSpan: 2 }".to_owned(),
        format!("{wide} Item {{ visible: false }}"),
    ] {
        let text = lowered(&grid(&rest));
        assert!(
            text.contains("Grid { Layout.fillWidth: true;"),
            "{rest}: {text}"
        );
    }
    for rest in [
        format!("Item {{ }} Item {{ }} {wide}"),
        format!("Item {{ }} {wide} Item {{ Layout.fillWidth: true; Layout.maximumWidth: 9 }}"),
    ] {
        let reason = kept_for(&grid(&rest));
        assert!(reason.contains("grows only where"), "{rest}: {reason}");
    }
}

/// Room past the maximum of every child that fills is spread by Qt's
/// layouts as room no child fills is: a `Grid` is told to `spread` it, and
/// a line layout keeps the file.
#[test]
fn room_past_every_maximum_is_spread() {
    for (bounded, others) in [
        ("Layout.maximumWidth: 45", ""),
        ("Layout.maximumWidth: 45", "Item { implicitWidth: 8 }"),
        ("Layout.maximumWidth: parent.width / 3", ""),
    ] {
        let children = format!("Item {{ Layout.fillWidth: true; {bounded} }} {others}");
        let reason = kept_for(&format!(
            "{LAYOUTS}RowLayout {{ width: 200; {children} }}\n"
        ));
        assert!(
            reason.contains("give a child `Layout.fillWidth: true` and no `Layout.maximumWidth`"),
            "{children}: {reason}"
        );
        let grid = |more: &str| {
            lowered(&format!(
                "{LAYOUTS}Item {{ GridLayout {{ width: 200; {children} {more} }} }}\n"
            ))
        };
        assert!(grid("").contains("spread: true"), "{}", grid(""));
        let filled = grid("Item { Layout.fillWidth: true }");
        assert!(!filled.contains("spread"), "{filled}");
    }
    let text = lowered(&format!(
        "{LAYOUTS}RowLayout {{ width: 200; Item {{ Layout.fillWidth: true; Layout.maximumWidth: 45 }} \
         Item {{ Layout.fillWidth: true }} }}\n"
    ));
    assert!(text.contains("Row {"), "{text}");
}

/// A maximum of `Infinity` is none, however it is written and whether the
/// child or the root of its file says it: the child takes all the room, no
/// layout spreads any, and the maximum stays as it was written.
#[test]
fn an_infinite_maximum_is_none_however_it_is_written() {
    for infinite in NO_MAXIMUM {
        let child = format!("Item {{ Layout.fillWidth: true; Layout.maximumWidth: {infinite} }}");
        let row = lowered(&format!("{LAYOUTS}RowLayout {{ width: 200; {child} }}\n"));
        assert!(row.contains("Row {"), "{row}");
        assert!(
            row.contains(&format!("Layout.maximumWidth: {infinite} }}")),
            "{row}"
        );
        let grid = lowered(&format!(
            "{LAYOUTS}Item {{ GridLayout {{ width: 200; {child} }} }}\n"
        ));
        assert!(!grid.contains("spread"), "{grid}");

        // The root's, as the pass reads it from the file.
        let filler = format!(
            "import QtQuick\nimport QtQuick.Layouts\n\
             Item {{ Layout.fillWidth: true; Layout.maximumWidth: {infinite} }}\n"
        );
        let root = crate::root(&filler, ljos_syntax::Scripts::Qml).expect("the file parses");
        let source = format!("{LAYOUTS}RowLayout {{ width: 200; Filler {{ }} }}\n");
        let found = lower(&source, &|name: &str| {
            (name == "Filler").then(|| root.clone())
        });
        assert!(
            matches!(found, Outcome::Lowered(_)),
            "{infinite}: {found:?}"
        );
    }
    // What is no infinity, or none the pass can read, may bound.
    for bound in [
        "-Infinity",
        "1e999 / 2",
        "Number.MAX_VALUE",
        "Other.POSITIVE_INFINITY",
    ] {
        kept_for(&format!(
            "{LAYOUTS}RowLayout {{ width: 200; Item {{ Layout.fillWidth: true; Layout.maximumWidth: {bound} }} }}\n"
        ));
    }
}

/// A size a layout is told that is not a whole number is rounded up, as
/// Qt's layouts round the cell they give it: a fraction written is written
/// rounded, a binding is wrapped in `Math.ceil`.
#[test]
fn a_layout_size_that_is_not_whole_is_rounded_up() {
    for (body, out) in [
        (
            "Item { RowLayout { Item { Layout.preferredWidth: 2.5 } } }",
            "Item { Row { spacing: 5; Item { Layout.alignment: Align.VCenter; Layout.preferredWidth: 3 } } }\n",
        ),
        (
            "Item { property real size: 20; ColumnLayout { Item { Layout.preferredHeight: size * 1.5; \
             Layout.minimumWidth: size / 3; Layout.maximumHeight: 40.2 } } }",
            "Item { property real size: 20; Column { spacing: 5; Item { \
             Layout.preferredHeight: Math.ceil(size * 1.5); Layout.minimumWidth: Math.ceil(size / 3); \
             Layout.maximumHeight: 41 } } }\n",
        ),
    ] {
        let text = lowered(&format!("{LAYOUTS}{body}\n"));
        assert!(text.ends_with(out), "{body}: {text}");
    }
}

/// A `GridLayout` puts a child in the cell its `Layout.row` and
/// `Layout.column` name, over the spans it says, as Ljós's `Grid` does.
#[test]
fn a_grid_layout_child_in_a_cell_of_its_own_is_lowered() {
    let text = lowered(&format!(
        "{LAYOUTS}Item {{ GridLayout {{ columns: 2; Item {{ Layout.row: 1; Layout.column: 1; Layout.columnSpan: 2 }} }} }}\n"
    ));
    assert!(
        text.ends_with(
            "Item { Grid { columnSpacing: 5; rowSpacing: 5; columns: 2; Item { Layout.alignment: Align.VCenter; \
             Layout.row: 1; Layout.column: 1; Layout.columnSpan: 2 } } }\n"
        ),
        "{text}"
    );
    let source = format!("{LAYOUTS}Item {{ GridLayout {{ Celled {{ }} }} }}\n");
    let Outcome::Lowered(lowered) = lower(&source, &layout_files) else {
        panic!("{:?}", lower(&source, &layout_files));
    };
    assert!(lowered.text.contains("Grid {"), "{}", lowered.text);
}

/// A `GridLayout` in a layout grows where a child of it fills, as a
/// `RowLayout` there does (qml6), and the pass says so.
#[test]
fn a_grid_layout_in_a_layout_is_told_to_fill_where_it_grows() {
    let text = lowered(&format!(
        "{LAYOUTS}Item {{ RowLayout {{ width: 200; Text {{ text: \"a\" }} \
         GridLayout {{ Text {{ text: \"b\"; Layout.fillWidth: true }} }} }} }}\n"
    ));
    assert!(text.contains("Grid { Layout.fillWidth: true;"), "{text}");
}

/// A child that always fills takes the room whatever one shown only some
/// of the time does, in a layout that is sized and in one that grows.
#[test]
fn a_child_that_always_fills_outweighs_one_that_fills_some_of_the_time() {
    for body in [
        "Item { property bool on; RowLayout { width: 50; Item { Layout.fillWidth: true } \
         Item { visible: on; Layout.fillWidth: true } } }",
        "Item { property bool on; RowLayout { width: 50; Item { visible: on; Layout.fillWidth: true } \
         Item { Layout.fillWidth: true } } }",
        "Item { property bool on; ColumnLayout { RowLayout { Item { Layout.fillWidth: true } \
         Item { visible: on; Layout.fillWidth: true } } } }",
        "Item { property bool on; ColumnLayout { RowLayout { Item { visible: on; Layout.fillWidth: true } \
         Item { Layout.fillWidth: true } } } }",
    ] {
        let text = lowered(&format!("{LAYOUTS}{body}\n"));
        assert!(text.contains("Row {"), "{body}: {text}");
    }
}

/// A `GridLayout` is a `Grid` with Qt's gaps written out, and each child
/// centred in its row; a name of it in a script is `Grid`'s.
#[test]
fn a_grid_layout_is_a_grid_with_its_defaults_written_out() {
    let text = lowered(&format!(
        "{LAYOUTS}Item {{ GridLayout {{ columns: 2; rowSpacing: 1; flow: GridLayout.LeftToRight\n    \
         Rectangle {{ implicitWidth: 20; implicitHeight: 10 }}\n    \
         Item {{ Layout.preferredWidth: 30; Layout.alignment: Qt.AlignRight }} }} }}\n"
    ));
    assert!(
        text.ends_with(
            "Item { Grid { columnSpacing: 5; columns: 2; rowSpacing: 1; flow: Grid.LeftToRight\n    \
             Rectangle { Layout.alignment: Align.VCenter; implicitWidth: 20; implicitHeight: 10 }\n    \
             Item { Layout.preferredWidth: 30; Layout.alignment: Align.Right | Align.VCenter } } }\n"
        ),
        "{text}"
    );
}

/// A top-to-bottom `GridLayout` counts its rows, the count along its flow,
/// as Ljós's `Grid` does; its `flow` names `Grid`'s enumeration.
#[test]
fn a_top_to_bottom_grid_layout_is_a_grid_of_its_rows() {
    let text = lowered(&format!(
        "{LAYOUTS}Item {{ GridLayout {{ flow: GridLayout.TopToBottom; rows: 2\n    \
         Rectangle {{ implicitWidth: 20; implicitHeight: 10 }}\n    \
         Rectangle {{ implicitWidth: 30; implicitHeight: 20 }}\n    \
         Rectangle {{ implicitWidth: 10; implicitHeight: 10 }} }} }}\n"
    ));
    assert!(
        text.ends_with(
            "Item { Grid { columnSpacing: 5; rowSpacing: 5; flow: Grid.TopToBottom; rows: 2\n    \
             Rectangle { Layout.alignment: Align.VCenter; implicitWidth: 20; implicitHeight: 10 }\n    \
             Rectangle { Layout.alignment: Align.VCenter; implicitWidth: 30; implicitHeight: 20 }\n    \
             Rectangle { Layout.alignment: Align.VCenter; implicitWidth: 10; implicitHeight: 10 } } }\n"
        ),
        "{text}"
    );
}

/// A `GridLayout` that may have room no child fills, sized by its file or
/// by one that uses it, is a `Grid` told to `spread` the room over its
/// cells, as Qt's does; one filled on both axes has none to spread.
#[test]
fn a_grid_layout_with_room_to_spare_spreads_it() {
    for (body, written) in [
        (
            "Item { GridLayout { width: 100; Item { implicitWidth: 10 } } }",
            "Item { Grid { columnSpacing: 5; rowSpacing: 5; spread: true; width: 100; ",
        ),
        (
            "GridLayout { columns: 3; Item { implicitWidth: 10 } }",
            "Grid { columnSpacing: 5; rowSpacing: 5; spread: true; columns: 3; ",
        ),
    ] {
        let text = lowered(&format!("{LAYOUTS}{body}\n"));
        assert!(text.contains(written), "{body}: {text}");
    }
    let text = lowered(&format!(
        "{LAYOUTS}GridLayout {{ Item {{ Layout.fillWidth: true; Layout.fillHeight: true }} }}\n"
    ));
    assert!(!text.contains("spread"), "{text}");
}

/// What a `StackLayout` attaches to its pages is `Pages`' own, read by its
/// name, handled, or read off a page.
#[test]
fn what_a_stack_layout_attaches_is_what_pages_does() {
    for (body, out) in [
        (
            "StackLayout { Item { visible: StackLayout.isCurrentItem } }",
            "Pages { Item { visible: Pages.isCurrentItem } }\n",
        ),
        (
            "StackLayout { Item { StackLayout.onIsCurrentItemChanged: {} } }",
            "Pages { Item { Pages.onIsCurrentItemChanged: {} } }\n",
        ),
        (
            "StackLayout { Item { id: page } property int at: page.StackLayout.index }",
            "Pages { Item { id: page } property int at: page.Pages.index }\n",
        ),
    ] {
        let text = lowered(&format!("{LAYOUTS}{body}\n"));
        assert!(text.ends_with(out), "{body}: {text}");
    }
}

/// The new name of a type a script reads would be the script's own.
#[test]
fn a_local_with_the_new_name_of_a_layout_keeps_the_file() {
    for (body, new) in [
        (
            "StackLayout { Item { function f() { const Pages = 1; return StackLayout.index + Pages } } }",
            "Pages",
        ),
        (
            "Item { function f() { const Grid = 1; return GridLayout.TopToBottom + Grid } }",
            "Grid",
        ),
    ] {
        let reason = kept_for(&format!("{LAYOUTS}{body}\n"));
        assert!(reason.contains(&format!("`{new}`")), "{body}: {reason}");
    }
}

/// A `StackLayout` is `Pages`, with what it says as it says it.
#[test]
fn a_stack_layout_is_pages() {
    let text = lowered(&format!(
        "{LAYOUTS}Item {{ StackLayout {{ currentIndex: 1; Item {{ }} Item {{ }} }} }}\n"
    ));
    assert!(
        text.ends_with("Item { Pages { currentIndex: 1; Item { } Item { } } }\n"),
        "{text}"
    );
}

/// What a `GridLayout` or `StackLayout` says that the pass cannot yet
/// carry over keeps the file, and says which.
#[test]
fn where_a_grid_layout_or_stack_layout_disagrees_the_file_is_kept() {
    for (body, why) in [
        (
            "GridLayout { rows: 2 }",
            "`rows` of a `GridLayout` is ignored",
        ),
        (
            "GridLayout { flow: GridLayout.TopToBottom; columns: 2 }",
            "`columns` of a `GridLayout` is ignored along a top-to-bottom flow",
        ),
        ("GridLayout { flow: f }", "`flow`"),
        (
            "GridLayout { layoutDirection: Qt.RightToLeft }",
            "`layoutDirection`",
        ),
        (
            "GridLayout { uniformCellWidths: true }",
            "`uniformCellWidths`",
        ),
        (
            "Item { GridLayout { property bool spread; width: 100; Item { implicitWidth: 10 } } }",
            "declares a `spread` of its own",
        ),
        (
            "RowLayout { property bool spread; Item { Layout.fillWidth: true } }",
            "Ljós's `Row` would read it as its `spread`",
        ),
        (
            "Column { function spread() {} Item { width: 10; height: 10 } }",
            "Ljós's `Column` would read it as its `spread`",
        ),
        (
            "RowLayout { Item { Layout.fillWidth: true } StackLayout { } }",
            "grows only where a child of it fills and is bounded by its children",
        ),
        (
            "RowLayout { Item { Layout.fillWidth: true; RowLayout.spread: 1 } }",
            "`RowLayout`'s attached properties are not in Ljos.Layout yet",
        ),
        (
            "GridLayout { Item { Layout.alignment: a } }",
            "`GridLayout` centres a child that says nothing of how it is aligned across the \
             row, where Ljós's `Grid` puts it at the top",
        ),
        (
            "GridLayout { Item { Layout.alignment: Qt.AlignBaseline } }",
            "`Qt.AlignBaseline` is not in Ljós's `Grid` yet",
        ),
    ] {
        let reason = kept_for(&format!("{LAYOUTS}{body}\n"));
        assert!(reason.contains(why), "{body}: {reason}");
    }
}

/// Each way a line layout and Ljós's arrangement would place a child
/// differently keeps the file, and says which.
#[test]
fn where_a_layout_and_the_arrangement_disagree_the_file_is_kept() {
    for (body, why) in [
        (
            "RowLayout { Text { text: \"a\"; width: 80 } }",
            "`width` of a `Text` in a `RowLayout`",
        ),
        (
            "RowLayout { Item { implicitWidth: 8; width: 80 } }",
            "`width` of a `Item`",
        ),
        (
            "Item { RowLayout { Item { Layout.preferredWidth: -2.5 } } }",
            "`Layout.preferredWidth` is not a whole number",
        ),
        (
            "RowLayout { width: 100; Item { implicitWidth: 8 } }",
            "spreads the room",
        ),
        (
            "ColumnLayout { anchors.fill: parent; Item { implicitHeight: 8 } }",
            "give a child `Layout.fillHeight: true`",
        ),
        (
            "ColumnLayout { Item { Layout.fillHeight: true } RowLayout { width: 50 } }",
            "a `RowLayout` in a `ColumnLayout` grows only where a child of it fills",
        ),
        (
            "Item { ColumnLayout { RowLayout { Layout.fillWidth: true; Item { } } } }",
            "a `RowLayout` in a `ColumnLayout` grows only where",
        ),
        (
            "Item { property bool on; ColumnLayout { RowLayout { Item { visible: on; Layout.fillWidth: true } } } }",
            "a `RowLayout` in a `ColumnLayout` grows only where",
        ),
        (
            "Item { property var names: []; ColumnLayout { RowLayout { Item { implicitWidth: 4 } \
             Repeater { model: names; Item { Layout.fillWidth: true } } } } }",
            "a `RowLayout` in a `ColumnLayout` grows only where",
        ),
        (
            "Item { ColumnLayout { RowLayout { Repeater { model: 0; Item { Layout.fillWidth: true } } } } }",
            "a `RowLayout` in a `ColumnLayout` grows only where",
        ),
        (
            "Item { ColumnLayout { RowLayout { Item { Layout.fillWidth: true; Layout.maximumWidth: 9 } } } }",
            "a `RowLayout` in a `ColumnLayout` grows only where",
        ),
        (
            "Item { ColumnLayout { RowLayout { Item { Layout.fillWidth: true; Layout.maximumWidth: 9 } \
             Item { implicitWidth: 4 } } } }",
            "a `RowLayout` in a `ColumnLayout` grows only where",
        ),
        (
            "Item { property bool on; ColumnLayout { RowLayout { Item { Layout.fillWidth: true; Layout.maximumWidth: 9 } \
             Item { visible: on; Layout.fillWidth: true } } } }",
            "a `RowLayout` in a `ColumnLayout` grows only where",
        ),
        (
            "RowLayout { Item { anchors.top: parent.top } }",
            "`anchors.top` on a child",
        ),
        ("RowLayout { uniformCellSizes: true }", "`uniformCellSizes`"),
        (
            "RowLayout { Item { Layout.alignment: Qt.AlignBaseline } }",
            "`Qt.AlignBaseline`",
        ),
        (
            "RowLayout { Item { Layout.alignment: a } }",
            "not one the pass can read",
        ),
        ("RowLayout { Swatch { } }", "a file of the project"),
    ] {
        let reason = kept_for(&format!("{LAYOUTS}{body}\n"));
        assert!(reason.contains(why), "{body}: {reason}");
    }
}

#[test]
fn a_positioner_is_lowered_as_it_is_written() {
    let source =
        "import QtQuick\nColumn { spacing: 4; Rectangle { width: 6; height: 4 } Swatch { } }\n";
    let locals = |name: &str| (name == "Swatch").then(|| root_of("Rectangle", &["color", "width"]));
    let Outcome::Lowered(lowered) = lower(source, &locals) else {
        panic!("not lowered");
    };
    assert!(
        lowered
            .text
            .ends_with("Column { spacing: 4; Rectangle { width: 6; height: 4 } Swatch { } }\n")
    );
}

/// What a value source or a `Behavior` of a file's root moves is that
/// file's own to place, as what the root binds is.
#[test]
fn a_positioner_child_is_checked_by_what_its_files_root_animates() {
    let locals = |name: &str| match name {
        "Slide" => Some(Root {
            animated: vec!["y".into()],
            ..root_of("Item", &["width"])
        }),
        "Deck" => Some(root_of("Slide", &[])),
        _ => None,
    };
    for (body, why) in [
        ("Row { Slide { } }", "`Slide`'s root sets `y`"),
        ("Row { Deck { } }", "`Deck`'s root sets `y`"),
        (
            "Item { component Drop: Item { Behavior on y { NumberAnimation {} } } Row { Drop { } } }",
            "`Drop`'s root sets `y`",
        ),
    ] {
        let Outcome::Kept(kept) = lower(&format!("import QtQuick\n{body}\n"), &locals) else {
            panic!("{body}: lowered");
        };
        assert!(kept.to_string().contains(why), "{body}: {kept}");
    }
    // Along the row it is the row's to place, in Qt's and in Ljós's.
    for body in [
        "Column { Slide { } }",
        "Row { Item { NumberAnimation on opacity { to: 1 } } }",
    ] {
        let source = format!("import QtQuick\n{body}\n");
        assert!(
            matches!(lower(&source, &locals), Outcome::Lowered(_)),
            "{body}: kept"
        );
    }
}

/// A child that is a file of the project is placed by what its root binds
/// too: Qt's `Row` ignores a `Layout` and a `y` there, Ljós's would not.
#[test]
fn a_positioner_child_is_checked_by_its_files_root() {
    let locals = |name: &str| match name {
        "Swatch" => Some(root_of("Item", &["Layout.fillWidth", "width"])),
        "Tile" => Some(root_of("Item", &["y"])),
        "Chip" => Some(root_of("Tile", &["color"])),
        "Pin" => Some(root_of("Item", &["anchors.centerIn"])),
        _ => None,
    };
    for (body, child, why) in [
        (
            "Row { Swatch { } }",
            "Swatch",
            "`Swatch`'s root sets `Layout.fillWidth`, which is ignored by Qt's `Row` and would \
             be honoured by Ljós's",
        ),
        ("Row { Tile { } }", "Tile", "`Tile`'s root sets `y`"),
        ("Row { Chip { } }", "Chip", "`Chip`'s root sets `y`"),
        ("Row { Pin { } }", "Pin", "`anchors.centerIn` on a child"),
        (
            "Item { component Mark: Item { y: 2 } Row { Mark { } } }",
            "Mark { }",
            "`Mark`'s root sets `y`",
        ),
    ] {
        let source = format!("import QtQuick\n{body}\n");
        let Outcome::Kept(kept) = lower(&source, &locals) else {
            panic!("{body}: lowered");
        };
        assert!(kept.to_string().contains(why), "{body}: {}", kept);
        assert_eq!(
            kept.at,
            source.rfind(child).unwrap(),
            "{body}: at the child"
        );
    }
}

/// The root of a file of the project, binding `values` (each also a name
/// it binds) and the names `others` with values the pass cannot read.
fn valued(type_name: &str, values: &[(&str, &str)], others: &[&str]) -> Root {
    let names = values.iter().map(|(n, _)| *n).chain(others.iter().copied());
    Root {
        values: values
            .iter()
            .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
            .collect(),
        ..root_of(type_name, &names.collect::<Vec<_>>())
    }
}

/// The files of the project the layout tests below hold.
fn layout_files(name: &str) -> Option<Root> {
    let chip = &[("implicitWidth", "40"), ("implicitHeight", "20")];
    match name {
        "Chip" => Some(valued("Rectangle", chip, &["color"])),
        "Bar" => Some(valued(
            "Rectangle",
            &[("Layout.fillWidth", "true"), ("implicitHeight", "4")],
            &[],
        )),
        "Dot" => Some(valued("Item", &[], &[])),
        "Big" => Some(valued("Chip", &[("implicitWidth", "60")], &[])),
        "Pinned" => Some(valued("Item", &[], &["anchors.centerIn"])),
        "Odd" => Some(valued("Item", &[], &["Layout.preferredWidth"])),
        "Aligned" => Some(valued("Item", chip, &["Layout.alignment"])),
        "Inner" => Some(valued("ColumnLayout", &[], &[])),
        // Its file imports no module that brings `Rectangle`: Qt does not
        // load it.
        "Bare" => Some(Root {
            imports: vec!["QtQuick.Layouts".to_owned()],
            ..valued("Rectangle", &[("implicitWidth", "40")], &[])
        }),
        "Gone" => Some(valued("Mystery", &[], &[])),
        "Ticker" => Some(valued("Timer", &[("interval", "10")], &[])),
        "Celled" => Some(valued("Item", &[("Layout.row", "1")], &[])),
        // It would fill, if it were shown.
        "Hidden" => Some(valued(
            "Rectangle",
            &[
                ("visible", "false"),
                ("Layout.fillWidth", "true"),
                ("implicitHeight", "4"),
            ],
            &[],
        )),
        // Its file imports the controls, whose `Button` it is, though the
        // file that holds it need not.
        "Pressed" => Some(Root {
            imports: vec!["QtQuick".to_owned(), "QtQuick.Controls.Basic".to_owned()],
            ..valued("Button", &[], &["text"])
        }),
        _ => None,
    }
}

/// A child that is a file of the project is sized in a layout by what its
/// root binds, under what the child binds: Qt's layout reads one item.
#[test]
fn a_layout_child_is_sized_by_its_files_root() {
    for (body, out) in [
        (
            "Item { RowLayout { Chip { } } }",
            "Item { Row { spacing: 5; Chip { Layout.alignment: Align.VCenter; } } }\n",
        ),
        // What the root fills leaves no room to spread.
        (
            "RowLayout { width: 100; Bar { } }",
            "Row { spacing: 5; width: 100; Bar { Layout.alignment: Align.VCenter; } }\n",
        ),
        // A root with no size of its own is counted, as an `Item` is.
        (
            "Item { ColumnLayout { Dot { } } }",
            "Item { Column { spacing: 5; Dot { Layout.fillWidth: false; } } }\n",
        ),
        // The child's own binding is read over its root's.
        (
            "Item { ColumnLayout { Big { implicitWidth: 0; width: 3 } } }",
            "Item { Column { spacing: 5; Big { implicitWidth: 0; width: 3 } } }\n",
        ),
        // The root's type is the one its own file's imports name.
        (
            "Item { RowLayout { Pressed { } } }",
            "Item { Row { spacing: 5; Pressed { Layout.alignment: Align.VCenter; } } }\n",
        ),
        // A root that is no item is not laid out, as a `Timer` written
        // there is not.
        (
            "Item { RowLayout { Ticker { } Chip { } } }",
            "Item { Row { spacing: 5; Ticker { } Chip { Layout.alignment: Align.VCenter; } } }\n",
        ),
        // Across a column, Qt's layout and Ljós's box put a child at the
        // start alike, so the alignment its root says holds as it is.
        (
            "Item { ColumnLayout { Aligned { } } }",
            "Item { Column { spacing: 5; Aligned { } } }\n",
        ),
        // A layout in a layout grows where its child's root fills.
        (
            "Item { ColumnLayout { RowLayout { Bar { } } } }",
            "Item { Column { spacing: 5; Row { Layout.fillWidth: true; spacing: 5; \
             Bar { Layout.alignment: Align.VCenter; } } } }\n",
        ),
    ] {
        let source = format!("{LAYOUTS}{body}\n");
        let Outcome::Lowered(lowered) = lower(&source, &layout_files) else {
            panic!("{body}: {:?}", lower(&source, &layout_files));
        };
        assert!(lowered.text.ends_with(out), "{body}: {}", lowered.text);
    }
}

/// What a file's root binds keeps a file that holds it in a layout where
/// the same written on the child would.
#[test]
fn a_layout_child_is_kept_by_its_files_root() {
    for (body, child, why) in [
        (
            "Item { RowLayout { Pinned { } } }",
            "Pinned",
            "`anchors.centerIn` on a child",
        ),
        (
            "Item { RowLayout { Big { width: 3 } } }",
            "width",
            "`width` of a `Big`",
        ),
        (
            "Item { RowLayout { Odd { } } }",
            "Odd",
            "`Layout.preferredWidth` is not a whole number",
        ),
        (
            "Item { RowLayout { Aligned { } } }",
            "Aligned",
            "`Layout.alignment` is not one the pass can read",
        ),
        (
            "Item { RowLayout { Inner { } } }",
            "Inner",
            "a file of the project",
        ),
        (
            "Item { RowLayout { Gone { } } }",
            "Gone",
            "a file of the project",
        ),
        // A delegate is a child of the layout as one written there is.
        (
            "Item { RowLayout { Repeater { model: 1; Inner { } } } }",
            "Inner",
            "a file of the project",
        ),
        (
            "Item { RowLayout { Bare { } } }",
            "Bare",
            "a file of the project",
        ),
        (
            "RowLayout { width: 100; Chip { } }",
            "RowLayout",
            "spreads the room",
        ),
        // A child that is not shown takes no room, and fills none.
        (
            "RowLayout { width: 100; Hidden { } Chip { } Chip { } }",
            "RowLayout",
            "spreads the room",
        ),
    ] {
        let source = format!("{LAYOUTS}{body}\n");
        let Outcome::Kept(kept) = lower(&source, &layout_files) else {
            panic!("{body}: lowered");
        };
        assert!(kept.to_string().contains(why), "{body}: {kept}");
        assert_eq!(kept.at, source.rfind(child).unwrap(), "{body}: {kept}");
    }
}

/// A project of `files` files, `Link1` built on `Link2` and so on, the
/// last on a sized `Rectangle`.
fn chain(files: usize) -> impl Fn(&str) -> Option<Root> {
    move |name: &str| {
        let at: usize = name.strip_prefix("Link")?.parse().ok()?;
        let base = if at == files {
            "Rectangle".to_owned()
        } else {
            format!("Link{}", at + 1)
        };
        let size = [("implicitWidth", "40"), ("implicitHeight", "20")];
        (1..=files).contains(&at).then(|| valued(&base, &size, &[]))
    }
}

/// A child's roots are followed through 16 files to the item of Qt's the
/// last is built on; a 17th is past what the pass follows.
#[test]
fn a_layout_childs_roots_are_followed_through_sixteen_files() {
    let source = format!("{LAYOUTS}Item {{ RowLayout {{ Link1 {{ }} }} }}\n");
    let Outcome::Lowered(lowered) = lower(&source, &chain(16)) else {
        panic!("16 files: {:?}", lower(&source, &chain(16)));
    };
    assert!(
        lowered
            .text
            .contains("Link1 { Layout.alignment: Align.VCenter; }"),
        "{}",
        lowered.text
    );
    let Outcome::Kept(kept) = lower(&source, &chain(17)) else {
        panic!("17 files: lowered");
    };
    assert!(kept.to_string().contains("a file of the project"), "{kept}");
}

/// A layout at the root of a file, or of an inline component, may be sized
/// by a file that uses it: with nothing to fill the room, Qt spreads it.
#[test]
fn a_root_layout_with_nothing_to_fill_it_is_kept() {
    for body in [
        "RowLayout { Item { implicitWidth: 8 } }",
        "Item { component Bar: ColumnLayout { Item { implicitHeight: 8 } } }",
        "Item { property Item bar: RowLayout { Item { implicitWidth: 8 } } }",
        "Item { Component { RowLayout { Item { implicitWidth: 8 } } } }",
    ] {
        let reason = kept_for(&format!("{LAYOUTS}{body}\n"));
        assert!(reason.contains("spreads the room"), "{body}: {reason}");
        assert!(
            reason.contains("a file that uses it may size it"),
            "{body}: {reason}"
        );
    }
    lowered(&format!(
        "{LAYOUTS}RowLayout {{ Item {{ implicitWidth: 8; Layout.fillWidth: true }} }}\n"
    ));
}

#[test]
fn an_alignment_the_pass_cannot_read_is_reported_at_its_binding() {
    let source = format!(
        "{LAYOUTS}Item {{ RowLayout {{ Item {{ Layout.alignment: {{ return Qt.AlignTop }} }} }} }}\n"
    );
    let Outcome::Kept(kept) = lower(&source, &no_locals) else {
        panic!("lowered");
    };
    assert_eq!(
        kept.at,
        source.find("Layout.alignment").unwrap(),
        "{}",
        kept
    );
}

#[test]
fn where_a_positioner_and_the_arrangement_disagree_the_file_is_kept() {
    for (body, why) in [
        (
            "Row { Item { Layout.fillWidth: true } }",
            "`Layout.fillWidth` is ignored by Qt's `Row` and would be honoured by Ljós's",
        ),
        ("Row { Item { y: 4 } }", "leaves a child's `y` to it"),
        ("Column { Item { x: 4 } }", "leaves a child's `x` to it"),
        (
            "Column { Item { NumberAnimation on x { to: 4 } } }",
            "leaves a child's `x` to it",
        ),
        (
            "Row { Item { Behavior on y { NumberAnimation {} } } }",
            "leaves a child's `y` to it",
        ),
        (
            "Row { Item { anchors.fill: parent } }",
            "`anchors.fill` on a child",
        ),
        (
            "Row { Item { anchors.verticalCenter: parent.verticalCenter } }",
            "`anchors.verticalCenter` places a child across Qt's `Row`, which honours it",
        ),
        (
            "Column { Item { anchors.right: parent.right } }",
            "places it across with `Layout.alignment`",
        ),
        // Along the row an anchor is overridden, as `anchors.fill` is.
        (
            "Row { Item { anchors.left: parent.left } }",
            "`anchors.left` on a child",
        ),
        (
            "Row { onPositioningComplete: {} }",
            "`onPositioningComplete` is a member of Qt's `Row`",
        ),
        (
            "Column { Text { text: Positioner.index } }",
            "it uses `Positioner`",
        ),
        ("Row { Repeater { model: 2; Item { y: 1 } } }", "`y`"),
    ] {
        let reason = kept_for(&format!("import QtQuick\n{body}\n"));
        assert!(reason.contains(why), "{body}: {reason}");
    }
}

/// A positioner's transitions are the arrangement's too: the row is lowered
/// and keeps them as written.
#[test]
fn a_row_with_transitions_is_lowered() {
    let text = lowered(
        "import QtQuick\nRow {\n    move: Transition { NumberAnimation { properties: \"x\" } }\n    \
         Rectangle { width: 4; height: 4 }\n}\n",
    );
    assert!(text.contains("import Ljos.Layout"), "{text}");
    assert!(
        text.contains("move: Transition { NumberAnimation { properties: \"x\" } }"),
        "{text}"
    );
}

/// A file that arranges children with Qt's positioners imports
/// `Ljos.Layout` on the line it imports `Ljos.Ui`; one that imported
/// QtQuick.Layouts imports it on that line.
#[test]
fn a_file_that_arranges_imports_ljos_layout() {
    let text = lowered("import QtQuick\nRow { Rectangle { width: 4; height: 4 } }\n");
    assert!(
        text.starts_with("pragma Scripts: JavaScript; import Ljos.Ui; import Ljos.Layout\nRow"),
        "{text}"
    );
    let text = lowered("import QtQuick\nRectangle { color: \"red\" }\n");
    assert!(!text.contains("Ljos.Layout"), "{text}");
    let text = lowered(&format!("{LAYOUTS}Item {{ }}\n"));
    assert!(
        text.starts_with("pragma Scripts: JavaScript; import Ljos.Ui\nimport Ljos.Layout\nItem"),
        "{text}"
    );
}

const TILE: &str = "Rectangle { width: 10; height: 10 }";

#[test]
fn a_grid_and_a_flow_are_lowered_as_they_are_written() {
    for body in [
        format!("Grid {{ columns: 2; spacing: 4; {TILE} {TILE} {TILE} }}"),
        // No spacing: a line it does not fill counts none.
        format!("Grid {{ columns: 3; {TILE} {TILE} }}"),
        format!("Grid {{ rows: 2; flow: Grid.TopToBottom; spacing: 3; {TILE} {TILE} {TILE} }}"),
        format!("Flow {{ width: 30; spacing: 2; {TILE} {TILE} {TILE} }}"),
    ] {
        let text = lowered(&format!("import QtQuick\n{body}\n"));
        assert!(text.ends_with(&format!("\n{body}\n")), "{body}: {text}");
    }
    let text = lowered(&format!("import QtQuick\nGrid {{ {TILE} }}\n"));
    assert!(
        text.ends_with(&format!("\nGrid {{ columns: 4; {TILE} }}\n")),
        "{text}"
    );
}

/// A count of 0 is no count to Qt's `Grid` (qml6), so a `columns: 0` is
/// its four columns, written once.
#[test]
fn a_grid_of_no_columns_is_given_qt_s_four_once() {
    for (body, want) in [
        (
            format!("Grid {{ columns: 0; {TILE} }}"),
            format!("Grid {{ columns: 4; {TILE} }}"),
        ),
        (
            format!("Grid {{ rows: 0; columns: 0; {TILE} }}"),
            format!("Grid {{ rows: 0; columns: 4; {TILE} }}"),
        ),
        (
            format!("Grid {{ rows: 0; {TILE} }}"),
            format!("Grid {{ columns: 4; rows: 0; {TILE} }}"),
        ),
    ] {
        let text = lowered(&format!("import QtQuick\n{body}\n"));
        assert!(text.ends_with(&format!("\n{want}\n")), "{body}: {text}");
    }
}

/// Each way Qt's `Grid` counts room Ljós's does not keeps the file, and
/// says which.
#[test]
fn where_a_grid_positioner_and_ljos_grid_disagree_the_file_is_kept() {
    for (body, why) in [
        (
            format!("Grid {{ columns: 3; spacing: 5; {TILE} {TILE} }}"),
            "spacing after a row of children it does not fill",
        ),
        (
            format!("Grid {{ spacing: 1; {TILE} }}"),
            "spacing after a row of children it does not fill",
        ),
        (
            format!("Grid {{ rows: 4; rowSpacing: 2; {TILE} {TILE} {TILE} {TILE} {TILE} }}"),
            "it has 4 rows and 5 children to fill them, 2 to a row",
        ),
        (
            format!("Grid {{ rows: 1; columns: 1; {TILE} {TILE} }}"),
            "a child beyond its rows and columns",
        ),
        (
            format!("Grid {{ columns: 2; spacing: 2; Repeater {{ model: 3; {TILE} }} }}"),
            "it has a `Repeater`",
        ),
        (
            format!("Grid {{ columns: 2; spacing: 2; Item {{ }} {TILE} }}"),
            "for as many children as it may show",
        ),
        (
            format!(
                "Grid {{ columns: 2; spacing: 2; {TILE} Rectangle {{ visible: on; width: 1; height: 1 }} }}"
            ),
            "for as many children as it may show",
        ),
        (
            "Grid { columns: n }".to_string(),
            "`columns` of a `Grid` is not a whole number",
        ),
        (
            "Grid { flow: f }".to_string(),
            "`flow` of a `Grid` is not one the pass can read",
        ),
        (
            "Grid { horizontalItemAlignment: a }".to_string(),
            "`horizontalItemAlignment` of a `Grid` is not one the pass can read",
        ),
        (
            "Grid { verticalItemAlignment: Grid.AlignLeft }".to_string(),
            "`verticalItemAlignment` of a `Grid` is not one the pass can read",
        ),
        (
            "Grid { Rectangle { anchors.centerIn: parent } }".to_string(),
            "`anchors.centerIn` on a child of a `Grid`",
        ),
        (
            "Flow { add: Transition { } }".to_string(),
            "`add` keeps a `Flow` as Qt's until the Box rules reach a wrapping line",
        ),
    ] {
        let reason = kept_for(&format!("import QtQuick\n{body}\n"));
        assert!(reason.contains(why), "{body}: {reason}");
    }
    // A hidden child and one with no size are left out by both.
    lowered(&format!(
        "import QtQuick\nGrid {{ columns: 2; spacing: 2; {TILE} {TILE} Rectangle {{ visible: false }} Item {{ width: 0 }} }}\n"
    ));
}

/// The files of [`layout_files`], with a `Base` beside them that a file
/// of a directory or a module of the project does not see: it names
/// another `Base`, or none.
struct Homes;

impl Locals for Homes {
    fn root(&self, name: &str) -> Option<Root> {
        match name {
            "Base" => layout_files("Chip"),
            // Its file imports a module this one does not, whose `Base` it
            // is built on.
            "Kitted" => Some(Root {
                imports: vec!["QtQuick".to_owned(), "My.Kit".to_owned()],
                ..valued("Base", &[], &[])
            }),
            // Its file imports a module of the project whose types the
            // project does not know, which may have a `Chip` too.
            "Opaque" => Some(Root {
                imports: vec!["QtQuick".to_owned(), "Other.Files".to_owned()],
                ..valued("Chip", &[], &[])
            }),
            // One whose types the project knows, without a `Chip`.
            "Clear" => Some(Root {
                imports: vec!["QtQuick".to_owned(), "Known.Files".to_owned()],
                ..valued("Chip", &[], &[])
            }),
            _ => layout_files(name),
        }
    }

    fn module(&self, uri: &str) -> Option<ProjectModule> {
        matches!(uri, "My.Kit" | "Other.Files" | "Known.Files").then_some(ProjectModule::Files)
    }

    fn imports_type(&self, from: Imported<'_>, name: &str) -> Option<bool> {
        match from {
            Imported::Module("Known.Files") => Some(false),
            _ => self.imported(from, name).map(|_| true),
        }
    }

    fn imported(&self, from: Imported<'_>, name: &str) -> Option<Root> {
        match (from, name) {
            (Imported::Module("My.Kit"), "Base") => Some(valued("ColumnLayout", &[], &[])),
            // `parts` has no `Base`.
            (Imported::Dir("parts"), "Widget") => Some(valued("Base", &[], &[])),
            (Imported::Dir("parts"), "Strip") => Some(valued("Tile", &[], &[])),
            (Imported::Dir("parts"), "Tile") => layout_files("Chip"),
            _ => None,
        }
    }
}

/// A root built on a name is built on what the name is in the root's file,
/// not in the file that holds the type: a name of that file's own
/// directory and imports, or none it can tell.
#[test]
fn a_roots_base_is_what_its_own_file_names() {
    let source = format!(
        "{LAYOUTS}import \"parts\"\nItem {{ RowLayout {{ Strip {{ }} Base {{ }} Clear {{ }} }} }}\n"
    );
    let Outcome::Lowered(_) = lower(&source, &Homes) else {
        panic!("{source}: kept");
    };
    for (body, child) in [
        ("Item { RowLayout { Widget { } } }", "Widget"),
        ("Item { RowLayout { Kitted { } } }", "Kitted"),
        ("Item { RowLayout { Opaque { } } }", "Opaque"),
    ] {
        let source = format!("{LAYOUTS}import \"parts\"\n{body}\n");
        let Outcome::Kept(kept) = lower(&source, &Homes) else {
            panic!("{body}: lowered");
        };
        assert!(
            kept.to_string().contains("a file of the project"),
            "{body}: {kept}"
        );
        assert_eq!(kept.at, source.rfind(child).unwrap(), "{body}: {kept}");
    }
}

/// The type a root is built on, as the members of an object of it go, is
/// what the root's own file names too: `parts` has no `Base`, so what a
/// `Widget` holds is not known, though the `Base` beside this file is a
/// `Rectangle`.
#[test]
fn the_type_a_roots_base_is_is_what_its_own_file_names() {
    let source = "import QtQuick\nimport \"parts\"\n\
                  Item { Widget { property color c: Qt.rgba(1, 0, 0, 1) } }\n";
    let Outcome::Kept(kept) = lower(source, &Homes) else {
        panic!("{source}: lowered");
    };
    assert!(kept.to_string().contains("`Qt.rgba`"), "{kept}");
    // Beside this file, the `Base` is this directory's.
    let source = "import QtQuick\nItem { Base { property color c: Qt.rgba(1, 0, 0, 1) } }\n";
    let Outcome::Lowered(_) = lower(source, &Homes) else {
        panic!("{source}: kept");
    };
}

/// A module `Kit` of the project whose `Widget` is built on `Base`, and a
/// module `Other` whose `Base` is a sized `Rectangle`.
struct Kits {
    /// The `Base` `Kit` lists, if it lists one.
    listed: Option<Root>,
    /// Whether `Widget`'s file imports `Other`.
    imports_other: bool,
    /// The `Base` a directory of `Kit`'s files has that `Kit` does not
    /// list: none known, one, or more than one.
    unlisted: Option<Option<Root>>,
}

impl Locals for Kits {
    fn root(&self, _: &str) -> Option<Root> {
        None
    }

    fn module(&self, uri: &str) -> Option<ProjectModule> {
        matches!(uri, "Kit" | "Other").then_some(ProjectModule::Files)
    }

    fn imported(&self, from: Imported<'_>, name: &str) -> Option<Root> {
        match (from, name) {
            (Imported::Module("Kit"), "Widget") => Some(Root {
                imports: ["QtQuick", "Other"][..1 + usize::from(self.imports_other)]
                    .iter()
                    .map(ToString::to_string)
                    .collect(),
                ..valued("Base", &[], &[])
            }),
            (Imported::Module("Kit"), "Base") => self.listed.clone(),
            (Imported::Module("Other"), "Base") => Some(valued("Rectangle", CHIP, &[])),
            _ => None,
        }
    }

    fn imports_type(&self, from: Imported<'_>, name: &str) -> Option<bool> {
        Some(self.imported(from, name).is_some())
    }

    fn unlisted(&self, uri: &str, name: &str) -> Option<Option<Root>> {
        if (uri, name) == ("Kit", "Base") {
            self.unlisted.clone()
        } else {
            Some(None)
        }
    }
}

/// A sized `Rectangle`'s members.
const CHIP: &[(&str, &str)] = &[("implicitWidth", "40"), ("implicitHeight", "20")];

/// A file of a module finds the files of its own directory that the
/// module does not list, as one beside a file of a directory does; one
/// the module lists comes first, and what the file imports before both.
#[test]
fn a_module_files_root_is_found_among_its_directorys_unlisted_files() {
    let source = format!("{LAYOUTS}import Kit\nItem {{ RowLayout {{ Widget {{ }} }} }}\n");
    let chip = || Some(valued("Rectangle", CHIP, &[]));
    let column = || Some(valued("ColumnLayout", &[], &[]));
    let kits = |listed, imports_other, unlisted| Kits {
        listed,
        imports_other,
        unlisted,
    };
    for (kits, case) in [
        // An unlisted `Base` that is sized is the one it is built on.
        (kits(None, false, Some(chip())), "an unlisted sized Base"),
        // `Other`'s `Base` comes before any of `Kit`'s directory.
        (
            kits(None, true, Some(column())),
            "Other's Base over an unlisted one",
        ),
        (kits(None, true, None), "Other's Base over two directories'"),
        (
            kits(column(), true, Some(None)),
            "Other's Base over a listed one",
        ),
        // Listed, `Kit`'s `Base` comes before one it does not list.
        (kits(chip(), false, Some(column())), "a listed Base"),
    ] {
        let Outcome::Lowered(_) = lower(&source, &kits) else {
            panic!("{case}: kept");
        };
    }
    for (kits, case) in [
        (
            kits(None, false, Some(column())),
            "an unlisted ColumnLayout",
        ),
        // Of more than one directory's, which it is is not known.
        (kits(None, false, None), "Bases of two directories"),
        (kits(column(), false, Some(chip())), "a listed ColumnLayout"),
    ] {
        let Outcome::Kept(kept) = lower(&source, &kits) else {
            panic!("{case}: lowered");
        };
        assert!(
            kept.to_string().contains("a file of the project"),
            "{case}: {kept}"
        );
    }
}

/// A `Widget` beside this file that imports `Other` and is built on
/// `Base`, and a `Plain` built on `Rectangle`, each beside a `Base` and a
/// `Rectangle` that are `ColumnLayout`s.
struct Shadowed;

impl Locals for Shadowed {
    fn root(&self, name: &str) -> Option<Root> {
        match name {
            "Widget" => Some(Root {
                imports: vec!["QtQuick".to_owned(), "Other".to_owned()],
                ..valued("Base", &[], &[])
            }),
            "Plain" => Some(valued("Rectangle", CHIP, &[])),
            "Base" | "Rectangle" => Some(valued("ColumnLayout", &[], &[])),
            _ => None,
        }
    }

    fn module(&self, uri: &str) -> Option<ProjectModule> {
        (uri == "Other").then_some(ProjectModule::Files)
    }

    fn imported(&self, from: Imported<'_>, name: &str) -> Option<Root> {
        matches!((from, name), (Imported::Module("Other"), "Base"))
            .then(|| valued("Rectangle", CHIP, &[]))
    }

    fn imports_type(&self, from: Imported<'_>, name: &str) -> Option<bool> {
        Some(self.imported(from, name).is_some())
    }
}

/// What a root's file imports has a name before a file beside it does:
/// the `Base` and the `Rectangle` its directory has are not the ones it is
/// built on.
#[test]
fn a_roots_imports_come_before_its_directory() {
    for body in ["Widget { }", "Plain { }"] {
        let source = format!("{LAYOUTS}Item {{ RowLayout {{ {body} }} }}\n");
        let Outcome::Lowered(_) = lower(&source, &Shadowed) else {
            panic!("{body}: kept");
        };
    }
}

/// A `Grid`'s item alignments are Ljós's `Grid`'s, as `Align` flags; one
/// written as `Qt`'s is left to the pass that lowers `Qt`'s members.
#[test]
fn a_grids_item_alignments_are_ljos_grids() {
    let text = lowered(&format!(
        "import QtQuick\nGrid {{ columns: 2; horizontalItemAlignment: Grid.AlignHCenter\n    \
         verticalItemAlignment: Grid.AlignBottom; {TILE} {TILE} }}\n"
    ));
    assert!(
        text.ends_with(&format!(
            "Grid {{ columns: 2; horizontalItemAlignment: Align.HCenter\n    \
             verticalItemAlignment: Align.Bottom; {TILE} {TILE} }}\n"
        )),
        "{text}"
    );
    let text = lowered(&format!(
        "import QtQuick\nGrid {{ columns: 1; horizontalItemAlignment: Qt.AlignRight; \
         verticalItemAlignment: (Grid.AlignVCenter); {TILE} }}\n"
    ));
    assert!(
        text.ends_with(&format!(
            "Grid {{ columns: 1; horizontalItemAlignment: Align.Right; \
             verticalItemAlignment: (Align.VCenter); {TILE} }}\n"
        )),
        "{text}"
    );
}

/// A directory `parts` with a `GridLayout` of its own, built on the type
/// given.
struct OwnGrid(&'static str);

impl Locals for OwnGrid {
    fn root(&self, _: &str) -> Option<Root> {
        None
    }

    fn imported(&self, from: Imported<'_>, name: &str) -> Option<Root> {
        matches!((from, name), (Imported::Dir("parts"), "GridLayout")).then(|| root_of(self.0, &[]))
    }
}

/// Imported after QtQuick.Layouts, a `GridLayout` is the import's, in a
/// script as on an object: neither is Ljos.Layout's `Grid`.
#[test]
fn a_grid_layout_of_an_import_after_qt_is_the_imports_in_a_script_too() {
    let source = "import QtQuick\nimport QtQuick.Layouts\nimport \"parts\"\n\
                  Item { GridLayout { } property var f: GridLayout.TopToBottom }\n";
    match lower(source, &OwnGrid("Item")) {
        Outcome::Lowered(lowered) => {
            assert!(lowered.text.contains("GridLayout { }"), "{}", lowered.text);
            assert!(
                lowered.text.contains("f: GridLayout.TopToBottom"),
                "{}",
                lowered.text
            );
        }
        other => panic!("not lowered: {other:?}"),
    }
}

/// A `GridLayout` of an import after QtQuick.Layouts built on a type
/// Ljós's API has no name for keeps the file, though only a script names it:
/// `GridLayout.TopToBottom` is not `Grid`'s there either.
#[test]
fn a_grid_layout_of_an_import_built_on_what_is_not_lowered_keeps_the_file() {
    let source = "import QtQuick\nimport QtQuick.Layouts\nimport \"parts\"\n\
                  Item { property var f: GridLayout.TopToBottom }\n";
    match lower(source, &OwnGrid("WorkerScript")) {
        Outcome::Kept(kept) => {
            assert!(kept.to_string().contains("WorkerScript"), "{}", kept);
        }
        other => panic!("not kept: {other:?}"),
    }
}

const CHOOSER: &str = "import QtQuick\nimport QtQml.Models\n";

/// A `Repeater` given a `DelegateChooser`, by its id or written in place,
/// makes the choices' delegates: the positioner reads each of them, and
/// the chooser stays where it is written.
#[test]
fn a_repeater_given_a_delegate_chooser_is_lowered() {
    for body in [
        "Column {\n    DelegateChooser {\n        id: chooser\n        role: \"kind\"\n        \
         DelegateChoice { roleValue: \"a\"; Text { text: \"A\" } }\n        \
         DelegateChoice { Text { text: \"other\" } }\n    }\n    \
         Repeater { model: 2; delegate: chooser }\n}\n",
        "Column {\n    Repeater {\n        model: 2\n        delegate: DelegateChooser {\n            \
         DelegateChoice { roleValue: 0; Text { text: \"A\" } }\n            \
         DelegateChoice { delegate: Rectangle { width: 4; height: 4 } }\n        }\n    }\n}\n",
    ] {
        let text = lowered(&format!("{CHOOSER}{body}"));
        assert!(text.contains("import Ljos.Models"), "{text}");
        assert!(text.contains("import Ljos.Layout"), "{text}");
        assert!(text.contains("DelegateChooser {"), "{text}");
    }
}

/// What the pass cannot read of a chooser keeps the file, as a `Repeater`
/// whose delegate it cannot read does; and every choice's delegate is a
/// child of the positioner, so what one of them binds is read.
#[test]
fn a_chooser_the_pass_cannot_read_keeps_the_file() {
    for (body, why) in [
        (
            "Column { Repeater { model: 2; delegate: DelegateChooser { choices: [] } } }",
            "the delegate of a `Repeater` is not one the pass can read",
        ),
        (
            "Column { Repeater { model: 2; delegate: DelegateChooser { } } }",
            "the delegate of a `Repeater` is not one the pass can read",
        ),
        (
            "Column { Repeater { model: 2; delegate: DelegateChooser { \
             DelegateChoice { delegate: Component { Item { } } } } } }",
            "the delegate of a `Repeater` is not one the pass can read",
        ),
        (
            "Row { DelegateChooser { id: chooser; DelegateChoice { \
             Component { Item { width: 4; height: 4; y: 1 } } } } \
             Repeater { model: 2; delegate: chooser } }",
            "the delegate of a `Repeater` is not one the pass can read",
        ),
        (
            "Row { Repeater { model: 2; Component { Item { y: 1 } } } }",
            "the delegate of a `Repeater` is not one the pass can read",
        ),
        (
            "Row { Repeater { model: 2; delegate: DelegateChooser { DelegateChoice { \
             Repeater { model: 1; Item { width: 4; height: 4; y: 1 } } } } } }",
            "the delegate of a `Repeater` is not one the pass can read",
        ),
        (
            "Row { Repeater { model: 2; delegate: DelegateChooser { DelegateChoice { \
             delegate: Repeater { model: 1; Item { width: 4; height: 4; y: 1 } } } } } }",
            "the delegate of a `Repeater` is not one the pass can read",
        ),
        (
            "Row { Repeater { model: 2; Repeater { model: 1; \
             Item { width: 4; height: 4; y: 1 } } } }",
            "the delegate of a `Repeater` is not one the pass can read",
        ),
        (
            "Column { Repeater { model: 2; delegate: elsewhere } }",
            "the delegate of a `Repeater` is not one the pass can read",
        ),
        (
            "Row { Repeater { model: 2; delegate: DelegateChooser { \
             DelegateChoice { Item { } } DelegateChoice { Item { y: 1 } } } } }",
            "`y`",
        ),
    ] {
        let reason = kept_for(&format!("{CHOOSER}{body}\n"));
        assert!(reason.contains(why), "{body}: {reason}");
    }
}

/// A choice whose delegate is another `DelegateChooser` makes one of that
/// chooser's choices, so the pass reads those: a nested chooser that it
/// can read is lowered, and what an inner choice binds is read.
#[test]
fn a_chooser_in_a_choice_is_read_through() {
    let text = lowered(&format!(
        "{CHOOSER}Column {{ Repeater {{ model: 2; delegate: DelegateChooser {{ \
         DelegateChoice {{ delegate: DelegateChooser {{ DelegateChoice {{ Text {{ text: \"A\" }} }} }} }} \
         DelegateChoice {{ Text {{ text: \"B\" }} }} }} }} }}\n"
    ));
    assert!(text.contains("import Ljos.Layout"), "{text}");
    assert_eq!(text.matches("DelegateChooser {").count(), 2, "{text}");
    for (body, why) in [
        (
            "Row { Repeater { model: 2; delegate: DelegateChooser { DelegateChoice { \
             delegate: DelegateChooser { DelegateChoice { Item { y: 1 } } } } } } }",
            "`y`",
        ),
        (
            "Row { Repeater { model: 2; delegate: DelegateChooser { DelegateChoice { \
             delegate: DelegateChooser { } } } } }",
            "the delegate of a `Repeater` is not one the pass can read",
        ),
    ] {
        let reason = kept_for(&format!("{CHOOSER}{body}\n"));
        assert!(reason.contains(why), "{body}: {reason}");
    }
}

/// A row makes one of the choices or none, so a choice that fills fills
/// only some of the time, even where the model has entries.
#[test]
fn a_choice_that_fills_fills_only_some_of_the_time() {
    let reason = kept_for(&format!(
        "{CHOOSER}import QtQuick.Layouts\nItem {{ ColumnLayout {{ RowLayout {{ Repeater {{ model: 2; \
         delegate: DelegateChooser {{ DelegateChoice {{ Item {{ Layout.fillWidth: true }} }} }} }} }} }} }}\n"
    ));
    assert!(
        reason.contains("a `RowLayout` in a `ColumnLayout` grows only where"),
        "{reason}"
    );
}

/// `forceLayout()` is Ljós's arrangement's as it is a positioner's: a
/// column's own call, by its id, by `parent` or unqualified inside it,
/// lowers with it, as a view's beside it does (#1315).
#[test]
fn a_force_layout_lowers_whoever_it_is_of() {
    for body in [
        "Item {\n    ListView { id: view; model: 2; delegate: Text { text: index } }\n    \
         Column { Text { text: \"a\" } }\n    Component.onCompleted: view.forceLayout()\n}",
        "Item {\n    Column { id: tableBody; Text { text: \"a\" } }\n    \
         function relayout() { tableBody.forceLayout() }\n}",
        "Column { Text { text: \"a\"; Component.onCompleted: parent.forceLayout() } }",
        "Column { Component.onCompleted: forceLayout(); Text { text: \"a\" } }",
    ] {
        let text = lowered(&format!("import QtQuick\n{body}\n"));
        assert!(text.contains("import Ljos.Layout"), "{body}: {text}");
        assert!(text.contains("forceLayout()"), "{body}: {text}");
    }
}

/// Whose `effectiveLayoutDirection` a script reads is its receiver's: a
/// view's, or a word of a string, leaves the row beside it to be lowered.
#[test]
fn a_view_s_layout_direction_is_the_view_s() {
    for body in [
        "Item {\n    ListView { id: view; model: 2 }\n    \
         Row { Text { text: \"a\" } }\n    property int d: view.effectiveLayoutDirection\n}",
        "Item {\n    ListView { model: 2; property int d: effectiveLayoutDirection }\n    \
         Row { Text { text: \"a\" } }\n}",
        "Item {\n    // a Row's effectiveLayoutDirection is not read here\n    \
         Row { Text { text: \"effectiveLayoutDirection\" } }\n}",
        "Item {\n    ListView { id: view; model: 2 }\n    \
         Row { Text { text: \"a\" } }\n    property int d: view[\"effectiveLayoutDirection\"]\n}",
        "Item {\n    ListView { id: view; model: 2 }\n    \
         Row { Text { text: \"a\" } }\n    property int d: view./* it */effectiveLayoutDirection\n}",
    ] {
        let text = lowered(&format!("import QtQuick\n{body}\n"));
        assert!(text.contains("import Ljos.Layout"), "{body}: {text}");
    }
}

/// The read that keeps a file is the positioner's own, not a view's
/// earlier in the file: the reason stands where the positioner is read.
#[test]
fn a_positioner_s_read_is_the_one_that_keeps_the_file() {
    let source = "import QtQuick\nItem {\n    ListView { id: view; model: 2 }\n    \
                  Row { id: row; Text { text: \"a\" } }\n    \
                  property int a: view.effectiveLayoutDirection\n    \
                  property int d: row.effectiveLayoutDirection\n}\n";
    let Outcome::Kept(kept) = lower(source, &no_locals) else {
        panic!("lowered: {source}");
    };
    assert!(
        kept.to_string()
            .contains("which only Qt's positioners have"),
        "{kept}"
    );
    assert_eq!(kept.at, source.rfind("effectiveLayoutDirection").unwrap());
}

/// A receiver after a character of more than one byte (a no-break
/// space, which a script reads as a space) is read whole, not cut inside
/// the character.
#[test]
fn a_receiver_after_a_wide_character_is_read_whole() {
    let source = "import QtQuick\nItem {\n    Row { id: row; Text { text: \"a\" } }\n    \
                  property int d:\u{a0}row.effectiveLayoutDirection\n}\n";
    assert!(kept_for(source).contains("which only Qt's positioners have"));
}

/// A positioner's own `effectiveLayoutDirection`, by its id, by `parent`
/// from a child or unqualified inside it, still keeps the file: Ljós's
/// arrangement has none. So does a receiver the file does not resolve.
#[test]
fn a_positioner_s_own_layout_direction_keeps_the_file() {
    for body in [
        "Item {\n    Row { id: row; Text { text: \"a\" } }\n    \
         property int d: row.effectiveLayoutDirection\n}",
        "Row { Text { text: \"a\"; property int d: parent.effectiveLayoutDirection } }",
        "Row { property int d: effectiveLayoutDirection; Text { text: \"a\" } }",
        "Item {\n    property Item target\n    Row { Text { text: \"a\" } }\n    \
         property int d: target.effectiveLayoutDirection\n}",
        // Read with its name as a key, or past a comment, it is read all
        // the same.
        "Item {\n    Row { id: row; Text { text: \"a\" } }\n    \
         property int d: row[\"effectiveLayoutDirection\"]\n}",
        "Item {\n    Row { id: row; Text { text: \"a\" } }\n    \
         property int d: row./* direction */effectiveLayoutDirection\n}",
        // Its `parent` is the one its `parent:` names, not the one it is
        // written in; and one the pass cannot follow may be the row.
        "Item {\n    Row { id: row; Text { text: \"a\" } }\n    \
         Rectangle { parent: row; property int d: parent.effectiveLayoutDirection }\n}",
        "Item {\n    Row { id: row; Text { text: \"a\" } }\n    \
         Rectangle { parent: [row][0]; property int d: parent.effectiveLayoutDirection }\n}",
        // A parameter by an id's name may hold the row, a brace in a
        // string of the parameters before it or not.
        "Item {\n    Row { id: row; Text { text: \"a\" } }\n    Item { id: other }\n    \
         function f(a = \"{\", other) { return other.effectiveLayoutDirection }\n}",
    ] {
        let reason = kept_for(&format!("import QtQuick\n{body}\n"));
        assert!(
            reason.contains("which only Qt's positioners have"),
            "{body}: {reason}"
        );
    }
}

/// What decides whether a read is of a positioner is what the receiver
/// names where it is read: a child's attached `Positioner` read from
/// outside the row, a delegate's `parent` (the row, past its `Repeater`)
/// and a function's parameter that shadows a view's id all keep the file.
#[test]
fn a_positioner_read_through_another_name_keeps_the_file() {
    for (body, why) in [
        (
            "Item {\n    Row { Text { id: cell; text: \"a\" } }\n    \
             property int n: cell.Positioner.index\n}",
            "it uses `Positioner`",
        ),
        (
            // The `cell` read at the root is the row's child: an inline
            // component's `cell` is of its own scope.
            "Item {\n    component Cell: Text { id: cell }\n    \
             Row { Text { id: cell; text: \"a\" } }\n    \
             property int n: cell.Positioner.index\n}",
            "it uses `Positioner`",
        ),
        (
            "Row { Repeater { model: 2; delegate: Text { \
             property int d: parent.effectiveLayoutDirection } } }",
            "which only Qt's positioners have",
        ),
        (
            "Item {\n    ListView { id: view; model: 2 }\n    \
             Row { id: row; Text { text: \"a\" } }\n    \
             function direction(view) { return view.effectiveLayoutDirection }\n    \
             property int d: direction(row)\n}",
            "which only Qt's positioners have",
        ),
    ] {
        let reason = kept_for(&format!("import QtQuick\n{body}\n"));
        assert!(reason.contains(why), "{body}: {reason}");
    }
}

/// A file whose default property is an alias to the children of the object
/// `to` in it.
fn giving(to: &str, bindings: &[&str]) -> Root {
    Root {
        takes: Some("content".to_owned()),
        gives: vec![Gives {
            name: "content".to_owned(),
            to: to.to_owned(),
            through: "data".to_owned(),
        }],
        imports: vec!["QtQuick".to_owned(), "QtQuick.Layouts".to_owned()],
        ..root_of("Item", bindings)
    }
}

/// The files the tests below give children to.
fn holders(name: &str) -> Option<Root> {
    let of = |ty: &str, bindings: &[&str]| Root {
        imports: vec!["QtQuick".to_owned(), "QtQuick.Layouts".to_owned()],
        ..root_of(ty, bindings)
    };
    match name {
        "InRow" => Some(giving("RowLayout", &[])),
        "InPlaces" => Some(giving("Row", &[])),
        "Line" => Some(of("RowLayout", &[])),
        "Longer" => Some(of("Line", &[])),
        "Cells" => Some(of("Grid", &["spacing"])),
        // Its file is kept, so its layout is Qt's still.
        "Kept" => Some(Root {
            kept: true,
            kept_alone: true,
            ..giving("RowLayout", &[])
        }),
        // Kept as well, for what another file gives it.
        "Held" => Some(Root {
            kept: true,
            ..giving("RowLayout", &[])
        }),
        // Another file's default alias, not of the children.
        "Titled" => Some(Root {
            properties: vec!["content".to_owned()],
            gives: Vec::new(),
            ..giving("RowLayout", &[])
        }),
        _ => layout_files(name),
    }
}

/// What a file gives the arrangement of another is written as that one lays
/// it out: Qt's `RowLayout` centres it, wherever it is.
#[test]
fn what_a_file_gives_anothers_layout_is_written_for_it() {
    for (body, out) in [
        (
            "InRow { Rectangle { } }",
            "InRow { Rectangle { Layout.alignment: Align.VCenter; } }\n",
        ),
        (
            "Line { Rectangle { } }",
            "Line { Rectangle { Layout.alignment: Align.VCenter; } }\n",
        ),
        (
            "Longer { Rectangle { } }",
            "Longer { Rectangle { Layout.alignment: Align.VCenter; } }\n",
        ),
        // Bound by its name, as well as by being written there.
        (
            "InRow { content: Rectangle { } }",
            "InRow { content: Rectangle { Layout.alignment: Align.VCenter; } }\n",
        ),
        (
            "Item { component Mine: RowLayout { Item { Layout.fillWidth: true } } \
             Mine { Rectangle { } } }",
            " Mine { Rectangle { Layout.alignment: Align.VCenter; } } }\n",
        ),
        // A positioner is given what it is.
        ("InPlaces { Rectangle { } }", "InPlaces { Rectangle { } }\n"),
        // Qt's layout, of a kept file, centres it itself; a layout grows
        // there where a child of its own fills.
        ("Kept { Rectangle { } }", "Kept { Rectangle { } }\n"),
        (
            "Kept { ColumnLayout { Rectangle { Layout.fillWidth: true } } }",
            "Kept { Column { Layout.fillWidth: true; spacing: 5; \
             Rectangle { Layout.fillWidth: true } } }\n",
        ),
        ("Held { Rectangle { } }", "Held { Rectangle { } }\n"),
        (
            "Held { ColumnLayout { Rectangle { Layout.fillWidth: true } } }",
            "Held { Column { Layout.fillWidth: true; spacing: 5; \
             Rectangle { Layout.fillWidth: true } } }\n",
        ),
        ("Titled { Rectangle { } }", "Titled { Rectangle { } }\n"),
    ] {
        let source = format!("{LAYOUTS}{body}\n");
        let Outcome::Lowered(lowered) = lower(&source, &holders) else {
            panic!("{body}: {:?}", lower(&source, &holders));
        };
        assert!(lowered.text.ends_with(out), "{body}: {}", lowered.text);
    }
}

/// What the rules of the arrangement keep a child in it for keeps the file
/// that gives it the child, and says whose arrangement it is.
#[test]
fn what_a_file_cannot_give_anothers_layout_keeps_it() {
    for (body, child, why) in [
        (
            "InRow { Text { width: 40; text: \"a\" } }",
            "width",
            "`InRow` puts it in its `RowLayout`, where `width` of a `Text`",
        ),
        (
            "InPlaces { Text { Layout.fillWidth: true; text: \"a\" } }",
            "Layout.fillWidth",
            "`InPlaces` puts it in its `Row`, where ",
        ),
        (
            "Cells { Rectangle { } }",
            "Rectangle",
            "`Cells` puts it in its `Grid`, where ",
        ),
        // A file Qt's layout lays out may be lowered, and be of another
        // size then.
        (
            "Kept { Inner { } }",
            "Inner",
            "`Kept` puts it in its `RowLayout`, where ",
        ),
        // Kept for another file only, the layout may be lowered yet.
        (
            "Held { Text { width: 40; text: \"a\" } }",
            "width",
            "`Held` puts it in its `RowLayout`, where `width` of a `Text`",
        ),
    ] {
        let source = format!("{LAYOUTS}{body}\n");
        let Outcome::Kept(kept) = lower(&source, &holders) else {
            panic!("{body}: lowered");
        };
        assert!(kept.to_string().contains(why), "{body}: {kept}");
        assert_eq!(kept.at, source.rfind(child).unwrap(), "{body}: {kept}");
    }
}

/// A layout in a layout grows where a child of it fills, and the files that
/// give it children may write that child.
#[test]
fn a_layout_given_children_says_whether_it_fills_or_keeps_the_file() {
    let given = |says: &str| {
        format!(
            "{LAYOUTS}Item {{\n    default property alias content: below.data\n    \
             RowLayout {{ ColumnLayout {{ id: below; {says} }} }}\n}}\n"
        )
    };
    for (says, fill) in [
        ("", "Layout.fillWidth"),
        ("Layout.fillWidth: true", "Layout.fillWidth"),
        ("Layout.fillWidth: false", "Layout.fillHeight"),
    ] {
        let reason = kept_for(&given(says));
        assert!(
            reason.contains("files that use this one give this `ColumnLayout` children")
                && reason.contains(&format!("give it `{fill}: false`")),
            "{says}: {reason}"
        );
    }
    let text = lowered(&given("Layout.fillWidth: false; Layout.fillHeight: false"));
    assert!(text.contains("Row { spacing: 5; Column { "), "{text}");
}

/// Ljós's box in a layout asks for the room its children need, and Qt's
/// positioner for none.
#[test]
fn a_positioner_a_layout_sizes_is_given_no_least_size() {
    for (says, out) in [
        (
            "Layout.fillWidth: true",
            "Row { Layout.minimumWidth: 0; Layout.fillWidth: true",
        ),
        (
            "Layout.preferredHeight: 10",
            "Row { Layout.minimumHeight: 0; Layout.preferredHeight: 10",
        ),
        (
            "Layout.maximumWidth: 10",
            "Row { Layout.minimumWidth: 0; Layout.maximumWidth: 10",
        ),
        (
            "Layout.fillWidth: true; Layout.minimumWidth: 5",
            "Row { Layout.fillWidth: true; Layout.minimumWidth: 5",
        ),
        ("Layout.fillWidth: false", "Row { Layout.fillWidth: false"),
    ] {
        let text = lowered(&format!(
            "{LAYOUTS}Item {{ ColumnLayout {{ Row {{ {says}; Rectangle {{ width: 9; height: 9 }} }} }} }}\n"
        ));
        assert!(text.contains(out), "{says}: {text}");
    }
}
