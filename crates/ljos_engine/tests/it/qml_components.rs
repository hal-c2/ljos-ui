//! Components: file components, inline components, required properties,
//! completion order, `Component.createObject` and incremental creation.

use std::cell::Cell;
use std::rc::Rc;

use crate::support;

use ljos_engine::{
    CreationHandle, CreationJob, EngineError, LjosObject, ObjectFlags, ObjectId, QtObject,
    SignalIndex, Value,
};
use ljos_runtime::{Lane, ProcId};
use support::engine;

#[test]
fn on_completed_runs_in_qts_order() {
    let h = engine();
    h.files(&[
        (
            "Foo",
            r#"import QtQuick
Item { Component.onCompleted: console.log("foo root")
  Item { Component.onCompleted: console.log("foo child") } }
"#,
        ),
        (
            "Main",
            r#"import QtQuick
Item {
    Component.onCompleted: console.log("root")
    Item { Component.onCompleted: console.log("a")
        Item { Component.onCompleted: console.log("a1") }
        Item { Component.onCompleted: console.log("a2") }
    }
    Item { Component.onCompleted: console.log("b") }
    Foo { Component.onCompleted: console.log("foo use") }
}
"#,
        ),
    ]);
    h.engine.create_from_url("Main", None, vec![]).unwrap();
    // Checked with qml6: each object before its children, the last child
    // first, and a component's own handler before its user's.
    assert_eq!(
        h.log(),
        vec![
            "root",
            "foo root",
            "foo use",
            "foo child",
            "b",
            "a",
            "a2",
            "a1"
        ]
    );
}

#[test]
fn a_file_component_is_a_type_with_its_own_properties() {
    let h = engine();
    h.files(&[
        (
            "Button",
            r#"import QtQuick
Item {
  id: me
  property string label: "?"
  property int clicks: 0
  signal clicked()
  onClicked: clicks++
  width: label.length * 10
}
"#,
        ),
        (
            "Main",
            r#"import QtQuick
Item {
  Button { id: b; objectName: "b"; label: "four" }
  property int total: b.clicks
}
"#,
        ),
    ]);
    let root = h.engine.create_from_url("Main", None, vec![]).unwrap();
    let b = h.find(root, "b");
    assert_eq!(h.num(b, "width"), 40.0);
    h.engine.emit_by_name(b, "clicked", &[]).unwrap();
    h.engine.emit_by_name(b, "clicked", &[]).unwrap();
    assert_eq!(h.num(root, "total"), 2.0);
    assert_eq!(h.engine.meta_of(b).unwrap().name.as_str(), "Button");
}

#[test]
fn a_property_typed_through_an_import_namespace_holds_an_object() {
    let h = engine();
    h.files(&[
        (
            "Holder",
            r#"import QtQuick as Q
Q.Item { property Q.Item target }
"#,
        ),
        (
            "Main",
            r#"import QtQuick
Item {
  Item { id: other; objectName: "other" }
  Holder { id: holder; target: other }
  property bool held: holder.target === other
}
"#,
        ),
    ]);
    let root = h.engine.create_from_url("Main", None, vec![]).unwrap();
    assert!(matches!(h.get(root, "held"), Value::Bool(true)));
    let log = h.log();
    assert!(
        !log.iter().any(|l| l.contains("Unable to assign")),
        "{log:?}"
    );
}

#[test]
fn ids_of_a_file_component_are_private_to_it() {
    let h = engine();
    h.files(&[
        (
            "Inner",
            "import QtQuick\nItem { id: box; property int v: 1; property int w: box.v * 2 }\n",
        ),
        (
            "Main",
            "import QtQuick\nItem { id: box; property int v: 10\n  Inner { objectName: \"i\" } }\n",
        ),
    ]);
    let root = h.engine.create_from_url("Main", None, vec![]).unwrap();
    let i = h.find(root, "i");
    assert_eq!(h.num(i, "w"), 2.0);
}

#[test]
fn inline_components_and_required_properties() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  component Cell: Item { required property int n; width: n * 2 }
  Cell { objectName: "c"; n: 4 }
}
"#,
    );
    let c = h.find(root, "c");
    assert_eq!(h.num(c, "width"), 8.0);
}

#[test]
fn a_missing_required_property_is_an_error() {
    let h = engine();
    h.files(&[(
        "Main",
        "import QtQuick\nItem {\n  required property int n\n}\n",
    )]);
    let before = h.engine.object_count();
    let err = h.engine.create_from_url("Main", None, vec![]).unwrap_err();
    assert!(
        matches!(&err, EngineError::RequiredNotSet(m)
            if m == "file:///Main.qml:3:3: Required property n was not initialized"),
        "{err:?}"
    );
    // Each line says it whole: the error reads as its lines, once.
    assert_eq!(
        err.to_string(),
        "file:///Main.qml:3:3: Required property n was not initialized"
    );
    assert_eq!(h.engine.object_count(), before);
    // Given as an initial property, it is set.
    let root = h
        .engine
        .create_from_url("Main", None, vec![("n".into(), Value::Int(3))])
        .unwrap();
    assert_eq!(h.num(root, "n"), 3.0);
}

#[test]
fn objects_are_completed_once_created() {
    let h = engine();
    let root = h.load("import QtQuick\nItem { Item { objectName: \"k\" } }\n");
    let k = h.find(root, "k");
    assert!(
        h.engine
            .flags(root)
            .unwrap()
            .contains(ObjectFlags::COMPLETED)
    );
    assert!(h.engine.flags(k).unwrap().contains(ObjectFlags::COMPLETED));
}

#[test]
fn component_create_object_makes_instances_with_properties() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  id: root
  property int base: 5
  property var made: []
  Component {
    id: comp
    Item { property int n; width: n + root.base }
  }
  function make(n) {
    var o = comp.createObject(root, { n: n })
    made = made.concat([o])
    return o.width
  }
  property int status: comp.status
}
"#,
    );
    assert_eq!(h.num(root, "status"), 1.0);
    let w = h
        .engine
        .invoke_by_name(root, "make", &[Value::Int(3)])
        .unwrap();
    assert_eq!(w.to_number(), 8.0);
    let kids = h.engine.visual_children(root);
    assert_eq!(kids.len(), 1);
    h.set(root, "base", Value::Int(10));
    assert_eq!(h.num(kids[0], "width"), 13.0);
    assert!(h.warnings().is_empty());
}

#[test]
fn a_component_from_a_url_is_created_with_initial_properties() {
    let h = engine();
    h.files(&[
        (
            "Label",
            "import QtQuick\nItem { property string text; width: text.length }\n",
        ),
        ("Main", "import QtQuick\nItem {}\n"),
    ]);
    let root = h.engine.create_from_url("Main", None, vec![]).unwrap();
    let l = h
        .engine
        .create_from_url(
            "Label",
            Some(root),
            vec![("text".into(), Value::from("hello"))],
        )
        .unwrap();
    assert_eq!(h.num(l, "width"), 5.0);
    assert_eq!(h.engine.visual_parent(l), Some(root));
    assert_eq!(h.engine.owner(l), Some(root));
}

#[test]
fn destroy_from_js_removes_the_object() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  Item { id: kid; objectName: "kid" }
  property bool gone: false
  function drop() { kid.destroy() }
}
"#,
    );
    let kid = h.find(root, "kid");
    h.engine.invoke_by_name(root, "drop", &[]).unwrap();
    // Deferred, as in Qt: gone once control returns to the event loop.
    h.pass_ms(0);
    assert!(!h.engine.is_alive(kid));
}

