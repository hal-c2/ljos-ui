//! What a virtualised view stands on in the engine: a model written in
//! Rust with the full row-signal set (`LjosListModel`), and delegates made
//! only for the rows a view asks for (`ViewDelegates`). `features/views/`
//! holds the behaviour checked against Qt; these tests cover what a
//! scenario cannot see.

use crate::support;

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use ljos_engine::{
    Atom, DelegateHost, DelegateNews, DelegateRow, DelegateRows, DelegateSource, Delegates, Engine,
    ItemModel, LjosListModel, Made, ModelChange, ModelSignals, ObjectId, ObjectRows, OutOfUse,
    QtObject, RemovalOrder, Urgency, Value, ViewDelegates, ViewHost,
};
use support::{Harness, engine};

/// Rows of one role, `label`, each with a key that stays with it.
#[derive(Default)]
struct Labels {
    rows: RefCell<Vec<(u64, String)>>,
    signals: RefCell<Option<ModelSignals>>,
    engine: RefCell<Option<Engine>>,
}

impl Labels {
    fn of(n: usize) -> Rc<Labels> {
        let l = Labels::default();
        l.rows
            .borrow_mut()
            .extend((0..n as u64).map(|k| (k, format!("r{k}"))));
        Rc::new(l)
    }

    fn signals(&self) -> ModelSignals {
        self.signals.borrow().clone().expect("the model is set")
    }

    fn insert(&self, e: &Engine, at: usize, key: u64) {
        self.signals().rows_about_to_be_inserted(e, at, 1);
        self.rows.borrow_mut().insert(at, (key, format!("r{key}")));
        self.signals().rows_inserted(e, at, 1);
    }

    fn remove(&self, e: &Engine, first: usize, count: usize) {
        self.signals().rows_about_to_be_removed(e, first, count);
        self.rows.borrow_mut().drain(first..first + count);
        self.signals().rows_removed(e, first, count);
    }

    fn move_row(&self, e: &Engine, from: usize, to: usize) {
        {
            let mut rows = self.rows.borrow_mut();
            let row = rows.remove(from);
            rows.insert(to, row);
        }
        self.signals().rows_moved(e, from, to, 1);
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

    fn set_data(&self, row: usize, role: &str, value: &Value) -> bool {
        if role != "label" || row >= self.row_count() {
            return false;
        }
        self.rows.borrow_mut()[row].1 = value.to_js_string().to_string();
        if let Some(e) = self.engine.borrow().as_ref() {
            self.signals().data_changed(e, row, 1, &["label"]);
        }
        true
    }

    fn row_key(&self, row: usize) -> u64 {
        self.rows.borrow()[row].0
    }
}

fn call(h: &Harness, obj: ObjectId, method: &str, args: &[Value]) -> Value {
    h.engine
        .invoke_by_name(obj, method, args)
        .unwrap_or_else(|e| panic!("{method}: {e}"))
}

fn model_object(h: &Harness, root: ObjectId, labels: &Rc<Labels>) -> ObjectId {
    let e = &h.engine;
    let holder = e.create_native(QtObject::default(), Some(root)).unwrap();
    let signals = e.set_list_model(holder, labels.clone()).unwrap();
    *labels.signals.borrow_mut() = Some(signals);
    *labels.engine.borrow_mut() = Some(e.clone());
    holder
}

#[test]
fn a_native_model_sends_the_full_row_signal_set() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
import QtQml
Item {
  id: root
  function labels() {
    var s = ""
    for (var i = 0; i < inst.count; i++) s += inst.objectAt(i).text + inst.objectAt(i).row
    return s
  }
  function rename() { inst.objectAt(0).rename("q") }
  Instantiator {
    id: inst
    objectName: "inst"
    model: null
    QtObject {
      property string text: label
      property int row: index
      function rename(to) { model.label = to }
    }
  }
}
"#,
    );
    let e = &h.engine;
    let inst = h.find(root, "inst");
    let labels = Labels::of(2);
    let holder = model_object(&h, root, &labels);
    // A second listener writes down every signal in order.
    let seen: Rc<RefCell<Vec<String>>> = Rc::default();
    let model = e.object_model(holder).expect("the object is a model");
    let log = seen.clone();
    model.subscribe(Rc::new(move |_: &Engine, c: &ModelChange| {
        log.borrow_mut().push(match c {
            ModelChange::RowsAboutToBeInserted { first, count } => format!("ai{first}+{count}"),
            ModelChange::RowsInserted { first, count } => format!("i{first}+{count}"),
            ModelChange::RowsAboutToBeRemoved { first, count } => format!("ar{first}+{count}"),
            ModelChange::RowsRemoved { first, count } => format!("r{first}+{count}"),
            ModelChange::RowsMoved { from, to, count } => format!("m{from}>{to}+{count}"),
            ModelChange::DataChanged { first, roles, .. } => format!("d{first}:{}", roles.len()),
            ModelChange::RolesChanged => "roles".to_string(),
            ModelChange::ModelReset => "reset".to_string(),
        });
    }));

    h.set(inst, "model", Value::Object(holder));
    assert_eq!(call(&h, root, "labels", &[]), Value::from("r00r11"));

    labels.insert(e, 1, 7);
    assert_eq!(call(&h, root, "labels", &[]), Value::from("r00r71r12"));

    // `model.label = v` in the delegate goes to the model, whose
    // `dataChanged` brings it back.
    call(&h, root, "rename", &[]);
    assert_eq!(call(&h, root, "labels", &[]), Value::from("q0r71r12"));

    let moved = labels.rows.borrow_mut().remove(0);
    labels.rows.borrow_mut().push(moved);
    labels.signals().rows_moved(e, 0, 2, 1);
    assert_eq!(call(&h, root, "labels", &[]), Value::from("r70r11q2"));

    labels.remove(e, 0, 1);
    assert_eq!(call(&h, root, "labels", &[]), Value::from("r10q1"));

    labels.rows.borrow_mut().clear();
    labels.signals().model_reset(e);
    assert_eq!(h.num(inst, "count"), 0.0);

    assert_eq!(
        *seen.borrow(),
        ["ai1+1", "i1+1", "d0:1", "m0>2+1", "ar0+1", "r0+1", "reset"]
    );
    assert!(labels.signals().is_watched());
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_list_model_says_what_is_about_to_change() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
import QtQml.Models
Item {
  function add() { lm.append({ name: "x" }) }
  ListModel { id: lm; objectName: "lm"; ListElement { name: "a" } }
}
"#,
    );
    let e = &h.engine;
    let lm = h.find(root, "lm");
    let model = e.object_model(lm).expect("a ListModel is a model");
    let seen: Rc<RefCell<Vec<(String, usize)>>> = Rc::default();
    let log = seen.clone();
    let rows = model.clone();
    model.subscribe(Rc::new(move |_: &Engine, c: &ModelChange| {
        let name = match c {
            ModelChange::RowsAboutToBeInserted { .. } => "about-insert",
            ModelChange::RowsInserted { .. } => "insert",
            ModelChange::RowsAboutToBeRemoved { .. } => "about-remove",
            ModelChange::RowsRemoved { .. } => "remove",
            _ => return,
        };
        // The count the model has while the listener runs.
        log.borrow_mut().push((name.to_string(), rows.row_count()));
    }));
    call(&h, root, "add", &[]);
    call(&h, lm, "remove", &[Value::Int(0)]);
    call(&h, lm, "clear", &[]);
    let seen = seen.borrow();
    let seen: Vec<(&str, usize)> = seen.iter().map(|(n, c)| (n.as_str(), *c)).collect();
    assert_eq!(
        seen,
        [
            ("about-insert", 1),
            ("insert", 2),
            ("about-remove", 2),
            ("remove", 1),
            ("about-remove", 1),
            ("remove", 0),
        ]
    );
}

/// Writes down what the view was told.
#[derive(Default)]
struct Told {
    log: RefCell<Vec<String>>,
}

impl ViewHost for Told {
    fn allocated(&self, _: &Engine, index: usize, _: ObjectId) {
        self.log.borrow_mut().push(format!("alloc{index}"));
    }
    fn ready(&self, _: &Engine, index: usize, _: ObjectId) {
        self.log.borrow_mut().push(format!("ready{index}"));
    }
    fn changed(&self, _: &Engine, change: &ModelChange, gone: &[(usize, ObjectId)]) {
        if let ModelChange::RowsRemoved { .. } = change {
            let gone: Vec<String> = gone.iter().map(|(i, _)| i.to_string()).collect();
            self.log
                .borrow_mut()
                .push(format!("gone[{}]", gone.join(",")));
        }
    }
    fn destroying(&self, _: &Engine, _: ObjectId) {
        self.log.borrow_mut().push("destroy".to_string());
    }
}

struct View {
    h: Harness,
    labels: Rc<Labels>,
    host: Rc<Told>,
    delegates: ViewDelegates,
}

fn view(rows: usize) -> View {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property Component c: Component {
    QtObject { property string text: label; property int row: index }
  }
}
"#,
    );
    let Value::Object(component) = h.get(root, "c") else {
        panic!("no component");
    };
    let labels = Labels::of(rows);
    let holder = model_object(&h, root, &labels);
    let host = Rc::new(Told::default());
    let delegates = ViewDelegates::new(root, host.clone());
    let model = h.engine.object_model(holder);
    delegates.set_source(&h.engine, model, Some(component));
    View {
        h,
        labels,
        host,
        delegates,
    }
}

impl View {
    fn now(&self, index: usize) -> (ObjectId, Made) {
        self.delegates
            .request(&self.h.engine, index, Urgency::Now)
            .unwrap_or_else(|| panic!("row {index} has no delegate"))
    }

    fn shows(&self, obj: ObjectId) -> String {
        format!(
            "{}@{}",
            self.h.get(obj, "text").to_js_string(),
            self.h.num(obj, "row")
        )
    }

    fn told(&self) -> Vec<String> {
        std::mem::take(&mut *self.host.log.borrow_mut())
    }
}

#[test]
fn delegates_exist_only_for_the_rows_asked_for() {
    let v = view(100_000);
    assert_eq!(v.delegates.count(), 100_000);
    assert_eq!(v.delegates.created(), 0, "nothing is made until asked");
    let (a, made) = v.now(50_000);
    assert_eq!(made, Made::Created);
    assert_eq!(v.shows(a), "r50000@50000");
    assert_eq!(v.now(50_000), (a, Made::Existing));
    v.now(50_001);
    assert_eq!(v.delegates.created(), 2);
    assert_eq!(v.delegates.live().len(), 2);
    assert_eq!(v.delegates.object_at(50_000), Some(a));
    assert_eq!(v.delegates.index_of(a), Some(50_000));
    assert_eq!(v.delegates.key_at(7), Some(7));
    assert_eq!(
        v.delegates.request(&v.h.engine, 100_000, Urgency::Now),
        None
    );
    assert_eq!(v.told(), ["alloc50000", "alloc50001"]);
}

