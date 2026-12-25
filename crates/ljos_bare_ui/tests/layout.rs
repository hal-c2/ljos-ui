//! `Row`, `Column` and `Repeater` on a device place their children where
//! the desktop does: each case is a scenario of the desktop's ledger
//! (`features/layouts/ljos-box.feature`, `features/views/`), with its
//! numbers.

use std::rc::Rc;
use std::sync::Arc;

use ljos_bare_ui::layout::layout_runs;
use ljos_compiler::{Project, compile_file};
use ljos_engine::{
    Engine, EngineError, LjosType, MapSource, ObjectId, PropIndex, Value, WriteKind,
};
use ljos_front::QtTypeOracle;
use ljos_runtime::VirtualClock;

fn load(source: &str) -> (Engine, ObjectId) {
    let engine = Engine::new();
    ljos_bare_ui::register(&engine);
    engine.set_clock(Rc::new(Arc::new(VirtualClock::new())));
    let mut project = Project::new(QtTypeOracle);
    project.add_ljos("Main", source);
    let c = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let mut files = MapSource::new();
    files.insert("Main", c.file);
    engine.set_component_source(files);
    let root = engine
        .create_from_url("Main", None, Vec::new())
        .expect("Main.ljos creates");
    (engine, root)
}

fn find(engine: &Engine, root: ObjectId, name: &str) -> ObjectId {
    let mut stack = vec![root];
    while let Some(o) = stack.pop() {
        if engine.read_by_name(o, "objectName").to_js_string().as_str() == name {
            return o;
        }
        stack.extend(engine.children(o));
    }
    panic!("no object named {name}")
}

fn num(engine: &Engine, root: ObjectId, name: &str, prop: &str) -> f64 {
    let o = find(engine, root, name);
    engine
        .read_by_name(o, prop)
        .as_number()
        .unwrap_or_else(|| panic!("{name}.{prop} is not a number"))
}

fn set(engine: &Engine, root: ObjectId, name: &str, prop: &str, v: Value) {
    let o = find(engine, root, name);
    engine
        .write_by_name(o, prop, v)
        .unwrap_or_else(|e| panic!("{name}.{prop}: {e}"));
}

#[track_caller]
fn expect(engine: &Engine, root: ObjectId, cases: &[(&str, &str, f64)]) {
    for &(name, prop, want) in cases {
        assert_eq!(num(engine, root, name, prop), want, "{name}.{prop}");
    }
}

#[test]
fn a_row_shares_out_what_its_fixed_children_leave() {
    let (e, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Row {
  objectName: "row"
  width: 400
  spacing: 5
  Rectangle { objectName: "a"; implicitWidth: 40; implicitHeight: 30 }
  Rectangle { objectName: "b"; Layout.fillWidth: true; implicitHeight: 30 }
  Rectangle { objectName: "c"; implicitWidth: 60; implicitHeight: 30 }
}
"#,
    );
    expect(
        &e,
        root,
        &[
            ("a", "x", 0.0),
            ("a", "width", 40.0),
            ("b", "x", 45.0),
            ("b", "width", 290.0),
            ("c", "x", 340.0),
            ("c", "width", 60.0),
            ("row", "height", 30.0),
        ],
    );
}

#[test]
fn room_is_shared_out_in_whole_pixels() {
    let (e, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Row {
  width: 100
  Rectangle { objectName: "a"; Layout.fillWidth: true; implicitHeight: 10 }
  Rectangle { objectName: "b"; Layout.fillWidth: true; implicitHeight: 10 }
  Rectangle { objectName: "c"; Layout.fillWidth: true; implicitHeight: 10 }
}
"#,
    );
    expect(
        &e,
        root,
        &[
            ("a", "x", 0.0),
            ("a", "width", 33.0),
            ("b", "x", 33.0),
            ("b", "width", 34.0),
            ("c", "x", 67.0),
            ("c", "width", 33.0),
        ],
    );
}

#[test]
fn an_explicit_width_is_the_request() {
    let (e, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Row {
  objectName: "row"
  width: 400
  Item { objectName: "a"; implicitWidth: 80; width: 50; height: 20 }
  Item { objectName: "b"; implicitWidth: 30; implicitHeight: 20 }
  Rectangle { objectName: "c"; Layout.fillWidth: true; implicitHeight: 20 }
}
"#,
    );
    expect(
        &e,
        root,
        &[
            ("a", "width", 50.0),
            ("b", "x", 50.0),
            ("b", "width", 30.0),
            ("c", "x", 80.0),
            ("c", "width", 320.0),
        ],
    );
}

#[test]
fn a_row_of_sized_children_packs_them_as_a_positioner() {
    let (e, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Row {
  objectName: "row"
  width: 400
  height: 50
  spacing: 4
  padding: 3
  Item { objectName: "a"; width: 20.5; height: 10 }
  Item { objectName: "skipped"; width: 0; height: 10 }
  Item { objectName: "b"; width: 30; height: 40 }
}
"#,
    );
    expect(
        &e,
        root,
        &[
            ("a", "x", 3.0),
            ("a", "y", 3.0),
            ("b", "x", 27.5),
            ("b", "y", 3.0),
            ("row", "implicitWidth", 60.5),
            ("row", "implicitHeight", 46.0),
        ],
    );
}

#[test]
fn a_child_whose_content_grows_is_given_its_new_size_rounded_up() {
    let (e, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Row {
  objectName: "row"
  Item { objectName: "a"; implicitWidth: 20.5; implicitHeight: 10; Layout.alignment: Align.Top }
  Item { objectName: "b"; implicitWidth: 10; implicitHeight: 10; Layout.alignment: Align.Top }
}
"#,
    );
    let row = find(&e, root, "row");
    let before = layout_runs(&e, row);
    set(&e, root, "a", "implicitWidth", Value::Real(30.25));
    expect(
        &e,
        root,
        &[
            ("a", "width", 31.0),
            ("b", "x", 31.0),
            ("row", "implicitWidth", 41.0),
        ],
    );
    assert!(layout_runs(&e, row) > before, "the change laid the row out");
}

