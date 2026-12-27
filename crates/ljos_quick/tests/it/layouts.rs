//! `QtQuick.Layouts` and the positioners: what the scenarios in
//! `features/layouts/` cannot see. How often a layout runs, and the values
//! native code reads from the attached objects.

use crate::common;

use common::*;
use ljos_engine::{Engine, EngineError, LjosType, MetaRef, ObjectId, Value, WriteKind};
use ljos_quick::{
    Column, Flow, Grid, Item, Layout, Positioner, Row, layout_runs, set_parent_item,
    set_parent_item_before,
};

fn layout_attached(e: &Engine, o: ObjectId) -> ObjectId {
    e.attached_object(o, &MetaRef::Static(Layout::static_meta()))
        .unwrap()
}

fn positioner_attached(e: &Engine, o: ObjectId) -> ObjectId {
    e.attached_object(o, &MetaRef::Static(Positioner::static_meta()))
        .unwrap()
}

const NESTED: &str = r#"
import QtQuick
import QtQuick.Layouts
Item {
    width: 400; height: 300
    ColumnLayout {
        objectName: "outer"; width: 400; height: 300
        RowLayout {
            objectName: "still"
            Layout.fillWidth: false
            Item { implicitWidth: 30; implicitHeight: 10 }
        }
        RowLayout {
            objectName: "inner"
            Item { objectName: "kid"; implicitWidth: 30; implicitHeight: 10; Layout.preferredWidth: 30 }
            Item { objectName: "rest"; implicitWidth: 30; implicitHeight: 10; Layout.fillWidth: true }
        }
    }
    RowLayout {
        objectName: "apart"
        Item { implicitWidth: 30; implicitHeight: 10 }
    }
}
"#;

fn runs(e: &Engine, root: ObjectId) -> [u64; 4] {
    ["outer", "still", "inner", "apart"].map(|n| layout_runs(e, find(e, root, n)))
}

#[test]
fn every_layout_runs_once_for_a_new_scene() {
    let e = engine();
    let root = load(&e, NESTED);
    let mut s = scene(&e, root, 400.0, 300.0);
    frame(&mut s, &e);
    assert_eq!(runs(&e, root), [1, 1, 1, 1]);
    assert_eq!(num(&e, find(&e, root, "rest"), "width"), 365.0);
}

/// A layout waits for the one it is in to be made and to give it a size. A
/// hidden one is given none, and places its children all the same.
#[test]
fn a_hidden_layout_in_a_layout_places_its_children_when_it_is_made() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
import QtQuick.Layouts
Item {
    ColumnLayout {
        RowLayout {
            visible: false; spacing: 5
            Item { implicitWidth: 30; implicitHeight: 10 }
            RowLayout {
                visible: false; spacing: 5
                Item { implicitWidth: 40; implicitHeight: 10 }
                Item { objectName: "deep"; implicitWidth: 30; implicitHeight: 10 }
            }
            Item { objectName: "second"; implicitWidth: 30; implicitHeight: 10 }
        }
    }
}
"#,
    );
    assert_eq!(num(&e, find(&e, root, "second"), "x"), 35.0);
    assert_eq!(num(&e, find(&e, root, "deep"), "x"), 45.0);
}

/// A row 40 high whose highest child is 46 gives one that fills it 46, and a
/// column as much of its width: Qt's layouts do, and so do `Ljos.Layout`'s,
/// which are arranged by code of their own (#1657).
#[test]
fn a_child_that_fills_a_short_layout_is_as_large_as_the_largest_beside_it() {
    const ROW: [&str; 3] = ["width: 70; height: 40", "Height", "height"];
    const COLUMN: [&str; 3] = ["width: 40; height: 70", "Width", "width"];
    let layouts: [(Rows, [&str; 3]); 4] = [
        (ROWS[0], ROW),
        ((ROWS[0].0, ROWS[0].1, "ColumnLayout"), COLUMN),
        (ROWS[1], ROW),
        ((ROWS[1].0, ROWS[1].1, "Column"), COLUMN),
    ];
    for ((load, import, layout), [size, across, read]) in layouts {
        let e = engine();
        let root = load(
            &e,
            &format!(
                r#"
import {import}
Item {{
    {layout} {{
        {size}
        Item {{ objectName: "large"; implicitWidth: 46; implicitHeight: 46 }}
        Item {{
            objectName: "filler"; implicitWidth: 10; implicitHeight: 10
            Layout.fill{across}: true
        }}
    }}
}}
"#
            ),
        );
        let mut s = scene(&e, root, 100.0, 100.0);
        frame(&mut s, &e);
        assert_eq!(num(&e, find(&e, root, "large"), read), 46.0, "{layout}");
        assert_eq!(num(&e, find(&e, root, "filler"), read), 46.0, "{layout}");
    }
}

#[test]
fn an_idle_scene_runs_no_layout() {
    let e = engine();
    let root = load(&e, NESTED);
    let mut s = scene(&e, root, 400.0, 300.0);
    frame(&mut s, &e);
    let before = runs(&e, root);
    for _ in 0..3 {
        frame(&mut s, &e);
    }
    assert_eq!(runs(&e, root), before);
}

#[test]
fn a_new_preferred_size_runs_the_layout_and_its_ancestors_only() {
    let e = engine();
    let root = load(&e, NESTED);
    let mut s = scene(&e, root, 400.0, 300.0);
    frame(&mut s, &e);
    let before = runs(&e, root);

    let kid = find(&e, root, "kid");
    set(
        &e,
        layout_attached(&e, kid),
        "preferredWidth",
        Value::Real(60.0),
    );
    frame(&mut s, &e);

    assert_eq!(num(&e, kid, "width"), 60.0);
    assert_eq!(num(&e, find(&e, root, "rest"), "x"), 65.0);
    assert_eq!(num(&e, find(&e, root, "rest"), "width"), 335.0);
    let after = runs(&e, root);
    // The layout the child is in and the one around it: once each. The
    // sibling layout kept its cell and the one elsewhere saw nothing.
    assert_eq!(
        [
            after[0] - before[0],
            after[1] - before[1],
            after[2] - before[2],
            after[3] - before[3],
        ],
        [1, 0, 1, 0]
    );

    frame(&mut s, &e);
    assert_eq!(runs(&e, root), after);
}

#[test]
fn a_new_size_runs_the_layout_but_measures_nothing_twice() {
    let e = engine();
    let root = load(&e, NESTED);
    let mut s = scene(&e, root, 400.0, 300.0);
    frame(&mut s, &e);
    let before = runs(&e, root);

    set(&e, find(&e, root, "outer"), "width", Value::Real(500.0));
    frame(&mut s, &e);

    assert_eq!(num(&e, find(&e, root, "rest"), "width"), 465.0);
    let after = runs(&e, root);
    // "still" does not fill, so it kept its size.
    assert_eq!(after[0] - before[0], 1);
    assert_eq!(after[1] - before[1], 0);
    assert_eq!(after[2] - before[2], 1);
    assert_eq!(after[3] - before[3], 0);
}

#[test]
fn a_layout_keeps_a_child_at_the_size_it_gave() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
import QtQuick.Layouts
RowLayout {
    Item { objectName: "a"; implicitWidth: 30; height: 10; Layout.preferredWidth: 30 }
    Item { objectName: "b"; width: 20; height: 10 }
}
"#,
    );
    let mut s = scene(&e, root, 400.0, 300.0);
    frame(&mut s, &e);
    let a = find(&e, root, "a");
    assert_eq!(num(&e, a, "width"), 30.0);

    // The item's width follows its implicit width until the layout says
    // otherwise, which it does: the preferred width is still 30 (Qt 6.11).
    set(&e, a, "implicitWidth", Value::Real(50.0));
    frame(&mut s, &e);
    assert_eq!(num(&e, a, "width"), 30.0);
    assert_eq!(num(&e, find(&e, root, "b"), "x"), 35.0);
}

