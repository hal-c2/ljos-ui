//! ListView, GridView and TableView against the scene: what a scenario in
//! `features/views/` cannot see, or cannot count exactly because Qt does
//! not promise it (how many delegates there are, and when they are made).

use crate::common;

use std::cell::RefCell;
use std::rc::Rc;

use common::*;
use ljos_engine::{Atom, Engine, LjosListModel, ModelSignals, ObjectId, QtObject, Value};
use ljos_quick::{
    QuickScene, child_items, update_system_prefs, view_delegate_leaving, view_layout_passes,
};
use ljos_runtime::{Clock, Time, VirtualClock};

/// A scene on `root` whose delegates are all made: frames until nothing
/// is left in the incubator.
fn settled(e: &Engine, root: ObjectId) -> QuickScene {
    let mut s = scene(e, root, 400.0, 400.0);
    settle(&mut s, e, 0);
    s
}

fn settle(s: &mut QuickScene, e: &Engine, from: u64) {
    for i in 0..40 {
        s.frame(e, Time::from_millis(from + i * 16));
    }
}

/// The names of the delegates a view has, in no order.
fn rows(e: &Engine, view: ObjectId) -> Vec<String> {
    let content = get(e, view, "contentItem")
        .as_object()
        .expect("a view has a content item");
    child_items(e, content)
        .into_iter()
        .map(|o| get(e, o, "objectName").to_js_string().to_string())
        .filter(|n| n.starts_with('r'))
        .collect()
}

fn row(e: &Engine, view: ObjectId, name: &str) -> ObjectId {
    let content = get(e, view, "contentItem").as_object().unwrap();
    child_items(e, content)
        .into_iter()
        .find(|o| get(e, *o, "objectName").to_js_string().as_str() == name)
        .unwrap_or_else(|| panic!("no delegate named {name}: {:?}", rows(e, view)))
}

fn warnings(e: &Engine) -> Vec<String> {
    e.take_log().into_iter().map(|l| l.message).collect()
}

const HUNDRED_THOUSAND: &str = r##"import QtQuick
ListView {
  width: 200; height: 300
  model: 100000
  delegate: Item { objectName: "r" + index; width: 200; height: 20 }
}
"##;

#[test]
fn a_list_of_100_000_rows_has_delegates_only_around_what_it_shows() {
    let e = engine();
    let root = load(&e, HUNDRED_THOUSAND);
    let mut s = settled(&e, root);
    assert_eq!(num(&e, root, "count"), 100_000.0);
    assert_eq!(num(&e, root, "contentHeight"), 2_000_000.0);
    // 15 rows are shown and `cacheBuffer` (320) holds 16 more after them;
    // one more starts on the edge of the buffer.
    let at_top = rows(&e, root);
    assert_eq!(at_top.len(), 32, "{at_top:?}");
    assert!(at_top.contains(&"r0".to_string()));

    // The middle: the buffer is on both sides now. The first row is the
    // current one, and `currentItem` stays wherever the view is.
    set(&e, root, "contentY", Value::Real(1_000_000.0));
    settle(&mut s, &e, 1000);
    let middle = rows(&e, root);
    assert_eq!(middle.len(), 48 + 1, "{middle:?}");
    assert!(middle.contains(&"r50000".to_string()));
    assert!(middle.contains(&"r0".to_string()));
    assert!(!middle.contains(&"r1".to_string()));
    assert_eq!(num(&e, row(&e, root, "r50000"), "y"), 1_000_000.0);

    // The end.
    e.invoke_by_name(root, "positionViewAtEnd", &[]).unwrap();
    settle(&mut s, &e, 2000);
    assert_eq!(num(&e, root, "contentY"), 2_000_000.0 - 300.0);
    let end = rows(&e, root);
    assert!(end.len() <= 32 + 1, "{end:?}");
    assert!(end.contains(&"r99999".to_string()));
    assert_eq!(warnings(&e), Vec::<String>::new());
}

#[test]
fn a_grid_of_100_000_cells_has_delegates_only_around_what_it_shows() {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
GridView {
  width: 240; height: 300
  cellWidth: 80; cellHeight: 60
  model: 100000
  delegate: Item { objectName: "r" + index; width: 80; height: 60 }
}
"##,
    );
    let mut s = settled(&e, root);
    assert_eq!(num(&e, root, "count"), 100_000.0);
    // Three in a line: 33 334 lines of 60.
    assert_eq!(num(&e, root, "contentHeight"), 33_334.0 * 60.0);
    let at_top = rows(&e, root).len();
    assert!((15..=40).contains(&at_top), "{at_top}");

    set(&e, root, "contentY", Value::Real(600_000.0));
    settle(&mut s, &e, 1000);
    let middle = rows(&e, root);
    assert!((15..=60).contains(&middle.len()), "{}", middle.len());
    let there = row(&e, root, "r30001");
    assert_eq!(
        (num(&e, there, "x"), num(&e, there, "y")),
        (80.0, 600_000.0)
    );
    assert_eq!(warnings(&e), Vec::<String>::new());
}

#[test]
fn the_rows_outside_what_is_shown_are_made_over_later_frames() {
    let e = engine();
    let root = load(&e, HUNDRED_THOUSAND);
    // Before any frame the view has what it shows, made at once: a view
    // is never blank where it has rows. The rows of the buffer wait for
    // the incubator, which a frame runs inside its budget.
    let at_once = rows(&e, root);
    assert_eq!(at_once.len(), 15, "{at_once:?}");
    let mut s = scene(&e, root, 400.0, 400.0);
    settle(&mut s, &e, 0);
    assert_eq!(rows(&e, root).len(), 32);
}

#[test]
fn the_rows_made_in_one_frame_are_laid_out_together() {
    let e = engine();
    // The incubator's budget is read on the engine's clock. On the wall
    // clock a loaded machine makes fewer rows in a frame and leaves the
    // rest to the next; this one moves only between frames.
    let clock = VirtualClock::new();
    e.set_clock(Rc::new(clock.clone()));
    let root = load(&e, HUNDRED_THOUSAND);
    let mut s = scene(&e, root, 400.0, 400.0);
    let mut t = 0;
    let mut frame = |s: &mut QuickScene| {
        let before = view_layout_passes(&e, root);
        clock.set(Time::from_millis(t));
        s.frame(&e, Time::from_millis(t));
        t += 16;
        view_layout_passes(&e, root) - before
    };
    // The buffer's rows are made by the incubator. Each was laid out
    // twice as it became ready; a frame now lays out what it made once.
    let passes: Vec<u64> = (0..40).map(|_| frame(&mut s)).collect();
    assert_eq!(rows(&e, root).len(), 32);
    assert!(passes.iter().all(|p| *p <= 1), "{passes:?}");
    // Scrolling by five rows a frame makes five rows a frame.
    for i in 1..=20 {
        set(&e, root, "contentY", Value::Real(f64::from(i) * 100.0));
        assert_eq!(frame(&mut s), 1, "frame {i}");
    }
    // Idle: nothing is laid out.
    assert_eq!(frame(&mut s), 0);
}