#[test]
fn incremental_creation_yields_and_finishes() {
    let h = engine();
    let mut src = String::from("import QtQuick\nItem {\n  property int sum: 0\n");
    for i in 0..50 {
        src.push_str(&format!("  Item {{ width: {i} }}\n"));
    }
    src.push_str("  Component.onCompleted: console.log(\"done\")\n}\n");
    h.files(&[("Main", &src)]);
    let (mut job, handle) = h.engine.make_later(
        ljos_engine::Request::url("Main").parent(None),
        Lane::Visible,
        ProcId::new(0, 0),
    );
    let mut steps = 0;
    loop {
        // A slice that is spent after every object.
        match job.step(&|| true) {
            ljos_runtime::JobPoll::Done => break,
            ljos_runtime::JobPoll::Yield => steps += 1,
            ljos_runtime::JobPoll::Failed(f) => panic!("{f:?}"),
        }
        assert!(h.log().is_empty(), "completion runs at the end");
    }
    assert!(steps > 10, "{steps}");
    let root = handle.result().unwrap().unwrap();
    assert_eq!(h.engine.visual_children(root).len(), 50);
    assert_eq!(h.log(), vec!["done"]);
}

/// A parent with fifty children, and a `Component` of the same.
const MANY: &str = r#"import QtQuick
Item {
  Component {
    id: comp
    Item {
      objectName: "made"
      property int n: 0
      Item {} Item {} Item {} Item {} Item {} Item {} Item {} Item {}
      Component.onCompleted: console.log("done " + n)
    }
  }
  property Component c: comp
}
"#;

#[test]
fn a_job_makes_an_object_from_a_component_and_reports_it() {
    let h = engine();
    let root = h.load(MANY);
    let comp = h.get(root, "c").as_object().unwrap();
    let seen = std::rc::Rc::new(std::cell::RefCell::new(None));
    let s = seen.clone();
    let (job, handle) = h.engine.make_later(
        ljos_engine::Request::component(comp)
            .parent(Some(root))
            .props(
                vec![("n".into(), Value::Int(4))],
                ljos_engine::Initial::Native,
            ),
        Lane::Visible,
        ProcId::new(0, 0),
    );
    let mut job = job.on_done(move |_, r| *s.borrow_mut() = Some(r.clone()));
    assert_eq!(handle.progress(), 0.0);
    let mut yields = 0;
    while matches!(job.step(&|| true), ljos_runtime::JobPoll::Yield) {
        yields += 1;
        assert!(seen.borrow().is_none());
    }
    assert!(yields > 4, "{yields}");
    let made = handle.result().unwrap().unwrap();
    assert_eq!(*seen.borrow(), Some(Ok(made)));
    assert_eq!(handle.progress(), 1.0);
    assert_eq!(h.num(made, "n"), 4.0);
    assert_eq!(h.engine.owner(made), Some(root));
    assert_eq!(h.log(), vec!["done 4"]);
}

#[test]
fn a_cancelled_job_leaves_nothing_behind() {
    let h = engine();
    let root = h.load(MANY);
    let comp = h.get(root, "c").as_object().unwrap();
    let before = h.engine.object_count();
    let called = std::rc::Rc::new(std::cell::Cell::new(false));
    let c = called.clone();
    let (job, handle) = h.engine.make_later(
        ljos_engine::Request::component(comp).parent(Some(root)),
        Lane::Visible,
        ProcId::new(0, 0),
    );
    let mut job = job.on_done(move |_, _| c.set(true));
    for _ in 0..4 {
        assert!(matches!(job.step(&|| true), ljos_runtime::JobPoll::Yield));
    }
    assert!(h.engine.object_count() > before, "the object is half made");
    handle.cancel();
    assert!(matches!(job.step(&|| true), ljos_runtime::JobPoll::Done));
    assert_eq!(h.engine.object_count(), before);
    assert!(h.engine.visual_children(root).is_empty());
    assert!(handle.result().unwrap().is_err());
    assert!(!called.get(), "nobody waits for a cancelled job");
    assert!(h.log().is_empty(), "it never completed");
}

#[test]
fn a_job_whose_parent_died_ends_with_an_error() {
    let h = engine();
    let root = h.load(MANY);
    let comp = h.get(root, "c").as_object().unwrap();
    let holder = h.engine.create_by_name("QtQuick", "Item", None).unwrap();
    let (mut job, handle) = h.engine.make_later(
        ljos_engine::Request::component(comp).parent(Some(holder)),
        Lane::Visible,
        ProcId::new(0, 0),
    );
    for _ in 0..3 {
        assert!(matches!(job.step(&|| true), ljos_runtime::JobPoll::Yield));
    }
    h.engine.destroy_now(holder);
    assert!(matches!(job.step(&|| true), ljos_runtime::JobPoll::Done));
    assert_eq!(handle.result(), Some(Err(EngineError::DeadObject(holder))));
}

#[test]
fn queued_jobs_wake_the_host_and_do_not_keep_the_engine() {
    let h = engine();
    let root = h.load(MANY);
    let comp = h.get(root, "c").as_object().unwrap();
    let woke = std::rc::Rc::new(std::cell::Cell::new(0));
    let w = woke.clone();
    h.engine.set_timer_wake(move || w.set(w.get() + 1));
    let (job, handle) = h.engine.make_later(
        ljos_engine::Request::component(comp).parent(Some(root)),
        Lane::Visible,
        ProcId::new(0, 0),
    );
    assert!(!h.engine.has_incubations());
    h.engine.incubate(job);
    assert_eq!(woke.get(), 1);
    assert!(h.engine.has_incubations());
    let mut jobs = h.engine.take_incubations();
    assert_eq!(jobs.len(), 1);
    assert!(!h.engine.has_incubations());
    // A job outlives its engine without keeping it alive.
    drop(h);
    assert!(matches!(
        jobs[0].step(&|| false),
        ljos_runtime::JobPoll::Done
    ));
    assert!(handle.result().unwrap().is_err());
}

#[test]
fn a_file_that_uses_a_missing_module_is_rejected() {
    let h = engine();
    h.files(&[("Main", "import QtQuick\nItem {}\n")]);
    // Loading succeeds when the module exists.
    assert!(h.engine.create_from_url("Main", None, vec![]).is_ok());
    let err = h.engine.create_from_url("Nope", None, vec![]).unwrap_err();
    assert!(err.to_string().contains("No such file"), "{err}");
}

/// An engine with `Ljos.Ui`'s `Item` and no other module of the prelude.
fn engine_with_ljos_ui_alone() -> support::Harness {
    let h = engine();
    h.engine
        .register_module(ljos_engine::module!("Ljos.Ui" 1.0 => [support::Item]));
    h
}

#[test]
fn a_ljos_file_loads_on_a_program_without_a_module_of_its_prelude() {
    // The prelude is what a `.ljos` file may name, not what it needs
    // (docs/DIALECT.md §4.24): a program built without `Ljos.Layout`
    // still loads a file that names nothing of it.
    let h = engine_with_ljos_ui_alone();
    h.files(&[("Main.ljos", "Item {\n    property int n: 2\n}\n")]);
    let root = h
        .engine
        .create_from_url("Main", None, vec![])
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(h.num(root, "n"), 2.0);
    assert!(h.warnings().is_empty(), "{:?}", h.warnings());
}

#[test]
fn a_type_of_a_prelude_module_the_program_lacks_is_said_where_named() {
    let h = engine_with_ljos_ui_alone();
    h.files(&[("Main.ljos", "Item {\n    Row { }\n}\n")]);
    let err = h.engine.create_from_url("Main", None, vec![]).unwrap_err();
    assert!(err.to_string().contains("Row"), "{err}");
}

#[test]
fn a_type_a_left_out_part_brings_says_what_brings_it() {
    // A crate built without one of its parts (ljos_platform without its
    // workers) registers the module and says what brings the type.
    let h = engine_with_ljos_ui_alone();
    h.engine
        .register_type_hint("Ljos.Ui", "Gauge", "the `gauges` feature brings it");
    let err = h
        .engine
        .create_by_name("Ljos.Ui", "Gauge", None)
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "type \"Gauge\" is not in module \"Ljos.Ui\": the `gauges` feature brings it"
    );
    let err = h
        .engine
        .create_by_name("Ljos.Ui", "Dial", None)
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "type \"Dial\" is not in module \"Ljos.Ui\"",
        "a type no hint names is said as before"
    );
}