#[test]
fn a_hidden_layout_still_lays_out_and_remembers_who_was_hidden() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
import QtQuick.Layouts
Item {
    RowLayout {
        objectName: "row"
        Item { objectName: "a"; width: 30; height: 10 }
        Item { objectName: "gone"; width: 30; height: 10; visible: false }
        Item { objectName: "b"; width: 20; height: 10 }
    }
}
"#,
    );
    let mut s = scene(&e, root, 400.0, 300.0);
    frame(&mut s, &e);
    let row = find(&e, root, "row");
    assert_eq!(num(&e, row, "implicitWidth"), 55.0);

    // Hidden, every child reads invisible; the two that were shown keep
    // their cells.
    set(&e, row, "visible", Value::Bool(false));
    set(&e, row, "spacing", Value::Real(1.0));
    frame(&mut s, &e);
    assert_eq!(num(&e, row, "implicitWidth"), 51.0);
    assert_eq!(num(&e, find(&e, root, "b"), "x"), 31.0);
}

#[test]
fn a_stack_hidden_from_the_start_shows_its_page_when_it_appears() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
import QtQuick.Layouts
Item {
    StackLayout {
        objectName: "stack"; visible: false; width: 100; height: 50; currentIndex: 1
        Item { objectName: "a" }
        Item { objectName: "b" }
    }
}
"#,
    );
    let mut s = scene(&e, root, 400.0, 300.0);
    frame(&mut s, &e);
    let stack = find(&e, root, "stack");
    assert_eq!(get(&e, stack, "count"), Value::Int(2));

    set(&e, stack, "visible", Value::Bool(true));
    frame(&mut s, &e);
    let (a, b) = (find(&e, root, "a"), find(&e, root, "b"));
    assert!(!get(&e, a, "visible").to_boolean());
    assert!(get(&e, b, "visible").to_boolean());
    assert_eq!(rect(&e, b), (0.0, 0.0, 100.0, 50.0));
}

const ROW: &str = r#"
import QtQuick
Row {
    objectName: "row"
    Item { objectName: "a"; width: 10; height: 10 }
    Item { objectName: "hidden"; width: 10; height: 10; visible: false }
    Item { objectName: "empty"; height: 10 }
    Item { objectName: "b"; width: 10; height: 10 }
    Item { objectName: "c"; width: 10; height: 10 }
}
"#;

fn place(e: &Engine, o: ObjectId) -> (i64, bool, bool) {
    let a = positioner_attached(e, o);
    (
        get(e, a, "index").to_number() as i64,
        get(e, a, "isFirstItem").to_boolean(),
        get(e, a, "isLastItem").to_boolean(),
    )
}

#[test]
fn a_positioner_tells_each_child_its_place() {
    let e = engine();
    let root = load(&e, ROW);
    let item = |n: &str| find(&e, root, n);
    // Laid out on completion: the places are there before any frame.
    assert_eq!(place(&e, item("a")), (0, true, false));
    let mut s = scene(&e, root, 400.0, 300.0);
    frame(&mut s, &e);

    assert_eq!(place(&e, item("a")), (0, true, false));
    assert_eq!(place(&e, item("b")), (1, false, false));
    // Children that are not positioned have no place.
    assert_eq!(place(&e, item("hidden")), (-1, false, false));
    assert_eq!(place(&e, item("empty")), (-1, false, false));

    // "c" asks only now: the positioner tells it in the next frame.
    positioner_attached(&e, item("c"));
    frame(&mut s, &e);
    assert_eq!(place(&e, item("c")), (2, false, true));
}

#[test]
fn a_child_that_appears_moves_the_ones_after_it() {
    let e = engine();
    let root = load(&e, ROW);
    let item = |n: &str| find(&e, root, n);
    for n in ["a", "hidden", "b", "c"] {
        positioner_attached(&e, item(n));
    }
    let mut s = scene(&e, root, 400.0, 300.0);
    frame(&mut s, &e);
    assert_eq!(place(&e, item("c")), (2, false, true));

    set(&e, item("hidden"), "visible", Value::Bool(true));
    frame(&mut s, &e);
    assert_eq!(place(&e, item("hidden")), (1, false, false));
    assert_eq!(place(&e, item("b")), (2, false, false));
    assert_eq!(place(&e, item("c")), (3, false, true));

    set(&e, item("a"), "visible", Value::Bool(false));
    frame(&mut s, &e);
    assert_eq!(place(&e, item("a")), (-1, false, false));
    assert_eq!(place(&e, item("hidden")), (0, true, false));
}

#[test]
fn the_grid_and_flow_tell_their_children_too() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
Item {
    Grid {
        columns: 2
        Item { objectName: "g1"; width: 10; height: 10 }
        Item { objectName: "g2"; width: 10; height: 10 }
        Item { objectName: "g3"; width: 10; height: 10 }
    }
    Flow {
        width: 15
        Item { objectName: "f1"; width: 10; height: 10 }
        Item { objectName: "f2"; width: 10; height: 10 }
    }
}
"#,
    );
    let item = |n: &str| find(&e, root, n);
    for n in ["g1", "g2", "g3", "f1", "f2"] {
        positioner_attached(&e, item(n));
    }
    let mut s = scene(&e, root, 400.0, 300.0);
    frame(&mut s, &e);
    assert_eq!(place(&e, item("g1")), (0, true, false));
    assert_eq!(place(&e, item("g3")), (2, false, true));
    assert_eq!(place(&e, item("f1")), (0, true, false));
    assert_eq!(place(&e, item("f2")), (1, false, true));
    assert_eq!(rect(&e, item("f2")), (0.0, 10.0, 10.0, 10.0));
    assert_eq!(rect(&e, item("g3")), (0.0, 10.0, 10.0, 10.0));
}

/// A `Positioner` object made after the positioner ran has the child's
/// place where it is made; no frame is needed. A child that has only just
/// joined has none until the positioner runs.
#[test]
fn a_positioner_object_made_after_the_layout_knows_the_place() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
Item {
    Row {
        objectName: "row"
        Item { objectName: "r1"; width: 10; height: 10 }
        Item { objectName: "gone"; width: 10; height: 10; visible: false }
        Item { objectName: "r2"; width: 10; height: 10 }
    }
    Flow {
        width: 15
        Item { objectName: "f1"; width: 10; height: 10 }
        Item { objectName: "f2"; width: 10; height: 10 }
    }
    Item { objectName: "late"; width: 10; height: 10 }
}
"#,
    );
    let item = |n: &str| find(&e, root, n);
    let mut s = scene(&e, root, 400.0, 300.0);
    frame(&mut s, &e);
    for n in ["r1", "gone", "r2", "f1", "f2", "late"] {
        positioner_attached(&e, item(n));
    }
    assert_eq!(place(&e, item("r1")), (0, true, false));
    assert_eq!(place(&e, item("gone")), (-1, false, false));
    assert_eq!(place(&e, item("r2")), (1, false, true));
    assert_eq!(place(&e, item("f2")), (1, false, true));
    assert_eq!(place(&e, item("late")), (-1, false, false));
    assert!(!s.needs_frame(), "asking costs no frame");

    let fresh = load(&e, "import QtQuick\nItem { width: 10; height: 10 }");
    set(&e, fresh, "parent", Value::Object(item("row")));
    positioner_attached(&e, fresh);
    assert_eq!(place(&e, fresh), (-1, false, false));
    assert_eq!(place(&e, item("r2")), (1, false, true));
    frame(&mut s, &e);
    assert_eq!(place(&e, fresh), (2, false, true));
    assert_eq!(place(&e, item("r2")), (1, false, false));
}