#[test]
fn rows_prepended_above_what_is_shown_do_not_move_it() {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
ListView {
  width: 200; height: 300
  model: lm
  function fill() { for (var i = 0; i < 200; i++) lm.append({ name: "n" + i }) }
  function prepend() { for (var i = 0; i < 50; i++) lm.insert(0, { name: "p" + i }) }
  ListModel { id: lm }
  delegate: Item {
    required property string name
    objectName: "r" + name; width: 200; height: 20
  }
}
"##,
    );
    e.invoke_by_name(root, "fill", &[]).unwrap();
    let mut s = settled(&e, root);
    set(&e, root, "contentY", Value::Real(1005.0));
    settle(&mut s, &e, 1000);
    let first = row(&e, root, "rn50");
    let seen = |e: &Engine| num(e, first, "y") - num(e, root, "contentY");
    assert_eq!(seen(&e), -5.0);

    e.invoke_by_name(root, "prepend", &[]).unwrap();
    // At once, and after the frames that follow: the row the user was
    // looking at is the same delegate at the same place in the view.
    assert_eq!(seen(&e), -5.0);
    settle(&mut s, &e, 2000);
    assert!(e.is_alive(first));
    assert_eq!(seen(&e), -5.0);
    assert_eq!(num(&e, root, "count"), 250.0);
    assert_eq!(
        e.invoke_by_name(
            root,
            "indexAt",
            &[
                Value::Real(10.0),
                Value::Real(num(&e, root, "contentY") + 10.0)
            ]
        )
        .unwrap(),
        Value::Int(100)
    );
    // None of the 50 rows that arrived above is in the buffer's reach
    // but the ones right before what is shown.
    assert!(!rows(&e, root).contains(&"rp49".to_string()));
    assert_eq!(warnings(&e), Vec::<String>::new());
}

#[test]
fn a_row_keeps_its_length_by_its_key_when_rows_move_under_it() {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
ListView {
  width: 200; height: 300
  cacheBuffer: 0
  model: lm
  function fill() { for (var i = 0; i < 100; i++) lm.append({ name: "n" + i, tall: i % 2 ? 40 : 20 }) }
  function shift() { lm.remove(0, 1) }
  ListModel { id: lm }
  delegate: Item {
    required property string name
    required property int tall
    objectName: "r" + name; width: 200; height: tall
  }
}
"##,
    );
    e.invoke_by_name(root, "fill", &[]).unwrap();
    let mut s = settled(&e, root);
    set(&e, root, "contentY", Value::Real(600.0));
    settle(&mut s, &e, 1000);
    // Far from what was measured the rows are where rows of the average
    // length put them; back at the start they are where they were.
    set(&e, root, "contentY", Value::Real(0.0));
    settle(&mut s, &e, 2000);
    assert_eq!(num(&e, row(&e, root, "rn1"), "y"), 20.0);
    assert_eq!(num(&e, row(&e, root, "rn2"), "y"), 60.0);
    // Row 0 goes: every row has another number and the same length.
    e.invoke_by_name(root, "shift", &[]).unwrap();
    settle(&mut s, &e, 3000);
    let (one, two) = (row(&e, root, "rn1"), row(&e, root, "rn2"));
    assert_eq!(num(&e, one, "height"), 40.0);
    assert_eq!(num(&e, two, "y") - num(&e, one, "y"), 40.0);
    assert_eq!(warnings(&e), Vec::<String>::new());
}

/// Rows of one role, `label`, each with a key that stays with it.
#[derive(Default)]
struct Labels {
    rows: RefCell<Vec<(u64, String)>>,
    signals: RefCell<Option<ModelSignals>>,
}

impl Labels {
    fn signals(&self) -> ModelSignals {
        self.signals.borrow().clone().expect("the model is set")
    }
}

impl LjosListModel for Labels {
    fn row_count(&self) -> usize {
        self.rows.borrow().len()
    }

    fn role_names(&self) -> Vec<Atom> {
        vec![Atom::from("label")]
    }

    fn data(&self, row: usize, role: &str) -> Value {
        match (self.rows.borrow().get(row), role) {
            (Some((_, s)), "label") => Value::from(s.as_str()),
            _ => Value::Undefined,
        }
    }

    fn row_key(&self, row: usize) -> u64 {
        self.rows.borrow()[row].0
    }
}

#[test]
fn a_model_written_in_rust_has_sections_that_follow_its_rows() {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
ListView {
  width: 200; height: 300
  model: null
  section.property: "label"
  section.criteria: ViewSection.FirstCharacter
  section.delegate: Item {
    required property string section
    objectName: "s" + section; width: 200; height: 20
  }
  delegate: Item {
    required property string label
    objectName: "r" + label; width: 200; height: 10
  }
}
"##,
    );
    let labels = Rc::new(Labels::default());
    labels.rows.borrow_mut().extend([
        (0, "apple".into()),
        (1, "avocado".into()),
        (2, "banana".into()),
    ]);
    let holder = e.create_native(QtObject::default(), Some(root)).unwrap();
    let signals = e.set_list_model(holder, labels.clone()).unwrap();
    *labels.signals.borrow_mut() = Some(signals);
    set(&e, root, "model", Value::Object(holder));
    let mut s = settled(&e, root);
    assert_eq!(num(&e, row(&e, root, "sa"), "y"), 0.0);
    assert_eq!(num(&e, row(&e, root, "sb"), "y"), 40.0);

    labels.signals().rows_about_to_be_inserted(&e, 0, 1);
    labels.rows.borrow_mut().insert(0, (3, "zucchini".into()));
    labels.signals().rows_inserted(&e, 0, 1);
    settle(&mut s, &e, 1000);
    assert_eq!(num(&e, row(&e, root, "rapple"), "y"), 50.0);
    assert_eq!(num(&e, row(&e, root, "rbanana"), "y"), 90.0);

    labels.signals().rows_about_to_be_removed(&e, 1, 2);
    labels.rows.borrow_mut().drain(1..3);
    labels.signals().rows_removed(&e, 1, 2);
    settle(&mut s, &e, 2000);
    assert_eq!(num(&e, row(&e, root, "rbanana"), "y"), 50.0);
    assert_eq!(num(&e, root, "contentHeight"), 60.0);
    assert_eq!(warnings(&e), Vec::<String>::new());
}

#[test]
fn a_model_written_in_rust_drives_a_view_with_its_row_signals() {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
ListView {
  width: 200; height: 300
  model: null
  delegate: Item {
    required property string label
    required property int index
    objectName: "r" + label; width: 200; height: 20
  }
}
"##,
    );
    let labels = Rc::new(Labels::default());
    labels
        .rows
        .borrow_mut()
        .extend((0..1000u64).map(|k| (k, format!("{k}"))));
    let holder = e.create_native(QtObject::default(), Some(root)).unwrap();
    let signals = e.set_list_model(holder, labels.clone()).unwrap();
    *labels.signals.borrow_mut() = Some(signals);
    set(&e, root, "model", Value::Object(holder));
    let mut s = settled(&e, root);
    assert_eq!(num(&e, root, "count"), 1000.0);
    assert_eq!(rows(&e, root).len(), 32);
    assert_eq!(num(&e, row(&e, root, "r3"), "y"), 60.0);

    // rowsInserted.
    labels.signals().rows_about_to_be_inserted(&e, 1, 1);
    labels.rows.borrow_mut().insert(1, (5000, "new".into()));
    labels.signals().rows_inserted(&e, 1, 1);
    settle(&mut s, &e, 1000);
    assert_eq!(num(&e, root, "count"), 1001.0);
    assert_eq!(num(&e, row(&e, root, "rnew"), "y"), 20.0);
    assert_eq!(num(&e, row(&e, root, "r3"), "y"), 80.0);
    assert_eq!(num(&e, row(&e, root, "r3"), "index"), 4.0);

    // dataChanged.
    labels.rows.borrow_mut()[1].1 = "renamed".into();
    labels.signals().data_changed(&e, 1, 1, &["label"]);
    assert_eq!(num(&e, row(&e, root, "rrenamed"), "y"), 20.0);

    // rowsMoved: the first row goes after the third.
    let moved = labels.rows.borrow_mut().remove(0);
    labels.rows.borrow_mut().insert(2, moved);
    labels.signals().rows_moved(&e, 0, 2, 1);
    settle(&mut s, &e, 2000);
    assert_eq!(num(&e, row(&e, root, "rrenamed"), "y"), 0.0);
    assert_eq!(num(&e, row(&e, root, "r0"), "y"), 40.0);

    // rowsRemoved.
    labels.signals().rows_about_to_be_removed(&e, 0, 2);
    labels.rows.borrow_mut().drain(0..2);
    labels.signals().rows_removed(&e, 0, 2);
    settle(&mut s, &e, 3000);
    assert_eq!(num(&e, root, "count"), 999.0);
    assert_eq!(num(&e, row(&e, root, "r0"), "y"), 0.0);
    assert!(!rows(&e, root).contains(&"rrenamed".to_string()));

    // modelReset.
    labels.rows.borrow_mut().truncate(3);
    labels.signals().model_reset(&e);
    settle(&mut s, &e, 4000);
    assert_eq!(num(&e, root, "count"), 3.0);
    assert_eq!(rows(&e, root).len(), 3);
    assert_eq!(num(&e, root, "contentHeight"), 60.0);
    assert_eq!(warnings(&e), Vec::<String>::new());
}