#[test]
fn a_delegate_follows_its_row_through_model_changes() {
    let v = view(10);
    let e = &v.h.engine;
    let (three, _) = v.now(3);
    let (five, _) = v.now(5);
    v.told();

    v.labels.insert(e, 0, 100);
    assert_eq!(v.shows(three), "r3@4");
    assert_eq!(v.delegates.index_of(five), Some(6));

    // Row 4 (the delegate `three`) goes to the end.
    let moved = v.labels.rows.borrow_mut().remove(4);
    v.labels.rows.borrow_mut().push(moved);
    v.labels.signals().rows_moved(e, 4, 10, 1);
    assert_eq!(v.shows(three), "r3@10");
    assert_eq!(v.shows(five), "r5@5");

    v.labels.set_data(5, "label", &Value::from("five"));
    assert_eq!(v.shows(five), "five@5");

    // A row that leaves keeps its delegate, at index -1, until the view
    // gives it back.
    v.labels.remove(e, 5, 1);
    assert_eq!(v.told(), ["gone[5]"]);
    assert_eq!(v.h.num(five, "row"), -1.0);
    assert_eq!(v.delegates.index_of(five), None);
    assert!(e.is_alive(five));
    assert_eq!(v.shows(three), "r3@9");
    assert!(!v.delegates.release(e, five, false));
    assert_eq!(v.told(), ["destroy"]);

    v.labels.rows.borrow_mut().clear();
    v.labels.signals().model_reset(e);
    assert!(v.delegates.live().is_empty());
    assert_eq!(v.told(), ["destroy"]);
    assert!(v.h.warnings().is_empty(), "{:?}", v.h.warnings());
}

#[test]
fn a_released_delegate_shows_another_row() {
    let v = view(100);
    let e = &v.h.engine;
    let (a, _) = v.now(1);
    assert!(v.delegates.release(e, a, true), "it went to the pool");
    assert_eq!(v.delegates.pooled(), 1);
    assert!(v.delegates.live().is_empty());
    let (b, made) = v.now(40);
    assert_eq!((b, made), (a, Made::Reused));
    assert_eq!(v.shows(b), "r40@40");
    assert_eq!(v.delegates.created(), 1);

    // Without reuse it is destroyed, and the next row gets a new one.
    assert!(!v.delegates.release(e, b, false));
    let (c, made) = v.now(41);
    assert_eq!(made, Made::Created);
    assert_ne!(c, a);

    v.delegates.release(e, c, true);
    v.delegates.trim_pool(e, 0);
    assert_eq!(v.delegates.pooled(), 0);
}

#[test]
fn a_delegate_and_who_follows_it_hear_which_row_it_shows() {
    let v = view(10);
    let e = &v.h.engine;
    let (three, _) = v.now(3);
    let (five, _) = v.now(5);
    assert_eq!(e.row_of_delegate(three), Some(DelegateRow::At(3)));
    let owner = e.owner(three).expect("the view");
    assert_eq!(e.row_of_delegate(owner), None, "no view made it");

    let told: Rc<RefCell<Vec<DelegateRow>>> = Rc::default();
    let log = told.clone();
    e.follow_row(three, move |_, row| log.borrow_mut().push(row));
    v.labels.insert(e, 0, 100);
    assert_eq!(e.row_of_delegate(three), Some(DelegateRow::At(4)));
    assert_eq!(e.row_of_delegate(five), Some(DelegateRow::At(6)));
    assert_eq!(told.take(), [DelegateRow::At(4)]);

    // It keeps saying the row it showed, waiting to show another.
    assert!(v.delegates.release(e, three, true), "it went to the pool");
    assert_eq!(e.row_of_delegate(three), Some(DelegateRow::At(4)));
    assert_eq!(v.now(8), (three, Made::Reused));
    assert_eq!(e.row_of_delegate(three), Some(DelegateRow::At(8)));

    // Gone with the row before it, it says how many are before the place
    // it had, whatever comes to that place or goes before it.
    v.labels.remove(e, 7, 2);
    assert_eq!(e.row_of_delegate(three), Some(DelegateRow::Left(7)));
    assert_eq!(told.take(), [DelegateRow::At(8), DelegateRow::Left(7)]);
    v.labels.insert(e, 7, 200);
    assert_eq!(e.row_of_delegate(three), Some(DelegateRow::Left(7)));
    v.labels.insert(e, 2, 300);
    v.labels.move_row(e, 0, 8);
    v.labels.remove(e, 5, 3);
    assert_eq!(e.row_of_delegate(three), Some(DelegateRow::Left(5)));
    let told = told.take();
    assert_eq!(told, [8, 7, 5].map(DelegateRow::Left));
    v.delegates.release(e, three, false);
    assert_eq!(e.row_of_delegate(three), None);
    assert!(v.h.warnings().is_empty(), "{:?}", v.h.warnings());
}

#[test]
fn what_is_written_in_a_delegate_is_made_inside_it() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
import QtQml
Item {
  function inner(i) { return inst.objectAt(i).inner }
  function row(i) { return inst.objectAt(i) }
  Instantiator {
    id: inst
    objectName: "inst"
    model: 3
    QtObject { property QtObject inner: QtObject {} }
  }
}
"#,
    );
    let e = &h.engine;
    let object = |method: &str, i: i32| match call(&h, root, method, &[Value::Int(i)]) {
        Value::Object(o) => o,
        other => panic!("{method}({i}) is {other:?}"),
    };
    let (row, inner) = (object("row", 2), object("inner", 2));
    assert_eq!(e.made_inside(inner), [inner, row, root]);
    assert_eq!(e.made_inside(row), [row, root]);
    assert_eq!(e.made_inside(root), [root]);
    assert_eq!(e.row_of_delegate(row), Some(DelegateRow::At(2)));
    assert_eq!(e.row_of_delegate(inner), None);

    let told: Rc<RefCell<Vec<DelegateRow>>> = Rc::default();
    let log = told.clone();
    e.follow_row(row, move |_, row| log.borrow_mut().push(row));
    h.set(h.find(root, "inst"), "model", Value::Int(2));
    e.process_deferred_deletes();
    assert!(!e.is_alive(row));
    assert!(
        told.borrow().iter().all(|r| *r == DelegateRow::Left(2)),
        "{told:?}"
    );
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

fn run_incubation(h: &Harness) {
    let mut rounds = 0;
    while h.engine.has_incubations() {
        for mut job in h.engine.take_incubations() {
            while !matches!(job.step(&|| false), ljos_runtime::JobPoll::Done) {}
        }
        rounds += 1;
        assert!(rounds < 10, "incubation does not settle");
    }
}

#[test]
fn a_delegate_asked_for_later_is_made_in_the_incubation_queue() {
    let v = view(100);
    let e = &v.h.engine;
    assert_eq!(v.delegates.request(e, 8, Urgency::Later), None);
    assert_eq!(v.delegates.request(e, 9, Urgency::Later), None);
    assert_eq!(v.delegates.request(e, 10, Urgency::Later), None);
    assert!(v.delegates.is_pending(8));
    assert_eq!(v.delegates.created(), 0);
    assert_eq!(
        v.delegates.request(e, 8, Urgency::Later),
        None,
        "still one job"
    );

    // The view needs row 9 on screen now: its job is finished early.
    let (nine, made) = v.now(9);
    assert_eq!(made, Made::Created);
    assert_eq!(v.shows(nine), "r9@9");

    // Row 10 is no longer wanted.
    v.delegates.cancel(e, 10);

    // A row inserted above moves the pending delegate with its row.
    v.labels.insert(e, 0, 500);
    run_incubation(&v.h);
    let eight = v.delegates.object_at(9).expect("row 8 is row 9 now");
    assert_eq!(v.shows(eight), "r8@9");
    assert_eq!(v.delegates.created(), 2);
    assert_eq!(v.delegates.live().len(), 2);
    assert!(v.told().contains(&"ready9".to_string()));
    assert!(v.h.warnings().is_empty(), "{:?}", v.h.warnings());
}

#[test]
fn rows_that_show_themselves_are_never_made_or_destroyed() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  QtObject { objectName: "a" }
  QtObject { objectName: "b" }
  QtObject { objectName: "c" }
}
"#,
    );
    let e = &h.engine;
    let (a, b, c) = (h.find(root, "a"), h.find(root, "b"), h.find(root, "c"));
    let rows = Rc::new(ObjectRows::default());
    rows.insert(e, 0, a);
    rows.insert(e, 1, b);
    assert_eq!(rows.delegate_source(), DelegateSource::Rows);
    let host = Rc::new(Told::default());
    let delegates = ViewDelegates::new(root, host.clone());
    // No component: the rows are what is shown.
    delegates.set_source(e, Some(rows.clone()), None);
    assert!(delegates.rows_show_themselves());
    assert_eq!(delegates.count(), 2);
    assert_eq!(
        delegates.request(e, 1, Urgency::Later),
        Some((b, Made::Created))
    );
    assert_eq!(
        delegates.request(e, 1, Urgency::Now),
        Some((b, Made::Existing))
    );
    assert_eq!(
        delegates.request(e, 0, Urgency::Now),
        Some((a, Made::Created))
    );
    assert_eq!(delegates.created(), 0, "the view made nothing");

    rows.insert(e, 0, c);
    assert_eq!(delegates.index_of(b), Some(2));
    assert!(rows.move_rows(e, 2, 0, 1));
    assert_eq!(rows.objects(), [b, c, a]);
    assert_eq!(delegates.index_of(b), Some(0));
    assert_eq!(delegates.index_of(a), Some(2));
    assert!(!rows.move_rows(e, 2, 5, 1), "no such row to move to");

    // A row that is given back, or leaves the model, stays alive; the
    // view is only told to let go of it.
    std::mem::take(&mut *host.log.borrow_mut());
    assert!(!delegates.release(e, a, true), "an own row is not pooled");
    assert_eq!(delegates.pooled(), 0);
    assert_eq!(rows.remove(e, 0, 1), [b]);
    delegates.release(e, b, false);
    rows.clear(e);
    assert!(delegates.live().is_empty());
    assert!(e.is_alive(a) && e.is_alive(b) && e.is_alive(c));
    let told = std::mem::take(&mut *host.log.borrow_mut());
    assert_eq!(told, ["destroy", "gone[0]", "destroy"]);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn rows_that_follow_a_list_tell_a_view_only_of_what_differs() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  QtObject { objectName: "a" }
  QtObject { objectName: "b" }
  QtObject { objectName: "c" }
  QtObject { objectName: "d" }
}
"#,
    );
    let e = &h.engine;
    let [a, b, c, d] = ["a", "b", "c", "d"].map(|name| h.find(root, name));
    let rows = Rc::new(ObjectRows::default());
    let host = Rc::new(Told::default());
    let delegates = ViewDelegates::new(root, host.clone());
    delegates.set_source(e, Some(rows.clone()), None);
    let follow = |want: &[ObjectId]| {
        let change = rows.difference(want.iter().copied());
        if let Some(change) = &change {
            rows.follow(e, change);
        }
        assert_eq!(rows.objects(), want);
        change.is_some()
    };
    assert!(follow(&[a, b, c]));
    for row in 0..3 {
        delegates.request(e, row, Urgency::Now);
    }
    std::mem::take(&mut *host.log.borrow_mut());

    assert!(!follow(&[a, b, c]));
    assert!(follow(&[a, d, b, c]));
    assert!(follow(&[c, a, d, b]));
    assert!(host.log.borrow().is_empty(), "no row was given up");
    assert_eq!(delegates.index_of(c), Some(0));
    assert_eq!(delegates.index_of(b), Some(3));
    assert!(follow(&[d, c]));
    let told = std::mem::take(&mut *host.log.borrow_mut());
    assert_eq!(told, ["gone[3]", "gone[1]"]);
    assert_eq!(delegates.index_of(c), Some(1), "the same delegate, moved");
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// Every list of up to `longest` entries out of `objects`.
fn lists_of(objects: &[ObjectId], longest: usize) -> Vec<Vec<ObjectId>> {
    let mut lists = vec![vec![]];
    let mut from = 0;
    for _ in 0..longest {
        let to = lists.len();
        for i in from..to {
            for object in objects {
                let mut longer = lists[i].clone();
                longer.push(*object);
                lists.push(longer);
            }
        }
        from = to;
    }
    lists
}

