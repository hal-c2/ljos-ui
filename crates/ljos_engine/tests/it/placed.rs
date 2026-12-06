//! Values that come from native code and not from the author: what a
//! layout writes ([`WriteKind::Layout`]) and what a binding native code
//! installs gives ([`Engine::bind_computed`]). Neither is an assignment in
//! Qt: the first leaves a binding where it is, and no `Behavior` sees
//! either.

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;

use ljos_engine::{Interception, LjosType, ObjectId, Provenance, Value, WriteKind};
use support::{Harness, Item, engine};

const BOUND: &str = r#"import QtQuick
Item {
    id: root
    property real w: 50
    Item { objectName: "child"; width: root.w }
}"#;

/// Makes every value on its way into `width` be taken, and noted.
fn intercept(h: &Harness, obj: ObjectId) -> Rc<RefCell<Vec<(f64, Interception)>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    h.engine.set_interceptor(
        obj,
        Item::WIDTH.index,
        Some(Rc::new(move |_, v, how| {
            log.borrow_mut().push((v.to_number(), how));
            true
        })),
    );
    seen
}

#[test]
fn a_layout_write_leaves_the_binding_and_fills_the_field() {
    let h = engine();
    let e = &h.engine;
    let root = h.load(BOUND);
    let child = h.find(root, "child");
    let p = Item::WIDTH.index;
    assert_eq!(h.num(child, "width"), 50.0);

    e.write_internal(child, p, Value::Real(80.0), WriteKind::Layout)
        .unwrap();
    assert_eq!(h.num(child, "width"), 80.0);
    assert_eq!(e.with::<Item, _>(child, |i| i.width).unwrap(), 80.0);
    assert!(e.is_bound(child, p));
    assert_eq!(e.provenance(child, p), Some(Provenance::Bound));

    h.set(root, "w", Value::Real(60.0));
    assert_eq!(h.num(child, "width"), 60.0);
    assert_eq!(e.with::<Item, _>(child, |i| i.width).unwrap(), 60.0);

    // An assignment still removes the binding.
    h.set(child, "width", Value::Real(33.0));
    h.set(root, "w", Value::Real(90.0));
    assert_eq!(h.num(child, "width"), 33.0);
    assert!(!e.is_bound(child, p));
}

#[test]
fn a_layout_write_without_a_binding_is_an_assignment() {
    let h = engine();
    let e = &h.engine;
    let p = Item::WIDTH.index;
    // With and without a node for the property.
    for watched in [false, true] {
        let item = e.create(Item::static_meta(), None).unwrap();
        if watched {
            e.effect(move |e| {
                e.read(item, p);
            })
            .unwrap();
        }
        assert_eq!(e.provenance(item, p), Some(Provenance::Default));
        e.write_internal(item, p, Value::Real(7.0), WriteKind::Layout)
            .unwrap();
        assert_eq!(e.read(item, p), Value::Real(7.0), "watched {watched}");
        assert_eq!(
            e.provenance(item, p),
            Some(Provenance::Assigned),
            "watched {watched}"
        );
    }
}

#[test]
fn no_interceptor_sees_a_layout_write() {
    let h = engine();
    let e = &h.engine;
    let root = h.load(BOUND);
    let child = h.find(root, "child");
    let p = Item::WIDTH.index;
    assert_eq!(h.num(child, "width"), 50.0);
    let seen = intercept(&h, child);

    e.write_internal(child, p, Value::Real(80.0), WriteKind::Layout)
        .unwrap();
    assert_eq!(h.num(child, "width"), 80.0);
    assert!(seen.borrow().is_empty());

    // What the author's binding gives next is seen, and taken here.
    h.set(root, "w", Value::Real(60.0));
    assert_eq!(h.num(child, "width"), 80.0);
    assert_eq!(*seen.borrow(), [(60.0, Interception::Binding)]);
}