#[test]
fn a_file_without_the_prelude_needs_every_module_it_imports() {
    // `pragma Prelude: none` makes `import Ljos.Layout` the file's own
    // line, as it is in a `.qml` file.
    let h = engine_with_ljos_ui_alone();
    h.files(&[(
        "Main.ljos",
        "pragma Prelude: none\nimport Ljos.Ui\nimport Ljos.Layout\nItem { }\n",
    )]);
    let err = h.engine.create_from_url("Main", None, vec![]).unwrap_err();
    assert!(
        err.to_string()
            .contains("module \"Ljos.Layout\" is not installed"),
        "{err}"
    );
}

/// Loads `source`, runs `drop()` and the deferred deletes, and returns
/// what the handlers wrote to `events`.
fn events_after_drop(source: &str) -> String {
    let h = engine();
    let root = h.load(source);
    h.engine.invoke_by_name(root, "drop", &[]).unwrap();
    assert_eq!(
        h.get(root, "events"),
        Value::from(""),
        "destroy() is deferred"
    );
    h.engine.process_deferred_deletes();
    assert!(h.warnings().is_empty());
    h.get(root, "events").to_js_string().to_string()
}

#[test]
fn destroying_a_component_instance_tells_children_before_parents() {
    let events = events_after_drop(
        r#"import QtQuick
Item {
  id: root
  property string events: ""
  Component {
    id: comp
    Item {
      id: top
      Component.onDestruction: root.events += "top" + top.children.length + (top.parent === root) + " "
      Item {
        Component.onDestruction: root.events += "middle "
        Item { Component.onDestruction: root.events += "bottom " }
      }
      QtObject { Component.onDestruction: root.events += "plain " }
    }
  }
  property var made: comp.createObject(root)
  function drop() { made.destroy() }
}
"#,
    );
    // Everything is still in place while the handlers run.
    assert_eq!(events, "bottom middle plain top1true ");
}

const LEAVES: &str = r#"import QtQuick
Item {
  id: root
  property string events: ""
  component Leaf: Item {
    property string name
    Component.onDestruction: root.events += name + " "
    Item { Component.onDestruction: root.events += parent.name + ".inner " }
  }
  Component {
    id: comp
    Item {
      Component.onDestruction: root.events += "top "
      Leaf { name: "first"; Component.onDestruction: root.events += "(first) " }
      Item {
        objectName: "inline"
        Component.onDestruction: root.events += "inline "
        Leaf { name: "second" }
      }
    }
  }
  property var made: comp.createObject(root)
  function drop() { DROP.destroy() }
}
"#;

#[test]
fn nested_component_instances_are_told_after_the_file_that_uses_them() {
    // The youngest instance first; an instance's root is told with its
    // own component, handlers written at the place of use included.
    assert_eq!(
        events_after_drop(&LEAVES.replace("DROP", "made")),
        "inline top second.inner second first.inner first (first) "
    );
}

#[test]
fn an_inline_object_destroyed_alone_is_not_told() {
    // Its file lives on, so only the component instance inside it hears.
    assert_eq!(
        events_after_drop(&LEAVES.replace("DROP", "made.children[1]")),
        "second.inner second "
    );
}

#[test]
fn a_root_of_derived_components_is_told_from_the_second_layer_outwards() {
    // Qt 6.11.2, by running qml6. A Loader, which announces the whole
    // instance itself, starts with the outermost file instead.
    let source = r#"import QtQuick
Item {
  id: root
  property string events: ""
  component Base: Item {
    property string name
    Component.onDestruction: root.events += name + ".base "
    Item { Component.onDestruction: root.events += parent.name + ".baseinner " }
  }
  component Kid: Base {
    Component.onDestruction: root.events += name + ".kid "
    Item { Component.onDestruction: root.events += parent.name + ".kidinner " }
  }
  component Top: Kid {
    Component.onDestruction: root.events += name + ".top "
    Item { Component.onDestruction: root.events += parent.name + ".topinner " }
  }
  Component {
    id: comp
    Top {
      name: "r"
      Component.onDestruction: root.events += "r.use "
      Item { Component.onDestruction: root.events += "r.usechild " }
      Kid { name: "k1" }
      Kid { name: "k2" }
    }
  }
  property var made: comp.createObject(root)
  function drop() { made.destroy() }
}
"#;
    let kids = "k2.kidinner k2.baseinner k2.base k2.kid k1.kidinner k1.baseinner k1.base k1.kid ";
    assert_eq!(
        events_after_drop(source),
        format!("r.kidinner r.baseinner r.base r.kid r.top r.use r.topinner r.usechild {kids}")
    );

    let h = engine();
    let root = h.load(source);
    let made = h.get(root, "made").as_object().unwrap();
    h.engine.announce_destruction(made);
    assert_eq!(
        h.get(root, "events").to_js_string().to_string(),
        format!("r.usechild {kids}r.topinner r.kidinner r.baseinner r.base r.kid r.top r.use ")
    );
    // Told once: the deletion that follows is silent.
    h.set(root, "events", Value::from(""));
    h.engine.destroy_now(made);
    assert_eq!(h.get(root, "events"), Value::from(""));
}

/// A tree with a component of its own and what counts the leaves made and
/// told, and `root.page`, an instance of it.
const LATE: &str = r#"import QtQuick
Item {
  id: root
  property int made: 0
  property int told: 0
  property int again: 0
  component Leaf: Item {
    Component.onCompleted: root.made++
    Component.onDestruction: root.told++
  }
  Component { id: outer; Leaf {} }
  Component {
    id: endless
    Item { Component.onDestruction: { root.again++; endless.createObject(parent) } }
  }
  Component {
    id: comp
    Item {
      property Component own: Component {
        Leaf { Leaf {} Leaf {} Item {} Item {} Item {} Item {} Item {} }
      }
    }
  }
  property var page: comp.createObject(root)
  function inner() { return page.own.createObject(root) === null }
  property Item stays: Item {}
  function leafInPage() { return outer.createObject(page) }
  function fromOutside() { outer.createObject(page); outer.createObject(page) }
  function forever() { endless.createObject(page) }
}
"#;

#[test]
fn a_component_of_a_tree_that_was_told_makes_nothing() {
    let h = engine();
    let root = h.load(LATE);
    let page = h.get(root, "page").as_object().unwrap();
    assert!(!h.engine.past_making(page));
    h.engine.announce_destruction(page);
    assert!(h.engine.past_making(page));
    assert_eq!(
        h.engine.invoke_by_name(root, "inner", &[]).unwrap(),
        Value::Bool(true)
    );
    assert_eq!(
        h.warnings(),
        ["QQmlComponent: Cannot create a component in an invalid context"]
    );
    assert_eq!(h.get(root, "made"), Value::from(0));
    h.engine.destroy_now(page);
    assert!(h.engine.past_making(page), "it is gone");
}

#[test]
fn what_is_given_to_a_tree_that_was_told_is_told_as_it_goes() {
    let h = engine();
    let root = h.load(LATE);
    let page = h.get(root, "page").as_object().unwrap();
    h.engine.announce_destruction(page);
    h.engine.invoke_by_name(root, "fromOutside", &[]).unwrap();
    assert_eq!(h.get(root, "made"), Value::from(2));
    assert_eq!(h.get(root, "told"), Value::from(0));
    h.engine.destroy_now(page);
    assert_eq!(h.get(root, "told"), Value::from(2));
    assert!(h.warnings().is_empty());
}

#[test]
fn what_a_handler_gives_to_an_owner_that_stays_is_not_told() {
    let h = engine();
    let root = h.load(LATE);
    let page = h.get(root, "page").as_object().unwrap();
    let stays = h.get(root, "stays").as_object().unwrap();
    h.engine.announce_destruction(page);
    let leaf = || {
        let made = h.engine.invoke_by_name(root, "leafInPage", &[]).unwrap();
        made.as_object().unwrap()
    };
    // The younger is told first, and its handler hands the older over.
    let (older, younger) = (leaf(), leaf());
    let given = Rc::new(Cell::new(None));
    let seen = given.clone();
    h.engine
        .connect(younger, SignalIndex::DESTROYED, move |e, _| {
            seen.set(Some(e.set_owner(older, Some(stays)).is_ok()));
        })
        .unwrap();
    h.engine.destroy_now(page);
    assert_eq!(given.get(), Some(true));
    assert!(h.engine.is_alive(older));
    assert!(!h.engine.is_alive(younger));
    assert_eq!(h.get(root, "made"), Value::from(2));
    assert_eq!(h.get(root, "told"), Value::from(1));
}