#[test]
fn an_attached_value_given_later_counts_though_it_is_the_default() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
import QtQuick.Layouts
Item {
    width: 400; height: 100
    RowLayout {
        objectName: "row"; width: 400; height: 100; spacing: 0
        Item {
            objectName: "edge"; implicitWidth: 30; implicitHeight: 10
            Layout.margins: 10; Layout.alignment: Qt.AlignLeft | Qt.AlignTop
        }
        RowLayout {
            objectName: "nested"
            Layout.alignment: Qt.AlignLeft | Qt.AlignTop
            Item { implicitWidth: 40; implicitHeight: 10; Layout.fillWidth: true }
        }
    }
}
"#,
    );
    let item = |n: &str| find(&e, root, n);
    let mut s = scene(&e, root, 400.0, 100.0);
    frame(&mut s, &e);
    assert_eq!(num(&e, item("edge"), "x"), 10.0);
    // A layout in a layout fills until it is told otherwise.
    assert_eq!(num(&e, item("nested"), "width"), 350.0);
    let ran = layout_runs(&e, item("row"));
    assert!(!s.needs_frame());

    // Both are the values the attached object already reads.
    set(
        &e,
        layout_attached(&e, item("edge")),
        "leftMargin",
        Value::Real(0.0),
    );
    set(
        &e,
        layout_attached(&e, item("nested")),
        "fillWidth",
        Value::Bool(false),
    );
    assert!(s.needs_frame(), "the layout heard about it");
    frame(&mut s, &e);
    assert_eq!(layout_runs(&e, item("row")), ran + 1);
    assert_eq!(num(&e, item("edge"), "x"), 0.0);
    assert_eq!(num(&e, item("nested"), "width"), 40.0);

    // Given a second time there is nothing to do.
    set(
        &e,
        layout_attached(&e, item("edge")),
        "leftMargin",
        Value::Real(0.0),
    );
    assert!(!s.needs_frame());
}

const PLACED: &str = r#"
import QtQuick
import QtQuick.Layouts
Item {
    id: root
    objectName: "root"
    width: 400; height: 100
    property real w: 50
    RowLayout {
        objectName: "layout"; width: 400; spacing: 0
        Rectangle { objectName: "bound"; width: root.w; height: 20; Layout.preferredWidth: 80 }
        Rectangle { objectName: "implicit"; implicitWidth: 30; height: 20; Layout.fillWidth: true }
        Rectangle { objectName: "same"; implicitWidth: 30; height: 20 }
    }
    Column {
        Rectangle { objectName: "across"; x: root.w; width: 10; height: 10 }
    }
}
"#;

#[test]
fn placing_a_child_leaves_its_binding_and_makes_a_size_a_given_one() {
    use ljos_engine::Provenance;

    let e = engine();
    let root = load(&e, PLACED);
    let mut s = scene(&e, root, 400.0, 100.0);
    frame(&mut s, &e);
    let [bound, implicit, same, across] =
        ["bound", "implicit", "same", "across"].map(|n| find(&e, root, n));
    let width = e.property_index(bound, "width").unwrap();
    let x = e.property_index(across, "x").unwrap();

    // The layout chose 80; the binding is still there and still bound.
    assert_eq!(num(&e, bound, "width"), 80.0);
    assert!(e.is_bound(bound, width));
    assert_eq!(e.provenance(bound, width), Some(Provenance::Bound));
    // A Column does not write x at all.
    assert_eq!(num(&e, across, "x"), 50.0);
    assert!(e.is_bound(across, x));

    // A size that followed the implicit size is a given size once a
    // layout set it to something else: it no longer follows. One the
    // layout had no reason to change still does (both as in Qt).
    assert_eq!(num(&e, implicit, "width"), 290.0);
    assert!(!ljos_quick::follows_implicit_size(&e, implicit, true));
    assert_eq!(e.provenance(implicit, width), Some(Provenance::Assigned));
    assert!(ljos_quick::follows_implicit_size(&e, same, true));

    // The binding's next value is the width, and nothing lays out for it.
    let before = layout_runs(&e, find(&e, root, "layout"));
    set(&e, root, "w", Value::Real(60.0));
    assert_eq!(num(&e, bound, "width"), 60.0);
    assert_eq!(num(&e, across, "x"), 60.0);
    frame(&mut s, &e);
    assert_eq!(num(&e, bound, "width"), 60.0);
    assert_eq!(layout_runs(&e, find(&e, root, "layout")), before);
}

const BOXES: &str = r#"
import Ljos.Ui
import Ljos.Layout
Item {
    width: 300; height: 300
    Box {
        objectName: "box"; width: 200; height: 100
        Rectangle { objectName: "a"; width: 20; height: 10 }
        Rectangle { objectName: "b"; Layout.fillWidth: true; implicitHeight: 10 }
    }
    Row {
        objectName: "fixed"; y: 150
        Rectangle { objectName: "c"; width: 20; height: 10 }
        Rectangle { objectName: "d"; width: 20; height: 10 }
    }
}
"#;

/// `Ljos.Layout`'s arrangement, planned (a child with a `Layout`) or placing as
/// a positioner (none has one), polishes once for a new scene and once for
/// each frame in which something it reads changed, however many did.
#[test]
fn a_box_polishes_once_for_each_change() {
    let e = engine();
    let root = load_ljos(&e, BOXES);
    let item = |n: &str| find(&e, root, n);
    let runs = || [layout_runs(&e, item("box")), layout_runs(&e, item("fixed"))];
    let mut s = scene(&e, root, 300.0, 300.0);
    frame(&mut s, &e);
    assert_eq!(runs(), [1, 1]);
    assert_eq!(num(&e, item("b"), "width"), 180.0);
    assert_eq!(num(&e, item("d"), "x"), 20.0);
    frame(&mut s, &e);
    assert_eq!(runs(), [1, 1], "an idle frame polishes nothing");

    // Two changes to each in one frame: one polish each.
    set(&e, item("box"), "spacing", Value::Real(4.0));
    set(&e, item("a"), "width", Value::Real(30.0));
    set(&e, item("fixed"), "spacing", Value::Real(4.0));
    set(&e, item("c"), "width", Value::Real(30.0));
    assert!(s.needs_frame());
    frame(&mut s, &e);
    assert_eq!(runs(), [2, 2]);
    assert_eq!(num(&e, item("b"), "x"), 34.0);
    assert_eq!(num(&e, item("b"), "width"), 166.0);
    assert_eq!(num(&e, item("d"), "x"), 34.0);
    assert!(!s.needs_frame());

    // A box turning is one more.
    set(&e, item("box"), "direction", Value::Int(1));
    frame(&mut s, &e);
    assert_eq!(runs(), [3, 2]);
    assert_eq!(num(&e, item("b"), "y"), 14.0);
    assert_eq!(num(&e, item("b"), "width"), 200.0);
    frame(&mut s, &e);
    assert_eq!(runs(), [3, 2]);
}

/// `box` with `first` (30 wide by its implicit width, or by a binding to
/// `root.wide`) and `second` (5 by 5) after it, in a container of the
/// type `kind` of the module `import`.
fn forced_source(import: &str, kind: &str, first: &str) -> String {
    format!(
        r#"
import {import}
Item {{
    id: root
    objectName: "root"
    width: 400; height: 300
    property real wide: 30
    {kind} {{
        id: box; objectName: "box"
        {first}
        Item {{ objectName: "second"; width: 5; height: 5 }}
    }}
}}
"#
    )
}

/// Loads `source`, gives it a frame, then makes `change` and calls the
/// box's `forceLayout()` in one batch, so that whatever the change
/// reaches has not run yet when the box measures (as in a handler that
/// runs before the change's own flush). Returns the box's width and the
/// second child's x and y as the call left them, and as the next frame
/// leaves them.
fn forced(
    load: fn(&Engine, &str) -> ObjectId,
    source: &str,
    change: impl FnOnce(&Engine, ObjectId),
) -> ([f64; 3], [f64; 3]) {
    let e = engine();
    let root = load(&e, source);
    let mut s = scene(&e, root, 400.0, 300.0);
    frame(&mut s, &e);
    let box_ = find(&e, root, "box");
    let second = find(&e, root, "second");
    let read = |e: &Engine| {
        [
            num(e, box_, "width"),
            num(e, second, "x"),
            num(e, second, "y"),
        ]
    };
    let now = e.batch(|| {
        change(&e, root);
        e.invoke_by_name(box_, "forceLayout", &[]).unwrap();
        read(&e)
    });
    frame(&mut s, &e);
    (now, read(&e))
}