/// `list` without one entry for each of `others` it has.
fn left_over(list: &[ObjectId], others: &[ObjectId]) -> Vec<ObjectId> {
    let mut left = list.to_vec();
    for other in others {
        if let Some(at) = left.iter().position(|o| o == other) {
            left.remove(at);
        }
    }
    left.sort();
    left
}

/// An object may be in several rows. Each list is made of each other one,
/// and who is told of the steps arrives at the same rows.
#[test]
fn rows_follow_any_small_list_from_any_other() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  QtObject { objectName: "a" }
  QtObject { objectName: "b" }
  QtObject { objectName: "c" }
}
"#,
    );
    let e = &h.engine;
    let objects = ["a", "b", "c"].map(|name| h.find(root, name));
    let lists = lists_of(&objects, 4);
    assert_eq!(lists.len(), 1 + 3 + 9 + 27 + 81);
    for now in &lists {
        for want in &lists {
            let rows = Rc::new(ObjectRows::default());
            for (row, object) in now.iter().enumerate() {
                rows.insert(e, row, *object);
            }
            let told = Rc::new(RefCell::new(now.clone()));
            let (model, seen) = (Rc::downgrade(&rows), told.clone());
            rows.subscribe(Rc::new(move |_: &Engine, change: &ModelChange| {
                let mut seen = seen.borrow_mut();
                match change {
                    ModelChange::RowsInserted { first, count } => {
                        let rows = model.upgrade().expect("the rows are held");
                        for row in *first..*first + *count {
                            seen.insert(row, rows.get(row).expect("a row that came"));
                        }
                    }
                    ModelChange::RowsRemoved { first, count } => {
                        seen.drain(*first..*first + *count);
                    }
                    ModelChange::RowsMoved { from, to, count } => {
                        let moved: Vec<ObjectId> = seen.drain(*from..*from + *count).collect();
                        seen.splice(*to..*to, moved);
                    }
                    _ => {}
                }
            }));
            let Some(change) = rows.difference(want.iter().copied()) else {
                assert_eq!(now, want, "no difference");
                continue;
            };
            let edit = rows.follow(e, &change);
            assert_eq!(rows.objects(), *want, "from {now:?}");
            assert_eq!(*told.borrow(), *want, "as told, from {now:?}");
            let mut gone = edit.gone.clone();
            gone.sort();
            assert_eq!(gone, left_over(now, want), "gone, {now:?} to {want:?}");
            assert_eq!(edit.edits, rows.edits(), "nobody else changed them");
            // A row that is not named shows what it did.
            for row in (0..want.len()).filter(|row| !edit.places.contains(row)) {
                assert_eq!(now.get(row), want.get(row), "{now:?} to {want:?}");
            }
        }
    }
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// A view that is told of a step may change the list the rows follow. They
/// have followed that when it returns, and the older change is left.
#[test]
fn rows_leave_a_change_when_a_newer_one_was_followed() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  QtObject { objectName: "a" }
  QtObject { objectName: "b" }
  QtObject { objectName: "c" }
  QtObject { objectName: "x" }
}
"#,
    );
    let e = &h.engine;
    let [a, b, c, x] = ["a", "b", "c", "x"].map(|name| h.find(root, name));
    for (want, newer) in [
        ([b, c, a], vec![x, b, c, a]),
        ([c, b, a], vec![x, c, b, a]),
        ([b, a, x], vec![a]),
        ([x, x, a], vec![]),
    ] {
        let rows = Rc::new(ObjectRows::default());
        for (row, object) in [a, b, c].into_iter().enumerate() {
            rows.insert(e, row, object);
        }
        let told = Cell::new(false);
        let (model, wanted) = (Rc::downgrade(&rows), newer.clone());
        rows.subscribe(Rc::new(move |e: &Engine, change: &ModelChange| {
            if matches!(change, ModelChange::RowsAboutToBeRemoved { .. }) || told.replace(true) {
                return;
            }
            let rows = model.upgrade().expect("the rows are held");
            if let Some(change) = rows.difference(wanted.iter().copied()) {
                rows.follow(e, &change);
            }
        }));
        let change = rows.difference(want.into_iter()).expect("they differ");
        let edit = rows.follow(e, &change);
        assert_eq!(rows.objects(), newer);
        assert!(rows.edits() > edit.edits, "another change was made");
    }
}

#[test]
fn rows_that_follow_a_list_come_to_an_empty_model_together() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  QtObject { objectName: "a" }
  QtObject { objectName: "b" }
  QtObject { objectName: "c" }
}
"#,
    );
    let e = &h.engine;
    let [a, b, c] = ["a", "b", "c"].map(|name| h.find(root, name));
    let rows = ObjectRows::default();
    let told = Rc::new(RefCell::new(Vec::new()));
    let log = told.clone();
    rows.subscribe(Rc::new(move |_: &Engine, change: &ModelChange| {
        if let ModelChange::RowsInserted { first, count } = change {
            log.borrow_mut().push((*first, *count));
        }
    }));
    for want in [vec![a, b], vec![c, a, b], vec![], vec![b, c, b]] {
        let change = rows.difference(want.iter().copied()).expect("they differ");
        rows.follow(e, &change);
        assert_eq!(rows.objects(), want);
    }
    assert_eq!(*told.borrow(), [(0, 2), (0, 1), (0, 3)]);
}

#[test]
fn a_model_that_brings_its_delegate_is_told_of_each_one() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property Component mine: Component { QtObject { property string text: "m" + index } }
  property Component views: Component { QtObject { property string text: "v" + index } }
}
"#,
    );
    let e = &h.engine;
    let component = |name: &str| match h.get(root, name) {
        Value::Object(c) => c,
        _ => panic!("no component {name}"),
    };
    let rows = Rc::new(DelegateRows::default());
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let (early, made, gone) = (log.clone(), log.clone(), log.clone());
    rows.on_allocated(Some(Rc::new(move |e: &Engine, row, object| {
        // Before any binding of the delegate ran.
        let text = e.read_by_name(object, "text").to_js_string();
        early.borrow_mut().push(format!("new{row}{text}"));
    })));
    rows.on_delegates(
        Some(Rc::new(move |_: &Engine, row, _| {
            made.borrow_mut().push(format!("made{row}"));
        })),
        Some(Rc::new(move |_: &Engine, _| {
            gone.borrow_mut().push("gone".to_string());
        })),
    );
    let host = Rc::new(Told::default());
    let delegates = ViewDelegates::new(root, host.clone());
    delegates.set_source(e, Some(rows.clone()), None);
    assert_eq!(delegates.count(), 0, "no model and no delegate yet");

    rows.set_model(e, Some(e.model_from_value(&Value::Int(3), Some(root))));
    assert_eq!(delegates.count(), 0, "rows without a delegate show nothing");
    rows.set_component(e, Some(component("mine")));
    assert_eq!(
        rows.delegate_source(),
        DelegateSource::Component(rows.component())
    );
    assert_eq!(delegates.count(), 3);
    let (one, _) = delegates.request(e, 1, Urgency::Now).expect("row 1");
    assert_eq!(h.get(one, "text"), Value::from("m1"));
    assert_eq!(*log.borrow(), ["new1", "made1"]);

    // Another delegate: every row is made again.
    rows.set_component(e, Some(component("mine")));
    assert_eq!(
        delegates.object_at(1),
        Some(one),
        "the same delegate changes nothing"
    );
    rows.set_component(e, None);
    assert!(delegates.live().is_empty());
    assert_eq!(*log.borrow(), ["new1", "made1", "gone"]);

    // What the view itself was given comes before the model's.
    rows.set_component(e, Some(component("mine")));
    delegates.set_source(e, Some(rows.clone()), Some(component("views")));
    let (two, _) = delegates.request(e, 2, Urgency::Now).expect("row 2");
    assert_eq!(h.get(two, "text"), Value::from("v2"));

    // The rows follow the model inside.
    rows.set_model(e, Some(e.model_from_value(&Value::Int(1), Some(root))));
    assert_eq!(delegates.count(), 1);
    assert!(delegates.live().is_empty());
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn views_of_one_delegate_model_share_the_object_of_each_row() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property Component mine: Component { QtObject { property string text: label } }
}
"#,
    );
    let e = &h.engine;
    let Value::Object(component) = h.get(root, "mine") else {
        panic!("no component");
    };
    let labels = Labels::of(3);
    let holder = model_object(&h, root, &labels);
    let rows = Rc::new(DelegateRows::default());
    let made: Rc<Cell<u32>> = Rc::default();
    let count = made.clone();
    rows.on_delegates(
        Some(Rc::new(move |_: &Engine, _, _| count.set(count.get() + 1))),
        None,
    );
    rows.set_model(e, e.object_model(holder));
    rows.set_component(e, Some(component));
    let view = |host: &Rc<Told>| {
        let owner = e.create_native(QtObject::default(), Some(root)).unwrap();
        let d = ViewDelegates::new(owner, host.clone());
        d.set_source(e, Some(rows.clone()), None);
        (owner, d)
    };
    let (first_host, second_host) = (Rc::new(Told::default()), Rc::new(Told::default()));
    let (_, first) = view(&first_host);
    let (second_owner, second) = view(&second_host);

    let (one, how) = first.request(e, 1, Urgency::Now).expect("row 1");
    assert_eq!(how, Made::Created);
    let (taken, _) = second.request(e, 1, Urgency::Now).expect("row 1 again");
    assert_eq!(taken, one, "a row is one object");
    assert_eq!(made.get(), 1);
    assert_eq!(
        e.owner(one),
        Some(second_owner),
        "the view showing it owns it"
    );
    assert!(second_host.log.borrow().iter().any(|l| l == "alloc1"));

    // The object follows its row.
    labels.insert(e, 0, 9);
    assert_eq!(rows.shared_delegate(e, 2), Some((one, true)));
    assert_eq!(rows.shared_delegate(e, 1), None);

    // The view that lost it leaves it where it is.
    assert!(!first.release(e, one, false));
    assert!(e.is_alive(one));
    assert!(first_host.log.borrow().iter().all(|l| l != "destroy"));
    // The last view to let go ends it: a row it took has nothing of its
    // own to show another row with.
    assert!(!second.release(e, one, true));
    e.process_deferred_deletes();
    assert!(!e.is_alive(one));
    assert_eq!(rows.shared_delegate(e, 2), None);
    let (fresh, _) = first.request(e, 2, Urgency::Now).expect("row 2");
    assert_ne!(fresh, one);
    assert_eq!(h.get(fresh, "text"), Value::from("r1"));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// Rows of three, each object a `QtObject` with its index, and a view
/// owner of its own for each view the test makes.
fn shared_rows(h: &Harness, root: ObjectId, model: Option<Rc<dyn ItemModel>>) -> Rc<DelegateRows> {
    let e = &h.engine;
    let Value::Object(component) = h.get(root, "mine") else {
        panic!("no component");
    };
    let rows = Rc::new(DelegateRows::default());
    rows.set_model(
        e,
        model.or_else(|| Some(e.model_from_value(&Value::Int(3), Some(root)))),
    );
    rows.set_component(e, Some(component));
    rows
}

const SHARED: &str = r#"import QtQuick
Item {
  property Component mine: Component { QtObject { property int at: index } }
}
"#;

