//! A binding that a passing fault stops before it has read all it depends
//! on (its time up, a full heap) still wakes when the rest changes, so it
//! catches up once the fault has passed.

use crate::support;

use std::time::Duration;

use ljos_engine::{Engine, ObjectId, Value};
use ljos_runtime::Fault;
use proptest::prelude::*;
use support::engine;

// `gate` is a plain JS object: what it holds is read without a dependency,
// so only `a` and `b` wake `sum`.
const PAGE: &str = r#"import QtQuick
Item {
  property int a: 1
  property int b: 2
  property var gate: ({ spin: false })
  property int sum: { var x = a; if (gate.spin) { for (;;) {} } return x + b }
  property int seen: sum
  function spin(on) { gate.spin = on }
}
"#;

#[test]
fn a_binding_interrupted_before_it_read_b_runs_again_when_b_changes() {
    let h = engine();
    let e = &h.engine;
    let root = h.load(PAGE);
    e.set_js_dispatch_budget(Duration::from_millis(5), Duration::from_millis(20))
        .unwrap();
    assert_eq!(h.num(root, "seen"), 3.0);

    e.invoke_by_name(root, "spin", &[Value::Bool(true)])
        .unwrap();
    h.set(root, "a", Value::Int(10));
    assert_eq!(h.num(root, "seen"), 3.0, "interrupted, the value is kept");
    assert!(
        e.faults()
            .iter()
            .any(|r| matches!(r.fault, Fault::JsInterrupted { .. })),
        "the interrupt is reported"
    );

    e.invoke_by_name(root, "spin", &[Value::Bool(false)])
        .unwrap();
    h.set(root, "b", Value::Int(20));
    assert_eq!(
        h.num(root, "seen"),
        30.0,
        "b, which the interrupted run never read, still wakes it"
    );
}

// Each kid's `v` is lazy: the handler's read of it is a run nested in the
// handler's. The work before `root.a` stands for a cheap binding that
// happens to be running when the dispatch as a whole runs out of time.
const KIDS: &str = r#"import QtQuick
Item {
  id: root
  property int a: 7
  Component {
    id: kid
    Item { property int v: { var n = 0; for (var i = 0; i < 30000; i++) n += i; return root.a } }
  }
  function make(count) {
    var total = 0
    for (var k = 0; k < count; k++) total += kid.createObject(root).v
    return total
  }
}
"#;

/// A dispatch whose nested runs together pass its cap is interrupted in
/// whichever nested binding runs then: a binding on its first run that read
/// nothing yet. It has no value of its own to keep and nothing that would
/// wake it, so it is run again after a wait, and then follows what it reads.
#[test]
fn a_first_run_the_dispatch_around_it_cut_off_runs_again() {
    let h = engine();
    let e = &h.engine;
    let root = h.load(KIDS);
    e.set_js_dispatch_budget(Duration::from_millis(5), Duration::from_millis(20))
        .unwrap();
    poll_clock(e);

    let _ = e.invoke_by_name(root, "make", &[Value::Int(200)]);
    assert!(
        e.faults()
            .iter()
            .any(|r| matches!(r.fault, Fault::JsInterrupted { .. })),
        "the dispatch is interrupted"
    );
    e.set_js_clock(None).unwrap();
    let kids: Vec<_> = e
        .children(root)
        .into_iter()
        .filter(|k| !matches!(e.read_by_name(*k, "v"), Value::Undefined))
        .collect();
    assert!(!kids.is_empty() && kids.len() < 200, "made {}", kids.len());

    h.pass_ms(1_000);
    h.set(root, "a", Value::Int(8));
    for k in &kids {
        assert_eq!(
            h.num(*k, "v"),
            8.0,
            "every kid follows `a`, the cut-off one too"
        );
    }
}

/// A millisecond a poll: time is script work, the same on any machine.
fn poll_clock(e: &Engine) {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Instant;

    let base = Instant::now();
    let t = Rc::new(Cell::new(Duration::ZERO));
    e.set_js_clock(Some(Rc::new(move |at| {
        if at == ljos_engine::JsTiming::Poll {
            t.set(t.get() + Duration::from_millis(1));
        }
        base + t.get()
    })))
    .unwrap();
}

/// What happens to the page of kids, in any order.
#[derive(Clone, Debug)]
enum Step {
    /// A handler makes this many kids and reads each one's binding, in a
    /// dispatch its cap may cut off.
    Make(i32),
    /// `a` is written.
    SetA(i32),
    /// This many milliseconds pass.
    Pass(u64),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        (1..60i32).prop_map(Step::Make),
        (-50..50i32).prop_map(Step::SetA),
        (0..20_000u64).prop_map(Step::Pass),
    ]
}

fn kids(h: &support::Harness, root: ObjectId) -> Vec<ObjectId> {
    h.engine
        .children(root)
        .into_iter()
        .filter(|k| !matches!(h.engine.read_by_name(*k, "v"), Value::Undefined))
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]

    /// Against a model that is only `a`: whatever dispatches were cut off
    /// and wherever, once the longest wait has passed every kid holds `a`,
    /// and none is left at its type's default.
    #[test]
    fn cut_off_bindings_always_catch_up(
        // Over what one kid's binding takes alone, so that only the
        // dispatch around it can cut it off.
        hard in 12..40u64,
        steps in proptest::collection::vec(step(), 1..8),
    ) {
        let h = engine();
        let e = &h.engine;
        let root = h.load(KIDS);
        e.set_js_dispatch_budget(Duration::from_millis(1), Duration::from_millis(hard))
            .unwrap();
        poll_clock(e);
        let mut a = 7;
        for s in steps {
            match s {
                Step::Make(n) => {
                    let _ = e.invoke_by_name(root, "make", &[Value::Int(n)]);
                }
                Step::SetA(n) => {
                    h.set(root, "a", Value::Int(n));
                    a = n;
                }
                Step::Pass(ms) => h.pass_ms(ms),
            }
            h.pass_ms(ljos_engine::backoff::LONGEST_WAIT.as_millis() as u64 + 1);
            for k in kids(&h, root) {
                prop_assert_eq!(h.num(k, "v"), f64::from(a));
            }
        }
    }
}