/// A page with a component instance in it, which a handler of the page's
/// own, heard first, can give away. It counts its end through what it was
/// given: the names of the page it is used in go with that page, as in Qt.
const GIVEN: &str = r#"import QtQuick
Item {
  id: root
  property int going: 0
  property int told: 0
  component Leaf: Item {
    id: leaf
    property Item book
    Component.onDestruction: leaf.book.told++
  }
  Component {
    id: comp
    Item {
      property Item child: Leaf { book: root }
      Component.onDestruction: root.going++
    }
  }
  property var page: comp.createObject(root)
  property Item stays: Item {}
}
"#;

#[test]
fn an_instance_an_on_destruction_gives_to_an_owner_that_stays_goes_on() {
    for announced in [false, true] {
        let h = engine();
        let root = h.load(GIVEN);
        let page = h.get(root, "page").as_object().unwrap();
        let child = h.get(page, "child").as_object().unwrap();
        let stays = h.get(root, "stays").as_object().unwrap();
        let going = h.engine.property_index(root, "going").unwrap();
        h.engine
            .watch(root, going, move |e, _| {
                e.set_owner(child, Some(stays)).unwrap();
            })
            .unwrap();
        if announced {
            h.engine.announce_destruction(page);
        }
        h.engine.destroy_now(page);
        assert_eq!(h.get(root, "going"), Value::from(1), "{announced}");
        assert!(h.engine.is_alive(child), "{announced}");
        assert!(!h.engine.past_making(child), "{announced}");
        assert_eq!(h.get(root, "told"), Value::from(0), "{announced}");
        h.engine.destroy_now(stays);
        assert_eq!(h.get(root, "told"), Value::from(1), "{announced}");
        assert!(h.warnings().is_empty(), "{announced}");
    }
}

#[test]
fn what_a_destroyed_handler_gives_away_hears_only_its_own_end() {
    let h = engine();
    let root = h.load(GIVEN);
    let page = h.get(root, "page").as_object().unwrap();
    let child = h.get(page, "child").as_object().unwrap();
    let stays = h.get(root, "stays").as_object().unwrap();
    h.engine
        .connect(page, SignalIndex::DESTROYED, move |e, _| {
            e.set_owner(child, Some(stays)).unwrap();
        })
        .unwrap();
    let heard = Rc::new(Cell::new(0));
    let count = heard.clone();
    h.engine
        .connect(child, SignalIndex::DESTROYED, move |_, _| {
            count.set(count.get() + 1);
        })
        .unwrap();
    h.engine.destroy_now(page);
    assert!(h.engine.is_alive(child));
    assert!(!h.engine.past_making(child));
    assert_eq!(heard.get(), 0);
    h.engine.destroy_now(stays);
    assert_eq!(heard.get(), 1);
    // The page told it before the handler gave it away, and once is enough.
    assert_eq!(h.get(root, "told"), Value::from(1));
}

/// What its component calls things it still finds once the tree the
/// component is written in is gone, but nothing of another by the name of
/// what went.
#[test]
fn what_is_made_for_an_owner_that_stays_outlives_the_tree_of_its_component() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  id: root
  property int n: 1
  property int told: 0
  component Leaf: Item {
    property int seen: root.n
    function who() { try { return near.objectName } catch (e) { return "nobody" } }
    Component.onDestruction: root.told++
  }
  Item { id: near; objectName: "far" }
  Component {
    id: comp
    Item { id: near; objectName: "near"; property Component own: Component { Leaf {} } }
  }
  property var page: comp.createObject(root)
  property Item stays: Item {}
  function make() { return page.own.createObject(stays) }
}
"#,
    );
    let page = h.get(root, "page").as_object().unwrap();
    let stays = h.get(root, "stays").as_object().unwrap();
    let made = h.engine.invoke_by_name(root, "make", &[]).unwrap();
    let made = made.as_object().unwrap();
    let who = || h.engine.invoke_by_name(made, "who", &[]).unwrap();
    assert_eq!(who(), Value::from("near"));
    h.engine.destroy_now(page);
    assert!(h.engine.is_alive(made));
    assert_eq!(h.get(root, "told"), Value::from(0));
    h.set(root, "n", Value::Int(2));
    assert_eq!(h.num(made, "seen"), 2.0);
    assert_eq!(who(), Value::from("nobody"));
    h.engine.destroy_now(stays);
    assert_eq!(h.get(root, "told"), Value::from(1));
    assert!(h.warnings().is_empty());
}

/// A job that makes `page.own` for `root.stays`, `steps` in or done.
fn half_made(
    h: &support::Harness,
    root: ObjectId,
    page: ObjectId,
    steps: usize,
) -> (CreationJob, CreationHandle) {
    let own = h.get(page, "own").as_object().unwrap();
    let stays = h.get(root, "stays").as_object().unwrap();
    let (mut job, handle) = h.engine.make_later(
        ljos_engine::Request::component(own).parent(Some(stays)),
        Lane::Visible,
        ProcId::new(0, 0),
    );
    for _ in 0..steps {
        if matches!(job.step(&|| true), ljos_runtime::JobPoll::Done) {
            break;
        }
    }
    (job, handle)
}

/// Lets go of a half-made object by `let_go` at every pause of its job,
/// and says how each ended. However it ends, a `Leaf` is told that it
/// goes exactly when it has heard that it is complete.
fn at_every_pause(
    let_go: impl Fn(&support::Harness, ObjectId, ObjectId, &CreationHandle),
) -> Vec<Result<(), EngineError>> {
    let mut ends = Vec::new();
    let mut applying = 0;
    for steps in 0.. {
        let h = engine();
        let root = h.load(LATE);
        let page = h.get(root, "page").as_object().unwrap();
        let stays = h.get(root, "stays").as_object().unwrap();
        let (mut job, handle) = half_made(&h, root, page, steps);
        if handle.result().is_some() {
            break;
        }
        applying += usize::from(handle.progress() > 0.0);
        let_go(&h, page, stays, &handle);
        while matches!(job.step(&|| true), ljos_runtime::JobPoll::Yield) {}
        let end = handle.result().unwrap();
        if end.is_err() && h.engine.is_alive(stays) {
            assert!(h.engine.visual_children(stays).is_empty(), "{steps}");
        }
        h.engine.destroy_now(stays);
        assert_eq!(h.get(root, "told"), h.get(root, "made"), "{steps} {end:?}");
        ends.push(end.map(|_| ()));
    }
    assert!(applying > 2, "{applying} of {}", ends.len());
    ends
}

#[test]
fn a_job_ends_with_the_tree_its_component_is_written_in() {
    for gone in [false, true] {
        let ends = at_every_pause(|h, page, _, _| {
            if gone {
                h.engine.destroy_now(page);
            } else {
                h.engine.announce_destruction(page);
            }
        });
        // What has begun to hear that it is complete goes on.
        let ended = ends.iter().take_while(|r| r.is_err()).count();
        assert!(ended > 9, "{gone} {ends:?}");
        assert!(ends[ended..].iter().all(Result::is_ok), "{gone} {ends:?}");
        for r in &ends[..ended] {
            assert_eq!(r, &Err(EngineError::InvalidContext), "{gone}");
        }
    }
}