#[test]
fn rows_given_themselves_have_none_until_they_are_apart() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let three = || Some(e.model_from_value(&Value::Int(3), Some(root)));
    let (one, other) = (
        shared_rows(&h, root, None),
        shared_rows(
            &h,
            root,
            Some(e.model_from_value(&Value::Int(2), Some(root))),
        ),
    );

    one.set_model(e, Some(one.clone()));
    assert_eq!(one.row_count(), 0);
    // Given again, it is the same refusal.
    one.set_model(e, Some(one.clone()));
    assert_eq!(
        h.warnings(),
        ["QML DelegateModel: its model has its rows from this one, so it is not used"]
    );

    one.set_model(e, Some(other.clone()));
    assert_eq!(one.row_count(), 2);
    let named = e.create_native(QtObject::default(), Some(root)).unwrap();
    other.name(named, "ComboBox");
    other.set_model(e, Some(one.clone()));
    assert_eq!((one.row_count(), other.row_count()), (0, 0));
    assert_eq!(
        h.warnings(),
        ["QML ComboBox: its model has its rows from this one, so it is not used"]
    );

    one.set_model(e, three());
    assert_eq!((one.row_count(), other.row_count()), (3, 3));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_view_in_a_row_gets_no_row_of_that_model() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let rows = shared_rows(&h, root, None);
    // A view in each row, which asks for the rows while its own is made.
    let inner: Rc<RefCell<Vec<ViewDelegates>>> = Rc::default();
    let (views, theirs) = (inner.clone(), Rc::downgrade(&rows));
    rows.on_allocated(Some(Rc::new(move |e: &Engine, _, object| {
        let Some(rows) = theirs.upgrade() else {
            return;
        };
        let owner = e.create_native(QtObject::default(), Some(object)).unwrap();
        let d = ViewDelegates::new(owner, Rc::new(Told::default()));
        d.set_source(e, Some(rows), None);
        assert!(d.request(e, 0, Urgency::Now).is_none());
        assert!(d.request(e, 1, Urgency::Now).is_none());
        views.borrow_mut().push(d);
    })));

    let (_, outer) = view_of(&h, root, &rows);
    let o: Vec<ObjectId> = (0..2)
        .map(|i| outer.request(e, i, Urgency::Now).expect("row").0)
        .collect();
    assert_eq!(inner.borrow().len(), 2, "each row was made once");
    assert_ne!(o[0], o[1]);
    // Nor once the rows are there.
    for d in inner.borrow().iter() {
        assert_eq!(d.count(), 3);
        for row in 0..3 {
            assert!(d.request(e, row, Urgency::Now).is_none(), "row {row}");
        }
        assert!(d.live().is_empty());
    }
    assert_eq!(outer.object_at(0), Some(o[0]));

    // A view beside the rows has them.
    let (_, beside) = view_of(&h, root, &rows);
    let (taken, _) = beside.request(e, 0, Urgency::Now).expect("row 0");
    assert_eq!(taken, o[0]);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

fn view_of(h: &Harness, root: ObjectId, rows: &Rc<DelegateRows>) -> (ObjectId, ViewDelegates) {
    let (owner, d, _) = view_over(h, root, rows.clone());
    (owner, d)
}

fn view_over(
    h: &Harness,
    root: ObjectId,
    rows: Rc<dyn ItemModel>,
) -> (ObjectId, ViewDelegates, Rc<Told>) {
    let e = &h.engine;
    let owner = e.create_native(QtObject::default(), Some(root)).unwrap();
    let host = Rc::new(Told::default());
    let d = ViewDelegates::new(owner, host.clone());
    d.set_source(e, Some(rows), None);
    (owner, d, host)
}

/// Delegates of an owner of their own that take freed rows.
fn taker_over(
    h: &Harness,
    root: ObjectId,
    rows: Rc<dyn ItemModel>,
) -> (ObjectId, Delegates, Rc<Placed>) {
    let e = &h.engine;
    let owner = e.create_native(QtObject::default(), Some(root)).unwrap();
    let placed = Rc::new(Placed::default());
    let taker = Delegates::new(owner, placed.clone(), RemovalOrder::FirstToLast);
    taker.set_takes_freed(true);
    taker.set_source(e, Some(rows), None);
    (owner, taker, placed)
}

#[test]
fn held_rows_follow_their_rows_through_moves_and_removals() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let labels = Labels::of(4);
    let holder = model_object(&h, root, &labels);
    let rows = shared_rows(&h, root, e.object_model(holder));
    let (_, first) = view_of(&h, root, &rows);
    let o: Vec<ObjectId> = (0..4)
        .map(|i| first.request(e, i, Urgency::Now).expect("row").0)
        .collect();

    // Row 0 goes to the end.
    let moved = labels.rows.borrow_mut().remove(0);
    labels.rows.borrow_mut().push(moved);
    labels.signals().rows_moved(e, 0, 3, 1);
    assert_eq!(rows.shared_delegate(e, 3), Some((o[0], true)));
    assert_eq!(rows.shared_delegate(e, 0), Some((o[1], true)));
    assert_eq!(rows.shared_delegate(e, 2), Some((o[3], true)));

    // Row 1 (o[2]) goes: those after it move up.
    labels.remove(e, 1, 1);
    assert_eq!(rows.shared_delegate(e, 1), Some((o[3], true)));
    assert_eq!(rows.shared_delegate(e, 2), Some((o[0], true)));
    assert_eq!(rows.shared_delegate(e, 3), None);

    // Another view asked for a row is given the object it has now.
    let (_, second) = view_of(&h, root, &rows);
    assert_eq!(second.request(e, 2, Urgency::Now).map(|r| r.0), Some(o[0]));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// Writes down the rows a `Delegates` placed and took out.
#[derive(Default)]
struct Placed {
    log: RefCell<Vec<String>>,
}

impl DelegateHost for Placed {
    fn added(&self, _: &Engine, index: usize, _: ObjectId) {
        self.log.borrow_mut().push(format!("added{index}"));
    }
    fn removed(&self, _: &Engine, index: usize, _: ObjectId) {
        self.log.borrow_mut().push(format!("removed{index}"));
    }
    fn count_changed(&self, _: &Engine, _: usize) {}
}

struct Behind {
    rows: Rc<DelegateRows>,
    list_owner: ObjectId,
    list: ViewDelegates,
    owner: ObjectId,
    taker: Delegates,
    placed: Rc<Placed>,
    /// Row 1's object, which the list made.
    one: ObjectId,
}

/// A list that shows row 1, and then delegates that take freed rows
/// over the same rows: they hold row 1 without showing it, and keep it.
fn taker_behind_a_list(h: &Harness, root: ObjectId) -> Behind {
    let e = &h.engine;
    let rows = shared_rows(h, root, None);
    let (list_owner, list) = view_of(h, root, &rows);
    let (one, _) = list.request(e, 1, Urgency::Now).expect("row 1");
    let (owner, taker, placed) = taker_over(h, root, rows.clone());
    assert_eq!(*placed.log.borrow(), ["added0", "added2"]);
    assert_eq!(taker.created(), 2, "row 1 is the list's object");
    // Qt 6.12: `itemAt` of a row held out of sight is null.
    assert_eq!(taker.object_at(1), None);
    assert_eq!(rows.shared_delegate(e, 1), Some((one, true)));
    assert_eq!(e.owner(one), Some(owner), "the taker keeps what it holds");
    Behind {
        rows,
        list_owner,
        list,
        owner,
        taker,
        placed,
        one,
    }
}

#[test]
fn delegates_that_take_freed_rows_show_one_the_list_lets_go() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let Behind {
        rows,
        list,
        owner,
        taker,
        placed,
        one,
        ..
    } = taker_behind_a_list(&h, root);

    assert!(!list.release(e, one, false));
    assert_eq!(*placed.log.borrow(), ["added0", "added2", "added1"]);
    assert_eq!(rows.shared_delegate(e, 1), Some((one, true)));
    assert_eq!(e.owner(one), Some(owner));
    assert_eq!(taker.object_at(1), Some(one));
    assert_eq!(h.num(one, "at"), 1.0);

    // Without taking freed rows, the row stays out of sight (Qt 6.12).
    let other = shared_rows(&h, root, None);
    let (_, list) = view_of(&h, root, &other);
    let (two, _) = list.request(e, 1, Urgency::Now).expect("row 1");
    let host = Rc::new(Placed::default());
    let repeater = Delegates::new(root, host.clone(), RemovalOrder::FirstToLast);
    repeater.set_source(e, Some(other.clone()), None);
    assert!(!list.release(e, two, false));
    assert_eq!(*host.log.borrow(), ["added0", "added2"]);
    assert_eq!(other.shared_delegate(e, 1), Some((two, false)));
    drop(taker);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn delegates_that_take_freed_rows_show_one_whose_list_is_destroyed() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let Behind {
        rows,
        list_owner,
        list,
        taker,
        placed,
        one,
        ..
    } = taker_behind_a_list(&h, root);

    // The list goes without letting go: its `destroyed` hands row 1 on.
    e.destroy_now(list_owner);
    drop(list);
    assert!(e.is_alive(one), "the taker owned it");
    assert_eq!(*placed.log.borrow(), ["added0", "added2", "added1"]);
    assert_eq!(rows.shared_delegate(e, 1), Some((one, true)));

    // The last holder to let go ends it.
    taker.set_source(e, None, None);
    e.process_deferred_deletes();
    assert!(!e.is_alive(one));
    assert_eq!(rows.shared_delegate(e, 1), None);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_row_taken_from_the_list_that_made_it_keeps_its_index() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let labels = Labels::of(3);
    let holder = model_object(&h, root, &labels);
    let rows = shared_rows(&h, root, e.object_model(holder));
    let (_, list) = view_of(&h, root, &rows);
    let (one, _) = list.request(e, 1, Urgency::Now).expect("row 1");
    let (_, taker, _) = taker_over(&h, root, rows.clone());
    assert!(!list.release(e, one, false));
    assert_eq!(taker.object_at(1), Some(one));

    // The view that made it is done with it: the one showing it now
    // keeps its index in step.
    labels.insert(e, 0, 9);
    assert_eq!(taker.object_at(2), Some(one));
    assert_eq!(h.num(one, "at"), 2.0);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_row_held_out_of_sight_outlives_the_list_that_showed_it() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let rows = shared_rows(&h, root, None);
    let (list_owner, list) = view_of(&h, root, &rows);
    let (one, _) = list.request(e, 1, Urgency::Now).expect("row 1");
    let host = Rc::new(Placed::default());
    let repeater = Delegates::new(root, host.clone(), RemovalOrder::FirstToLast);
    repeater.set_source(e, Some(rows.clone()), None);
    assert_eq!(*host.log.borrow(), ["added0", "added2"]);

    e.destroy_now(list_owner);
    drop(list);
    assert!(e.is_alive(one), "the repeater still holds it");
    assert_eq!(rows.shared_delegate(e, 1), Some((one, false)));
    assert_eq!(repeater.object_at(1), None, "out of sight, as on Qt 6.12");
    repeater.set_source(e, None, None);
    e.process_deferred_deletes();
    assert!(!e.is_alive(one));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn an_object_model_row_is_shown_by_one_repeater() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  QtObject { objectName: "a" }
}
"#,
    );
    let e = &h.engine;
    let a = h.find(root, "a");
    let rows = Rc::new(ObjectRows::default());
    rows.insert(e, 0, a);
    let repeater = |host: &Rc<Placed>| {
        let owner = e.create_native(QtObject::default(), Some(root)).unwrap();
        let d = Delegates::new(owner, host.clone(), RemovalOrder::FirstToLast);
        d.set_source(e, Some(rows.clone()), None);
        d
    };
    let (first_host, second_host) = (Rc::new(Placed::default()), Rc::new(Placed::default()));
    let first = repeater(&first_host);
    let second = repeater(&second_host);
    assert_eq!(*first_host.log.borrow(), ["added0"]);
    assert!(second_host.log.borrow().is_empty(), "Qt 6.12 shows it once");
    assert_eq!(second.object_at(0), None);

    // The first lets go: on Qt 6.12 the second still shows nothing.
    first.set_source(e, None, None);
    assert_eq!(*first_host.log.borrow(), ["added0", "removed0"]);
    assert!(second_host.log.borrow().is_empty());
    assert!(e.is_alive(a));
    drop(second);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn delegates_show_again_a_row_a_list_took_from_them_once_the_list_goes() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let rows = shared_rows(&h, root, None);
    let (_, _taker, placed) = taker_over(&h, root, rows.clone());
    assert_eq!(*placed.log.borrow(), ["added0", "added1", "added2"]);

    let (list_owner, list) = view_of(&h, root, &rows);
    let (one, _) = list.request(e, 1, Urgency::Now).expect("row 1");
    placed.log.borrow_mut().clear();

    // Scrolled out of sight, it is still the list's to show.
    assert!(!list.release(e, one, false));
    assert!(placed.log.borrow().is_empty());
    assert_eq!(list.request(e, 1, Urgency::Now).map(|r| r.0), Some(one));

    e.destroy_now(list_owner);
    drop(list);
    assert_eq!(*placed.log.borrow(), ["added1"]);
    assert_eq!(rows.shared_delegate(e, 1), Some((one, true)));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// Delegates that take freed rows and had placed every one, and a list