#[test]
fn a_size_the_author_gives_is_not_rounded() {
    let (e, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Row {
  objectName: "row"
  Item { objectName: "a"; width: 20.5; height: 10; Layout.alignment: Align.Top }
  Item { objectName: "b"; Layout.preferredWidth: 7.5; implicitHeight: 10 }
  Item { objectName: "c"; implicitWidth: 10; implicitHeight: 10; Layout.alignment: Align.Top }
}
"#,
    );
    expect(
        &e,
        root,
        &[
            ("a", "width", 20.5),
            ("b", "x", 20.5),
            ("b", "width", 7.5),
            ("c", "x", 28.0),
            ("row", "implicitWidth", 38.0),
        ],
    );
}

#[test]
fn a_row_in_a_column_is_held_to_its_childrens_minimum() {
    let (e, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Column {
  objectName: "column"
  width: 50
  Row {
    objectName: "inner"
    spacing: 4
    padding: 2
    Layout.fillWidth: true
    Rectangle { Layout.minimumWidth: 60; Layout.fillWidth: true; implicitHeight: 10 }
    Rectangle { Layout.minimumWidth: 30; Layout.fillWidth: true; implicitHeight: 10 }
  }
}
"#,
    );
    expect(&e, root, &[("inner", "width", 98.0)]);
}

#[test]
fn a_column_stacks_its_children_and_aligns_them_across() {
    // The smartwatch's pages: a column of chips, each centred across, with
    // the column as wide as its widest child.
    let (e, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Column {
  objectName: "column"
  spacing: 6
  padding: 4
  Rectangle { objectName: "a"; implicitWidth: 100; implicitHeight: 20; Layout.alignment: Align.HCenter }
  Rectangle { objectName: "b"; implicitWidth: 60; implicitHeight: 30; Layout.alignment: Align.HCenter }
  Rectangle { objectName: "c"; implicitWidth: 40; implicitHeight: 10; Layout.alignment: Align.Right }
}
"#,
    );
    expect(
        &e,
        root,
        &[
            ("column", "implicitWidth", 108.0),
            (
                "column",
                "implicitHeight",
                4.0 + 20.0 + 6.0 + 30.0 + 6.0 + 10.0 + 4.0,
            ),
            ("a", "x", 4.0),
            ("a", "y", 4.0),
            ("b", "x", 24.0),
            ("b", "y", 30.0),
            ("c", "x", 64.0),
            ("c", "y", 66.0),
        ],
    );
}

#[test]
fn a_repeater_in_a_column_makes_its_rows_in_place() {
    let (e, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Column {
  objectName: "column"
  spacing: 2
  Rectangle { objectName: "head"; width: 10; height: 5 }
  Repeater {
    objectName: "rep"
    model: 3
    Rectangle { objectName: "row" + index; width: 20 + index * 10; height: 8 }
  }
  Rectangle { objectName: "tail"; width: 10; height: 5 }
}
"#,
    );
    expect(
        &e,
        root,
        &[
            ("rep", "count", 3.0),
            ("head", "y", 0.0),
            ("row0", "y", 7.0),
            ("row1", "y", 17.0),
            ("row2", "y", 27.0),
            ("row2", "width", 40.0),
            ("tail", "y", 37.0),
            ("column", "implicitHeight", 42.0),
            ("column", "implicitWidth", 40.0),
        ],
    );

    // Fewer rows: the ones left are taken out, and what follows moves up.
    set(&e, root, "rep", "model", Value::Int(1));
    expect(
        &e,
        root,
        &[
            ("rep", "count", 1.0),
            ("tail", "y", 17.0),
            ("column", "implicitHeight", 22.0),
        ],
    );
}

#[test]
fn a_repeater_of_an_array_hands_each_row_its_element() {
    let (e, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Row {
  objectName: "row"
  Repeater {
    objectName: "rep"
    model: [12, 30, 7]
    Item { objectName: "cell" + index; width: modelData; height: 4 }
  }
}
"#,
    );
    expect(
        &e,
        root,
        &[
            ("rep", "count", 3.0),
            ("cell0", "x", 0.0),
            ("cell1", "x", 12.0),
            ("cell2", "x", 42.0),
            ("row", "implicitWidth", 49.0),
        ],
    );
    let rep = find(&e, root, "rep");
    let second = e
        .invoke_by_name(rep, "itemAt", &[Value::Int(1)])
        .expect("itemAt")
        .as_object()
        .expect("an item");
    assert_eq!(second, find(&e, root, "cell1"));
}