#[test]
fn a_job_ends_with_the_owner_of_what_it_makes() {
    for gone in [false, true] {
        let ends = at_every_pause(|h, _, stays, _| {
            if gone {
                h.engine.destroy_now(stays);
            } else {
                h.engine.announce_destruction(stays);
            }
        });
        // Told before any of it was there, it is made in the tree that
        // goes, and told with it.
        let made = ends.iter().take_while(|r| r.is_ok()).count();
        assert!(if gone { made == 0 } else { made < 4 }, "{gone} {ends:?}");
        for r in &ends[made..] {
            assert!(matches!(r, Err(EngineError::DeadObject(_))), "{gone} {r:?}");
        }
    }
}

#[test]
fn a_job_called_off_tells_only_what_was_complete() {
    let ends = at_every_pause(|_, _, _, handle| handle.cancel());
    assert!(ends.iter().all(Result::is_err), "{ends:?}");
}

/// A slice's `check` that says stop when it is asked for the `n`th time.
fn on_the(n: usize) -> impl Fn() -> bool {
    let asked = Cell::new(0);
    move || {
        asked.set(asked.get() + 1);
        asked.get() >= n
    }
}

/// Frames' slices, unlike `|| true`, do not stop at each place they can:
/// here the first ends among the objects, and the second goes past the
/// bindings and the native hooks to a handler.
#[test]
fn a_job_let_go_among_the_handlers_tells_only_what_was_complete() {
    let mut applying = 0;
    let mut among_handlers = 0;
    for first in 1.. {
        let mut paused_applying = false;
        for second in 1.. {
            let h = engine();
            let root = h.load(LATE);
            let page = h.get(root, "page").as_object().unwrap();
            let stays = h.get(root, "stays").as_object().unwrap();
            let (mut job, handle) = half_made(&h, root, page, 0);
            let _ = job.step(&on_the(first));
            // 0 before the first object is applied, 1 once the job is done.
            paused_applying = handle.progress() > 0.0 && handle.progress() < 1.0;
            if !paused_applying {
                break;
            }
            let _ = job.step(&on_the(second));
            if handle.result().is_some() {
                break;
            }
            let made = h.num(root, "made");
            among_handlers += usize::from(made > 0.0 && made < 3.0);
            if second % 2 == 0 {
                handle.cancel();
            } else {
                h.engine.destroy_now(stays);
            }
            let _ = job.step(&|| true);
            assert!(handle.result().unwrap().is_err());
            assert_eq!(
                h.get(root, "told"),
                h.get(root, "made"),
                "slices of {first} and {second}"
            );
        }
        applying += usize::from(paused_applying);
        // The first slice went past the objects.
        if applying > 0 && !paused_applying {
            break;
        }
    }
    assert!(applying > 2, "{applying}");
    assert!(among_handlers > 0);
}

/// The attached object is made by a binding, after the pause that hushed
/// what it is attached to.
#[test]
fn a_job_called_off_does_not_tell_what_attached_itself_late() {
    let mut attached = 0;
    for steps in 0.. {
        let h = engine();
        // As an application runs them: each binding is a step of its own.
        h.engine.set_eager_bindings(true);
        let root = h.load(
            r#"import QtQuick
Item {
  id: root
  property int made: 0
  property int told: 0
  Component.onDestruction: console.log("gone")
  property Item page: Item {
    property Component own: Component {
      Item {
        property int a: {
          console.log("listens");
          Component.completed.connect(() => root.made++);
          Component.destruction.connect(() => root.told++);
          return 1;
        }
        Item {
          property int b: {
            console.log("listens");
            Component.completed.connect(() => root.made++);
            Component.destruction.connect(() => root.told++);
            return 1;
          }
        }
      }
    }
  }
  property Item stays: Item {}
}
"#,
        );
        let page = h.get(root, "page").as_object().unwrap();
        let stays = h.get(root, "stays").as_object().unwrap();
        let (mut job, handle) = half_made(&h, root, page, steps);
        if handle.result().is_some() {
            assert_eq!(h.get(root, "made"), Value::from(2));
            break;
        }
        attached += usize::from(!h.log().is_empty());
        handle.cancel();
        let _ = job.step(&|| true);
        h.engine.destroy_now(stays);
        assert_eq!(h.get(root, "told"), h.get(root, "made"), "{steps}");
    }
    assert!(attached > 0);
}

/// An object made for `page`, whose root lets go of that as it completes.
/// `LISTEN` is how the objects are heard from.
const LETS_GO: &str = r#"import QtQuick
Item {
  id: root
  property string events: ""
  property int letGo: 0
  component Sub: Item {}
  property Item page: Item {}
  Component {
    id: comp
    Item {
      id: top
      Component.onCompleted: { LISTEN root.events += "a-done "; root.letGo++ }
      INNER { id: kid; objectName: "kid"; HANDLER Component.onCompleted: root.events += "b-done " }
    }
  }
  function make() { comp.createObject(page) }
}
"#;

fn lets_go(source: &str) -> (support::Harness, ObjectId, ObjectId) {
    let h = engine();
    let root = h.load(source);
    let page = h.get(root, "page").as_object().unwrap();
    let let_go = h.engine.property_index(root, "letGo").unwrap();
    h.engine
        .watch(root, let_go, move |e, _| e.announce_destruction(page))
        .unwrap();
    h.engine.invoke_by_name(root, "make", &[]).unwrap();
    (h, root, page)
}

/// Nothing of the program listened before the creation began.
#[test]
fn the_first_to_listen_while_a_tree_is_made_hears_of_it_once() {
    for inner in ["Item", "Sub"] {
        let source = LETS_GO
            .replace(
                "LISTEN",
                r#"kid.Component.destruction.connect(() => root.events += "b-gone ");"#,
            )
            .replace("INNER", inner)
            .replace("HANDLER", "");
        let (h, root, page) = lets_go(&source);
        assert_eq!(
            h.get(root, "events"),
            Value::from("a-done b-done "),
            "{inner}"
        );
        h.engine.destroy_now(page);
        assert_eq!(
            h.get(root, "events"),
            Value::from("a-done b-done b-gone "),
            "{inner}"
        );
    }
}

/// As above, two objects below the last one that was told.
#[test]
fn an_inline_object_further_down_is_told_when_it_is_destroyed_by_hand() {
    let source = LETS_GO
        .replace("LISTEN", "")
        .replace("INNER", "Item")
        .replace(
            "HANDLER",
            r#"Component.onDestruction: root.events += "b-gone ";
      Item {
        objectName: "deep"
        Component.onCompleted: root.events += "c-done "
        Component.onDestruction: root.events += "c-gone "
      }"#,
        );
    let (h, root, page) = lets_go(&source);
    h.engine.destroy_now(h.find(page, "deep"));
    let so_far = "a-done b-done c-done c-gone ";
    assert_eq!(h.get(root, "events"), Value::from(so_far));
    h.engine.destroy_now(page);
    let all = format!("{so_far}b-gone ");
    assert_eq!(h.get(root, "events"), Value::from(all.as_str()));
}

/// By what places it, before any of its own code runs: an item that hears
/// of its new child, say.
#[test]
fn a_creation_called_off_as_it_is_placed_completes_nothing() {
    let h = engine();
    let root = h.load(LATE);
    let page = h.get(root, "page").as_object().unwrap();
    let stays = h.get(root, "stays").as_object().unwrap();
    let own = h.get(page, "own").as_object().unwrap();
    let request = ljos_engine::Request::component(own)
        .parent(Some(stays))
        .placed(|e, root| e.call_off(root));
    let (made, _) = h.engine.make(request).unwrap();
    h.engine.destroy_now(made);
    assert_eq!(h.get(root, "made"), Value::from(0));
    assert_eq!(h.get(root, "told"), Value::from(0));
}

/// It is complete only after its file was told, and goes with the tree or,
/// destroyed by hand, before it.
#[test]
fn an_inline_object_that_completes_in_a_tree_that_was_told_is_told_as_it_goes() {
    let source = LETS_GO
        .replace("LISTEN", "")
        .replace("INNER", "Item")
        .replace(
            "HANDLER",
            r#"Component.onDestruction: root.events += "b-gone ";"#,
        );
    for by_hand in [false, true] {
        let (h, root, page) = lets_go(&source);
        if by_hand {
            h.engine.destroy_now(h.find(page, "kid"));
        }
        h.engine.destroy_now(page);
        assert_eq!(
            h.get(root, "events"),
            Value::from("a-done b-done b-gone "),
            "by hand: {by_hand}"
        );
    }
}