/// that took row 1 from them.
struct Taken {
    rows: Rc<DelegateRows>,
    list_owner: ObjectId,
    list: ViewDelegates,
    /// Kept, or the delegates go.
    _taker: Delegates,
    placed: Rc<Placed>,
    one: ObjectId,
}

fn a_row_taken_from_delegates(h: &Harness, root: ObjectId) -> Taken {
    let e = &h.engine;
    let rows = shared_rows(h, root, None);
    let (_, taker, placed) = taker_over(h, root, rows.clone());
    let (list_owner, list) = view_of(h, root, &rows);
    let (one, _) = list.request(e, 1, Urgency::Now).expect("row 1");
    placed.log.borrow_mut().clear();
    Taken {
        rows,
        list_owner,
        list,
        _taker: taker,
        placed,
        one,
    }
}

/// Ends the list of a [`Taken`] in one way, after the row was scrolled out
/// of its sight or while it shows it: the delegates place it again, once.
fn the_row_comes_back(end: impl Fn(&Engine, &Taken)) {
    for scrolled in [false, true] {
        let h = engine();
        let root = h.load(SHARED);
        let e = &h.engine;
        let taken = a_row_taken_from_delegates(&h, root);
        if scrolled {
            assert!(!taken.list.release(e, taken.one, false));
            assert!(taken.placed.log.borrow().is_empty(), "it is the list's");
        }
        end(e, &taken);
        assert_eq!(*taken.placed.log.borrow(), ["added1"], "{scrolled}");
        assert_eq!(taken.rows.shared_delegate(e, 1), Some((taken.one, true)));
        assert!(h.warnings().is_empty(), "{:?}", h.warnings());
    }
}

#[test]
fn delegates_show_again_a_row_a_list_took_from_them_once_it_is_called_back() {
    the_row_comes_back(|e, t| {
        e.put_out_of_use(t.list_owner, OutOfUse::UntilPlaced);
        t.rows.recall(e);
        t.rows.recall(e);
    });
}

#[test]
fn delegates_show_again_a_row_a_list_took_from_them_once_it_has_another_model() {
    the_row_comes_back(|e, t| {
        t.list.set_source(e, None, None);
        t.list.set_source(e, None, None);
    });
}

#[test]
fn delegates_show_again_a_row_a_list_took_from_them_once_it_is_destroyed() {
    the_row_comes_back(|e, t| {
        e.destroy_now(t.list_owner);
    });
}

#[test]
fn a_list_that_shows_a_row_again_has_it_until_it_lets_go_again() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let t = a_row_taken_from_delegates(&h, root);
    assert!(!t.list.release(e, t.one, false));
    let (_, other) = view_of(&h, root, &t.rows);
    assert_eq!(
        other.request(e, 1, Urgency::Now).map(|r| r.0),
        Some(t.one),
        "another list has it now"
    );
    t.list.set_source(e, None, None);
    assert!(t.placed.log.borrow().is_empty(), "the other list shows it");
    other.set_source(e, None, None);
    assert_eq!(*t.placed.log.borrow(), ["added1"]);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_row_left_to_the_list_that_scrolled_it_away_follows_its_index() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let labels = Labels::of(3);
    let holder = model_object(&h, root, &labels);
    let rows = shared_rows(&h, root, e.object_model(holder));
    let (owner, _taker, placed) = taker_over(&h, root, rows.clone());
    let (_, list) = view_of(&h, root, &rows);
    let (one, _) = list.request(e, 1, Urgency::Now).expect("row 1");
    placed.log.borrow_mut().clear();
    assert!(!list.release(e, one, false));
    assert!(placed.log.borrow().is_empty(), "it is the list's");
    assert_eq!(rows.delegate_shower(e, one), Some(owner), "who keeps it");

    labels.insert(e, 0, 9);
    assert_eq!(h.num(one, "at"), 2.0);
    assert_eq!(list.request(e, 2, Urgency::Now).map(|r| r.0), Some(one));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_row_refused_by_delegates_that_are_going_is_shown_by_nobody() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let Behind {
        rows,
        list_owner,
        list,
        owner,
        taker: _taker,
        placed,
        one,
    } = taker_behind_a_list(&h, root);

    e.destroy(owner);
    assert!(!list.release(e, one, false));
    assert_eq!(*placed.log.borrow(), ["added0", "added2"], "refused");
    assert_eq!(rows.delegate_shower(e, one), None);
    assert!(!rows.shows_delegate(e, one, owner));
    assert_eq!(rows.shared_delegate(e, 1), Some((one, false)));

    // The list has it again, and it does not go with the delegates.
    assert_eq!(list.request(e, 1, Urgency::Now).map(|r| r.0), Some(one));
    assert_eq!(e.owner(one), Some(list_owner));
    e.process_deferred_deletes();
    assert!(!e.is_alive(owner));
    assert!(e.is_alive(one));
    assert_eq!(rows.shared_delegate(e, 1), Some((one, true)));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_row_refused_by_delegates_that_are_going_is_offered_to_the_next() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let Behind {
        rows,
        list,
        owner,
        taker: _taker,
        placed,
        one,
        ..
    } = taker_behind_a_list(&h, root);
    let (next_owner, next, next_placed) = taker_over(&h, root, rows.clone());
    assert!(next_placed.log.borrow().is_empty(), "each row is shown");

    e.destroy(owner);
    assert!(!list.release(e, one, false));
    assert_eq!(*placed.log.borrow(), ["added0", "added2"], "refused");
    assert_eq!(*next_placed.log.borrow(), ["added1"]);
    assert_eq!(rows.delegate_shower(e, one), Some(next_owner));
    assert_eq!(e.owner(one), Some(next_owner));

    e.process_deferred_deletes();
    assert!(e.is_alive(one));
    assert_eq!(*next_placed.log.borrow(), ["added1", "added0", "added2"]);
    assert_eq!(next.object_at(1), Some(one));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_model_is_told_of_the_views_that_come_and_go() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let rows = shared_rows(&h, root, None);
    let told = views_told(&rows);
    let (first, list) = view_of(&h, root, &rows);
    let (second, _other) = view_of(&h, root, &rows);
    assert_eq!(*told.borrow(), [first, second]);
    list.set_source(e, Some(rows.clone()), None);
    assert_eq!(*told.borrow(), [first, second], "the same model");
    list.set_source(e, None, None);
    e.destroy_now(second);
    assert_eq!(*told.borrow(), [first, second, first, second]);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// The views `rows` is told of from now on, in order.
fn views_told(rows: &DelegateRows) -> Rc<RefCell<Vec<ObjectId>>> {
    let told: Rc<RefCell<Vec<ObjectId>>> = Rc::default();
    let log = told.clone();
    rows.listen_to_delegates(Rc::new(move |_: &Engine, news| {
        if let DelegateNews::Views(view) = news {
            log.borrow_mut().push(*view);
        }
    }));
    told
}

/// What `rows` tells of its delegates, the views left out.
fn news_of(rows: &dyn ItemModel) -> Rc<RefCell<Vec<DelegateNews>>> {
    let told: Rc<RefCell<Vec<DelegateNews>>> = Rc::default();
    let log = told.clone();
    rows.listen_to_delegates(Rc::new(move |_: &Engine, news| {
        if !matches!(news, DelegateNews::Views(_)) {
            log.borrow_mut().push(*news);
        }
    }));
    told
}