/// A view of `count` rows of a model written in Rust, whose signals come
/// outside any batch. A delegate counts itself in `made`, and is as long
/// as its `index` says, which a row before it changes.
fn driven(e: &Engine, view: &str, more: &str, count: u64) -> (ObjectId, Rc<Labels>, QuickScene) {
    let root = load(
        e,
        &format!(
            r#"import QtQuick
{view} {{
  id: root
  property int made: 0
  width: 200; height: 200
  model: null
  {more}
  delegate: Item {{
    required property string label
    required property int index
    width: 10 + index; height: 10 + index
    implicitWidth: 10 + index; implicitHeight: 10 + index
    Component.onCompleted: root.made++
  }}
}}
"#
        ),
    );
    let labels = Rc::new(Labels::default());
    let rows = (0..count).map(|k| (k, format!("{k}")));
    labels.rows.borrow_mut().extend(rows);
    let holder = e.create_native(QtObject::default(), Some(root)).unwrap();
    let signals = e.set_list_model(holder, labels.clone()).unwrap();
    *labels.signals.borrow_mut() = Some(signals);
    set(e, root, "model", Value::Object(holder));
    let s = settled(e, root);
    (root, labels, s)
}

const PATH: &str = "path: Path { PathLine { x: 90 } }";

/// How many delegates `view` makes for a row that came and went before it
/// laid out, where the other rows change length meanwhile.
fn made_for_a_passing_row(view: &str, more: &str) -> f64 {
    let e = engine();
    let (root, labels, mut s) = driven(&e, view, more, 2);
    assert_eq!(num(&e, root, "made"), 2.0, "{view}");
    set(&e, root, "made", Value::Int(0));
    labels.rows.borrow_mut().insert(0, (9, "new".into()));
    labels.signals().rows_inserted(&e, 0, 1);
    labels.rows.borrow_mut().remove(0);
    labels.signals().rows_removed(&e, 0, 1);
    settle(&mut s, &e, 2000);
    num(&e, root, "made")
}

#[test]
fn a_path_or_table_makes_nothing_for_a_row_that_passes() {
    assert_eq!(made_for_a_passing_row("PathView", PATH), 0.0);
    assert_eq!(made_for_a_passing_row("TableView", ""), 0.0);
}

/// The current row goes with the one before it, and a handler of the new
/// `currentIndex` has the view laid out at once.
#[test]
fn a_path_view_keeps_the_current_item_a_handler_gave_it_as_the_old_one_goes() {
    let e = engine();
    let more = format!(
        "{PATH}
         property bool armed: false; highlightMoveDuration: 0
         onCurrentIndexChanged: if (armed) positionViewAtIndex(0, PathView.Beginning)"
    );
    let (root, labels, mut s) = driven(&e, "PathView", &more, 4);
    let label = || {
        let item = get(&e, root, "currentItem").as_object();
        item.map(|o| get(&e, o, "label").to_js_string().to_string())
    };
    set(&e, root, "currentIndex", Value::Int(1));
    settle(&mut s, &e, 1000);
    assert_eq!(label().as_deref(), Some("1"));
    set(&e, root, "armed", Value::Bool(true));
    labels.rows.borrow_mut().drain(0..2);
    labels.signals().rows_removed(&e, 0, 2);
    assert_eq!(num(&e, root, "currentIndex"), 0.0);
    assert_eq!(label().as_deref(), Some("2"));
    settle(&mut s, &e, 2000);
    assert_eq!(label().as_deref(), Some("2"));
}

#[test]
fn a_screen_reader_keeps_twenty_more_rows_on_each_side() {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
ListView {
  width: 200; height: 300
  cacheBuffer: 0
  model: 100000
  delegate: Item { objectName: "r" + index; width: 200; height: 20 }
}
"##,
    );
    let mut s = settled(&e, root);
    set(&e, root, "contentY", Value::Real(10_000.0));
    settle(&mut s, &e, 1000);
    let plain = rows(&e, root).len();
    assert!((15..=17).contains(&plain), "{plain}");
    update_system_prefs(&e, |p| p.screen_reader_active = true);
    settle(&mut s, &e, 2000);
    let listening = rows(&e, root).len();
    assert!(
        (plain + 40..=plain + 42).contains(&listening),
        "{plain} then {listening}"
    );
    update_system_prefs(&e, |p| p.screen_reader_active = false);
    settle(&mut s, &e, 3000);
    assert_eq!(rows(&e, root).len(), plain);
}

#[test]
fn a_delegate_model_filtered_on_a_group_shows_only_its_members() {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
import QtQml.Models
Item {
  width: 200; height: 300
  function pick() { dm.items.addGroups(1, 1, ["selected"]); dm.items.addGroups(3, 1, ["selected"]) }
  function filter() { dm.filterOnGroup = "selected" }
  ListModel { id: lm
    ListElement { name: "a" } ListElement { name: "b" } ListElement { name: "c" } ListElement { name: "d" } }
  DelegateModel {
    id: dm; objectName: "dm"; model: lm
    groups: [DelegateModelGroup { id: sel; objectName: "sel"; name: "selected" }]
    delegate: Item {
      required property string name
      objectName: "r" + name; width: 200; height: 20
      property var grp: DelegateModel.groups
    }
  }
  ListView { objectName: "list"; anchors.fill: parent; model: dm }
}
"##,
    );
    let mut s = settled(&e, root);
    let (list, dm, sel) = (
        find(&e, root, "list"),
        find(&e, root, "dm"),
        find(&e, root, "sel"),
    );
    assert_eq!(num(&e, list, "count"), 4.0);
    assert_eq!(
        num(&e, get(&e, dm, "items").as_object().unwrap(), "count"),
        4.0
    );
    assert_eq!(
        num(
            &e,
            get(&e, dm, "persistedItems").as_object().unwrap(),
            "count"
        ),
        0.0
    );
    e.invoke_by_name(root, "pick", &[]).unwrap();
    settle(&mut s, &e, 1000);
    assert_eq!(num(&e, sel, "count"), 2.0);
    let grp = match get(&e, row(&e, list, "rb"), "grp") {
        Value::List(items) => items
            .iter()
            .map(|v| v.to_js_string().to_string())
            .collect::<Vec<_>>(),
        v @ Value::Js(_) => {
            let n = e
                .js_member(&v, "length")
                .map_or(0, |l| l.to_number() as usize);
            (0..n)
                .filter_map(|i| e.js_member(&v, &i.to_string()))
                .map(|v| v.to_js_string().to_string())
                .collect()
        }
        v => panic!("grp is {v:?}"),
    };
    assert_eq!(grp, ["items", "selected"]);
    e.invoke_by_name(root, "filter", &[]).unwrap();
    settle(&mut s, &e, 2000);
    assert_eq!(num(&e, list, "count"), 2.0);
    assert_eq!(num(&e, list, "contentHeight"), 40.0);
    assert_eq!(num(&e, row(&e, list, "rb"), "y"), 0.0);
    assert_eq!(num(&e, row(&e, list, "rd"), "y"), 20.0);
    assert!(!rows(&e, list).contains(&"ra".to_string()));
    assert_eq!(warnings(&e), Vec::<String>::new());
}