/// What `examples/smartwatch` still needs of a device: its files compiled
/// as an app's build compiles them, then made on an engine with only this
/// crate's types. A type it is refused is stood in for by a plain `Item`
/// of that name, so the next refusal shows; the list is printed.
///
/// `cargo test -p ljos_bare_ui --test layout -- --ignored --nocapture`
#[test]
#[ignore = "a report, not a gate: prints what the smartwatch is refused"]
fn what_the_smartwatch_is_refused() {
    use ljos_engine::{LjosType, MetaBuilder, Version};

    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/smartwatch");
    let results = ljos_compiler::compile_project(&dir).expect("the project reads");
    let mut files = MapSource::new();
    let mut refused = Vec::new();
    for r in results {
        match r.result {
            Ok(c) => {
                if c.has_errors() {
                    refused.push(format!("compile {}: {:?}", r.key, c.diagnostics));
                }
                files.insert(&r.key, c.file);
            }
            Err(d) => refused.push(format!("compile {}: {d:?}", r.key)),
        }
    }

    let engine = Engine::new();
    ljos_bare_ui::register(&engine);
    engine.set_clock(Rc::new(Arc::new(VirtualClock::new())));
    engine.set_component_source(files);
    for _ in 0..64 {
        match engine.create_from_url("Main", None, Vec::new()) {
            Ok(_) => {
                refused.push("Main is made".to_owned());
                break;
            }
            Err(err) => {
                let text = err.to_string();
                refused.push(format!("load: {text}"));
                // `type "Name" is not in module "uri"`: stand in for it.
                // `module "uri" is not installed`: stand in for the module
                // with a type of its own, so the next refusal is its types'.
                let quoted: Vec<&str> = text.split('"').skip(1).step_by(2).collect();
                let (name, uri) = if text.contains("is not in module") && quoted.len() >= 2 {
                    (quoted[0].to_owned(), quoted[1].to_owned())
                } else if text.contains("is not installed") && !quoted.is_empty() {
                    ("StandIn".to_owned(), quoted[0].to_owned())
                } else {
                    break;
                };
                let meta = MetaBuilder::new(&name)
                    .module(&uri)
                    .face(ljos_bare_ui::Item::static_meta())
                    .build_shared();
                engine.register_type(&uri, Version::new(1, 0), meta);
            }
        }
    }
    for entry in engine.take_log() {
        refused.push(format!(
            "log {:?} {}: {}",
            entry.level, entry.category, entry.message
        ));
    }
    println!("--- examples/smartwatch on a device ---");
    for line in &refused {
        println!("{line}");
    }
}

/// An anchored item made and destroyed again and again, as a device's
/// program does with its pages: the anchors forget each one it destroys.
#[test]
fn an_anchored_item_destroyed_is_followed_no_more() {
    let engine = Engine::new();
    ljos_bare_ui::register(&engine);
    engine.set_clock(Rc::new(Arc::new(VirtualClock::new())));
    let mut project = Project::new(QtTypeOracle);
    project.add_ljos("Main", "import Ljos.Ui\nItem { width: 100; height: 100 }\n");
    project.add_ljos("Pin", "import Ljos.Ui\nItem { anchors.fill: parent }\n");
    let mut files = MapSource::new();
    for key in ["Main", "Pin"] {
        let c = compile_file(&project, key).unwrap_or_else(|d| panic!("{d:?}"));
        assert!(!c.has_errors(), "{:?}", c.diagnostics);
        files.insert(key, c.file);
    }
    engine.set_component_source(files);
    let root = engine
        .create_from_url("Main", None, Vec::new())
        .expect("Main.ljos creates");
    let before = ljos_bare_ui::anchors::followed(&engine);
    for i in 0..16 {
        let pin = engine
            .create_from_url("Pin", Some(root), Vec::new())
            .expect("Pin.ljos creates");
        assert_eq!(
            ljos_bare_ui::anchors::followed(&engine),
            before + 1,
            "made {i}"
        );
        assert!(engine.destroy_now(pin));
        assert_eq!(
            ljos_bare_ui::anchors::followed(&engine),
            before,
            "destroyed {i}"
        );
    }
}

/// An item placed by its right edge: its own `onWidthChanged` reads the
/// `x` its new width gives, as on the desktop.
#[test]
fn an_items_own_size_handler_reads_where_its_anchors_put_it() {
    let (e, root) = load(
        r#"
import Ljos.Ui
Item {
  width: 100
  height: 100
  Item {
    id: pin
    objectName: "pin"
    anchors.right: parent.right
    anchors.bottom: parent.bottom
    width: 10
    height: 10
    property real seenX: -1
    property real seenY: -1
    onWidthChanged: pin.seenX = pin.x
    onHeightChanged: pin.seenY = pin.y
  }
}
"#,
    );
    expect(&e, root, &[("pin", "x", 90.0), ("pin", "y", 90.0)]);
    set(&e, root, "pin", "width", Value::Real(20.0));
    set(&e, root, "pin", "height", Value::Real(30.0));
    expect(
        &e,
        root,
        &[
            ("pin", "seenX", 80.0),
            ("pin", "seenY", 70.0),
            ("pin", "x", 80.0),
        ],
    );
}

#[test]
fn a_flow_starts_a_new_line_for_a_child_that_does_not_fit() {
    let (engine, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Item {
    Flow {
        objectName: "flow"
        width: 90; spacing: 4
        Item { objectName: "a"; width: 30; height: 20 }
        Item { objectName: "b"; width: 26; height: 14 }
        Item { objectName: "c"; width: 24; height: 22 }
        Item { objectName: "d"; width: 40; height: 10 }
        Item { objectName: "e"; width: 20; height: 20 }
        Item { objectName: "f"; width: 50; height: 12 }
    }
}
"#,
    );
    expect(
        &engine,
        root,
        &[
            ("a", "x", 0.0),
            ("b", "x", 34.0),
            ("c", "x", 64.0),
            ("c", "y", 0.0),
            // 64 + 24 + 4 + 40 is past 90: a new line under the thickest.
            ("d", "x", 0.0),
            ("d", "y", 26.0),
            ("e", "x", 44.0),
            ("e", "y", 26.0),
            ("f", "x", 0.0),
            ("f", "y", 50.0),
            ("flow", "implicitHeight", 62.0),
        ],
    );
    // Wider, the fourth fits on the first line.
    set(&engine, root, "flow", "width", Value::Real(140.0));
    expect(&engine, root, &[("d", "x", 92.0), ("d", "y", 0.0)]);
}

#[test]
fn a_flow_right_to_left_places_each_child_from_its_right_edge() {
    let (engine, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Item {
    Flow {
        width: 100; spacing: 4; layoutDirection: Direction.RightToLeft
        Item { objectName: "a"; width: 30; height: 20 }
        Item { objectName: "b"; width: 26; height: 14 }
        Item { objectName: "hidden"; width: 50; height: 50; visible: false }
        Item { objectName: "c"; width: 50; height: 10 }
    }
}
"#,
    );
    expect(
        &engine,
        root,
        &[
            ("a", "x", 70.0),
            ("b", "x", 40.0),
            // 34 + 26 + 4 + 50 is past 100: the next line, from the right.
            ("c", "x", 50.0),
            ("c", "y", 24.0),
        ],
    );
}