#[test]
fn no_interceptor_sees_what_a_computed_binding_gives() {
    let h = engine();
    let e = &h.engine;
    let p = Item::WIDTH.index;
    let item = e.create(Item::static_meta(), None).unwrap();
    let source = e.create(Item::static_meta(), None).unwrap();
    e.write(source, p, Value::Real(10.0), WriteKind::Imperative)
        .unwrap();
    let seen = intercept(&h, item);

    e.bind_computed(item, p, move |e| e.read(source, p))
        .unwrap();
    assert_eq!(e.read(item, p), Value::Real(10.0));
    e.write(source, p, Value::Real(50.0), WriteKind::Imperative)
        .unwrap();
    assert_eq!(e.read(item, p), Value::Real(50.0));
    assert!(seen.borrow().is_empty());

    // The same binding installed as the author's is seen every time
    // after it replaced a value.
    e.bind(item, p, move |e| e.read(source, p)).unwrap();
    e.write(source, p, Value::Real(70.0), WriteKind::Imperative)
        .unwrap();
    assert_eq!(e.read(item, p), Value::Real(50.0));
    assert!(!seen.borrow().is_empty());
}

/// What an interceptor puts off with [`Engine::after_binding`] is done
/// when the binding has given its value: before the read (or, with eager
/// bindings, the write) that ran the binding returns, and it may write
/// the property the binding is on.
#[test]
fn work_an_interceptor_puts_off_runs_when_the_binding_has_its_value() {
    let h = engine();
    let e = &h.engine;
    let root = h.load(BOUND);
    let child = h.find(root, "child");
    let p = Item::WIDTH.index;
    assert_eq!(h.num(child, "width"), 50.0);

    let log = Rc::new(RefCell::new(Vec::new()));
    let seen = log.clone();
    e.set_interceptor(
        child,
        p,
        Some(Rc::new(move |e, v, how| {
            assert_eq!(how, Interception::Binding);
            let (to, log) = (v.to_number(), seen.clone());
            e.after_binding(move |e| {
                log.borrow_mut().push(to);
                // Half the way, as an animation's first step would be.
                let half = (e.peek(child, p).to_number() + to) / 2.0;
                e.write_internal(child, p, Value::Real(half), WriteKind::Animation)
                    .unwrap();
            });
            true
        })),
    );
    h.set(root, "w", Value::Real(70.0));
    assert_eq!(h.num(child, "width"), 60.0);
    assert_eq!(*log.borrow(), [70.0]);
    assert!(e.is_bound(child, p));

    // Outside a binding there is nothing to wait for.
    let ran = Rc::new(RefCell::new(false));
    let r = ran.clone();
    e.after_binding(move |_| *r.borrow_mut() = true);
    assert!(*ran.borrow());
}

/// An animation step to a number property, every frame for each
/// animated property, goes the shortest way there is; what reads the
/// property sees it as it would any other write.
#[test]
fn an_animation_step_reaches_what_reads_the_property() {
    let h = engine();
    let e = &h.engine;
    let root = h.load(
        r#"import QtQuick
Item {
    property real r: 0
    property int n: 0
    property real twice: r * 2
    property int heard: 0
    onRChanged: heard++
    Item { objectName: "child"; width: r + 1 }
}"#,
    );
    let child = h.find(root, "child");
    assert_eq!(h.num(root, "twice"), 0.0);
    assert_eq!(h.num(child, "width"), 1.0);
    let r = e.property_index(root, "r").unwrap();
    let n = e.property_index(root, "n").unwrap();

    e.write_internal(root, r, Value::Real(2.5), WriteKind::Animation)
        .unwrap();
    assert_eq!(h.num(root, "r"), 2.5);
    assert_eq!(h.num(root, "twice"), 5.0);
    assert_eq!(h.num(root, "heard"), 1.0);
    assert_eq!(h.num(child, "width"), 3.5);
    assert_eq!(e.with::<Item, _>(child, |i| i.width).unwrap(), 3.5);

    // A native field, and a number of another kind, which is converted.
    let w = Item::WIDTH.index;
    e.write_internal(child, w, Value::Real(9.0), WriteKind::Animation)
        .unwrap();
    assert_eq!(e.with::<Item, _>(child, |i| i.width).unwrap(), 9.0);
    e.write_internal(root, n, Value::Real(3.75), WriteKind::Animation)
        .unwrap();
    assert_eq!(h.get(root, "n"), Value::Int(3));
}