#[test]
fn a_move_transition_moves_rows_and_then_the_view_is_idle() {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
ListView {
  width: 200; height: 300
  model: lm
  function shift() { lm.move(0, 2, 1) }
  ListModel { id: lm
    ListElement { name: "a" } ListElement { name: "b" } ListElement { name: "c" } }
  move: Transition { NumberAnimation { properties: "x,y"; duration: 160 } }
  displaced: Transition { NumberAnimation { properties: "x,y"; duration: 160 } }
  delegate: Item {
    required property string name
    objectName: "r" + name; width: 200; height: 20
  }
}
"##,
    );
    let mut s = settled(&e, root);
    let a = row(&e, root, "ra");
    e.invoke_by_name(root, "shift", &[]).unwrap();
    // Part of the way there: the moved row is between where it was and
    // its new place, and the view asks for frames until it is there.
    for i in 0..4 {
        s.frame(&e, Time::from_millis(1000 + i * 16));
    }
    let y = num(&e, a, "y");
    assert!((2.0..38.0).contains(&y), "{y}");
    settle(&mut s, &e, 1100);
    assert_eq!(num(&e, a, "y"), 40.0);
    let out = s.frame(&e, Time::from_millis(5000));
    assert_eq!(out.next_wake, None);
    assert!(!out.changed);
    assert_eq!(warnings(&e), Vec::<String>::new());
}

/// Of the rows that leave in one change, each that is shown out stays for its
/// transition; the others go at the layout, and are told as leaving. Which it
/// is, is up to the transition the layout finds: a script can turn it on or
/// off, or take it away, once the rows have left.
#[test]
fn of_rows_that_leave_together_those_shown_out_are_not_leaving() {
    // The view shows the first two alone, and the rest have nobody to be
    // shown out to.
    let out = [false, false, true];
    for (enabled, duration, after, leaving) in [
        (true, 200, "", out),
        (false, 200, "", [true; 3]),
        // Over there and then, it keeps no row.
        (true, 0, "", [true; 3]),
        (true, 200, "exit.enabled = false", [true; 3]),
        (true, 200, "remove = null", [true; 3]),
        (true, 200, "fade.duration = 0", [true; 3]),
        (false, 200, "exit.enabled = true", out),
    ] {
        let e = engine();
        let qml = r##"import QtQuick
ListView {
  width: 200; height: 40
  model: lm
  function drop() { lm.remove(0, 3); AFTER }
  ListModel { id: lm
    ListElement { name: "a" } ListElement { name: "b" }
    ListElement { name: "c" } ListElement { name: "d" } }
  remove: Transition {
    id: exit
    enabled: ENABLED
    NumberAnimation { id: fade; property: "opacity"; to: 0; duration: DURATION }
  }
  delegate: Item {
    required property string name
    objectName: "r" + name; width: 200; height: 20
  }
}
"##;
        let case = format!("enabled: {enabled}, duration: {duration}, then {after:?}");
        let qml = (qml.replace("ENABLED", &enabled.to_string()))
            .replace("DURATION", &duration.to_string())
            .replace("AFTER", after);
        let root = load(&e, &qml);
        let mut s = settled(&e, root);
        let gone = ["ra", "rb", "rc"].map(|n| row(&e, root, n));
        e.invoke_by_name(root, "drop", &[]).unwrap();
        assert_eq!(gone.map(|o| e.is_alive(o)), [true; 3], "{case}");
        let told = gone.map(|o| view_delegate_leaving(&e, o));
        assert_eq!(told, leaving, "{case}");
        for i in 0..4 {
            s.frame(&e, Time::from_millis(1000 + i * 16));
        }
        // What was told as leaving has left, and nothing else.
        assert_eq!(gone.map(|o| !e.is_alive(o)), leaving, "{case}");
        settle(&mut s, &e, 1100);
        assert_eq!(gone.map(|o| e.is_alive(o)), [false; 3], "{case}");
        assert_eq!(rows(&e, root), ["rd"], "{case}");
        assert_eq!(warnings(&e), Vec::<String>::new(), "{case}");
    }
}

#[test]
fn a_view_that_is_idle_asks_for_no_frame() {
    let e = engine();
    let root = load(&e, HUNDRED_THOUSAND);
    let mut s = settled(&e, root);
    // Nothing polls (0 % CPU when idle): with every delegate made and
    // nothing moving, a frame leaves nothing to come back for.
    let out = s.frame(&e, Time::from_millis(5000));
    assert_eq!(out.next_wake, None);
    assert!(!out.changed);
}

/// A new view whose rows get their length from text laid out at polish
/// time: before the first row is measured, every row it could fit at 1
/// each was made and dropped again.
#[test]
fn a_new_view_of_text_rows_makes_only_what_it_shows() {
    let e = engine();
    let root = load(
        &e,
        r#"import QtQuick
Item {
  id: root
  width: 200; height: 300
  property int created: 0
  property int destroyed: 0
  readonly property int live: created - destroyed
  property bool grown: false
  ListView {
    anchors.fill: parent
    model: 1000
    delegate: Column {
      required property int index
      width: 200
      Text { text: "Row " + parent.index; font.pixelSize: 20 }
      Rectangle { width: 10; height: root.grown ? 60 : 0 }
      Component.onCompleted: root.created++
      Component.onDestruction: root.destroyed++
    }
  }
}"#,
    );
    let mut s = scene(&e, root, 200.0, 300.0);
    settle(&mut s, &e, 0);
    // Qt: 27 (rows of 23 and the cache). 66 before.
    let created = num(&e, root, "created");
    assert!((20.0..=34.0).contains(&created), "created {created}");
    assert_eq!(num(&e, root, "live"), created);
    set(&e, root, "grown", Value::Bool(true));
    settle(&mut s, &e, 1000);
    // Qt: 8.
    let live = num(&e, root, "live");
    assert!((5.0..=12.0).contains(&live), "live {live}");
}

/// A new view whose rows are a text over a block of fixed height: the
/// first row's length is not the block's alone, which a column has before
/// its text is laid out. Rows made at that length were dropped again once
/// they had their own.
#[test]
fn a_new_view_makes_no_row_it_lets_go_when_its_rows_are_text_over_a_block() {
    let e = engine();
    let root = load(
        &e,
        r#"import QtQuick
Item {
  id: root
  width: 400; height: 300
  property int created: 0
  property int destroyed: 0
  ListView {
    anchors.fill: parent
    model: 40
    delegate: Column {
      required property int index
      width: 400
      Text { text: "Row " + parent.index; font.pixelSize: 40 }
      Rectangle { width: 10; height: 50 }
      Component.onCompleted: root.created++
      Component.onDestruction: root.destroyed++
    }
  }
}"#,
    );
    let mut s = scene(&e, root, 400.0, 300.0);
    settle(&mut s, &e, 0);
    // Qt: 7 made (rows of 95, the view and its cache of 320) and none let go.
    let created = num(&e, root, "created");
    assert!((6.0..=8.0).contains(&created), "created {created}");
    assert_eq!(num(&e, root, "destroyed"), 0.0);
}

/// A first row shorter than the rest does not stand for them: each row is
/// laid out before the view decides whether another fits, as on Qt, and
/// in the frame the view first shows.
#[test]
fn a_view_measures_each_row_before_it_makes_the_next() {
    let e = engine();
    let root = load(
        &e,
        r#"import QtQuick
Item {
  id: root
  width: 400; height: 300
  property int created: 0
  property int destroyed: 0
  ListView {
    anchors.fill: parent
    cacheBuffer: 200
    model: 40
    delegate: Column {
      required property int index
      objectName: "r" + index
      width: 400
      Text {
        text: parent.index === 0 ? "first" : "a\nb\nc\nd"
        lineHeightMode: Text.FixedHeight; lineHeight: 25
      }
      Component.onCompleted: root.created++
      Component.onDestruction: root.destroyed++
    }
  }
}"#,
    );
    let mut s = scene(&e, root, 400.0, 300.0);
    s.frame(&e, Time::ZERO);
    // Rows of 25 and 100: 0 to 3 are shown, 4 and 5 start in the cache.
    let r3 = find(&e, root, "r3");
    assert_eq!(num(&e, r3, "y"), 225.0);
    settle(&mut s, &e, 16);
    assert_eq!(num(&e, root, "created"), 6.0);
    assert_eq!(num(&e, root, "destroyed"), 0.0);
    let r5 = find(&e, root, "r5");
    assert_eq!(num(&e, r5, "y"), 425.0);
}