#[test]
fn a_grid_puts_each_child_in_the_next_cell_of_its_row() {
    let (engine, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Item {
    Grid {
        objectName: "grid"
        columns: 2; columnSpacing: 4; rowSpacing: 6
        Item { objectName: "a"; width: 30; height: 20 }
        Item { objectName: "b"; width: 16; height: 30 }
        Item { objectName: "c"; width: 24; height: 12 }
    }
}
"#,
    );
    expect(
        &engine,
        root,
        &[
            ("a", "x", 0.0),
            ("a", "y", 0.0),
            ("b", "x", 34.0),
            ("b", "y", 0.0),
            // The second row starts under the first one's tallest child.
            ("c", "x", 0.0),
            ("c", "y", 36.0),
            ("grid", "implicitWidth", 50.0),
            ("grid", "implicitHeight", 48.0),
        ],
    );
}

/// A box named "box" whose first child is `first` and whose second is a
/// 5 by 5 item named "second", in a root with a `wide` of 30.
fn forced_source(kind: &str, first: &str) -> String {
    format!(
        r#"
import Ljos.Ui
import Ljos.Layout
Item {{
    id: root
    objectName: "root"
    width: 400; height: 300
    property real wide: 30
    {kind} {{
        objectName: "box"
        {first}
        Item {{ objectName: "second"; width: 5; height: 5 }}
    }}
}}
"#
    )
}

/// Makes `change` and calls the box's `forceLayout()` in one batch, so
/// that whatever the change reaches has not run yet when the box measures
/// (as in a handler that runs before its own change is flushed). Returns
/// the box's width and the second child's x and y as the call left them,
/// and as they are once the batch is over.
fn forced(source: &str, change: impl FnOnce(&Engine, ObjectId)) -> ([f64; 3], [f64; 3]) {
    let (e, root) = load(source);
    let read = |e: &Engine| {
        [
            num(e, root, "box", "width"),
            num(e, root, "second", "x"),
            num(e, root, "second", "y"),
        ]
    };
    let box_ = find(&e, root, "box");
    let now = e.batch(|| {
        change(&e, root);
        e.invoke_by_name(box_, "forceLayout", &[]).unwrap();
        read(&e)
    });
    (now, read(&e))
}

#[track_caller]
fn forced_like_the_batch(kind: &str, got: ([f64; 3], [f64; 3]), want: [f64; 3]) {
    assert_eq!(got.0, want, "{kind}: as forceLayout() left it");
    assert_eq!(got.1, want, "{kind}: once the batch is over");
}

const FIRST: &str = r#"Item { objectName: "first"; implicitWidth: 30; implicitHeight: 10 }"#;
/// Its implicit width is a child's: the change reaches the box only
/// through an item the box does not place.
const FIRST_THROUGH_A_CHILD: &str = r#"Item {
            objectName: "first"; implicitWidth: inner.width; implicitHeight: 10
            Item { id: inner; objectName: "inner"; width: 30 }
        }"#;
/// A box of its own, whose size is what it last laid out.
const FIRST_NESTED: &str = r#"Column {
            objectName: "first"
            Item { objectName: "inner"; implicitWidth: 30; implicitHeight: 10 }
        }"#;
/// Two boxes deep: the change is two levels under the one asked.
const FIRST_NESTED_TWICE: &str = r#"Column {
            objectName: "first"
            Row {
                Item { objectName: "inner"; implicitWidth: 30; implicitHeight: 10 }
            }
        }"#;
const ROW_40: [f64; 3] = [45.0, 40.0, 0.0];
const COLUMN_40: [f64; 3] = [40.0, 0.0, 10.0];

fn widen(name: &'static str, prop: &'static str) -> impl Fn(&Engine, ObjectId) {
    move |e, root| set(e, root, name, prop, Value::Real(40.0))
}

/// The case #1628 names, and the class around it: whatever a change made
/// in the same handler reaches, `forceLayout()` measures it as it is now.
#[test]
fn a_box_forced_in_the_change_measures_what_the_change_reached() {
    let boxes = [
        ("Row", "", ROW_40),
        ("Column", "", COLUMN_40),
        ("Grid", "columns: 2", ROW_40),
        ("Flow", "width: 100", [100.0, 40.0, 0.0]),
    ];
    for (kind, props, want) in boxes {
        for (case, first, change) in [
            ("written", FIRST, widen("first", "implicitWidth")),
            (
                "through a child",
                FIRST_THROUGH_A_CHILD,
                widen("inner", "width"),
            ),
            ("nested", FIRST_NESTED, widen("inner", "implicitWidth")),
            (
                "nested twice",
                FIRST_NESTED_TWICE,
                widen("inner", "implicitWidth"),
            ),
        ] {
            let source = forced_source(kind, &format!("{props}\n        {first}"));
            forced_like_the_batch(&format!("{kind}, {case}"), forced(&source, change), want);
        }
    }
}

/// The same, written by a handler of the root's `wide` into an item inside
/// a nested box: the handler runs before the effects its write reached.
#[test]
fn a_box_forced_from_a_handler_measures_the_size_the_handler_wrote() {
    for (kind, want) in [("Row", ROW_40), ("Column", COLUMN_40)] {
        let (e, root) = load(&format!(
            r#"
import Ljos.Ui
import Ljos.Layout
Item {{
    id: root
    width: 400; height: 300
    property real wide: 30
    onWideChanged: {{ inner.implicitWidth = wide; box.forceLayout(); seen = box.width }}
    property real seen: 0
    {kind} {{
        id: box; objectName: "box"
        Column {{
            Item {{ id: inner; implicitWidth: 30; implicitHeight: 10 }}
        }}
        Item {{ objectName: "second"; width: 5; height: 5 }}
    }}
}}
"#
        ));
        e.write_by_name(root, "wide", Value::Real(40.0)).unwrap();
        assert_eq!(
            e.read_by_name(root, "seen").as_number(),
            Some(want[0]),
            "{kind}"
        );
        expect(
            &e,
            root,
            &[("second", "x", want[1]), ("second", "y", want[2])],
        );
    }
}