/// As in Qt: what has yet to hear that it is complete when a handler lets
/// go of the tree hears neither that nor that it goes.
#[test]
fn a_handler_that_lets_go_of_its_tree_is_the_last_to_run() {
    let h = engine();
    let root = h.load(LATE);
    let page = h.get(root, "page").as_object().unwrap();
    let (mut job, handle) = half_made(&h, root, page, 0);
    while handle.progress() == 0.0 {
        let _ = job.step(&|| true);
    }
    assert!(handle.result().is_none());
    let made = h.engine.property_index(root, "made").unwrap();
    let making = handle.clone();
    h.engine
        .watch(root, made, move |e, _| {
            if let Some(o) = making.half_made() {
                e.announce_destruction(o);
            }
        })
        .unwrap();
    while matches!(job.step(&|| false), ljos_runtime::JobPoll::Yield) {}
    if let Some(Ok(o)) = handle.result() {
        h.engine.destroy_now(o);
    }
    assert_eq!(h.get(root, "made"), Value::from(1));
    assert_eq!(h.get(root, "told"), Value::from(1));
}

#[test]
fn a_job_goes_on_without_its_component_while_the_tree_stands() {
    let h = engine();
    let root = h.load(LATE);
    let page = h.get(root, "page").as_object().unwrap();
    let (mut job, handle) = half_made(&h, root, page, 4);
    let own = h.get(page, "own").as_object().unwrap();
    h.engine.destroy_now(own);
    while matches!(job.step(&|| true), ljos_runtime::JobPoll::Yield) {}
    assert!(handle.result().unwrap().is_ok());
    assert_eq!(h.get(root, "made"), Value::from(3));
}

/// The tree is only told that it goes, and stands: it is over for what
/// was made of a component in it all the same.
#[test]
fn a_job_without_its_component_ends_as_the_tree_is_told() {
    let h = engine();
    let root = h.load(LATE);
    let page = h.get(root, "page").as_object().unwrap();
    let stays = h.get(root, "stays").as_object().unwrap();
    let (mut job, handle) = half_made(&h, root, page, 4);
    let own = h.get(page, "own").as_object().unwrap();
    h.engine.destroy_now(own);
    h.engine.announce_destruction(page);
    while matches!(job.step(&|| true), ljos_runtime::JobPoll::Yield) {}
    assert_eq!(handle.result(), Some(Err(EngineError::InvalidContext)));
    assert!(h.engine.visual_children(stays).is_empty());
    assert_eq!(h.get(root, "made"), Value::from(0));
}

#[test]
fn a_handler_that_makes_its_own_type_again_does_not_hold_the_engine() {
    let h = engine();
    let root = h.load(LATE);
    let page = h.get(root, "page").as_object().unwrap();
    h.engine.invoke_by_name(root, "forever", &[]).unwrap();
    h.engine.destroy_now(page);
    assert!(!h.engine.is_alive(page));
    let warnings = h.warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains("Component.onDestruction made objects 1000 times over"),
        "{warnings:?}"
    );
}

/// Whatever shows the warning is code as well, and may make objects.
#[test]
fn what_is_made_as_the_engine_gives_up_goes_with_the_rest() {
    let h = engine();
    let root = h.load(LATE);
    let page = h.get(root, "page").as_object().unwrap();
    h.engine.invoke_by_name(root, "forever", &[]).unwrap();
    let made = Rc::new(Cell::new(None));
    let sink = made.clone();
    let engine = h.engine.downgrade();
    h.engine.set_warning_handler(move |_| {
        let e = engine.upgrade().unwrap();
        let leaf = e.invoke_by_name(root, "leafInPage", &[]).unwrap();
        sink.set(leaf.as_object());
    });
    h.engine.destroy_now(page);
    let made = made.get().expect("the warning made an object");
    assert!(!h.engine.is_alive(made));
}

#[test]
fn a_creation_that_fails_tells_the_object_it_drops() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  id: root
  property string events: ""
  Component {
    id: comp
    Item { required property int needed; Component.onDestruction: root.events += "failed " }
  }
  property var made: comp.createObject(root)
}
"#,
    );
    assert_eq!(h.get(root, "made"), Value::Null);
    assert_eq!(h.get(root, "events"), Value::from("failed "));
    assert_eq!(h.warnings().len(), 1);
}

#[test]
fn an_inline_component_reads_the_ids_of_the_file_that_uses_it() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  id: root
  property int n: 5
  component Leaf: Item { property int m: root.n + 1 }
  Leaf { objectName: "leaf" }
}
"#,
    );
    let leaf = h.find(root, "leaf");
    assert_eq!(h.num(leaf, "m"), 6.0);
    h.set(root, "n", Value::Int(9));
    assert_eq!(h.num(leaf, "m"), 10.0);
    assert!(h.warnings().is_empty());
}

#[test]
fn a_url_is_resolved_against_the_file_that_declares_the_object() {
    let h = engine();
    h.files(&[
        (
            "parts/Part",
            "import QtQuick\nItem { Item { objectName: \"inner\" } }\n",
        ),
        ("Main", "import QtQuick\nItem { objectName: \"main\" }\n"),
    ]);
    let e = &h.engine;
    let main = e.create_from_url("Main", None, Vec::new()).unwrap();
    // A root made straight from a URL is declared by its own file.
    let part = e
        .create_from_url("file:///parts/Part.qml", Some(main), Vec::new())
        .unwrap();
    let inner = h.find(part, "inner");
    assert_eq!(e.resolve_url(main, "Leaf.qml"), "file:///Leaf.qml");
    assert_eq!(e.resolve_url(inner, "Leaf.qml"), "file:///parts/Leaf.qml");
    assert_eq!(e.resolve_url(inner, "../Leaf.qml"), "file:///Leaf.qml");
    assert_eq!(e.resolve_url(inner, "qrc:/x/Leaf.qml"), "qrc:/x/Leaf.qml");
    assert_eq!(e.resolve_url(inner, ""), "");
    // The resolved URL names the file again.
    let again = e.resolve_url(inner, "Part.qml");
    assert!(e.create_from_url(&again, Some(main), Vec::new()).is_ok());
}