/// Rows that stay 0 long after their polish: the view does not wait on
/// them for good.
#[test]
fn a_view_of_rows_of_no_length_still_fills() {
    let e = engine();
    let root = load(
        &e,
        r#"import QtQuick
Item {
  id: root
  width: 200; height: 300
  property int created: 0
  ListView {
    anchors.fill: parent
    model: 1000
    delegate: Column {
      width: 200
      Component.onCompleted: root.created++
    }
  }
}"#,
    );
    let mut s = scene(&e, root, 200.0, 300.0);
    settle(&mut s, &e, 0);
    assert!(num(&e, root, "created") > 30.0);
}

#[test]
fn a_row_appended_and_shown_at_the_end_is_laid_out_once_each_way() {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
ListView {
  width: 200; height: 100
  model: ListModel { id: m }
  delegate: Item { objectName: "r" + index; width: 200; height: 20 }
  function add() { m.append({ v: 1 }); positionViewAtEnd() }
}
"##,
    );
    let mut s = settled(&e, root);
    for _ in 0..12 {
        e.invoke_by_name(root, "add", &[]).unwrap();
    }
    settle(&mut s, &e, 1000);
    let before = view_layout_passes(&e, root);
    e.invoke_by_name(root, "add", &[]).unwrap();
    // The model's change waits for the polish; going to the end lays the
    // rows out first, which measures the new row, and once more where
    // the view goes. The view stays there, and no pass follows.
    assert_eq!(view_layout_passes(&e, root) - before, 2);
    assert_eq!(num(&e, root, "contentY"), 13.0 * 20.0 - 100.0);
    assert_eq!(warnings(&e), Vec::<String>::new());
}

#[test]
fn a_table_view_forced_in_a_batch_lays_its_cells_out_once() {
    let e = engine();
    let root = load(
        &e,
        r#"import QtQuick
TableView {
  width: 200; height: 200
  model: 4
  delegate: Item { implicitWidth: 100; implicitHeight: 20 }
}
"#,
    );
    let _s = settled(&e, root);
    let force = |model: Option<i32>| {
        let before = view_layout_passes(&e, root);
        e.batch(|| {
            if let Some(n) = model {
                set(&e, root, "model", Value::Int(n));
            }
            e.invoke_by_name(root, "forceLayout", &[]).unwrap();
        });
        view_layout_passes(&e, root) - before
    };
    // The pass the batch's end runs is the one asked for: one laid out
    // at once as well would be the same pass twice.
    assert_eq!(force(None), 1);
    assert_eq!(force(Some(6)), 1);
    assert_eq!(num(&e, root, "rows"), 6.0);
    assert_eq!(num(&e, root, "contentHeight"), 120.0);
    // Outside a batch the effect asked runs at once, and is the pass.
    let before = view_layout_passes(&e, root);
    e.invoke_by_name(root, "forceLayout", &[]).unwrap();
    assert_eq!(view_layout_passes(&e, root) - before, 1);
    assert_eq!(warnings(&e), Vec::<String>::new());
}

/// A table whose `rowHeightProvider` hides rows and counts its calls.
fn hiding(e: &Engine, more: &str) -> ObjectId {
    let source = format!(
        r#"import QtQuick
TableView {{
  width: 200; height: 200
  property var seen: ({{ calls: 0 }})
  function calls() {{ return seen.calls }}
  function shows(row) {{ return itemAtCell(0, row) !== null }}
  delegate: Item {{ implicitWidth: 100; implicitHeight: 20 }}
  {more}
}}
"#
    );
    load(e, &source)
}

/// How often the view lays its cells out during `what`, and how often it
/// asks its `rowHeightProvider`.
fn passes_and_calls(e: &Engine, view: ObjectId, what: impl FnOnce()) -> (u64, u64) {
    let calls = || {
        let n = e.invoke_by_name(view, "calls", &[]).unwrap();
        n.to_number() as u64
    };
    let before = (view_layout_passes(e, view), calls());
    what();
    (view_layout_passes(e, view) - before.0, calls() - before.1)
}

fn shows(e: &Engine, view: ObjectId, row: i32) -> bool {
    e.invoke_by_name(view, "shows", &[Value::Int(row)]).unwrap() == Value::Bool(true)
}

/// The engine's turns, one a frame, on a clock that moves only there: what
/// asks for the next turn has it in the next frame.
struct Turns(VirtualClock);

impl Turns {
    fn new(e: &Engine) -> Self {
        let clock = VirtualClock::new();
        e.set_clock(Rc::new(clock.clone()));
        Self(clock)
    }

    fn run(&self, e: &Engine, s: &mut QuickScene, turns: usize) {
        for _ in 0..turns {
            self.0.advance_ms(16);
            s.frame(e, self.0.now());
        }
    }
}

/// What a pass asks at most: the hidden rows of one pass, and a few calls
/// for those in sight.
const ASKED_IN_A_PASS: u64 = 1024 + 40;

#[test]
fn a_table_view_asks_a_bounded_number_of_hidden_rows_in_a_pass() {
    let e = engine();
    let turns = Turns::new(&e);
    let root = hiding(
        &e,
        "model: 5010; rowHeightProvider: r => { seen.calls++; return r < 5000 ? 0 : 50 }",
    );
    let mut s = scene(&e, root, 400.0, 400.0);
    let calls = || e.invoke_by_name(root, "calls", &[]).unwrap().to_number() as u64;
    let passes = view_layout_passes(&e, root);
    assert!(
        calls() <= passes * ASKED_IN_A_PASS,
        "{} in {passes}",
        calls()
    );
    // Each turn goes on where the one before stopped, so the row behind
    // all of them is found, and no row is asked twice for it.
    for _ in 0..10 {
        let (passes, calls) = passes_and_calls(&e, root, || turns.run(&e, &mut s, 1));
        assert!(calls <= passes * ASKED_IN_A_PASS, "{calls} in {passes}");
    }
    assert_eq!(num(&e, root, "topRow"), 5000.0);
    assert!(shows(&e, root, 5000));
    assert_eq!(num(&e, root, "contentHeight"), 500.0);
    assert!((5000..5200).contains(&calls()), "{} in all", calls());
    // Then the view rests.
    assert_eq!(
        passes_and_calls(&e, root, || turns.run(&e, &mut s, 1)),
        (0, 0)
    );

    // A pass for another reason asks no hidden row again.
    let (passes, calls) = passes_and_calls(&e, root, || set(&e, root, "height", Value::Int(150)));
    assert!(passes >= 1);
    assert!(calls <= passes * 40, "{calls} in {passes}");

    // One that is asked for asks them, as many in a pass, and what is in
    // sight stays there meanwhile.
    let (passes, calls) = passes_and_calls(&e, root, || {
        e.invoke_by_name(root, "forceLayout", &[]).unwrap();
    });
    assert!(calls >= 1024, "{calls}");
    assert!(calls <= passes * ASKED_IN_A_PASS, "{calls} in {passes}");
    assert_eq!(num(&e, root, "topRow"), 5000.0);
    assert!(shows(&e, root, 5000));
    turns.run(&e, &mut s, 10);
    assert_eq!(
        passes_and_calls(&e, root, || turns.run(&e, &mut s, 1)),
        (0, 0)
    );
    assert_eq!(warnings(&e), Vec::<String>::new());
}