/// A `kind` of three 10 by 10 items whose `handler` runs `change` once and
/// lays it out again, in the pass that a second child of 20 by 20 began:
/// the places and size read in the handler, and once that pass is over.
fn laid_out_again(kind: &str, props: &str, handler: &str, change: &str) -> [String; 2] {
    let (e, root) = load(&format!(
        r#"
import Ljos.Ui
import Ljos.Layout
Item {{
    id: root
    width: 400; height: 300
    property string seen
    property string places: [a, b, c].map((i: Item) => `${{i.x}},${{i.y}}`).join(" ") + ` ${{box.implicitWidth}}x${{box.implicitHeight}} least ${{box.Layout.minimumWidth}}x${{box.Layout.minimumHeight}}`
    {kind} {{
        id: box; objectName: "box"
        {props}
        property bool go
        {handler}: if (go) {{
            go = false
            {change}
            forceLayout()
            root.seen = root.places
        }}
        Item {{ id: a; implicitWidth: 10; implicitHeight: 10 }}
        Item {{ id: b; objectName: "b"; implicitWidth: 10; implicitHeight: 10 }}
        Item {{ id: c; implicitWidth: 10; implicitHeight: 10 }}
    }}
}}
"#
    ));
    set(&e, root, "box", "go", Value::Bool(true));
    let box_ = find(&e, root, "box");
    e.batch(|| {
        set(&e, root, "b", "implicitWidth", Value::Real(20.0));
        set(&e, root, "b", "implicitHeight", Value::Real(20.0));
        e.invoke_by_name(box_, "forceLayout", &[]).unwrap();
    });
    assert!(
        !e.read_by_name(box_, "go").to_boolean(),
        "{kind}: {handler} ran"
    );
    ["seen", "places"].map(|p| e.read_by_name(root, p).to_js_string().to_string())
}

/// A handler of a box's own implicit size that lays it out again has the
/// last word: the pass that gave the size puts nothing back (#1695). The
/// places are the desktop's and Qt's
/// (`features/layouts/force-layout-from-size-handler.feature`).
#[test]
fn a_box_laid_out_again_from_its_implicit_size_handler_keeps_the_newer_places() {
    let boxes = [
        (
            "Row",
            "",
            ["0,0 17,0 44,0 54x20", "0,0 10,0 50,0 60x20"],
            true,
        ),
        (
            "Column",
            "",
            ["0,0 0,17 0,44 20x54", "0,0 0,10 0,30 40x40"],
            true,
        ),
        (
            "Grid",
            "columns: 2",
            ["0,0 17,0 0,27 37x37", "0,0 10,0 0,20 50x30"],
            true,
        ),
        // A `Flow` is no box: it has no smallest size of its own.
        (
            "Flow",
            "",
            ["0,0 17,0 44,0 54x20", "0,0 10,0 50,0 60x20"],
            false,
        ),
    ];
    for (kind, props, wants, has_least) in boxes {
        for handler in ["onImplicitWidthChanged", "onImplicitHeightChanged"] {
            for (change, want) in ["spacing = 7", "b.implicitWidth = 40"].iter().zip(wants) {
                let case = format!("{kind}, {change} in {handler}");
                let got = laid_out_again(kind, props, handler, change);
                let size = want.rsplit(' ').next().unwrap();
                let least = if has_least { size } else { "0x0" };
                let want = format!("{want} least {least}");
                assert_eq!(got[1], want, "{case}: once it is laid out");
                assert!(
                    got[0].starts_with(want.split(" least").next().unwrap()),
                    "{case}: in the handler: {}",
                    got[0]
                );
            }
        }
    }
}

/// A size a box only read is the child's own: when a handler of the box's
/// size moved it on, the box does not write the older one back over the
/// binding that gives it.
#[test]
fn a_box_writes_no_size_it_only_read() {
    for (kind, props) in [("Row", ""), ("Column", ""), ("Grid", "columns: 2")] {
        let (e, root) = load(&format!(
            r#"
import Ljos.Ui
import Ljos.Layout
Item {{
    id: root
    width: 400; height: 300
    property real side: 10
    {kind} {{
        objectName: "box"
        {props}
        property bool go
        onImplicitWidthChanged: if (go) root.side = 30
        Item {{ objectName: "first"; implicitWidth: 10; implicitHeight: 10 }}
        Item {{ objectName: "bound"; width: root.side; height: root.side }}
    }}
}}
"#
        ));
        set(&e, root, "box", "go", Value::Bool(true));
        let box_ = find(&e, root, "box");
        e.batch(|| {
            set(&e, root, "first", "implicitWidth", Value::Real(50.0));
            e.invoke_by_name(box_, "forceLayout", &[]).unwrap();
        });
        expect(
            &e,
            root,
            &[("bound", "width", 30.0), ("bound", "height", 30.0)],
        );
        set(&e, root, "box", "go", Value::Bool(false));
        e.write_by_name(root, "side", Value::Real(12.0)).unwrap();
        expect(&e, root, &[("bound", "width", 12.0)]);
        let wide = if kind == "Column" { 50.0 } else { 62.0 };
        assert_eq!(num(&e, root, "box", "implicitWidth"), wide, "{kind}");
    }
}

/// The objects in the list `prop` of `obj`.
#[track_caller]
fn listed(e: &Engine, obj: ObjectId, prop: PropIndex) -> Vec<ObjectId> {
    let Value::List(l) = e.read(obj, prop) else {
        panic!("no list");
    };
    l.iter().filter_map(Value::as_object).collect()
}

