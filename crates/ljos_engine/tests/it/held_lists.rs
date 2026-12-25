//! A `var` given a list of objects holds the property's list
//! (features/language/var-holds-a-list.feature). What a scenario cannot
//! see: that tier 1 and tier 2 give the same list, that the list left by
//! an object that is gone is empty, and that holding it keeps nothing.

use crate::support;

use ljos_engine::{LjosType, ObjectId, Value};
use support::{Harness, engine};

const MAIN: &str = r#"import QtQuick
Item {
  id: root
  property list<Item> own: [a]
  property var path: root.own
  property var picked: root.width >= 0 ? root.own : null
  property var native: root.width >= 0 ? root.children : null
  property var inside: null
  property var written: null
  property var given: null
  property int read: -1
  signal sent(var got)
  onSent: got => given = got
  function write() { written = root.own; inside = [root.own, root.children] }
  function look() { read = 100 * inside[0].length + 10 * inside[1].length + written.length }
  Item { id: a }
  Item { id: b }
  Item { id: c }
}
"#;

fn call(h: &Harness, root: ObjectId, name: &str) {
    h.engine.invoke_by_name(root, name, &[]).expect(name);
}

fn len(h: &Harness, v: &Value) -> usize {
    match h.engine.plain(v) {
        Value::List(items) => items.len(),
        other => panic!("not a list: {other:?}"),
    }
}

fn push(h: &Harness, on: ObjectId, prop: &str, child: ObjectId) {
    let meta = h.engine.meta_of(on).expect("a type");
    let p = meta.property_index(prop).expect(prop);
    h.engine.list_push(on, p, child).expect("pushes");
}

#[test]
fn every_tier_gives_a_var_the_list_itself() {
    for check in [false, true] {
        let h = engine();
        h.engine.set_tier1(true);
        h.engine.set_tier1_check(check);
        let root = h.load(MAIN);
        call(&h, root, "write");
        let own = h.engine.read_by_name(root, "own");
        h.engine
            .emit_by_name(root, "sent", &[h.engine.read_by_name(root, "written")])
            .expect("emits");

        // Held values, read before the lists grow: a binding would be
        // evaluated again, and give the new entries either way.
        let held = |name: &str| h.engine.read_by_name(root, name);
        let (path, picked, native) = (held("path"), held("picked"), held("native"));
        let (written, given) = (held("written"), held("given"));
        let children = len(&h, &native);
        assert_eq!(len(&h, &own), 1);

        let extra = h
            .engine
            .create(support::Item::static_meta(), None)
            .expect("an Item");
        push(&h, root, "own", extra);
        push(&h, root, "children", extra);
        for (name, v, want) in [
            ("path", &path, 2),
            ("picked", &picked, 2),
            ("native", &native, children + 1),
            ("written", &written, 2),
            ("given", &given, 2),
        ] {
            assert_eq!(len(&h, v), want, "{name}, checked: {check}");
        }
        // `plain` copies the lists inside an array, so a script looks.
        call(&h, root, "look");
        assert_eq!(h.num(root, "read"), (202 + 10 * (children + 1)) as f64);

        let warnings = h.warnings();
        assert!(warnings.is_empty(), "{warnings:?}");
        let stats = h.engine.tier1_stats();
        assert_eq!(stats.mismatches, 0, "{stats:?}");
        assert!(stats.runs > 0, "{stats:?}");
    }
}

// Qt 6.12.1 reads it as empty as well, though with a `length` that is
// undefined, and Qt 6.11.2 crashes.
#[test]
fn the_list_of_an_object_that_is_gone_is_empty() {
    let h = engine();
    let root = h.load(
        r#"import QtQuick
Item {
  id: root
  property var own
  property var native
  property var values
  property string seen
  Component {
    id: made
    Item {
      property list<Item> own: [kept]
      property list<int> values: [1, 2]
      Item { }
    }
  }
  Item { id: kept }
  function hold() {
    const o = made.createObject(root)
    o.objectName = "o"
    own = o.own; native = o.children; values = o.values
  }
  function look() {
    seen = own.length + " " + native.length + " " + values.length + " " + own[0]
    for (const i of own) seen += "!"
  }
}
"#,
    );
    call(&h, root, "hold");
    call(&h, root, "look");
    let seen = h.get(root, "seen");
    assert!(
        matches!(&seen, Value::String(s) if s.starts_with("1 1 2 ")),
        "{seen:?}"
    );
    let o = h.find(root, "o");
    h.engine.destroy_now(o);
    assert!(!h.engine.is_alive(o), "held by a var's list");
    call(&h, root, "look");
    assert_eq!(h.get(root, "seen"), Value::from("0 0 2 undefined"));
    assert_eq!(len(&h, &h.engine.read_by_name(root, "own")), 0);
    let warnings = h.warnings();
    assert!(warnings.is_empty(), "{warnings:?}");
}