/// The first object of a type made from another builds accessors only for
/// what the type adds: the base's are its base's own functions, which every
/// type made from the same base shares. The prototype lists them first.
#[test]
fn a_type_s_first_object_builds_only_what_its_type_adds() {
    let h = engine();
    h.files(&[
        (
            "Base",
            "import QtQuick\nItem { property int alpha: 1\n function hello() { return 'hi' }\n signal rang }\n",
        ),
        (
            "One",
            "import QtQuick\nBase { property int omega: 2\n function bye() { return alpha + omega } }\n",
        ),
        (
            "Two",
            "import QtQuick\nBase { property int alpha: 5\n function hello() { return 'own' } }\n",
        ),
        (
            "Main",
            r#"import QtQuick
Item {
    One { id: one }
    Two { id: two }
    function shape() {
        var proto = (o) => Object.getPrototypeOf(o);
        var get = (o, n) => Object.getOwnPropertyDescriptor(proto(o), n).get;
        var same = (n) => get(one, n) === get(two, n);
        var names = Object.getOwnPropertyNames(proto(one));
        var before = (a, b) => names.indexOf(a) >= 0 && names.indexOf(a) < names.indexOf(b);
        return [same("x"), same("rang"), same("alpha"), same("hello"),
                before("x", "alpha"), before("alpha", "omega"), before("omega", "rang"),
                before("rang", "omegaChanged"), before("hello", "bye"),
                one.bye(), one.hello(), two.alpha, two.hello(), typeof two.rang,
                String(one).replace(/\(.*/, "")].join(" ")
    }
}
"#,
        ),
    ]);
    let root = h.engine.create_from_url("Main", None, vec![]).unwrap();
    let shape = h.engine.invoke_by_name(root, "shape", &[]).unwrap();
    assert_eq!(
        shape.to_js_string().to_string(),
        "true true false false true true true true true 3 hi 5 own function One_QMLTYPE_1"
    );
}

#[test]
fn the_engine_knows_the_modules_the_application_uses() {
    let h = engine();
    h.files(&[
        ("Leaf", "import QtQml\nQtObject {}\n"),
        ("Main", "import QtQuick\nItem { Leaf {} }\n"),
    ]);
    assert!(!h.engine.uses_module("QtQuick"));
    h.engine.create_from_url("Main", None, vec![]).unwrap();
    assert!(h.engine.uses_module("QtQuick"));
    // Leaf's import, and the module of the type it makes.
    assert!(h.engine.uses_module("QtQml"));
    assert!(!h.engine.uses_module("QtQuick.Controls"));
}

/// A native type that cannot be made: its constructor panics, as native
/// work that ran out of memory or met a bug would.
#[derive(Debug, LjosObject)]
#[ljos(module = "QtQuick", name = "Text", extends = QtObject)]
struct Dud {
    #[ljos(base)]
    base: QtObject,
}

impl Default for Dud {
    fn default() -> Self {
        panic!("no Dud today")
    }
}

#[test]
fn a_job_that_panics_still_tells_whoever_waits_for_it() {
    use std::cell::RefCell;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::rc::Rc;

    let h = engine();
    h.engine
        .register_module(ljos_engine::module!("QtQuick" 2.0 => [Dud]));
    let root = h.load(
        "import QtQuick\nItem {\n  Component { id: comp; Item { Text {} } }\n  property Component c: comp\n}\n",
    );
    let comp = h.get(root, "c").as_object().unwrap();
    let before = h.engine.children(root);
    let told: Rc<RefCell<Option<Result<(), String>>>> = Rc::default();
    let t = told.clone();
    let (job, handle) = h.engine.make_later(
        ljos_engine::Request::component(comp).parent(Some(root)),
        Lane::Visible,
        ProcId::new(0, 0),
    );
    let mut job = job.on_done(move |_, r| {
        *t.borrow_mut() = Some(r.as_ref().map(|_| ()).map_err(|e| e.to_string()));
    });
    let stepped = catch_unwind(AssertUnwindSafe(|| {
        while let ljos_runtime::JobPoll::Yield = job.step(&|| true) {}
    }));
    // The panic goes on to the scheduler, which reports it to the owner.
    assert!(stepped.is_err());
    // And whoever waits for the object hears that it was not made.
    let told = told.borrow().clone().expect("on_done was called");
    let err = told.unwrap_err();
    assert!(err.contains("no Dud today"), "{err}");
    assert!(matches!(handle.result(), Some(Err(EngineError::Panic(_)))));
    // Nothing half made is left under the root.
    assert_eq!(h.engine.children(root), before);
}

#[test]
fn a_job_that_panics_closes_its_creation_when_whoever_waits_panics_too() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    let h = engine();
    h.engine
        .register_module(ljos_engine::module!("QtQuick" 2.0 => [Dud]));
    let root = h.load(
        "import QtQuick\nItem {\n  Component { id: comp; Item { Text {} } }\n  property Component c: comp\n}\n",
    );
    let comp = h.get(root, "c").as_object().unwrap();
    let (job, _handle) = h.engine.make_later(
        ljos_engine::Request::component(comp).parent(Some(root)),
        Lane::Visible,
        ProcId::new(0, 0),
    );
    let mut job = job.on_done(|_, _| panic!("whoever waits panics too"));
    let stepped = catch_unwind(AssertUnwindSafe(|| {
        while let ljos_runtime::JobPoll::Yield = job.step(&|| true) {}
    }));
    // The job's own panic goes on, not the one of whoever waits.
    let payload = stepped.expect_err("the panic goes on");
    let said = payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_default();
    assert!(said.contains("no Dud today"), "{said}");
    h.warnings();
    // The creation is closed: what a later one's bindings say is logged,
    // not held for a creation that never ends.
    h.files(&[(
        "Later",
        "import QtQuick\nItem { property int n: nowhere.y }\n",
    )]);
    let later = h.engine.create_from_url("Later", None, vec![]).unwrap();
    h.get(later, "n");
    let warned = h.warnings();
    assert!(warned.iter().any(|w| w.contains("nowhere")), "{warned:?}");
}

#[test]
fn a_job_that_panics_leaves_no_context_behind() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    let h = engine();
    h.engine
        .register_module(ljos_engine::module!("QtQuick" 2.0 => [Dud]));
    let root = h.load(
        "import QtQuick\nItem {\n  Component { id: comp; Item { Item { Text {} } } }\n  property Component c: comp\n}\n",
    );
    let comp = h.get(root, "c").as_object().unwrap();
    let attempt = || {
        let (mut job, _handle) = h.engine.make_later(
            ljos_engine::Request::component(comp).parent(Some(root)),
            Lane::Visible,
            ProcId::new(0, 0),
        );
        let stepped = catch_unwind(AssertUnwindSafe(|| {
            while let ljos_runtime::JobPoll::Yield = job.step(&|| true) {}
        }));
        assert!(stepped.is_err());
        h.warnings();
    };
    // The first attempt may keep what any later one shares.
    attempt();
    let before = h.engine.context_count();
    attempt();
    // The component's context was made before its first object and is
    // given to none of them until all exist.
    assert_eq!(h.engine.context_count(), before);
}

#[test]
fn a_component_that_cannot_be_made_leaves_no_context_behind() {
    let h = engine();
    h.files(&[
        ("Inner", "import QtQuick\nItem { Item {} }\n"),
        ("Main", "import QtQuick\nItem { Inner { Main {} } }\n"),
    ]);
    let attempt = || {
        let made = h.engine.create_from_url("Main", None, Vec::new());
        assert!(made.is_err(), "it instantiates itself");
        h.warnings();
    };
    attempt();
    let before = h.engine.context_count();
    attempt();
    assert_eq!(h.engine.context_count(), before);
}

const PANICS_NOW: &str = "import QtQuick\nItem {\n  Component { id: comp; Item { Item { Text {} } } }\n  property Component c: comp\n}\n";

/// Made at once, as a job is in slices: a constructor's panic gives back
/// what was allocated.
#[test]
fn a_creation_made_now_that_panics_leaves_no_context_behind() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    let h = engine();
    h.engine
        .register_module(ljos_engine::module!("QtQuick" 2.0 => [Dud]));
    let root = h.load(PANICS_NOW);
    let comp = h.get(root, "c").as_object().unwrap();
    let attempt = || {
        let made = catch_unwind(AssertUnwindSafe(|| {
            h.engine
                .make(ljos_engine::Request::component(comp).parent(Some(root)))
        }));
        assert!(made.is_err(), "the panic goes on");
        h.warnings();
    };
    attempt();
    let before = h.engine.context_count();
    attempt();
    assert_eq!(h.engine.context_count(), before);
}

/// A creation a panic cut short is closed all the same: left open, what
/// waits for no creation to be running would never run.
#[test]
fn a_creation_made_now_that_panics_is_closed() {
    use std::cell::Cell;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::rc::Rc;

    let h = engine();
    h.engine
        .register_module(ljos_engine::module!("QtQuick" 2.0 => [Dud]));
    let root = h.load(PANICS_NOW);
    let comp = h.get(root, "c").as_object().unwrap();
    let made = catch_unwind(AssertUnwindSafe(|| {
        h.engine
            .make(ljos_engine::Request::component(comp).parent(Some(root)))
    }));
    assert!(made.is_err(), "the panic goes on");
    h.warnings();
    let ran = Rc::new(Cell::new(false));
    let r = ran.clone();
    h.engine.after_creation(move |_| r.set(true));
    assert!(ran.get(), "no creation is running");
}