#[test]
fn a_table_view_whose_rows_are_all_hidden_rests_once_it_asked_them() {
    let e = engine();
    let turns = Turns::new(&e);
    let root = hiding(
        &e,
        "model: 5000; rowHeightProvider: r => { seen.calls++; return 0 }
  property var other: r => r < 4990 ? 0 : 20",
    );
    let mut s = scene(&e, root, 400.0, 400.0);
    turns.run(&e, &mut s, 10);
    let calls = e.invoke_by_name(root, "calls", &[]).unwrap().to_number();
    assert_eq!(calls, 5000.0);
    assert_eq!(num(&e, root, "topRow"), -1.0);
    assert_eq!(num(&e, root, "contentHeight"), 50.0);
    let rest = passes_and_calls(&e, root, || turns.run(&e, &mut s, 10));
    assert_eq!(rest, (0, 0));

    // Another provider is asked too.
    set(&e, root, "rowHeightProvider", get(&e, root, "other"));
    turns.run(&e, &mut s, 10);
    assert_eq!(num(&e, root, "topRow"), 4990.0);
    assert_eq!(warnings(&e), Vec::<String>::new());
}

#[test]
fn a_table_view_stays_where_it_is_while_it_asks_its_hidden_rows_again() {
    let e = engine();
    let turns = Turns::new(&e);
    let root = hiding(
        &e,
        "property ListModel rows: ListModel {}
  rowHeightProvider: r => { seen.calls++; return r < 1500 ? 0 : 50 }
  function more() { rows.append({ a: -1 }) }
  Component.onCompleted: {
    for (let i = 0; i < 1600; ++i) rows.append({ a: i });
    model = rows
  }",
    );
    let mut s = scene(&e, root, 400.0, 400.0);
    turns.run(&e, &mut s, 10);
    set(&e, root, "contentY", Value::Real(500.0));
    turns.run(&e, &mut s, 10);
    let at = |e: &Engine| (num(e, root, "contentY"), num(e, root, "topRow"));
    assert_eq!(at(&e), (500.0, 1510.0));
    let shown = child_items(&e, get(&e, root, "contentItem").as_object().unwrap());
    // Every height is asked for anew, and the first pass does not get to
    // the rows in sight.
    e.invoke_by_name(root, "more", &[]).unwrap();
    turns.run(&e, &mut s, 1);
    assert_eq!(num(&e, root, "contentY"), 500.0);
    assert!(shown.iter().all(|o| e.is_alive(*o)));
    turns.run(&e, &mut s, 10);
    assert_eq!(at(&e), (500.0, 1510.0));
    assert_eq!(num(&e, root, "contentHeight"), 101.0 * 50.0);
    assert_eq!(warnings(&e), Vec::<String>::new());
}

#[test]
fn a_table_view_asks_a_bounded_number_of_columns_in_a_pass_and_each_once() {
    let e = engine();
    let turns = Turns::new(&e);
    let root = load(
        &e,
        &format!(
            r#"import QtQuick
import Qt.labs.qmlmodels
TableView {{
  width: 200; height: 100
  property var seen: ({{ calls: 0 }})
  function calls() {{ return seen.calls }}
  function shows(column) {{ return itemAtCell(column, 0) !== null }}
  columnWidthProvider: c => {{ seen.calls++; return c < 2500 ? 0 : 50 }}
  delegate: Item {{ implicitWidth: 50; implicitHeight: 20 }}
  model: TableModel {{ rows: [{{ a: 1 }}]; {} }}
}}
"#,
            "TableModelColumn { display: \"a\" } ".repeat(3000)
        ),
    );
    let mut s = scene(&e, root, 400.0, 400.0);
    let calls = || e.invoke_by_name(root, "calls", &[]).unwrap().to_number() as u64;
    let passes = view_layout_passes(&e, root);
    assert!(
        calls() <= passes * ASKED_IN_A_PASS,
        "{} in {passes}",
        calls()
    );
    // Each turn goes on where the one before stopped, so the column behind
    // the hidden ones is found, and no column is asked twice for it.
    for _ in 0..10 {
        let (passes, calls) = passes_and_calls(&e, root, || turns.run(&e, &mut s, 1));
        assert!(calls <= passes * ASKED_IN_A_PASS, "{calls} in {passes}");
    }
    assert_eq!(num(&e, root, "leftColumn"), 2500.0);
    assert_eq!(num(&e, root, "rightColumn"), 2503.0);
    assert!(shows(&e, root, 2500));
    assert!((2504..2520).contains(&calls()), "{} in all", calls());

    // A move within the columns in sight asks none, one that brings a
    // column into sight asks that one: before it has cells and after.
    let rest = passes_and_calls(&e, root, || turns.run(&e, &mut s, 1));
    assert_eq!(rest, (0, 0));
    let mut moved = |x: f64| {
        let (_, calls) = passes_and_calls(&e, root, || {
            set(&e, root, "contentX", Value::Real(x));
            turns.run(&e, &mut s, 2);
        });
        calls
    };
    assert_eq!(moved(5.0), 2);
    assert_eq!(moved(10.0), 0);
    assert_eq!(moved(60.0), 2);
    assert_eq!(moved(0.0), 0);
    assert_eq!(warnings(&e), Vec::<String>::new());
}

#[test]
fn a_table_view_forced_again_while_it_takes_a_model_lays_out_the_new_cells() {
    // Taking the model closes the editor, whose onDestruction forces a
    // layout of the cells there still are: the layout forced after the
    // model was given is of the cells that come after. It is forced where
    // the model is given, in the handler of the model's change, and in
    // the handler of what the model is bound to, which runs in the flush
    // before the view has the model.
    for (way, forced) in ["swap", "onModelChanged", "onUseMoreChanged"]
        .into_iter()
        .enumerate()
    {
        let e = engine();
        let root = load(
            &e,
            r#"import QtQuick
import QtQml.Models
import Qt.labs.qmlmodels
TableView {
  id: tv
  width: 200; height: 400
  property int way: 0
  property bool useMore: false
  property bool editing: false
  property real seen: -1
  selectionModel: ItemSelectionModel {}
  property var few: TableModel { rows: [{ a: "0" }, { a: "1" }]; TableModelColumn { display: "a" } }
  property var more: TableModel {
    rows: [{ a: "0" }, { a: "1" }, { a: "2" }, { a: "3" }, { a: "4" }, { a: "5" }]
    TableModelColumn { display: "a" }
  }
  model: useMore ? more : few
  delegate: Rectangle {
    required property string display
    implicitWidth: 100; implicitHeight: 20
    TableView.editDelegate: Item {
      Component.onCompleted: tv.editing = true
      Component.onDestruction: { tv.editing = false; tv.forceLayout() }
    }
  }
  function force() { forceLayout(); seen = contentHeight }
  function open() { edit(few.index(0, 0)) }
  function swap() { useMore = true; if (way === 0) force() }
  onModelChanged: if (way === 1) force()
  onUseMoreChanged: if (way === 2) force()
}
"#,
        );
        let _s = settled(&e, root);
        set(&e, root, "way", Value::Int(way as i32));
        e.invoke_by_name(root, "open", &[]).unwrap();
        assert_eq!(get(&e, root, "editing"), Value::Bool(true), "{forced}");
        e.invoke_by_name(root, "swap", &[]).unwrap();
        assert_eq!(get(&e, root, "editing"), Value::Bool(false), "{forced}");
        assert_eq!(num(&e, root, "seen"), 120.0, "forced in {forced}");
        assert_eq!(warnings(&e), Vec::<String>::new(), "{forced}");
    }
}