/// A slot an animation keeps for a number property writes as the step
/// above does, and gives the value back when it no longer fits.
#[test]
fn a_number_slot_writes_as_an_animation_step_does() {
    let h = engine();
    let e = &h.engine;
    let root = h.load(
        r#"import QtQuick
Item {
    property real r: 0
    property int n: 0
    property string s: ""
    property real twice: r * 2
    property int seen: 0
    onNChanged: seen = n
    property int heard: 0
    onRChanged: heard++
    Item { objectName: "child"; width: r + 1; x: twice }
}"#,
    );
    let child = h.find(root, "child");
    let r = e.property_index(root, "r").unwrap();
    let n = e.property_index(root, "n").unwrap();
    let s = e.property_index(root, "s").unwrap();
    // Not a number, and a number nothing follows: neither has a slot.
    assert!(e.number_slot(root, s).is_none());
    assert!(
        e.number_slot(root, e.property_index(root, "heard").unwrap())
            .is_none()
    );
    // `x` has a node, since a binding gives it its value.
    let x = Item::X.index;
    // A property followed without a node is given one by the first write,
    // as an animation's first step is written the generic way.
    for p in [r, n] {
        e.write_internal(root, p, Value::Int(0), WriteKind::Animation)
            .unwrap();
    }
    let (rs, ns, xs) = (
        e.number_slot(root, r).unwrap(),
        e.number_slot(root, n).unwrap(),
        e.number_slot(child, x).unwrap(),
    );

    // Outside a batch, and with a number of the other kind, nothing is
    // written.
    assert_eq!(e.write_number(&rs, Value::Real(1.0)), Err(Value::Real(1.0)));
    e.graph().batch(|| {
        assert_eq!(e.write_number(&ns, Value::Real(2.0)), Err(Value::Real(2.0)));
    });
    assert_eq!(h.num(root, "r"), 0.0);

    e.graph().batch(|| {
        e.write_number(&rs, Value::Real(2.5)).unwrap();
        e.write_number(&ns, Value::Int(4)).unwrap();
    });
    assert_eq!(h.num(root, "r"), 2.5);
    assert_eq!(h.num(root, "twice"), 5.0);
    assert_eq!(h.num(root, "heard"), 1.0);
    assert_eq!(h.get(root, "n"), Value::Int(4));
    assert_eq!(h.num(root, "seen"), 4.0);
    assert_eq!(h.num(child, "width"), 3.5);
    assert_eq!(e.with::<Item, _>(child, |i| i.width).unwrap(), 3.5);
    // The animated value holds over the binding until the binding runs
    // again, and the native field has it.
    assert_eq!(h.num(child, "x"), 5.0);
    e.graph()
        .batch(|| e.write_number(&xs, Value::Real(7.5)).unwrap());
    assert_eq!(e.with::<Item, _>(child, |i| i.x).unwrap(), 7.5);
    assert_eq!(h.num(child, "x"), 7.5);
}

#[test]
fn a_binding_s_numbers_go_into_the_native_field_as_the_generic_store_puts_them() {
    let h = engine();
    let e = &h.engine;
    let root = h.load(
        r#"import QtQuick
Item {
    property real r: 1.5
    property int i: 2
    property var label: "a"
    Item { objectName: "child"; x: r * 2; y: i; width: r; height: label }
}"#,
    );
    let child = h.find(root, "child");
    // Bindings run when read; the field has a binding's value after that.
    let field = |f: fn(&Item) -> f64| {
        e.refresh_fields(child);
        e.with::<Item, _>(child, f).unwrap()
    };
    assert_eq!(field(|c| c.x), 3.0);
    // An int widens into a real field.
    assert_eq!(h.get(child, "y"), Value::Real(2.0));
    assert_eq!(field(|c| c.y), 2.0);
    h.set(root, "r", Value::Real(4.0));
    h.set(root, "i", Value::Int(-3));
    assert_eq!(field(|c| c.x), 8.0);
    assert_eq!(field(|c| c.y), -3.0);
    assert_eq!(h.num(child, "width"), 4.0);
    // What is not a number is converted the generic way, before and after.
    h.set(root, "label", Value::String("7".into()));
    assert_eq!(field(|c| c.height), 7.0);
    h.set(root, "label", Value::Real(1.25));
    assert_eq!(field(|c| c.height), 1.25);
    // An interceptor still sees each value and keeps the field from it.
    let seen = intercept(&h, child);
    h.set(root, "r", Value::Real(6.0));
    assert_eq!(field(|c| c.width), 4.0);
    assert_eq!(seen.borrow().last().map(|s| s.0), Some(6.0));
}