/// Given to the `children` it is in, an item goes to their end; given to
/// `data` it stays where it is.
#[test]
fn a_child_given_to_the_children_it_is_in_goes_last() {
    let (e, root) = load(&forced_source("Row", r#"Item { objectName: "first" }"#));
    let [box_, first, second] = ["box", "first", "second"].map(|n| find(&e, root, n));
    let lists = [
        ljos_bare_ui::Item::CHILDREN.index,
        ljos_bare_ui::Item::DATA.index,
    ];
    let holds = |order: [ObjectId; 2], what: &str| {
        for list in lists {
            assert_eq!(listed(&e, box_, list), order, "{what}");
        }
        assert_eq!(e.visual_parent(first), Some(box_), "{what}");
    };
    holds([first, second], "declared");
    e.list_append(box_, lists[1], first).unwrap();
    holds([first, second], "given to data");
    e.list_append(box_, lists[0], first).unwrap();
    holds([second, first], "given to children");
    e.list_append(box_, lists[0], first).unwrap();
    holds([second, first], "the last given to children");
}

/// `data` is the resources and the children together, so what is given to
/// `resources` or taken out of it is so in `data` too; an item there keeps
/// its parent (`features/items/resources-in-data.feature`).
#[test]
fn what_is_given_to_resources_is_in_data_too() {
    use ljos_bare_ui::Item;
    let (e, root) = load(&forced_source("Row", r#"Item { objectName: "first" }"#));
    let [box_, first, second] = ["box", "first", "second"].map(|n| find(&e, root, n));
    let holds = |resources: &[ObjectId], children: &[ObjectId], data: &[ObjectId], what: &str| {
        for (list, want) in [
            (Item::RESOURCES.index, resources),
            (Item::CHILDREN.index, children),
            (Item::DATA.index, data),
        ] {
            assert_eq!(listed(&e, box_, list), want, "{what}");
        }
    };
    let both = [first, second];
    holds(&[], &both, &both, "declared");
    let resources = Item::RESOURCES.index;
    e.list_append(box_, resources, root).unwrap();
    holds(&[root], &both, &[first, second, root], "given one");
    assert_eq!(e.visual_parent(root), None);
    e.list_append(box_, resources, root).unwrap();
    holds(&[root], &both, &[first, second, root], "given it again");
    e.list_append(box_, resources, first).unwrap();
    let twice = [first, second, root, first];
    holds(&[root, first], &both, &twice, "given a child");
    e.list_truncate(box_, resources, 1).unwrap();
    holds(&[root], &both, &[first, second, root], "shortened");
    assert_eq!(e.visual_parent(first), Some(box_));
    e.list_append(box_, resources, first).unwrap();
    e.list_truncate(box_, Item::DATA.index, 0).unwrap();
    holds(&[], &[], &[], "data emptied");
    assert_eq!(e.visual_parent(first), None);
    // Destroyed, it leaves the lists of whoever it was given to.
    e.list_append(second, resources, first).unwrap();
    assert_eq!(listed(&e, second, Item::DATA.index), [first]);
    e.destroy(first);
    e.process_deferred_deletes();
    for list in [resources, Item::DATA.index] {
        assert!(listed(&e, second, list).is_empty());
    }
}

/// What is no item and is put in `data` is that item's own from then on;
/// `resources` only lists it (`features/items/data-owner.feature`).
#[test]
fn what_is_put_in_data_goes_with_the_item() {
    use ljos_bare_ui::Item;
    let (e, root) = load(&forced_source("Row", r#"Item { objectName: "first" }"#));
    let [box_, first, second] = ["box", "first", "second"].map(|n| find(&e, root, n));
    let timer = |owner| {
        e.create_native(ljos_engine::Timer::default(), Some(owner))
            .unwrap()
    };
    let (kept, listed_only, gone) = (timer(first), timer(first), timer(box_));
    e.list_append(second, Item::DATA.index, kept).unwrap();
    e.list_append(second, Item::RESOURCES.index, listed_only)
        .unwrap();
    e.list_append(first, Item::DATA.index, gone).unwrap();
    e.destroy(first);
    e.process_deferred_deletes();
    assert_eq!(
        [kept, listed_only, gone].map(|o| e.is_alive(o)),
        [true, false, false]
    );
    assert_eq!(listed(&e, second, Item::DATA.index), [kept]);
    // Out of the list again, it still goes with the item.
    e.list_truncate(second, Item::DATA.index, 0).unwrap();
    assert_eq!(e.owner(kept), Some(second));
}

/// An item cannot go inside itself: whichever way it is asked, the tree
/// stays as it was, its `parent` says so, and a box asked to lay out goes
/// through the tree once.
#[test]
fn an_item_put_inside_itself_stays_where_it_was() {
    let (e, root) = load(&forced_source(
        "Row",
        r#"Column { objectName: "first"; Item { objectName: "inner"; implicitWidth: 30; implicitHeight: 10 } }"#,
    ));
    let [box_, first, inner] = ["box", "first", "inner"].map(|n| find(&e, root, n));
    e.take_log();
    e.write_by_name(first, "parent", Value::Object(inner))
        .unwrap();
    let log = e.take_log();
    assert!(
        log.iter().any(|l| l.message.contains("Cannot set parent")),
        "{log:?}"
    );
    assert_eq!(e.read_by_name(first, "parent").as_object(), Some(box_));
    let data = ljos_bare_ui::Item::DATA.index;
    assert!(e.list_append(inner, data, first).is_err());
    assert_eq!(e.visual_parent(first), Some(box_));
    assert!(e.visual_children(inner).is_empty());

    // The list alone, written from native code.
    let children = ljos_bare_ui::Item::CHILDREN.index;
    let pushed = e.list_push(inner, children, first);
    assert!(
        matches!(pushed, Err(EngineError::NotPlaced(_))),
        "{pushed:?}"
    );
    let given = Value::list(vec![Value::Object(first)]);
    e.write_internal(inner, children, given, WriteKind::Host)
        .unwrap();
    assert!(
        e.read(inner, children)
            .as_list()
            .is_some_and(<[_]>::is_empty)
    );
    e.batch(|| {
        e.write_by_name(inner, "implicitWidth", Value::Real(40.0))
            .unwrap();
        e.invoke_by_name(box_, "forceLayout", &[]).unwrap();
        assert_eq!(num(&e, root, "second", "x"), 40.0);
    });
}

/// A bound `parent` that gives an item inside reads the one the item has,
/// and the next one it gives is taken.
#[test]
fn a_parent_bound_inside_the_item_itself_reads_the_one_it_has() {
    let (e, root) = load(
        r#"
import Ljos.Ui
Item {
    id: root
    objectName: "root"
    property Item wanted: inner
    Item { objectName: "other" }
    Item {
        objectName: "outer"
        parent: root.wanted
        Item { id: inner; objectName: "inner" }
    }
}
"#,
    );
    let [other, outer, inner] = ["other", "outer", "inner"].map(|n| find(&e, root, n));
    let parent = || e.read_by_name(outer, "parent").as_object();
    assert_eq!(parent(), Some(root), "declared");
    for (wanted, has) in [(other, other), (inner, other), (root, root)] {
        e.write_by_name(root, "wanted", Value::Object(wanted))
            .unwrap();
        assert_eq!(parent(), Some(has));
        assert_eq!(e.visual_parent(outer), Some(has));
    }
}

/// Moved some other way than by its `parent:` binding, an item reads the
/// parent it has, and the next one the binding gives moves it again:
/// whether or not the binding's last one was refused.
#[test]
fn an_item_with_a_bound_parent_moved_another_way_reads_the_one_it_has() {
    for refused in [false, true] {
        let (e, root) = load(
            r#"
import Ljos.Ui
Item {
    id: root
    property Item wanted: first
    Item { id: first }
    Item { objectName: "second" }
    Item { objectName: "third" }
    Item {
        objectName: "it"
        parent: root.wanted
        Item { objectName: "inside" }
    }
}
"#,
        );
        let [second, third, it, inside] =
            ["second", "third", "it", "inside"].map(|n| find(&e, root, n));
        let want = |o: ObjectId| {
            e.write_by_name(root, "wanted", Value::Object(o)).unwrap();
        };
        if refused {
            want(inside);
        }
        let data = ljos_bare_ui::Item::DATA.index;
        e.list_append(third, data, it).unwrap();
        let has = |p: ObjectId, what: &str| {
            let read = e.read_by_name(it, "parent").as_object();
            assert_eq!(read, Some(p), "{what}, refused {refused}");
            assert_eq!(e.visual_parent(it), Some(p), "{what}, refused {refused}");
        };
        has(third, "moved");
        want(second);
        has(second, "the binding's next");
    }
}

/// What a script gives the box's `children` moves there, and is measured
/// with the rest: a box, whose size its effect gives.
#[test]
fn a_box_forced_measures_a_child_given_to_its_children() {
    let (e, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Item {
    width: 400; height: 300
    Row { objectName: "box"; Item { width: 5; height: 5 } }
    Column {
        objectName: "given"
        Item { objectName: "inner"; implicitWidth: 30; implicitHeight: 10 }
    }
}
"#,
    );
    let [box_, given] = ["box", "given"].map(|n| find(&e, root, n));
    let children = ljos_bare_ui::Item::CHILDREN.index;
    e.list_append(box_, children, given).unwrap();
    assert_eq!(e.visual_parent(given), Some(box_));
    assert_eq!(e.read_by_name(given, "parent").as_object(), Some(box_));
    assert_eq!(num(&e, root, "box", "width"), 35.0);
    e.batch(|| {
        set(&e, root, "inner", "implicitWidth", Value::Real(40.0));
        e.invoke_by_name(box_, "forceLayout", &[]).unwrap();
        assert_eq!(num(&e, root, "box", "width"), 45.0, "asked");
    });
    assert_eq!(
        num(&e, root, "box", "width"),
        45.0,
        "once the batch is over"
    );
}

/// Boxes put in each other's `children` before either was laid out: the
/// first is in, the one that would close the ring is not, and laying them
/// out ends (#1675).
#[test]
fn boxes_put_in_each_other_are_laid_out() {
    use ljos_bare_ui::Item;
    use ljos_bare_ui::layout::{Column, Grid, Row};

    fn ring<T: LjosType + Default>(by_hook: bool) {
        let e = Engine::new();
        ljos_bare_ui::register(&e);
        let children = Item::CHILDREN.index;
        let [a, b] = [(); 2].map(|()| {
            let o = e.create_native_incomplete(T::default(), None).unwrap();
            for size in ["width", "height"] {
                e.write_by_name(o, size, Value::Real(10.0)).unwrap();
            }
            o
        });
        let put = |at: ObjectId, item: ObjectId| {
            if by_hook {
                e.list_append(at, children, item)
            } else {
                e.list_push(at, children, item)
            }
        };
        let kind = T::static_meta().name.to_string();
        assert_eq!(put(a, b).is_ok(), by_hook, "{kind}");
        assert!(put(b, a).is_err(), "{kind}: the ring");
        assert!(put(a, a).is_err(), "{kind}: itself");
        e.complete(b).unwrap();
        e.complete(a).unwrap();
        for o in [a, b] {
            e.invoke_by_name(o, "forceLayout", &[]).unwrap();
        }
        assert_eq!(e.visual_parent(a), None, "{kind}");
        assert_eq!(e.visual_parent(b), by_hook.then_some(a), "{kind}");
    }
    for by_hook in [false, true] {
        ring::<Row>(by_hook);
        ring::<Column>(by_hook);
        ring::<Grid>(by_hook);
        ring::<ljos_bare_ui::flow::Flow>(by_hook);
    }
}

/// Asked again with nothing changed, a `Flow` leaves what a script moved
/// (#1648); asked after a change it places it.
#[test]
fn a_flow_forced_with_nothing_changed_leaves_a_moved_child() {
    let (e, root) = load(&forced_source(
        "Flow",
        r#"width: 100
        Item { objectName: "first"; implicitWidth: 30; implicitHeight: 10 }"#,
    ));
    let box_ = find(&e, root, "box");
    let force = || e.invoke_by_name(box_, "forceLayout", &[]).unwrap();
    force();
    let placed = num(&e, root, "second", "x");
    set(&e, root, "second", "x", Value::Real(99.0));
    force();
    assert_eq!(num(&e, root, "second", "x"), 99.0, "nothing changed");
    e.batch(|| {
        set(&e, root, "first", "implicitWidth", Value::Real(40.0));
        force();
        assert_eq!(num(&e, root, "second", "x"), placed + 10.0, "changed");
    });
}

/// Being frozen follows who owns what, and a box may sit in one of another
/// owner: a frozen box waits for the thaw when something in it that is not
/// frozen changes its size, or only how small it can be.
#[test]
fn a_frozen_box_around_one_that_is_not_waits_for_the_thaw() {
    for (change, to, asked) in [
        ("wide", 40.0, true),
        ("wide", 40.0, false),
        ("least", 30.0, true),
        ("least", 30.0, false),
    ] {
        let what = format!("{change}, asked {asked}");
        let (e, root) = load(
            r#"
import Ljos.Ui
import Ljos.Layout
Item {
    id: root
    width: 400; height: 300
    property real wide: 30
    property real least: 10
    Row {
        objectName: "box"
        Row {
            objectName: "page"; width: 40
            Item {
                objectName: "rest"; implicitWidth: 30; implicitHeight: 10
                Layout.fillWidth: true
            }
        }
    }
    Row {
        objectName: "visitor"
        Layout.fillWidth: true
        Item {
            implicitWidth: root.wide; implicitHeight: 10
            Layout.fillWidth: true; Layout.minimumWidth: root.least
        }
    }
}
"#,
        );
        let [box_, page, visitor] = ["box", "page", "visitor"].map(|n| find(&e, root, n));
        let data = ljos_bare_ui::Item::DATA.index;
        e.list_append(page, data, visitor).unwrap();
        let widths = || {
            [
                num(&e, root, "rest", "width"),
                num(&e, root, "visitor", "width"),
                num(&e, root, "page", "implicitWidth"),
            ]
        };
        let was = widths();
        assert_eq!(was[0] + was[1], 40.0, "{what}: at first");
        let runs = layout_runs(&e, page);
        e.set_frozen(page, true).unwrap();
        e.batch(|| {
            e.write_by_name(root, change, Value::Real(to)).unwrap();
            if asked {
                e.invoke_by_name(box_, "forceLayout", &[]).unwrap();
                assert_eq!(widths(), was, "{what}: asked");
            }
        });
        assert_eq!(widths(), was, "{what}: frozen");
        assert_eq!(layout_runs(&e, page), runs, "{what}: frozen");
        e.set_frozen(page, false).unwrap();
        let [rest, visitor, _] = widths();
        assert_eq!(rest + visitor, 40.0, "{what}: thawed");
        assert!(visitor > was[1], "{what}: {visitor}, was {was:?}");
    }
}

/// A frozen box is given its size by one around it that is not, and shares
/// it out at the thaw.
#[test]
fn a_frozen_box_given_a_new_size_shares_it_out_at_the_thaw() {
    let (e, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Item {
    width: 400; height: 300
    Row {
        objectName: "around"; width: 100
        Row {
            objectName: "page"; Layout.fillWidth: true
            Item {
                objectName: "inner"; implicitWidth: 30; implicitHeight: 10
                Layout.fillWidth: true
            }
        }
    }
}
"#,
    );
    expect(
        &e,
        root,
        &[("page", "width", 100.0), ("inner", "width", 100.0)],
    );
    let page = find(&e, root, "page");
    e.set_frozen(page, true).unwrap();
    set(&e, root, "around", "width", Value::Real(200.0));
    expect(
        &e,
        root,
        &[("page", "width", 200.0), ("inner", "width", 100.0)],
    );
    e.set_frozen(page, false).unwrap();
    expect(&e, root, &[("inner", "width", 200.0)]);
}

/// features/layouts/implicit-size-binding.feature: the implicit size a box
/// works out leaves a binding the program put on it, which gives the size
/// again when what it reads changes; laid out again, the box keeps that
/// size until its content asks for another.
#[test]
fn a_bound_implicit_size_follows_its_binding_again() {
    let (e, root) = load(
        r#"
import Ljos.Ui
import Ljos.Layout
Item {
  objectName: "root"
  property real wanted: 10
  Row {
    objectName: "row"
    implicitWidth: parent.wanted
    Item { objectName: "cell"; implicitWidth: 30; implicitHeight: 10 }
  }
}
"#,
    );
    // Each read of the cell's width lays the box out again first.
    set(&e, root, "cell", "implicitWidth", Value::Real(40.0));
    let _ = num(&e, root, "cell", "width");
    expect(&e, root, &[("row", "implicitWidth", 40.0)]);
    set(&e, root, "root", "wanted", Value::Real(70.0));
    let _ = num(&e, root, "cell", "width");
    expect(&e, root, &[("row", "implicitWidth", 70.0)]);
    set(&e, root, "cell", "implicitWidth", Value::Real(50.0));
    let _ = num(&e, root, "cell", "width");
    expect(&e, root, &[("row", "implicitWidth", 50.0)]);
    set(&e, root, "root", "wanted", Value::Real(80.0));
    let _ = num(&e, root, "cell", "width");
    expect(&e, root, &[("row", "implicitWidth", 80.0)]);
}