/// `Panel.qml` binds a property, `Used.qml` binds another over it, and
/// `Main.qml` makes a `Used`: each has a handler for both.
fn three_files() -> support::Harness {
    let h = engine();
    let handlers = |who: &str| {
        format!(
            r#"onValueChanged: console.log("{who} value", value)
  onOtherChanged: console.log("{who} other", other)
  onManyChanged: console.log("{who} many", many.length)
  Component.onCompleted: console.log("{who} complete")"#
        )
    };
    let panel = format!(
        r#"import QtQuick
Item {{
  property real src
  property real value: src * 2
  property real other: src + 1
  property var many: [1, 2]
  property alias size: box.width
  size: src * 3
  onSizeChanged: console.log("size", size)
  Item {{ id: box; width: 1 }}
  {}
}}
"#,
        handlers("panel")
    );
    let used = format!(
        r#"import QtQuick
Panel {{
  other: src + 10
  Item {{ property real at: parent.src }}
  {}
}}
"#,
        handlers("used")
    );
    let main = format!(
        r#"import QtQuick
Item {{
  id: root
  property real src: 5
  property Component c: Component {{
    Used {{
      src: root.src
      Item {{}}
      {}
    }}
  }}
}}
"#,
        handlers("main")
    );
    h.files(&[("Panel", &panel), ("Used", &used), ("Main", &main)]);
    h
}

const TOLD: [&str; 13] = [
    "panel many 2",
    "used many 2",
    "main many 2",
    "panel value 10",
    "used value 10",
    "main value 10",
    "panel other 15",
    "used other 15",
    "main other 15",
    "size 15",
    "panel complete",
    "used complete",
    "main complete",
];

/// Makes `Main.qml`'s component in slices that each stop when asked for
/// the `n`th time, with `between` in every pause; what was said, and how
/// often it paused.
fn in_slices(
    n: usize,
    eager: bool,
    between: impl Fn(&support::Harness, ObjectId, &CreationHandle),
) -> (Vec<String>, usize) {
    in_slices_of(&three_files(), n, eager, between)
}

/// [`in_slices`] of the files of `h`.
fn in_slices_of(
    h: &support::Harness,
    n: usize,
    eager: bool,
    between: impl Fn(&support::Harness, ObjectId, &CreationHandle),
) -> (Vec<String>, usize) {
    h.engine.set_eager_bindings(eager);
    let root = h
        .engine
        .create_from_url("Main", None, Vec::new())
        .expect("Main.qml creates");
    let c = h.get(root, "c").as_object().unwrap();
    let (mut job, handle) = h.engine.make_later(
        ljos_engine::Request::component(c).parent(Some(root)),
        Lane::Visible,
        ProcId::new(0, 0),
    );
    let mut said = Vec::new();
    let mut pauses = 0;
    while matches!(job.step(&on_the(n)), ljos_runtime::JobPoll::Yield) {
        pauses += 1;
        assert!(pauses < 1000, "the job never ends");
        between(h, root, &handle);
        said.extend(h.log());
    }
    said.extend(h.log());
    let end = handle.result().expect("told");
    assert_eq!(end.is_err(), handle.is_cancelled(), "{end:?}");
    (said, pauses)
}

/// Whatever file a handler is in, and wherever the creation pauses, it is
/// told what it is told when the object is made at once.
#[test]
fn change_handlers_hear_the_same_wherever_a_creation_pauses() {
    for eager in [false, true] {
        let (mut at_once, pauses) = in_slices(usize::MAX, eager, |_, _, _| {});
        assert_eq!(pauses, 0);
        let mut told = TOLD.map(String::from).to_vec();
        for n in 1.. {
            let (said, pauses) = in_slices(n, eager, |_, _, _| {});
            assert_eq!(said, at_once, "stopping at {n}, eager: {eager}");
            if pauses == 0 {
                assert!(n > 5, "{n}");
                break;
            }
        }
        // The component's file first, then outward.
        for what in [" many", " value", " other", " complete"] {
            let of = |all: &[String]| -> Vec<String> {
                let about = all.iter().filter(|s| s.contains(what));
                about.cloned().collect()
            };
            assert_eq!(of(&at_once), of(&told), "eager: {eager}");
        }
        // Which property is first is the bindings' order, not this test's.
        at_once.sort();
        told.sort();
        assert_eq!(at_once, told);
    }
}

/// What the bindings read may change in a pause: all the files hear of the
/// same values, and the last is the one there is.
#[test]
fn every_file_hears_of_a_change_in_a_pause() {
    for eager in [false, true] {
        for n in 1.. {
            let (said, pauses) =
                in_slices(n, eager, |h, root, _| h.set(root, "src", Value::from(8)));
            if pauses == 0 {
                break;
            }
            let heard = |who: &str| {
                let of = format!("{who} value ");
                let values = said.iter().filter_map(|s| s.strip_prefix(&of));
                values.map(String::from).collect::<Vec<_>>()
            };
            let panel = heard("panel");
            assert_eq!(
                panel.last().map(String::as_str),
                Some("16"),
                "{n}: {said:?}"
            );
            assert_eq!(heard("used"), panel, "{n}: {said:?}");
            assert_eq!(heard("main"), panel, "{n}: {said:?}");
        }
    }
}

/// A host freezes and thaws what it has of an object that is being made.
fn freeze_and_thaw(h: &support::Harness, handle: &CreationHandle) {
    if let Some(half) = handle.half_made() {
        h.engine.set_frozen(half, true).unwrap();
        h.engine.set_frozen(half, false).unwrap();
    }
}

/// What a creation holds back in a pause is not the host's to let go.
#[test]
fn a_thaw_in_a_pause_tells_no_change_handler() {
    for eager in [false, true] {
        let (at_once, _) = in_slices(usize::MAX, eager, |_, _, _| {});
        for n in 1.. {
            let (said, pauses) = in_slices(n, eager, |h, _, handle| freeze_and_thaw(h, handle));
            assert_eq!(said, at_once, "stopping at {n}, eager: {eager}");
            if pauses == 0 {
                break;
            }
        }
        // Nor where the creation is then called off.
        for last in 1.. {
            let pause = Cell::new(0);
            let (said, pauses) = in_slices(1, eager, |h, _, handle| {
                freeze_and_thaw(h, handle);
                pause.set(pause.get() + 1);
                if pause.get() == last {
                    handle.cancel();
                }
            });
            assert!(at_once.starts_with(&said), "pause {last}: {said:?}");
            if pauses < last {
                break;
            }
        }
    }
}

/// One the host froze in a pause, and left so, is frozen when it is made:
/// its change handlers wait for the thaw.
#[test]
fn what_is_frozen_in_a_pause_stays_frozen_once_it_is_made() {
    let mut told = TOLD.map(String::from).to_vec();
    told.sort();
    for eager in [false, true] {
        for n in 1.. {
            let h = three_files();
            let frozen = Cell::new(None);
            // What was said before it froze: later than the first, a pause
            // may come when the handlers have run.
            let before = std::cell::RefCell::new(Vec::new());
            let (said, pauses) = in_slices_of(&h, n, eager, |h, _, handle| {
                if frozen.get().is_none()
                    && let Some(half) = handle.half_made()
                {
                    before.borrow_mut().extend(h.log());
                    h.engine.set_frozen(half, true).unwrap();
                    frozen.set(Some(half));
                }
            });
            if pauses == 0 {
                break;
            }
            let Some(half) = frozen.get() else {
                assert!(n > 1, "each step pauses, so one with the root made");
                continue;
            };
            // Completion is no change, and is told all the same.
            assert!(
                said.iter().all(|s| s.ends_with(" complete")),
                "stopping at {n}, eager: {eager}: {said:?}"
            );
            assert!(h.engine.is_frozen(half));
            h.engine.set_frozen(half, false).unwrap();
            let thawed = h.log();
            if n == 1 {
                assert_eq!(thawed.len(), 10, "eager: {eager}: {thawed:?}");
            }
            let mut all = before.into_inner();
            all.extend(said);
            all.extend(thawed);
            all.sort();
            assert_eq!(all, told, "stopping at {n}, eager: {eager}");
        }
    }
}