fn widen_first(e: &Engine, root: ObjectId) {
    set(
        e,
        find(e, root, "first"),
        "implicitWidth",
        Value::Real(40.0),
    );
}

const FIRST: &str = r#"Item { objectName: "first"; implicitWidth: 30; implicitHeight: 10 }"#;
const FIRST_BOUND: &str =
    r#"Item { objectName: "first"; implicitWidth: root.wide; implicitHeight: 10 }"#;
/// Its implicit width is a child's: the change reaches the box only
/// through an item the box does not place.
const FIRST_THROUGH_A_CHILD: &str = r#"Item {
            objectName: "first"; implicitWidth: inner.width; implicitHeight: 10
            Item { id: inner; objectName: "inner"; width: 30 }
        }"#;
/// A container of its own, of the type `kind`: its width is what it last
/// laid out. `props` are more of its child's.
fn first_nested(kind: &str, props: &str) -> String {
    format!(
        r#"{kind} {{
            objectName: "first"
            Item {{ objectName: "inner"; implicitWidth: 30; implicitHeight: 10; {props} }}
        }}"#
    )
}
/// A Text: its implicit width follows its text.
const FIRST_TEXT: &str = r#"Text { objectName: "first"; text: "ab" }"#;
/// A Text inside the child: its implicit width reaches the box through an
/// item the box does not place.
const FIRST_TEXT_INSIDE: &str = r#"Item {
            objectName: "first"; implicitWidth: label.implicitWidth; implicitHeight: 10
            Text { id: label; objectName: "inner"; text: "ab" }
        }"#;

/// What a row-like container gives once its first child is 40 wide: the
/// second child 5 further on.
const ROW_40: [f64; 3] = [45.0, 40.0, 0.0];
const COLUMN_40: [f64; 3] = [40.0, 0.0, 10.0];

#[track_caller]
fn forced_like_the_frame(kind: &str, got: ([f64; 3], [f64; 3]), want: [f64; 3]) {
    assert_eq!(got.0, want, "{kind}: as forceLayout() left it");
    assert_eq!(got.1, want, "{kind}: after the frame");
}

/// #1628: a pending implicit width, written by a script, is what the
/// forced layout measures, in every positioner.
#[test]
fn a_positioner_forced_in_the_change_measures_a_written_implicit_width() {
    for (kind, want) in [
        ("Row", ROW_40),
        ("Column", COLUMN_40),
        ("Grid", ROW_40),
        ("Flow", ROW_40),
    ] {
        let src = forced_source("QtQuick", kind, FIRST);
        forced_like_the_frame(kind, forced(load, &src, widen_first), want);
    }
}

/// …and in each of Ljós's arrangements, as a positioner (no child has a
/// `Layout`) and as a layout (one has).
#[test]
fn an_arrangement_forced_in_the_change_measures_a_written_implicit_width() {
    let as_layout = r#"Item { objectName: "first"; implicitWidth: 30; implicitHeight: 10; Layout.fillWidth: false }"#;
    for first in [FIRST, as_layout] {
        for (kind, want) in [("Row", ROW_40), ("Column", COLUMN_40), ("Grid", ROW_40)] {
            let src = forced_source("Ljos.Ui\nimport Ljos.Layout", kind, first);
            forced_like_the_frame(kind, forced(load_ljos, &src, widen_first), want);
        }
    }
}

/// A binding's input changed: the implicit width it gives is measured.
#[test]
fn a_container_forced_in_the_change_measures_a_bound_implicit_width() {
    let wider = |e: &Engine, root: ObjectId| set(e, root, "wide", Value::Real(40.0));
    for (kind, want) in [
        ("Row", ROW_40),
        ("Column", COLUMN_40),
        ("Grid", ROW_40),
        ("Flow", ROW_40),
    ] {
        let src = forced_source("QtQuick", kind, FIRST_BOUND);
        forced_like_the_frame(kind, forced(load, &src, wider), want);
    }
    for (kind, want) in [("Row", ROW_40), ("Column", COLUMN_40), ("Grid", ROW_40)] {
        let src = forced_source("Ljos.Ui\nimport Ljos.Layout", kind, FIRST_BOUND);
        forced_like_the_frame(kind, forced(load_ljos, &src, wider), want);
    }
}

/// The change is in an item inside the child, which the box neither
/// places nor reads: the child's implicit size is still measured as it
/// now is.
#[test]
fn a_container_forced_in_the_change_measures_a_change_inside_a_child() {
    let wider = |e: &Engine, root: ObjectId| {
        set(e, find(e, root, "inner"), "width", Value::Real(40.0));
    };
    for (kind, want) in [
        ("Row", ROW_40),
        ("Column", COLUMN_40),
        ("Grid", ROW_40),
        ("Flow", ROW_40),
    ] {
        let src = forced_source("QtQuick", kind, FIRST_THROUGH_A_CHILD);
        forced_like_the_frame(kind, forced(load, &src, wider), want);
    }
    for (kind, want) in [("Row", ROW_40), ("Column", COLUMN_40), ("Grid", ROW_40)] {
        let src = forced_source("Ljos.Ui\nimport Ljos.Layout", kind, FIRST_THROUGH_A_CHILD);
        forced_like_the_frame(kind, forced(load_ljos, &src, wider), want);
    }
}

/// What a container and one nested in it are made of: the loader, the
/// module, the containers with what each gives once its first child is 40
/// wide, and the kinds to nest in them with more of the inner child's
/// properties. The positioners that are told of a change (`Row`, `Column`),
/// those that read again (`Grid`, `Flow`), the layouts, and Ljós's boxes as
/// a positioner and as a layout.
type Nested = (
    fn(&Engine, &str) -> ObjectId,
    &'static str,
    &'static [(&'static str, [f64; 3])],
    &'static [(&'static str, &'static str)],
);

const NESTED_KINDS: [Nested; 2] = [
    (
        load,
        "QtQuick\nimport QtQuick.Layouts",
        &[
            ("Row", ROW_40),
            ("Column", COLUMN_40),
            ("Grid", ROW_40),
            ("Flow", ROW_40),
        ],
        &[
            ("Row", ""),
            ("Column", ""),
            ("Grid", ""),
            ("Flow", ""),
            ("RowLayout", ""),
            ("ColumnLayout", ""),
            ("GridLayout", ""),
            ("StackLayout", ""),
        ],
    ),
    (
        load_ljos,
        "Ljos.Ui\nimport Ljos.Layout",
        &[("Row", ROW_40), ("Column", COLUMN_40), ("Grid", ROW_40)],
        &[
            ("Row", ""),
            ("Column", ""),
            ("Grid", ""),
            ("Row", "Layout.fillWidth: false"),
            ("Column", "Layout.fillWidth: false"),
            ("Grid", "Layout.fillWidth: false"),
        ],
    ),
];

/// Calls `f` with each container of [`NESTED_KINDS`] holding each kind: what it
/// is, the loader, the source and what the container gives at 40.
fn each_nested(mut f: impl FnMut(&str, fn(&Engine, &str) -> ObjectId, &str, [f64; 3])) {
    for (load, import, kinds, nested) in NESTED_KINDS {
        for &(kind, want) in kinds {
            for &(inside, props) in nested {
                let src = forced_source(import, kind, &first_nested(inside, props));
                f(&format!("{kind} with {inside} {props}"), load, &src, want);
            }
        }
    }
}

fn widen_inner(e: &Engine, root: ObjectId) {
    set(
        e,
        find(e, root, "inner"),
        "implicitWidth",
        Value::Real(40.0),
    );
}