#[test]
fn going_where_the_view_already_is_lays_no_rows_out() {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
ListView {
  width: 200; height: 100
  model: ListModel { id: m }
  delegate: Item { objectName: "r" + index; width: 200; height: 20 }
  function add() { m.append({ v: 1 }); positionViewAtEnd() }
}
"##,
    );
    let mut s = settled(&e, root);
    let passes = |e: &Engine, f: &str| {
        let before = view_layout_passes(e, root);
        e.invoke_by_name(root, f, &[]).unwrap();
        view_layout_passes(e, root) - before
    };
    e.invoke_by_name(root, "add", &[]).unwrap();
    // Rows that do not fill the view: the end is where the view is. Going
    // to the end lays the new row out, once, and the view stays. Going
    // there again lays nothing out: the rows are laid out there already.
    let adds: Vec<u64> = (0..3).map(|_| passes(&e, "add")).collect();
    let end = passes(&e, "positionViewAtEnd");
    assert_eq!((adds, end), (vec![1; 3], 0));
    assert_eq!(rows(&e, root).len(), 4);
    // Rows that fill it, with the view at the end already.
    for _ in 0..8 {
        e.invoke_by_name(root, "add", &[]).unwrap();
    }
    settle(&mut s, &e, 1000);
    assert_eq!(num(&e, root, "contentY"), 12.0 * 20.0 - 100.0);
    assert_eq!(passes(&e, "positionViewAtEnd"), 0);
    assert_eq!(num(&e, root, "contentY"), 12.0 * 20.0 - 100.0);
    assert_eq!(warnings(&e), Vec::<String>::new());
}

/// A scroll that keeps the same rows in the window around what is shown
/// lays nothing out: the rows are where they were. One that brings a row
/// in lays them out.
#[test]
fn a_scroll_inside_the_cache_buffer_lays_no_rows_out() {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
ListView {
  id: v
  width: 200; height: 100
  cacheBuffer: 1000
  model: 30
  property int created: 0
  delegate: Item { width: 200; height: 20; Component.onCompleted: v.created++ }
}
"##,
    );
    let mut s = settled(&e, root);
    let created = num(&e, root, "created");
    assert_eq!(created, 30.0);
    let before = view_layout_passes(&e, root);
    for (i, y) in [50.0, 120.0, 400.0, 0.0].into_iter().enumerate() {
        e.write_by_name(root, "contentY", Value::Real(y)).unwrap();
        settle(&mut s, &e, 1000 + i as u64 * 1000);
        assert_eq!(num(&e, root, "contentY"), y);
        let at = e
            .invoke_by_name(root, "indexAt", &[Value::Real(10.0), Value::Real(y + 30.0)])
            .unwrap();
        assert_eq!(at.to_number(), ((y + 30.0) / 20.0).floor());
    }
    assert_eq!(view_layout_passes(&e, root), before);
    assert_eq!(num(&e, root, "created"), created);

    // A row outside the buffer: the rows are laid out.
    e.write_by_name(root, "cacheBuffer", Value::Int(0)).unwrap();
    settle(&mut s, &e, 9000);
    let before = view_layout_passes(&e, root);
    e.write_by_name(root, "contentY", Value::Real(300.0))
        .unwrap();
    settle(&mut s, &e, 10_000);
    assert!(view_layout_passes(&e, root) > before);
    let at = e
        .invoke_by_name(root, "indexAt", &[Value::Real(10.0), Value::Real(330.0)])
        .unwrap();
    assert_eq!(at.to_number(), 16.0);
    assert_eq!(warnings(&e), Vec::<String>::new());
}

/// A GridView scrolled inside its cache buffer keeps its cells too, the
/// last line short of a whole one included.
#[test]
fn a_grid_scrolled_inside_the_cache_buffer_lays_no_cells_out() {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
GridView {
  id: v
  width: 200; height: 100
  cellWidth: 50; cellHeight: 20
  cacheBuffer: 1000
  model: 58
  property int created: 0
  delegate: Item { width: 50; height: 20; Component.onCompleted: v.created++ }
}
"##,
    );
    let mut s = settled(&e, root);
    assert_eq!(num(&e, root, "created"), 58.0);
    let before = view_layout_passes(&e, root);
    for (i, y) in [50.0, 120.0, 190.0, 0.0].into_iter().enumerate() {
        e.write_by_name(root, "contentY", Value::Real(y)).unwrap();
        settle(&mut s, &e, 1000 + i as u64 * 1000);
        assert_eq!(num(&e, root, "contentY"), y);
        let at = e
            .invoke_by_name(root, "indexAt", &[Value::Real(60.0), Value::Real(y + 30.0)])
            .unwrap();
        assert_eq!(at.to_number(), ((y + 30.0) / 20.0).floor() * 4.0 + 1.0);
    }
    assert_eq!(view_layout_passes(&e, root), before);
    assert_eq!(num(&e, root, "created"), 58.0);

    // Cells outside the buffer: they are laid out.
    e.write_by_name(root, "cacheBuffer", Value::Int(0)).unwrap();
    settle(&mut s, &e, 9000);
    let before = view_layout_passes(&e, root);
    e.write_by_name(root, "contentY", Value::Real(200.0))
        .unwrap();
    settle(&mut s, &e, 10_000);
    assert!(view_layout_passes(&e, root) > before);
    let at = e
        .invoke_by_name(root, "indexAt", &[Value::Real(60.0), Value::Real(230.0)])
        .unwrap();
    assert_eq!(at.to_number(), 45.0);
    assert_eq!(warnings(&e), Vec::<String>::new());
}

/// A view beside a panel whose width animates is as wide as what the
/// panel leaves, and its rows of wrapped text wrap again each frame. It
/// lays its rows out once a frame, when the texts and the columns they
/// are in have their new lengths: not once as the width moves and again
/// as each length changes. A view whose size and rows did not change
/// (the panel's tabs) is not laid out at all.
#[test]
fn a_view_a_moving_width_reaches_lays_its_rows_out_once_a_frame() {
    let e = engine();
    let clock = VirtualClock::new();
    e.set_clock(Rc::new(clock.clone()));
    let root = load(
        &e,
        r##"import QtQuick
Item {
  id: root
  width: 800; height: 400
  property bool open: false
  ListView {
    objectName: "side"
    anchors.left: parent.left; anchors.right: panel.left
    height: 400
    model: 40
    delegate: Column {
      width: ListView.view.width
      Text { text: "Sender " + index; font.bold: true }
      Text {
        width: parent.width
        wrapMode: Text.Wrap
        text: "the quick brown fox jumps over a lazy dog while light falls on northern hills " + index
      }
    }
  }
  Rectangle {
    id: panel
    anchors.right: parent.right
    height: 400
    width: root.open ? 600 : 0
    Behavior on width { NumberAnimation { duration: 250 } }
    clip: true
    ListView {
      objectName: "tabs"
      width: 300; height: 30
      orientation: ListView.Horizontal
      model: 3
      delegate: Item { width: 100; height: 30 }
    }
  }
}"##,
    );
    let side = find(&e, root, "side");
    let tabs = find(&e, root, "tabs");
    let mut s = scene(&e, root, 800.0, 400.0);
    let mut t = 0;
    let mut frame = |s: &mut QuickScene| {
        clock.set(Time::from_millis(t));
        s.frame(&e, Time::from_millis(t));
        t += 16;
    };
    for _ in 0..40 {
        frame(&mut s);
    }
    set(&e, root, "open", Value::Bool(true));
    let mut passes = Vec::new();
    for _ in 0..12 {
        let (a, b) = (view_layout_passes(&e, side), view_layout_passes(&e, tabs));
        frame(&mut s);
        passes.push((
            view_layout_passes(&e, side) - a,
            view_layout_passes(&e, tabs) - b,
        ));
    }
    // The animation starts at the width it had: its first frame moves
    // nothing.
    assert_eq!(passes[1..], [(1, 0); 11], "(view, tabs) passes a frame");
    assert!(num(&e, side, "width") < 800.0);
}