#[test]
fn a_model_is_told_of_the_views_of_a_proxy_that_come_and_go() {
    let h = engine();
    let (root, rows, proxy) = turned_around(&h);
    let e = &h.engine;
    let told = views_told(&rows);
    let (first, list, _) = view_over(&h, root, proxy.clone());
    let (second, _other, _) = view_over(&h, root, proxy.clone());
    assert_eq!(*told.borrow(), [first, second]);
    let (mut showing, mut both) = (e.views_showing(&*rows), [first, second]);
    showing.sort_unstable();
    both.sort_unstable();
    assert_eq!(showing, both);
    // The proxy's row 0 is their row 2.
    assert_eq!(e.row_shown(first, &*proxy, 0), Some(0));
    assert_eq!(e.row_shown(first, &*rows, 0), Some(2));
    assert_eq!(e.row_shown(first, &*rows, 3), None);

    list.set_source(e, None, None);
    e.destroy_now(second);
    assert_eq!(*told.borrow(), [first, second, first, second]);
    assert!(e.views_showing(&*rows).is_empty());
    assert_eq!(e.row_shown(first, &*rows, 0), None);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// A model that hands on the delegates of `behind`, which may hand on its
/// own: nothing refuses that in models written in Rust.
struct HandsOn {
    behind: RefCell<Weak<dyn ItemModel>>,
}

impl HandsOn {
    fn of(behind: Weak<dyn ItemModel>) -> Rc<HandsOn> {
        let behind = RefCell::new(behind);
        Rc::new(HandsOn { behind })
    }
}

impl ItemModel for HandsOn {
    fn row_count(&self) -> usize {
        3
    }
    fn role_names(&self) -> Vec<Atom> {
        Vec::new()
    }
    fn data(&self, _: &Engine, _: usize, _: &str) -> Value {
        Value::Undefined
    }
    fn delegates_from(&self) -> Option<Rc<dyn ItemModel>> {
        self.behind.borrow().upgrade()
    }
    fn row_behind(&self, row: usize) -> Option<usize> {
        Some(2 - row)
    }
}

#[test]
fn the_views_of_models_that_hand_on_each_other_are_found() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let rows = shared_rows(&h, root, None);
    let last = HandsOn::of(Weak::<HandsOn>::new());
    let behind: Rc<dyn ItemModel> = last.clone();
    let middle = HandsOn::of(Rc::downgrade(&behind));
    let behind: Rc<dyn ItemModel> = middle.clone();
    let first = HandsOn::of(Rc::downgrade(&behind));
    *last.behind.borrow_mut() = Rc::downgrade(&behind);
    let (view, _list, _) = view_over(&h, root, first.clone());

    assert_eq!(e.views_showing(&*first), [view]);
    assert_eq!(e.views_showing(&*last), [view]);
    assert_eq!(e.row_shown(view, &*first, 0), Some(0));
    assert_eq!(e.row_shown(view, &*middle, 0), Some(2));
    assert_eq!(e.row_shown(view, &*last, 0), Some(0));
    // It is in no chain that ends, nor in this one.
    assert!(e.views_showing(&*rows).is_empty());
    assert_eq!(e.row_shown(view, &*rows, 0), None);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_model_is_told_of_the_views_of_a_proxy_that_gets_or_loses_it() {
    let h = engine();
    let (root, rows, proxy) = turned_around(&h);
    let e = &h.engine;
    let pm = h.find(root, "pm");
    let source = h.get(pm, "model");
    let (taker_owner, _taker, placed) = taker_over(&h, root, rows.clone());
    placed.log.borrow_mut().clear();
    let (owner, list, _) = view_over(&h, root, proxy.clone());
    let (top, _) = list.request(e, 0, Urgency::Now).expect("row 0");
    // Out of sight, it is left to the list for as long as that has them.
    assert!(!list.release(e, top, false));
    assert!(placed.log.borrow().is_empty());

    let told = views_told(&rows);
    h.set(pm, "model", Value::Null);
    assert_eq!(*told.borrow(), [owner]);
    assert_eq!(e.views_showing(&*rows), [taker_owner]);
    assert_eq!(*placed.log.borrow(), ["added2"], "it went back");
    assert_eq!(rows.delegate_shower(e, top), Some(taker_owner));
    assert_eq!(list.count(), 0);

    h.set(pm, "model", source);
    assert_eq!(*told.borrow(), [owner, owner]);
    assert_eq!(list.request(e, 0, Urgency::Now).map(|r| r.0), Some(top));
    assert_eq!(rows.delegate_shower(e, top), Some(owner));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_view_shows_the_delegates_a_proxy_gets_later() {
    let h = engine();
    let (root, rows, proxy) = turned_around(&h);
    let e = &h.engine;
    let pm = h.find(root, "pm");
    let source = h.get(pm, "model");
    let labels = Labels::of(2);
    let plain = model_object(&h, root, &labels);
    for (key, first) in [(8, Value::Null), (9, Value::Object(plain))] {
        h.set(pm, "model", first);
        // Neither view was given a delegate, so they have no rows yet.
        let (_, list, _) = view_over(&h, root, proxy.clone());
        let (owner, each, _) = taker_over(&h, root, proxy.clone());
        labels.insert(e, 0, key);
        assert_eq!((list.count(), each.count()), (0, 0));
        assert_eq!(list.request(e, 0, Urgency::Now), None);

        h.set(pm, "model", source.clone());
        assert_eq!((list.count(), each.count()), (3, 3));
        let row = each.object_at(0).expect("row 0");
        assert_eq!(rows.shared_delegate(e, 2), Some((row, true)));
        assert_eq!(rows.delegate_shower(e, row), Some(owner));
        each.set_source(e, None, None);
        list.set_source(e, None, None);
    }
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_model_of_objects_tells_of_each_that_becomes_a_row_and_is_one_no_more() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let object = || e.create_native(QtObject::default(), Some(root)).unwrap();
    let (a, b, c) = (object(), object(), object());
    let rows = Rc::new(ObjectRows::default());
    let told = news_of(&*rows);
    let news = || std::mem::take(&mut *told.borrow_mut());
    for (i, o) in [a, b, c].into_iter().enumerate() {
        rows.insert(e, i, o);
    }
    assert_eq!(news(), [], "no view has one yet");

    let view = |owner| {
        let d = ViewDelegates::new(owner, Rc::new(Told::default()));
        d.set_source(e, Some(rows.clone()), None);
        d
    };
    let (first, second) = (view(object()), view(object()));
    first.request(e, 1, Urgency::Now);
    second.request(e, 1, Urgency::Now);
    assert_eq!(news(), [DelegateNews::Made(b)], "once, whoever has it");
    rows.move_rows(e, 1, 0, 1);
    assert_eq!(news(), []);
    rows.remove(e, 0, 1);
    assert_eq!(news(), [DelegateNews::Gone(b)]);
    rows.clear(e);
    assert_eq!(news(), [DelegateNews::Gone(a), DelegateNews::Gone(c)]);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_delegate_model_tells_everyone_who_listens_until_they_do_not() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let rows = shared_rows(&h, root, None);
    let told = news_of(&*rows);
    let count: Rc<Cell<u32>> = Rc::default();
    let other = count.clone();
    let id = rows.listen_to_delegates(Rc::new(move |_: &Engine, _| {
        other.set(other.get() + 1);
    }));
    let (_, list) = view_of(&h, root, &rows);
    let (one, _) = list.request(e, 1, Urgency::Now).expect("row 1");
    assert_eq!(
        *told.borrow(),
        [DelegateNews::Allocated(one), DelegateNews::Made(one)]
    );
    assert_eq!(count.get(), 3, "the view as well");
    rows.unlisten_to_delegates(id);
    list.set_source(e, None, None);
    e.process_deferred_deletes();
    assert_eq!(told.borrow().last(), Some(&DelegateNews::Gone(one)));
    assert_eq!(count.get(), 3);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// A proxy tells what its source tells of the rows, whichever source it
/// has, and of the views that show the proxy itself.
#[test]
fn a_sort_filter_proxy_tells_of_its_sources_delegates() {
    let h = engine();
    let e = &h.engine;
    let root = h.load(
        r#"import QtQuick
import QtQml.Models
Item {
  property Component mine: Component { QtObject { } }
  SortFilterProxyModel { objectName: "pm" }
}
"#,
    );
    let pm = h.find(root, "pm");
    let proxy = e.object_model(pm).expect("the proxy is a model");
    let told = news_of(&*proxy);
    let views = Rc::new(RefCell::new(Vec::new()));
    let log = views.clone();
    let id = proxy.listen_to_delegates(Rc::new(move |_: &Engine, news| {
        if let DelegateNews::Views(view) = news {
            log.borrow_mut().push(*view);
        }
    }));
    let owner = e.create_native(QtObject::default(), Some(root)).unwrap();
    let list = ViewDelegates::new(owner, Rc::new(Told::default()));
    let mut last = None;
    for source in 0..2 {
        let holder = e.create_native(QtObject::default(), Some(root)).unwrap();
        e.set_object_model(holder, Some(shared_rows(&h, root, None)))
            .unwrap();
        h.set(pm, "model", Value::Object(holder));
        list.set_source(e, Some(proxy.clone()), None);
        told.borrow_mut().clear();
        let (row, _) = list.request(e, 0, Urgency::Now).expect("row 0");
        assert_eq!(
            *told.borrow(),
            [DelegateNews::Allocated(row), DelegateNews::Made(row)],
            "source {source}"
        );
        last = Some(row);
    }
    assert_eq!(*views.borrow(), [owner], "the view shows the proxy, once");
    proxy.unlisten_to_delegates(id);
    list.set_source(e, None, None);
    e.process_deferred_deletes();
    assert_eq!(told.borrow().last().copied(), last.map(DelegateNews::Gone));
    assert_eq!(*views.borrow(), [owner]);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_replaced_list_lets_go_of_its_rows_and_gets_no_more() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let Behind {
        rows,
        list_owner,
        list,
        taker,
        placed,
        one,
        ..
    } = taker_behind_a_list(&h, root);

    e.put_out_of_use(list_owner, OutOfUse::UntilPlaced);
    // What it has stays until the rows are called back.
    assert_eq!(list.request(e, 1, Urgency::Now).map(|r| r.0), Some(one));
    rows.recall(e);
    assert_eq!(*placed.log.borrow(), ["added0", "added2", "added1"]);
    assert_eq!(rows.shared_delegate(e, 1), Some((one, true)));
    assert_eq!(list.request(e, 1, Urgency::Now), None);
    assert_eq!(list.request(e, 0, Urgency::Now), None);

    // Put somewhere, it is a list like any other.
    e.set_visual_parent(list_owner, Some(root)).unwrap();
    assert_eq!(list.request(e, 1, Urgency::Now).map(|r| r.0), Some(one));
    assert_eq!(taker.count(), 3);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// Delegates that do `then` once the first of them is told to go.
struct ThenDo<F> {
    placed: Placed,
    then: RefCell<Option<F>>,
}

impl<F: FnOnce(&Engine)> DelegateHost for ThenDo<F> {
    fn added(&self, e: &Engine, index: usize, object: ObjectId) {
        self.placed.added(e, index, object);
    }
    fn removed(&self, e: &Engine, index: usize, object: ObjectId) {
        self.placed.removed(e, index, object);
        let then = self.then.borrow_mut().take();
        if let Some(then) = then {
            then(e);
        }
    }
    fn count_changed(&self, _: &Engine, _: usize) {}
}

/// Four rows' delegates in an item that was replaced, called back, with
/// `then` done as the first goes: what they were told since, and which rows
/// have a delegate.
fn called_back(then: impl Fn(&Engine, &Labels, ObjectId) + 'static) -> (Vec<String>, Vec<bool>) {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let labels = Labels::of(4);
    let holder = model_object(&h, root, &labels);
    let rows = shared_rows(&h, root, e.object_model(holder));
    let owner = e.create_native(QtObject::default(), Some(root)).unwrap();
    let host = Rc::new(ThenDo {
        placed: Placed::default(),
        then: RefCell::new(Some(move |e: &Engine| then(e, &labels, owner))),
    });
    let repeater = Delegates::new(owner, host.clone(), RemovalOrder::FirstToLast);
    repeater.set_source(e, Some(rows.clone()), None);
    assert_eq!(repeater.objects().len(), 4);
    host.placed.log.borrow_mut().clear();

    e.put_out_of_use(owner, OutOfUse::UntilPlaced);
    rows.recall(e);
    let have = (0..repeater.count()).map(|i| repeater.object_at(i).is_some());
    let have = have.collect();
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
    (host.placed.log.take(), have)
}

#[test]
fn rows_that_change_while_they_are_called_back_all_go() {
    let (told, have) = called_back(|e, labels, _| labels.remove(e, 0, 1));
    assert_eq!(told, ["removed0", "removed0", "removed1", "removed2"]);
    assert_eq!(have, [false; 3]);

    let (told, have) = called_back(|e, labels, _| labels.insert(e, 0, 9));
    assert_eq!(told, ["removed0", "removed2", "removed3", "removed4"]);
    assert_eq!(have, [false; 5]);
}

#[test]
fn a_view_put_back_in_use_while_its_rows_are_called_back_has_them_all() {
    let (told, have) = called_back(|e, _, owner| e.put_in_use(owner));
    assert_eq!(told, ["removed0", "added0"]);
    assert_eq!(have, [true; 4]);
}

#[test]
fn a_list_in_what_was_replaced_is_called_back_while_it_has_its_place() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let Behind {
        rows,
        list_owner,
        list,
        taker,
        placed,
        one,
        ..
    } = taker_behind_a_list(&h, root);
    let around = e.create_native(QtObject::default(), Some(root)).unwrap();
    e.set_visual_parent(around, Some(root)).unwrap();
    e.set_visual_parent(list_owner, Some(around)).unwrap();

    // A list somewhere else keeps its rows.
    let elsewhere = e.create_native(QtObject::default(), Some(root)).unwrap();
    e.put_out_of_use(elsewhere, OutOfUse::UntilPlaced);
    rows.recall(e);
    assert_eq!(*placed.log.borrow(), ["added0", "added2"]);
    e.put_out_of_use(around, OutOfUse::UntilPlaced);
    rows.recall(e);
    assert_eq!(*placed.log.borrow(), ["added0", "added2", "added1"]);
    assert_eq!(rows.shared_delegate(e, 1), Some((one, true)));
    assert_eq!(list.request(e, 1, Urgency::Now), None);
    assert_eq!(taker.count(), 3);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_list_that_is_going_gets_no_rows() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let rows = shared_rows(&h, root, None);
    let (going, first) = view_of(&h, root, &rows);
    let (_, second) = view_of(&h, root, &rows);
    let (zero, _) = second.request(e, 0, Urgency::Now).expect("row 0");
    e.destroy(going);
    assert_eq!(first.request(e, 0, Urgency::Now), None);
    assert_eq!(first.request(e, 1, Urgency::Now), None);
    assert_eq!(second.request(e, 0, Urgency::Now).map(|r| r.0), Some(zero));
    e.process_deferred_deletes();
    assert!(e.is_alive(zero));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// The objects made for the rows, in the order they were allocated, and
/// those told to go.
#[derive(Default)]
struct Objects {
    allocated: RefCell<Vec<ObjectId>>,
    gone: RefCell<Vec<ObjectId>>,
}

fn objects_of(rows: &DelegateRows) -> Rc<Objects> {
    let objects = Rc::new(Objects::default());
    let (made, gone) = (objects.clone(), objects.clone());
    rows.on_allocated(Some(Rc::new(move |_: &Engine, _, o| {
        made.allocated.borrow_mut().push(o);
    })));
    rows.on_delegates(
        None,
        Some(Rc::new(move |_: &Engine, o| {
            gone.gone.borrow_mut().push(o);
        })),
    );
    objects
}

#[test]
fn a_row_whose_list_is_replaced_while_it_is_made_goes_once_made() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let rows = shared_rows(&h, root, None);
    let objects = objects_of(&rows);
    let (first_owner, first, first_told) = view_over(&h, root, rows.clone());
    let (_, second) = view_of(&h, root, &rows);
    assert_eq!(first.request(e, 1, Urgency::Later), None);
    assert!(first.is_pending(1));

    e.put_out_of_use(first_owner, OutOfUse::UntilPlaced);
    run_incubation(&h);
    let made = objects.allocated.borrow().clone();
    assert_eq!(made.len(), 1, "the job ran to its end");
    assert_eq!(*first_told.log.borrow(), ["alloc1", "destroy"]);
    assert_eq!(*objects.gone.borrow(), made);
    assert!(!first.is_pending(1));
    assert_eq!(first.object_at(1), None);
    assert_eq!(rows.shared_delegate(e, 1), None, "nobody has the row");
    e.process_deferred_deletes();
    assert!(!e.is_alive(made[0]));

    let (one, how) = second.request(e, 1, Urgency::Now).expect("row 1");
    assert_eq!(how, Made::Created);
    assert_eq!(rows.shared_delegate(e, 1), Some((one, true)));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_replaced_list_does_not_take_the_row_it_was_making_from_the_other() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let rows = shared_rows(&h, root, None);
    let objects = objects_of(&rows);
    let (first_owner, first) = view_of(&h, root, &rows);
    let (second_owner, second) = view_of(&h, root, &rows);
    assert_eq!(first.request(e, 1, Urgency::Later), None);
    e.put_out_of_use(first_owner, OutOfUse::UntilPlaced);
    let (one, _) = second.request(e, 1, Urgency::Now).expect("row 1");

    run_incubation(&h);
    let made = objects.allocated.borrow().clone();
    assert_eq!(made.len(), 2, "each list made one");
    assert_eq!(made[0], one);
    assert_eq!(*objects.gone.borrow(), [made[1]]);
    assert_eq!(first.object_at(1), None);
    assert_eq!(rows.shared_delegate(e, 1), Some((one, true)));
    assert_eq!(rows.delegate_shower(e, one), Some(second_owner));
    e.process_deferred_deletes();
    assert!(!e.is_alive(made[1]));
    assert!(e.is_alive(one));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_list_given_back_keeps_the_rows_the_other_list_took_in_step() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let labels = Labels::of(3);
    let holder = model_object(&h, root, &labels);
    let rows = shared_rows(&h, root, e.object_model(holder));
    let (first_owner, first) = view_of(&h, root, &rows);
    let (second_owner, second) = view_of(&h, root, &rows);
    let (one, _) = first.request(e, 1, Urgency::Now).expect("row 1");
    e.put_out_of_use(first_owner, OutOfUse::UntilPlaced);
    assert_eq!(second.request(e, 1, Urgency::Now).map(|r| r.0), Some(one));
    labels.insert(e, 0, 9);
    assert_eq!(h.num(one, "at"), 2.0);

    e.put_out_of_use(second_owner, OutOfUse::UntilPlaced);
    e.set_visual_parent(first_owner, Some(root)).unwrap();
    assert_eq!(first.request(e, 2, Urgency::Now).map(|r| r.0), Some(one));
    assert_eq!(h.num(one, "at"), 2.0);
    labels.insert(e, 0, 10);
    assert_eq!(h.num(one, "at"), 3.0);
    assert_eq!(first.object_at(3), Some(one));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_list_given_back_shows_the_objects_of_an_object_model_again() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  QtObject { objectName: "a" }
}
"#,
    );
    let e = &h.engine;
    let a = h.find(root, "a");
    let rows = Rc::new(ObjectRows::default());
    rows.insert(e, 0, a);
    let (first_owner, first, _) = view_over(&h, root, rows.clone());
    let (second_owner, second, _) = view_over(&h, root, rows.clone());
    assert_eq!(first.request(e, 0, Urgency::Now).map(|r| r.0), Some(a));
    e.put_out_of_use(first_owner, OutOfUse::UntilPlaced);
    assert_eq!(second.request(e, 0, Urgency::Now).map(|r| r.0), Some(a));
    assert_eq!(rows.delegate_shower(e, a), Some(second_owner));
    assert_eq!(first.request(e, 0, Urgency::Now), None);

    e.put_out_of_use(second_owner, OutOfUse::UntilPlaced);
    e.set_visual_parent(first_owner, Some(root)).unwrap();
    assert_eq!(first.request(e, 0, Urgency::Now).map(|r| r.0), Some(a));
    assert_eq!(rows.delegate_shower(e, a), Some(first_owner));
    assert_eq!(second.request(e, 0, Urgency::Now), None);
    second.release(e, a, false);
    first.release(e, a, false);
    e.process_deferred_deletes();
    assert_eq!(rows.delegate_shower(e, a), None);
    assert!(e.is_alive(a), "the model does not own it");
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// Rows of three behind a proxy that turns their order around: its row 0
/// is their row 2.
fn turned_around(h: &Harness) -> (ObjectId, Rc<DelegateRows>, Rc<dyn ItemModel>) {
    let root = h.load(
        r#"import QtQuick
import QtQml.Models
Item {
  property Component mine: Component { QtObject { property int at: index } }
  SortFilterProxyModel {
    objectName: "pm"
    sorters: [RoleSorter { roleName: "label"; sortOrder: Qt.DescendingOrder }]
  }
}
"#,
    );
    let e = &h.engine;
    let labels = model_object(h, root, &Labels::of(3));
    let rows = shared_rows(h, root, e.object_model(labels));
    let source = e.create_native(QtObject::default(), Some(root)).unwrap();
    e.set_object_model(source, Some(rows.clone())).unwrap();
    let pm = h.find(root, "pm");
    h.set(pm, "model", Value::Object(source));
    let proxy = e.object_model(pm).expect("the proxy is a model");
    assert_eq!(proxy.data(e, 0, "label").to_js_string().as_str(), "r2");
    (root, rows, proxy)
}

#[test]
fn a_row_goes_between_a_list_and_delegates_through_a_sorting_proxy() {
    let h = engine();
    let (root, rows, proxy) = turned_around(&h);
    let e = &h.engine;
    let (owner, _taker, placed) = taker_over(&h, root, proxy.clone());
    assert_eq!(*placed.log.borrow(), ["added0", "added1", "added2"]);
    placed.log.borrow_mut().clear();
    let (list_owner, list, _) = view_over(&h, root, proxy.clone());
    let (top, _) = list.request(e, 0, Urgency::Now).expect("row 0");
    assert_eq!(rows.shared_delegate(e, 2), Some((top, true)));
    assert_eq!(proxy.delegate_shower(e, top), Some(list_owner));
    assert_eq!(h.num(top, "at"), 0.0);

    // Scrolled out of sight it is left to the list, which has it again.
    assert!(!list.release(e, top, false));
    assert!(placed.log.borrow().is_empty());
    assert_eq!(list.request(e, 0, Urgency::Now).map(|r| r.0), Some(top));
    assert!(!list.release(e, top, false));
    list.set_source(e, None, None);
    assert_eq!(*placed.log.borrow(), ["added0"]);
    assert_eq!(proxy.delegate_shower(e, top), Some(owner));
    assert_eq!(h.num(top, "at"), 0.0);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_list_given_back_shows_its_rows_again_through_a_sorting_proxy() {
    let h = engine();
    let (root, rows, proxy) = turned_around(&h);
    let e = &h.engine;
    let (first_owner, first, _) = view_over(&h, root, proxy.clone());
    let (second_owner, second, _) = view_over(&h, root, proxy.clone());
    let (top, _) = first.request(e, 0, Urgency::Now).expect("row 0");
    e.put_out_of_use(first_owner, OutOfUse::UntilPlaced);
    assert_eq!(second.request(e, 0, Urgency::Now).map(|r| r.0), Some(top));
    assert_eq!(first.request(e, 0, Urgency::Now), None);

    e.put_out_of_use(second_owner, OutOfUse::UntilPlaced);
    e.set_visual_parent(first_owner, Some(root)).unwrap();
    assert_eq!(first.request(e, 0, Urgency::Now).map(|r| r.0), Some(top));
    assert_eq!(rows.delegate_shower(e, top), Some(first_owner));
    assert_eq!(rows.shared_delegate(e, 2), Some((top, true)));
    assert_eq!(h.num(top, "at"), 0.0);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_list_given_back_shows_the_rows_the_other_list_took() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let rows = shared_rows(&h, root, None);
    let (first_owner, first) = view_of(&h, root, &rows);
    let (second_owner, second) = view_of(&h, root, &rows);
    let (one, _) = first.request(e, 1, Urgency::Now).expect("row 1");
    e.put_out_of_use(first_owner, OutOfUse::UntilPlaced);
    assert_eq!(second.request(e, 1, Urgency::Now).map(|r| r.0), Some(one));
    assert_eq!(first.request(e, 1, Urgency::Now), None);

    e.put_out_of_use(second_owner, OutOfUse::UntilPlaced);
    e.set_visual_parent(first_owner, Some(root)).unwrap();
    assert_eq!(first.request(e, 1, Urgency::Now).map(|r| r.0), Some(one));
    assert_eq!(second.request(e, 1, Urgency::Now), None);
    // One row, one hold each: it goes with the last.
    assert!(!second.release(e, one, false));
    assert!(e.is_alive(one));
    first.release(e, one, false);
    e.process_deferred_deletes();
    assert!(!e.is_alive(one));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_replaced_repeater_gets_the_rows_that_came_meanwhile_when_it_is_put_back() {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let labels = Labels::of(2);
    let holder = model_object(&h, root, &labels);
    let rows = shared_rows(&h, root, e.object_model(holder));
    let owner = e.create_native(QtObject::default(), Some(root)).unwrap();
    let placed = Rc::new(Placed::default());
    let repeater = Delegates::new(owner, placed.clone(), RemovalOrder::FirstToLast);
    repeater.set_source(e, Some(rows.clone()), None);
    placed.log.borrow_mut().clear();

    e.put_out_of_use(owner, OutOfUse::UntilPutBack);
    labels.insert(e, 2, 9);
    assert!(placed.log.borrow().is_empty());
    assert_eq!(rows.shared_delegate(e, 2), None);
    assert_eq!(
        repeater.count(),
        3,
        "how many rows there are is the model's"
    );

    e.put_in_use(owner);
    assert_eq!(*placed.log.borrow(), ["added2"]);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// A repeater in an item of its own inside one that was replaced: `leave`
/// takes the item it is in (the second) out of the replaced one (the
/// first), and the repeater gets the row that came meanwhile once that item
/// is in one in use, no sooner.
fn a_repeater_leaves_what_was_replaced(leave: impl Fn(&Engine, ObjectId, ObjectId)) {
    let h = engine();
    let root = h.load(SHARED);
    let e = &h.engine;
    let labels = Labels::of(2);
    let holder = model_object(&h, root, &labels);
    let rows = shared_rows(&h, root, e.object_model(holder));
    let item = || e.create_native(QtObject::default(), Some(root)).unwrap();
    let (replaced, wrapper, owner, used) = (item(), item(), item(), item());
    e.set_visual_parent(wrapper, Some(replaced)).unwrap();
    e.set_visual_parent(owner, Some(wrapper)).unwrap();
    let placed = Rc::new(Placed::default());
    let repeater = Delegates::new(owner, placed.clone(), RemovalOrder::FirstToLast);
    repeater.set_source(e, Some(rows), None);
    e.put_out_of_use(replaced, OutOfUse::UntilPutBack);
    labels.insert(e, 2, 9);
    placed.log.borrow_mut().clear();

    leave(e, replaced, wrapper);
    assert!(placed.log.borrow().is_empty(), "it has no place yet");
    labels.insert(e, 3, 10);
    assert!(placed.log.borrow().is_empty(), "it has no place yet");
    e.set_visual_parent(wrapper, Some(used)).unwrap();
    assert_eq!(*placed.log.borrow(), ["added2", "added3"]);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_repeater_moved_out_of_what_was_replaced_gets_the_rows_that_came_meanwhile() {
    a_repeater_leaves_what_was_replaced(|_, _, _| {});
    a_repeater_leaves_what_was_replaced(|e, _, wrapper| {
        e.set_visual_parent(wrapper, None).unwrap();
    });
}

#[test]
fn a_repeater_that_outlives_what_was_replaced_gets_the_rows_that_came_meanwhile() {
    a_repeater_leaves_what_was_replaced(|e, replaced, _| {
        e.destroy_now(replaced);
    });
}

#[test]
fn a_replaced_list_lets_go_of_the_objects_of_an_object_model() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  QtObject { objectName: "a" }
}
"#,
    );
    let e = &h.engine;
    let a = h.find(root, "a");
    let rows = Rc::new(ObjectRows::default());
    rows.insert(e, 0, a);
    let owner = e.create_native(QtObject::default(), Some(root)).unwrap();
    let list = ViewDelegates::new(owner, Rc::new(Told::default()));
    list.set_source(e, Some(rows.clone()), None);
    assert_eq!(list.request(e, 0, Urgency::Now).map(|r| r.0), Some(a));

    e.put_out_of_use(owner, OutOfUse::UntilPutBack);
    rows.recall(e);
    assert_eq!(rows.shared_delegate(e, 0), None, "nobody holds it");
    assert_eq!(list.request(e, 0, Urgency::Now), None);
    assert!(e.is_alive(a), "the model does not own it");
    e.put_in_use(owner);
    assert_eq!(list.request(e, 0, Urgency::Now).map(|r| r.0), Some(a));
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn an_object_gets_named_values_in_its_context() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property Component plain: Component { QtObject { property string text: "s-" + section } }
  property Component strict: Component {
    QtObject { required property string section; property string text: "r-" + section }
  }
}
"#,
    );
    let e = &h.engine;
    for (name, expected) in [("plain", "s-fruit"), ("strict", "r-fruit")] {
        let Value::Object(component) = h.get(root, name) else {
            panic!("no component");
        };
        let mut parented = None;
        let made = e
            .create_in_context(
                component,
                Some(root),
                &[("section", Value::from("fruit"))],
                |_, o| parented = Some(o),
            )
            .unwrap();
        assert_eq!(parented, Some(made));
        assert_eq!(h.get(made, "text"), Value::from(expected));
    }
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

/// Asks for the row again from inside the make of its delegate, as a
/// binding reading `itemAtIndex` or a layout pass of the view would.
#[derive(Default)]
struct AsksAgain {
    delegates: RefCell<Option<ViewDelegates>>,
    inner: RefCell<Vec<Option<(ObjectId, Made)>>>,
}

impl ViewHost for AsksAgain {
    fn allocated(&self, e: &Engine, index: usize, _: ObjectId) {
        let d = self.delegates.borrow().clone().expect("the view is set");
        let got = d.request(e, index, Urgency::Now);
        self.inner.borrow_mut().push(got);
    }
    fn changed(&self, _: &Engine, _: &ModelChange, _: &[(usize, ObjectId)]) {}
}

#[test]
fn a_row_asked_for_while_its_delegate_is_made_is_made_once() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  property Component c: Component {
    QtObject { property string text: label; property int row: index }
  }
}
"#,
    );
    let Value::Object(component) = h.get(root, "c") else {
        panic!("no component");
    };
    let labels = Labels::of(3);
    let holder = model_object(&h, root, &labels);
    let host = Rc::new(AsksAgain::default());
    let delegates = ViewDelegates::new(root, host.clone());
    *host.delegates.borrow_mut() = Some(delegates.clone());
    let model = h.engine.object_model(holder);
    delegates.set_source(&h.engine, model, Some(component));
    let before = h.engine.children(root).len();
    let (obj, made) = delegates
        .request(&h.engine, 1, Urgency::Now)
        .expect("row 1 has a delegate");
    assert_eq!(made, Made::Created);
    // The ask from inside the make gets nothing, not a second delegate.
    assert_eq!(*host.inner.borrow(), [None]);
    assert_eq!(delegates.created(), 1);
    assert_eq!(delegates.live().len(), 1);
    assert_eq!(delegates.object_at(1), Some(obj));
    assert_eq!(
        delegates.request(&h.engine, 1, Urgency::Now),
        Some((obj, Made::Existing))
    );
    assert_eq!(
        h.engine.children(root).len(),
        before + 1,
        "no second delegate"
    );
    *host.delegates.borrow_mut() = None;
}