/// The box's width and the second child's x and y.
fn box_and_second(e: &Engine, root: ObjectId) -> [f64; 3] {
    let second = find(e, root, "second");
    [
        num(e, find(e, root, "box"), "width"),
        num(e, second, "x"),
        num(e, second, "y"),
    ]
}

fn force(e: &Engine, root: ObjectId) {
    e.invoke_by_name(find(e, root, "box"), "forceLayout", &[])
        .unwrap();
}

/// The child is a positioner or an arrangement itself, whose content
/// changed: it is laid out first, so its new size is the one measured
/// (Qt 6.12.1 measures the size it had: see
/// `features/layouts/force-layout-pending-sizes.feature`).
#[test]
fn a_container_forced_in_the_change_lays_out_a_nested_one_first() {
    each_nested(|what, load, src, want| {
        forced_like_the_frame(what, forced(load, src, widen_inner), want);
    });
}

/// Before a scene shows them nothing follows what a nested container
/// places its children by, as in `Component.onCompleted`; nor once the
/// scene shows them no more.
#[test]
fn a_container_forced_with_no_scene_lays_out_a_nested_one_first() {
    each_nested(|what, load, src, want| {
        let e = engine();
        let root = load(&e, src);
        widen_inner(&e, root);
        force(&e, root);
        assert_eq!(box_and_second(&e, root), want, "{what}: before a scene");
        let mut s = scene(&e, root, 400.0, 300.0);
        frame(&mut s, &e);
        assert_eq!(box_and_second(&e, root), want, "{what}: after the frame");

        let box_ = find(&e, root, "box");
        ljos_quick::set_parent_item(&e, box_, None).unwrap();
        frame(&mut s, &e);
        set(
            &e,
            find(&e, root, "inner"),
            "implicitWidth",
            Value::Real(30.0),
        );
        force(&e, root);
        let back = want.map(|v| if v >= 40.0 { v - 10.0 } else { v });
        assert_eq!(box_and_second(&e, root), back, "{what}: out of the scene");
    });
}

/// A nested positioner that gives up warns once as it is completed. Asked
/// to lay out around it with nothing changed, neither that nor the scene's
/// first polish says it again.
#[test]
fn a_nested_positioner_forced_with_no_scene_warns_once() {
    let e = engine();
    let src = forced_source(
        "QtQuick",
        "Row",
        r#"Row {
            objectName: "first"
            Item { width: 30; height: 10; anchors.left: parent.left }
        }"#,
    );
    let root = load(&e, &src);
    let warned = |e: &Engine| {
        (e.take_log().iter())
            .filter(|l| l.category == "anchors" || l.message.contains("anchors"))
            .count()
    };
    assert_eq!(warned(&e), 1, "completed");
    force(&e, root);
    assert_eq!(warned(&e), 0, "forced");
    let mut s = scene(&e, root, 400.0, 300.0);
    frame(&mut s, &e);
    assert_eq!(warned(&e), 0, "the first frame");
}

/// Forced twice before a frame, outside any batch: the child added before
/// the first is followed by the second too, though the scene has not read
/// the nested positioner's children again.
#[test]
fn a_container_forced_again_measures_a_child_added_before_the_first_time() {
    for (nested, at) in [
        ("Row", [40.0, 80.0]),
        ("Column", [30.0, 50.0]),
        ("Grid", [40.0, 80.0]),
        ("Flow", [40.0, 80.0]),
        ("RowLayout", [45.0, 85.0]),
    ] {
        let e = engine();
        let root = load(
            &e,
            &forced_source(
                "QtQuick\nimport QtQuick.Layouts",
                "Row",
                &first_nested(nested, ""),
            ),
        );
        let mut s = scene(&e, root, 400.0, 300.0);
        frame(&mut s, &e);
        let added = make::<Item>(&e, Some(find(&e, root, "first")));
        set(&e, added, "implicitHeight", Value::Real(10.0));
        for (wide, x) in [(10.0, at[0]), (50.0, at[1])] {
            set(&e, added, "implicitWidth", Value::Real(wide));
            force(&e, root);
            let got = num(&e, find(&e, root, "second"), "x");
            assert_eq!(got, x, "{nested}: a child {wide} wide");
        }
        frame(&mut s, &e);
        assert_eq!(num(&e, find(&e, root, "second"), "x"), at[1], "{nested}");
    }
}

const CHAIN: &str = r#"KIND {
    objectName: "first"
    Item { objectName: "inner"; width: 30; height: 10 }
    Item { width: 10; height: 10; onXChanged: if (x > 35) last.width = 20 }
    Item { id: last; width: 10; height: 10 }
}"#;

/// Placing the children sets off a change to one of them: the next pass
/// takes it, whether asked for or the frame's, and a frame leaves none
/// (Qt 6.12.1 gives 70 after the frame).
#[test]
fn a_change_made_as_a_positioner_places_is_laid_out_next() {
    for kind in ["Row", "Grid", "Flow"] {
        for asked in [true, false] {
            let e = engine();
            let src = forced_source("QtQuick", "Row", &CHAIN.replace("KIND", kind));
            let root = load(&e, &src);
            let mut s = scene(&e, root, 400.0, 300.0);
            frame(&mut s, &e);
            let inner = find(&e, root, "inner");
            set(&e, inner, "width", Value::Real(40.0));
            if asked {
                force(&e, root);
                force(&e, root);
                assert_eq!(
                    num(&e, find(&e, root, "second"), "x"),
                    70.0,
                    "{kind}: asked"
                );
            }
            frame(&mut s, &e);
            let x = num(&e, find(&e, root, "second"), "x");
            assert_eq!(x, 70.0, "{kind}, asked {asked}: the frame");
        }
    }
}

/// Written or declared, a parent inside the item itself is refused and
/// `parent` reads the one it has.
#[test]
fn a_parent_inside_the_item_itself_is_refused() {
    let e = engine();
    let root = load(
        &e,
        r#"import QtQuick
        Item {
            Item { objectName: "outer"; Item { objectName: "inside" } }
            Item { objectName: "declared"; parent: own; Item { id: own; objectName: "own" } }
        }"#,
    );
    let said = |e: &Engine| {
        (e.take_log().iter())
            .filter(|l| l.message.contains("Cannot set parent"))
            .count()
    };
    assert_eq!(said(&e), 1, "declared");
    let declared = find(&e, root, "declared");
    assert_eq!(e.visual_parent(declared), Some(root));
    assert_eq!(e.read_by_name(declared, "parent").as_object(), Some(root));
    let [outer, inside] = ["outer", "inside"].map(|n| find(&e, root, n));
    set(&e, outer, "parent", Value::Object(inside));
    assert_eq!(said(&e), 1, "written");
    assert_eq!(e.visual_parent(outer), Some(root));
    assert_eq!(e.read_by_name(outer, "parent").as_object(), Some(root));
}

fn children(e: &Engine, o: ObjectId) -> Vec<ObjectId> {
    match e.read_by_name(o, "children") {
        Value::List(l) => l.iter().filter_map(Value::as_object).collect(),
        other => panic!("children is {other:?}"),
    }
}

/// Who hears that an item goes before another may move it on, or on and
/// back: it is once in the lists of the parent it ends with, and in no other.
#[test]
fn an_item_moved_on_as_it_is_put_before_another_is_listed_once() {
    for back in [false, true] {
        let e = engine();
        let [from, to, on] = [(); 3].map(|()| make::<Item>(&e, None));
        let [it, anchor] = [from, to].map(|p| make::<Item>(&e, Some(p)));
        let heard = std::cell::Cell::new(false);
        e.on_visual_parent_changed(move |e, o, _| {
            if o == it && !heard.replace(true) {
                set_parent_item(e, it, Some(on)).unwrap();
                if back {
                    set_parent_item(e, it, Some(to)).unwrap();
                }
            }
        });
        set_parent_item_before(&e, it, to, anchor).unwrap();
        let (end, in_to, in_on) = if back {
            (to, vec![anchor, it], vec![])
        } else {
            (on, vec![anchor], vec![it])
        };
        assert_eq!(e.visual_parent(it), Some(end), "back {back}");
        assert_eq!(e.read_by_name(it, "parent").as_object(), Some(end));
        assert!(children(&e, from).is_empty(), "back {back}");
        assert_eq!(children(&e, to), in_to, "back {back}");
        assert_eq!(children(&e, on), in_on, "back {back}");
    }
}