#[test]
fn replaced_highlights_are_destroyed_after_the_handler_without_accumulating() {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
Item {
  id: root; width: 100; height: 100
  property int made: 0
  property int gone: 0
  Component {
    id: one
    Item {
      width: 100; height: 20
      Component.onCompleted: root.made++
      Component.onDestruction: root.gone++
    }
  }
  Component {
    id: two
    Item {
      width: 100; height: 20
      Component.onCompleted: root.made++
      Component.onDestruction: root.gone++
    }
  }
  ListView {
    id: view; objectName: "view"; anchors.fill: parent; model: 2
    highlight: one; highlightMoveDuration: 0
    delegate: Item { width: 100; height: 20 }
  }
  function swap(useOne) { view.highlight = useOne ? one : two }
}
"##,
    );
    let view = find(&e, root, "view");
    let mut s = settled(&e, root);
    let baseline = e.object_count();
    for i in 0..32 {
        let old = get(&e, view, "highlightItem").as_object().unwrap();
        e.invoke_by_name(root, "swap", &[Value::Bool(i % 2 == 1)])
            .unwrap();
        assert_eq!(num(&e, root, "gone"), i as f64, "before frame {i}");
        s.frame(&e, Time::from_millis(1000 + i * 16));
        assert!(e.is_alive(old), "deferred until the next turn {i}");
        assert_eq!(e.owner(old), None, "out of the ownership tree {i}");
        assert_eq!(num(&e, root, "gone"), i as f64, "after settle {i}");
        s.frame(&e, Time::from_millis(1008 + i * 16));
        assert!(!e.is_alive(old), "destroyed in the next turn {i}");
        assert_eq!(num(&e, root, "gone"), (i + 1) as f64, "next turn {i}");
        assert_eq!(e.object_count(), baseline, "next turn {i}");
    }
    assert_eq!(num(&e, root, "made"), 33.0);
    assert_eq!(warnings(&e), Vec::<String>::new());
}

#[test]
fn merged_section_headers_are_destroyed_after_the_handler_without_accumulating() {
    let e = engine();
    let root = load(
        &e,
        r##"import QtQuick
Item {
  id: root; width: 100; height: 200
  property int gone: 0
  ListModel {
    id: model
    ListElement { grp: "A" }
    ListElement { grp: "A" }
    ListElement { grp: "A" }
  }
  ListView {
    id: view; anchors.fill: parent; model: model; section.property: "grp"
    section.delegate: Item {
      width: 100; height: 10
      Component.onDestruction: root.gone++
    }
    delegate: Item { width: 100; height: 20 }
  }
  function splitAndMerge() {
    model.setProperty(1, "grp", "B"); view.forceLayout()
    model.setProperty(1, "grp", "A"); view.forceLayout()
  }
}
"##,
    );
    let mut s = settled(&e, root);
    e.invoke_by_name(root, "splitAndMerge", &[]).unwrap();
    s.frame(&e, Time::from_millis(1000));
    let baseline = e.object_count();
    let retired = num(&e, root, "gone");
    for i in 0..32 {
        e.invoke_by_name(root, "splitAndMerge", &[]).unwrap();
        assert_eq!(
            num(&e, root, "gone"),
            retired + (i * 2) as f64,
            "before frame {i}"
        );
        s.frame(&e, Time::from_millis(2000 + i * 16));
        assert_eq!(
            num(&e, root, "gone"),
            retired + ((i + 1) * 2) as f64,
            "after frame {i}"
        );
        assert_eq!(e.object_count(), baseline, "after frame {i}");
    }
    assert_eq!(warnings(&e), Vec::<String>::new());
}

const PERSISTED_DELEGATES: &str = r##"import QtQuick
import QtQml.Models
Item {
  id: root; width: 200; height: 300
  property int gone: 0
  ListModel {
    id: model
    ListElement { name: "a" }
    ListElement { name: "b" }
    ListElement { name: "c" }
  }
  DelegateModel {
    id: dm; objectName: "dm"; model: model
    delegate: Item {
      required property string name
      objectName: "r" + name; width: 200; height: 20
      Component.onDestruction: if (name === "a") root.gone++
    }
  }
  ListView { id: view; objectName: "view"; anchors.fill: parent; model: dm }
  function hide() {
    dm.persistedItems.insert(0); dm.items.remove(0, 1); view.forceLayout()
  }
  function release() { dm.persistedItems.remove(0, 1); view.forceLayout() }
}
"##;

fn hidden_persisted_delegate(e: &Engine) -> (ObjectId, ObjectId, ObjectId, ObjectId, QuickScene) {
    hidden_persisted_delegate_of(e, PERSISTED_DELEGATES)
}

fn hidden_persisted_delegate_of(
    e: &Engine,
    qml: &str,
) -> (ObjectId, ObjectId, ObjectId, ObjectId, QuickScene) {
    let root = load(e, qml);
    let (view, dm) = (find(e, root, "view"), find(e, root, "dm"));
    let mut s = settled(e, root);
    let delegate = row(e, view, "ra");
    e.invoke_by_name(root, "hide", &[]).unwrap();
    s.frame(e, Time::from_millis(1000));
    assert!(e.is_alive(delegate));
    assert_eq!(num(e, root, "gone"), 0.0);
    assert_eq!(num(e, view, "count"), 2.0);
    (root, view, dm, delegate, s)
}

#[test]
fn hidden_persisted_delegate_is_destroyed_when_persistence_ends() {
    let e = engine();
    let (root, _view, _dm, delegate, mut s) = hidden_persisted_delegate(&e);
    let before = e.object_count();
    e.invoke_by_name(root, "release", &[]).unwrap();
    assert!(e.is_alive(delegate), "deferred until the handler returns");
    assert_eq!(num(&e, root, "gone"), 0.0);
    s.frame(&e, Time::from_millis(2000));
    assert!(e.is_alive(delegate), "the current settle leaves it alone");
    assert_eq!(num(&e, root, "gone"), 0.0);
    s.frame(&e, Time::from_millis(2016));
    assert!(!e.is_alive(delegate));
    assert_eq!(num(&e, root, "gone"), 1.0);
    assert!(e.object_count() < before);
    assert_eq!(warnings(&e), Vec::<String>::new());
}

#[test]
fn a_proxy_between_leaves_a_persisted_delegate_to_its_model() {
    let e = engine();
    let given = "model: dm }";
    assert!(PERSISTED_DELEGATES.contains(given));
    let between = "model: SortFilterProxyModel { model: dm } }";
    let qml = PERSISTED_DELEGATES.replace(given, between);
    let (root, _view, _dm, delegate, mut s) = hidden_persisted_delegate_of(&e, &qml);
    e.invoke_by_name(root, "release", &[]).unwrap();
    s.frame(&e, Time::from_millis(2000));
    s.frame(&e, Time::from_millis(2016));
    assert!(!e.is_alive(delegate));
    assert_eq!(num(&e, root, "gone"), 1.0);
    assert_eq!(warnings(&e), Vec::<String>::new());
}

#[test]
fn hidden_persisted_delegate_is_destroyed_with_model() {
    let e = engine();
    let (root, _view, dm, delegate, mut s) = hidden_persisted_delegate(&e);
    e.destroy(dm);
    s.frame(&e, Time::from_millis(2000));
    assert!(e.is_alive(delegate));
    s.frame(&e, Time::from_millis(2016));
    assert!(!e.is_alive(delegate));
    assert_eq!(num(&e, root, "gone"), 1.0);
}

#[test]
fn hidden_persisted_delegate_is_destroyed_with_view() {
    let e = engine();
    let (root, view, _dm, delegate, mut s) = hidden_persisted_delegate(&e);
    e.destroy(view);
    s.frame(&e, Time::from_millis(2000));
    assert!(!e.is_alive(delegate));
    assert_eq!(num(&e, root, "gone"), 1.0);
}