/// A view of `rows` labels shown by `delegate`, told to `host`.
fn view_with(rows: usize, delegate: &str, host: Rc<dyn ViewHost>) -> (Harness, ViewDelegates) {
    let h = engine();
    let root = h.load(&format!(
        "import QtQuick\nItem {{\n  property Component c: Component {{\n    {delegate}\n  }}\n}}\n"
    ));
    let Value::Object(component) = h.get(root, "c") else {
        panic!("no component");
    };
    let labels = Labels::of(rows);
    let holder = model_object(&h, root, &labels);
    let delegates = ViewDelegates::new(root, host);
    let model = h.engine.object_model(holder);
    delegates.set_source(&h.engine, model, Some(component));
    (h, delegates)
}

#[test]
fn a_delegate_a_full_heap_cut_short_is_told_gone_before_it_goes() {
    let host = Rc::new(Told::default());
    let (h, delegates) = view_with(
        3,
        "QtObject { property int row: index; Component.onCompleted: { \
         const a = []; for (let i = 0; i < 200000; i++) a.push({ i: i, s: 'x' + i }) } }",
        host.clone(),
    );
    let e = &h.engine;
    e.eval_js("1").expect("scripts run");
    assert!(e.collect_garbage());
    let held = e.script_memory().expect("scripts run").bytes;
    assert!(e.set_script_heap_limit(Some(held + 64 * 1024)));
    assert_eq!(delegates.request(e, 1, Urgency::Now), None);
    assert_eq!(delegates.request(e, 2, Urgency::Later), None);
    run_incubation(&h);
    // The view was told of each one when it was allocated, so it hears
    // that each goes, made at once or later.
    let told = std::mem::take(&mut *host.log.borrow_mut());
    assert_eq!(told, ["alloc1", "destroy", "alloc2", "destroy"]);
    assert!(e.set_script_heap_limit(None));
    h.warnings();
}