/// Positioners put in each other's `children` before either was laid out:
/// the first is in, the one that would close the ring is not, and laying
/// them out ends (#1675).
#[test]
fn positioners_put_in_each_other_are_laid_out() {
    fn ring<T: LjosType + Default>(by_hook: bool, batched: bool) {
        let e = engine();
        let list = Item::CHILDREN.index;
        let [a, b] = [(); 2].map(|()| {
            let o = e.create_native_incomplete(T::default(), None).unwrap();
            for (prop, v) in [("width", 10.0), ("height", 10.0), ("padding", 2.0)] {
                set(&e, o, prop, Value::Real(v));
            }
            o
        });
        let put = |at: ObjectId, item: ObjectId| {
            if by_hook {
                e.list_append(at, list, item)
            } else {
                e.list_push(at, list, item)
            }
        };
        let kind = T::static_meta().name.to_string();
        let what = format!("{kind}, by the hook {by_hook}, batched {batched}");
        let lay_out = || {
            assert_eq!(put(a, b).is_ok(), by_hook, "{what}");
            assert!(put(b, a).is_err(), "{what}: the ring");
            assert!(put(a, a).is_err(), "{what}: itself");
            let whole = Value::list(vec![Value::Object(a), Value::Object(b)]);
            e.write_internal(b, list, whole, WriteKind::Host).unwrap();
            assert!(children(&e, b).is_empty(), "{what}: written whole");
            for o in [a, b] {
                e.invoke_by_name(o, "forceLayout", &[]).unwrap();
                e.complete(o).unwrap();
                e.invoke_by_name(o, "forceLayout", &[]).unwrap();
            }
        };
        if batched {
            e.batch(lay_out);
        } else {
            lay_out();
        }
        assert_eq!(e.visual_parent(a), None, "{what}");
        assert_eq!(e.visual_parent(b), by_hook.then_some(a), "{what}");
        if by_hook {
            assert_eq!([num(&e, b, "x"), num(&e, b, "y")], [2.0, 2.0], "{what}");
        }
    }
    for by_hook in [false, true] {
        for batched in [false, true] {
            ring::<Row>(by_hook, batched);
            ring::<Column>(by_hook, batched);
            ring::<Grid>(by_hook, batched);
            ring::<Flow>(by_hook, batched);
        }
    }
}

/// Native code that puts an item another holds straight in `children` is
/// told so: the list says whose parent this is, `list_append` places it.
#[test]
fn an_item_another_holds_is_not_put_straight_in_children() {
    let e = engine();
    let [a, b] = [(); 2].map(|()| make::<Item>(&e, None));
    let it = make::<Item>(&e, Some(a));
    let list = Item::CHILDREN.index;
    let got = e.list_push(b, list, it);
    assert!(matches!(got, Err(EngineError::NotPlaced(_))), "{got:?}");
    e.list_append(b, list, it).unwrap();
    assert_eq!(children(&e, b), [it]);
    assert!(children(&e, a).is_empty());
}

/// Asked again with nothing changed, a positioner leaves what a script
/// moved, the scene there or gone (#1648), and says nothing about a child
/// it gave up on again.
#[test]
fn a_positioner_forced_with_nothing_changed_does_nothing() {
    for (kind, props) in [
        ("Row", ""),
        ("Column", ""),
        ("Grid", "columns: 2"),
        // One without a height has another after its first pass, and is
        // laid out once more for it.
        ("Flow", "width: 100; height: 50"),
    ] {
        let e = engine();
        let first = format!(
            r#"{props}
            Item {{ objectName: "first"; width: 30; height: 10 }}"#
        );
        let root = load(&e, &forced_source("QtQuick", kind, &first));
        let second = find(&e, root, "second");
        let untouched = |when: &str| {
            set(&e, second, "x", Value::Real(99.0));
            force(&e, root);
            assert_eq!(num(&e, second, "x"), 99.0, "{kind}: {when}");
        };
        untouched("before a scene");
        let mut s = scene(&e, root, 400.0, 300.0);
        frame(&mut s, &e);
        untouched("in a scene");
        frame(&mut s, &e);
        assert_eq!(num(&e, second, "x"), 99.0, "{kind}: the frame after");
        let box_ = find(&e, root, "box");
        set(&e, box_, "padding", Value::Real(3.0));
        force(&e, root);
        let placed = num(&e, second, "x");
        assert_ne!(placed, 99.0, "{kind}: changed");
        e.batch(|| {
            set(&e, box_, "padding", Value::Real(5.0));
            force(&e, root);
            assert_eq!(num(&e, second, "x"), placed + 2.0, "{kind}: in a batch");
            set(&e, second, "x", Value::Real(99.0));
            force(&e, root);
            assert_eq!(num(&e, second, "x"), 99.0, "{kind}: again in the batch");
        });
        frame(&mut s, &e);
        assert_eq!(num(&e, second, "x"), 99.0, "{kind}: and the frame after");
    }
}

/// Moved some other way than by its `parent:` binding, an item reads the
/// parent it has, and the next one the binding gives moves it again:
/// whether or not the binding's last one was refused.
#[test]
fn an_item_with_a_bound_parent_moved_another_way_reads_the_one_it_has() {
    for refused in [false, true] {
        let e = engine();
        let root = load(
            &e,
            r#"import QtQuick
            Item {
                property Item wanted: first
                Item { id: first }
                Item { objectName: "second" }
                Item { objectName: "third" }
                Item { objectName: "it"; parent: wanted; Item { objectName: "inside" } }
            }"#,
        );
        let [second, third, it, inside] =
            ["second", "third", "it", "inside"].map(|n| find(&e, root, n));
        if refused {
            set(&e, root, "wanted", Value::Object(inside));
        }
        ljos_quick::set_parent_item(&e, it, Some(third)).unwrap();
        let has = |p: ObjectId, what: &str| {
            let read = e.read_by_name(it, "parent").as_object();
            assert_eq!(read, Some(p), "{what}, refused {refused}");
            assert_eq!(e.visual_parent(it), Some(p), "{what}, refused {refused}");
        };
        has(third, "moved");
        set(&e, root, "wanted", Value::Object(second));
        has(second, "the binding's next");
    }
}

/// The host is woken inside the change, by the first thing the scene
/// marks, and may ask for a layout there: a nested container the change
/// reached is due by then.
#[test]
fn a_container_forced_as_the_host_is_woken_lays_out_a_nested_one_first() {
    // Qt 6.12.1: a Grid with cells left in its row is wider by the spacing
    // after its last child.
    for (nested, at) in [("Row", 42.0), ("Grid", 49.0), ("Flow", 42.0)] {
        let e = engine();
        let first = format!(
            r#"{nested} {{
            objectName: "first"
            Item {{ implicitWidth: 30; implicitHeight: 10 }}
            Item {{ implicitWidth: 5; implicitHeight: 10 }}
        }}"#
        );
        let src = forced_source("QtQuick\nimport QtQuick.Layouts", "Row", &first);
        let root = load(&e, &src);
        let mut s = scene(&e, root, 400.0, 300.0);
        frame(&mut s, &e);
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let (weak, saw) = (e.downgrade(), std::rc::Rc::clone(&seen));
        s.set_waker(move || {
            let Some(e) = weak.upgrade() else { return };
            force(&e, root);
            saw.borrow_mut()
                .push(num(&e, find(&e, root, "second"), "x"));
        });
        set(&e, find(&e, root, "first"), "spacing", Value::Real(7.0));
        assert_eq!(*seen.borrow(), [at], "{nested}");
        frame(&mut s, &e);
        let x = num(&e, find(&e, root, "second"), "x");
        assert_eq!(x, at, "{nested}: after the frame");
    }
}

/// A frozen container (a covered page's) waits for the thaw: asking one
/// around it does not lay it out, whether the change came before it was
/// frozen or after.
#[test]
fn a_container_forced_around_a_frozen_one_leaves_it_until_the_thaw() {
    for before in [true, false] {
        each_nested(|what, load, src, want| {
            let e = engine();
            let root = load(&e, src);
            let mut s = scene(&e, root, 400.0, 300.0);
            frame(&mut s, &e);
            let first = find(&e, root, "first");
            let was = box_and_second(&e, root);
            if before {
                widen_inner(&e, root);
                e.set_frozen(first, true).unwrap();
            } else {
                e.set_frozen(first, true).unwrap();
                widen_inner(&e, root);
            }
            force(&e, root);
            assert_eq!(num(&e, first, "width"), 30.0, "{what}, {before}: frozen");
            assert_eq!(box_and_second(&e, root), was, "{what}, {before}: frozen");
            e.set_frozen(first, false).unwrap();
            force(&e, root);
            assert_eq!(box_and_second(&e, root), want, "{what}, {before}: thawed");
            frame(&mut s, &e);
            assert_eq!(box_and_second(&e, root), want, "{what}, {before}: frame");
        });
    }
}

/// How a source is loaded, what it imports and the row it lays out with.
type Rows = (fn(&Engine, &str) -> ObjectId, &'static str, &'static str);
const ROWS: [Rows; 2] = [
    (load, "QtQuick\nimport QtQuick.Layouts", "RowLayout"),
    (load_ljos, "Ljos.Ui\nimport Ljos.Layout", "Row"),
];

/// Being frozen follows who owns what, and a layout may sit in one of
/// another owner: a page's layout that is frozen waits for the thaw when
/// something in it that is not frozen changes its size, or only how small
/// it can be.
#[test]
fn a_frozen_layout_around_one_that_is_not_waits_for_the_thaw() {
    for (load, import, kind) in ROWS {
        for (change, to, asked) in [
            ("wide", 40.0, true),
            ("wide", 40.0, false),
            ("least", 30.0, true),
            ("least", 30.0, false),
        ] {
            let what = format!("{kind}, {change}, asked {asked}");
            let e = engine();
            let root = load(
                &e,
                &format!(
                    r#"
import {import}
Item {{
    id: root
    width: 400; height: 300
    property real wide: 30
    property real least: 10
    Row {{
        objectName: "box"
        {kind} {{
            objectName: "page"; spacing: 0; width: 40
            Item {{
                objectName: "rest"; implicitWidth: 30; implicitHeight: 10
                Layout.fillWidth: true
            }}
        }}
    }}
    {kind} {{
        objectName: "visitor"; spacing: 0
        Layout.fillWidth: true
        Item {{
            implicitWidth: root.wide; implicitHeight: 10
            Layout.fillWidth: true; Layout.minimumWidth: root.least
        }}
    }}
}}
"#
                ),
            );
            let mut s = scene(&e, root, 400.0, 300.0);
            let [page, visitor] = ["page", "visitor"].map(|n| find(&e, root, n));
            ljos_quick::set_parent_item(&e, visitor, Some(page)).unwrap();
            frame(&mut s, &e);
            let widths =
                |e: &Engine| ["rest", "visitor"].map(|n| num(e, find(e, root, n), "width"));
            let was = (widths(&e), num(&e, page, "implicitWidth"));
            assert_eq!(was.0.iter().sum::<f64>(), 40.0, "{what}: at first");
            let runs = layout_runs(&e, page);
            e.set_frozen(page, true).unwrap();
            set(&e, root, change, Value::Real(to));
            if asked {
                force(&e, root);
            } else {
                frame(&mut s, &e);
            }
            let now = (widths(&e), num(&e, page, "implicitWidth"));
            assert_eq!(now, was, "{what}: frozen");
            assert_eq!(layout_runs(&e, page), runs, "{what}: frozen");
            e.set_frozen(page, false).unwrap();
            frame(&mut s, &e);
            assert!(layout_runs(&e, page) > runs, "{what}: thawed");
            let [rest, visitor] = widths(&e);
            assert_eq!(rest + visitor, 40.0, "{what}: thawed");
            assert!(visitor > was.0[1], "{what}: {visitor}, was {was:?}");
        }
    }
}

/// A frozen layout is given its size by one around it that is not, and
/// shares it out at the thaw; also when it was frozen before the first
/// frame.
#[test]
fn a_frozen_layout_given_a_new_size_shares_it_out_at_the_thaw() {
    for (load, import, kind) in ROWS {
        for first in [true, false] {
            let what = format!("{kind}, frozen before the first frame {first}");
            let e = engine();
            let root = load(
                &e,
                &format!(
                    r#"
import {import}
Item {{
    width: 400; height: 300
    {kind} {{
        objectName: "around"; width: 100
        {kind} {{
            objectName: "page"; Layout.fillWidth: true
            Item {{
                objectName: "inner"; implicitWidth: 30; implicitHeight: 10
                Layout.fillWidth: true
            }}
        }}
    }}
}}
"#
                ),
            );
            let mut s = scene(&e, root, 400.0, 300.0);
            let [around, page, inner] = ["around", "page", "inner"].map(|n| find(&e, root, n));
            if first {
                e.set_frozen(page, true).unwrap();
                frame(&mut s, &e);
            } else {
                frame(&mut s, &e);
                assert_eq!(num(&e, inner, "width"), 100.0, "{what}: at first");
                e.set_frozen(page, true).unwrap();
            }
            let was = num(&e, inner, "width");
            set(&e, around, "width", Value::Real(200.0));
            frame(&mut s, &e);
            assert_eq!(num(&e, page, "width"), 200.0, "{what}: frozen");
            assert_eq!(num(&e, inner, "width"), was, "{what}: frozen");
            e.set_frozen(page, false).unwrap();
            frame(&mut s, &e);
            assert_eq!(num(&e, inner, "width"), 200.0, "{what}: thawed");
        }
    }
}

/// `Ljos.Layout`'s Row and Column put a moved child back whenever they are
/// asked, before the first frame too. QtQuick's leave it, as Qt's do
/// (`features/layouts/positioner-force-layout.feature`).
#[test]
fn an_arrangement_asked_before_the_first_frame_puts_a_moved_child_back() {
    for (kind, axis) in [("Row", "x"), ("Column", "y")] {
        let e = engine();
        let first = r#"Item { width: 10; height: 10 }"#;
        let src = forced_source("Ljos.Ui\nimport Ljos.Layout", kind, first);
        let root = load_ljos(&e, &src);
        let second = find(&e, root, "second");
        for _ in 0..2 {
            force(&e, root);
            assert_eq!(num(&e, second, axis), 10.0, "{kind}");
            set(&e, second, axis, Value::Real(99.0));
        }
    }
}

/// A Text's content changed, as the child or inside it: the width its
/// new text takes is measured.
#[test]
fn a_container_forced_in_the_change_measures_a_text_s_new_content() {
    let longer = |e: &Engine, root: ObjectId| {
        set(
            e,
            find(e, root, "inner"),
            "text",
            Value::from("a much longer line"),
        );
    };
    let longer_first = |e: &Engine, root: ObjectId| {
        set(
            e,
            find(e, root, "first"),
            "text",
            Value::from("a much longer line"),
        );
    };
    for kind in ["Row", "Grid", "Flow"] {
        for (first, change) in [
            (FIRST_TEXT, &longer_first as &dyn Fn(&Engine, ObjectId)),
            (FIRST_TEXT_INSIDE, &longer),
        ] {
            let src = forced_source("QtQuick", kind, first);
            let (now, after) = forced(load, &src, change);
            assert_eq!(now, after, "{kind} with {first}");
            assert!(after[1] > 30.0, "{kind} with {first}: {after:?}");
        }
    }
}