/// Panics the first time it is told of a delegate, as a view's own code
/// with a bug in it would.
#[derive(Default)]
struct PanicsOnce {
    panicked: Cell<bool>,
    allocated: Cell<Option<ObjectId>>,
}

impl ViewHost for PanicsOnce {
    fn allocated(&self, _: &Engine, index: usize, obj: ObjectId) {
        self.allocated.set(Some(obj));
        if !self.panicked.replace(true) {
            panic!("no row {index} today");
        }
    }
    fn changed(&self, _: &Engine, _: &ModelChange, _: &[(usize, ObjectId)]) {}
}

const ROW: &str = "QtObject { property int row: index }";

#[test]
fn a_delegate_whose_make_panicked_is_made_again_later() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    let host = Rc::new(PanicsOnce::default());
    let (h, delegates) = view_with(3, ROW, host.clone());
    let e = &h.engine;
    assert_eq!(e.next_timer_deadline(), None);
    let asked = catch_unwind(AssertUnwindSafe(|| delegates.request(e, 1, Urgency::Now)));
    assert!(asked.is_err(), "the panic goes on");
    let half = host.allocated.get().expect("it was allocated");
    assert!(e.is_going(half), "what was made of it goes");
    assert!(
        e.next_timer_deadline().is_some(),
        "it is made again, not never"
    );
    h.pass_ms(60_000);
    let (made, how) = delegates.request(e, 1, Urgency::Now).expect("row 1");
    assert_eq!(how, Made::Created);
    assert_eq!(h.num(made, "row"), 1.0);
    h.warnings();
}

#[test]
fn a_delegate_made_later_whose_view_panicked_leaves_nothing_behind() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    let host = Rc::new(PanicsOnce::default());
    let (h, delegates) = view_with(3, ROW, host.clone());
    let e = &h.engine;
    assert_eq!(delegates.request(e, 1, Urgency::Later), None);
    let stepped = catch_unwind(AssertUnwindSafe(|| run_incubation(&h)));
    assert!(stepped.is_err(), "the panic goes on");
    let half = host.allocated.get().expect("it was allocated");
    // Told of after the root existed: the step's unwind destroys it.
    assert!(!e.is_alive(half), "what was made of it went");
    h.warnings();
}

#[test]
fn a_delegate_forced_through_a_panic_still_tells_the_view_of_the_next() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    let host = Rc::new(PanicsOnce::default());
    let told = Rc::new(Told::default());
    let both: Rc<dyn ViewHost> = Rc::new(Both(host.clone(), told.clone()));
    let (h, delegates) = view_with(3, ROW, both);
    let e = &h.engine;
    assert_eq!(delegates.request(e, 1, Urgency::Later), None);
    // Needed now: the job is finished early, and it panics.
    let asked = catch_unwind(AssertUnwindSafe(|| delegates.request(e, 1, Urgency::Now)));
    assert!(asked.is_err(), "the panic goes on");
    told.log.borrow_mut().clear();
    // A later delegate made in the queue is told ready, as it is when
    // nothing was forced.
    assert_eq!(delegates.request(e, 2, Urgency::Later), None);
    run_incubation(&h);
    assert!(
        told.log.borrow().contains(&"ready2".to_string()),
        "{:?}",
        told.log.borrow()
    );
    h.warnings();
}

/// Tells two hosts.
struct Both(Rc<PanicsOnce>, Rc<Told>);

impl ViewHost for Both {
    fn allocated(&self, e: &Engine, index: usize, obj: ObjectId) {
        self.1.allocated(e, index, obj);
        self.0.allocated(e, index, obj);
    }
    fn ready(&self, e: &Engine, index: usize, obj: ObjectId) {
        self.1.ready(e, index, obj);
    }
    fn changed(&self, e: &Engine, change: &ModelChange, gone: &[(usize, ObjectId)]) {
        self.1.changed(e, change, gone);
    }
    fn destroying(&self, e: &Engine, obj: ObjectId) {
        self.1.destroying(e, obj);
    }
}