const REMEASURED: &str = r#"
import Ljos.Ui
import Ljos.Layout
Item {
    objectName: "root"
    width: 400; height: 300
    Box {
        id: box; objectName: "box"; direction: Box.Column
        property bool grow
        property real seen
        onImplicitWidthChanged: {
            if (grow) {
                grow = false
                cell.implicitHeight = 30
                box.forceLayout()
                seen = box.implicitHeight
            }
        }
        Item { id: cell; objectName: "cell"; implicitWidth: 30; implicitHeight: 10 }
    }
}
"#;

/// Faults and warnings logged since the last look.
fn complaints(e: &Engine) -> Vec<String> {
    e.take_log()
        .into_iter()
        .filter(|l| l.level >= ljos_engine::LogLevel::Warning)
        .map(|l| l.message)
        .collect()
}

/// A handler of the implicit width that changes the content and lays the
/// box out again at once reads the newer height on its next line, and the
/// box keeps it: the pass the frame began gives no older height after the
/// handler's.
#[test]
fn a_layout_measured_again_from_its_implicit_width_handler_keeps_the_newer_height() {
    let e = engine();
    let root = load_ljos(&e, REMEASURED);
    let mut s = scene(&e, root, 400.0, 300.0);
    frame(&mut s, &e);
    let (box_, cell) = (find(&e, root, "box"), find(&e, root, "cell"));
    set(&e, box_, "grow", Value::Bool(true));
    complaints(&e);
    e.batch(|| {
        set(&e, cell, "implicitWidth", Value::Real(40.0));
        set(&e, cell, "implicitHeight", Value::Real(20.0));
    });
    frame(&mut s, &e);
    assert!(!get(&e, box_, "grow").to_boolean(), "the handler ran");
    assert_eq!(num(&e, box_, "seen"), 30.0, "measured again at once");
    assert_eq!(num(&e, box_, "implicitWidth"), 40.0);
    assert_eq!(num(&e, box_, "implicitHeight"), 30.0, "the handler's pass");
    frame(&mut s, &e);
    assert_eq!(num(&e, box_, "implicitHeight"), 30.0);
    assert_eq!(complaints(&e), Vec::<String>::new());
}

/// The same, when the pass that gives the width is a script's
/// `forceLayout()` and no frame's: the handler the width calls lays the
/// box out again before that pass gives its height, and the older height
/// it had worked out is not given after the newer one.
#[test]
fn a_layout_a_script_lays_out_keeps_the_height_its_width_handler_measured_since() {
    let e = engine();
    let root = load_ljos(&e, REMEASURED);
    let mut s = scene(&e, root, 400.0, 300.0);
    frame(&mut s, &e);
    let (box_, cell) = (find(&e, root, "box"), find(&e, root, "cell"));
    set(&e, box_, "grow", Value::Bool(true));
    complaints(&e);
    e.batch(|| {
        set(&e, cell, "implicitWidth", Value::Real(40.0));
        set(&e, cell, "implicitHeight", Value::Real(20.0));
    });
    e.invoke_by_name(box_, "forceLayout", &[])
        .expect("forceLayout");
    assert!(!get(&e, box_, "grow").to_boolean(), "the handler ran");
    assert_eq!(num(&e, box_, "seen"), 30.0, "measured again at once");
    assert_eq!(num(&e, box_, "implicitHeight"), 30.0, "the handler's pass");
    frame(&mut s, &e);
    assert_eq!(num(&e, box_, "implicitHeight"), 30.0, "and kept");
    assert_eq!(complaints(&e), Vec::<String>::new());
}

/// What the box says is the least it can take is of the newer pass too: the
/// one that called the handler gives no older one after it.
#[test]
fn a_box_laid_out_again_from_its_implicit_width_handler_keeps_the_newer_least() {
    // As a positioner, and as a layout: a child with a `Layout` makes it one.
    for of_cell in ["", "Layout.alignment: Align.Left;"] {
        let e = engine();
        let source = REMEASURED
            .replace(
                "property bool grow",
                "Layout.fillWidth: true; property bool grow",
            )
            .replace("id: cell;", &format!("id: cell; {of_cell}"));
        let root = load_ljos(&e, &source);
        let mut s = scene(&e, root, 400.0, 300.0);
        frame(&mut s, &e);
        let (box_, cell) = (find(&e, root, "box"), find(&e, root, "cell"));
        set(&e, box_, "grow", Value::Bool(true));
        e.batch(|| {
            set(&e, cell, "implicitWidth", Value::Real(40.0));
            set(&e, cell, "implicitHeight", Value::Real(20.0));
        });
        e.invoke_by_name(box_, "forceLayout", &[])
            .expect("forceLayout");
        assert_eq!(num(&e, box_, "seen"), 30.0, "the handler ran: {of_cell}");
        let attached = layout_attached(&e, box_);
        assert_eq!(num(&e, attached, "minimumHeight"), 30.0, "{of_cell}");
        frame(&mut s, &e);
        assert_eq!(num(&e, attached, "minimumHeight"), 30.0, "{of_cell}");
    }
}

/// Two proxies of one box, both shown. `first` has the box, and `bound`
/// says who a binding on `effectiveTarget()` believes has it.
const PROXIES: &str = r#"
import QtQuick
import QtQuick.Layouts
Item {
    id: root; width: 300; height: 200
    property string bound: [first, second].map(p => p.effectiveTarget() ? p.objectName : "-").join(" ")
    Rectangle { id: box; objectName: "box"; implicitWidth: 30; implicitHeight: 20 }
    Item {
        objectName: "around"
        LayoutItemProxy { id: first; objectName: "first"; width: 40; height: 40; target: box }
    }
    LayoutItemProxy { id: second; objectName: "second"; width: 50; height: 40; target: box }
}
"#;

/// Ljós only: Qt's binding keeps the value it got first.
#[test]
fn a_binding_on_a_proxys_effective_target_follows_the_target() {
    let e = engine();
    let root = load(&e, PROXIES);
    let bound = || get(&e, root, "bound").to_js_string().as_str().to_owned();
    let [first, second] = ["first", "second"].map(|n| find(&e, root, n));
    assert_eq!(bound(), "first -");
    set(&e, first, "visible", Value::Bool(false));
    assert_eq!(bound(), "- second");
    set(&e, second, "target", Value::Null);
    assert_eq!(bound(), "- -");
    set(&e, first, "visible", Value::Bool(true));
    assert_eq!(bound(), "first -");
    assert_eq!(complaints(&e), Vec::<String>::new());
}

/// Ljós only: on Qt the box is then in no item and hidden, while the other
/// proxy says that it shows it.
#[test]
fn a_destroyed_proxy_gives_its_target_to_another_that_is_shown() {
    // By itself, and with the item around it.
    for gone in ["first", "around"] {
        let e = engine();
        let root = load(&e, PROXIES);
        let [box_, second] = ["box", "second"].map(|n| find(&e, root, n));
        assert_eq!(num(&e, box_, "width"), 40.0);
        assert!(e.destroy_now(find(&e, root, gone)));
        assert_eq!(e.visual_parent(box_), Some(second), "{gone}");
        assert!(get(&e, box_, "visible").to_boolean(), "{gone}");
        assert_eq!(num(&e, box_, "width"), 50.0, "{gone}");
    }
}

#[test]
fn a_proxy_and_its_target_that_go_together_say_nothing() {
    let e = engine();
    let root = load(
        &e,
        r#"
import QtQuick
import QtQuick.Layouts
Item {
    Item {
        objectName: "group"
        LayoutItemProxy { objectName: "before"; width: 40; height: 40; target: box }
        Rectangle { id: box; implicitWidth: 30; implicitHeight: 20 }
        LayoutItemProxy { objectName: "after"; width: 50; height: 40; target: box }
    }
}
"#,
    );
    complaints(&e);
    assert!(e.destroy_now(find(&e, root, "group")));
    assert_eq!(complaints(&e), Vec::<String>::new());
}
