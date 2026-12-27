//! One test per rule in ARCHITECTURE.md §6.2 and §8.3.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ljos_reactive::{
    Diagnostic, Graph, Leftover, NodeId, NodeState, Options, OverrideValue, Provenance,
    ReactiveError, Reader, RestoreMode, WriteKind,
};

type Log<T> = Rc<RefCell<Vec<T>>>;

fn log<T>() -> Log<T> {
    Rc::new(RefCell::new(Vec::new()))
}

fn counter() -> Rc<Cell<u32>> {
    Rc::new(Cell::new(0))
}

fn counted_binding(
    g: &Graph<i64>,
    count: &Rc<Cell<u32>>,
    f: impl Fn(&Graph<i64>) -> i64 + 'static,
) -> NodeId {
    let c = count.clone();
    g.binding(g.root(), 0, move |g| {
        c.set(c.get() + 1);
        f(g)
    })
    .unwrap()
}

#[test]
fn bindings_are_lazy_and_cached() {
    let g = Graph::new();
    let a = g.property(g.root(), 1).unwrap();
    let n = counter();
    let b = counted_binding(&g, &n, move |g| g.get(a) + 1);
    assert_eq!(n.get(), 0, "not evaluated until read");
    assert_eq!(g.state(b), Some(NodeState::Dirty));
    assert_eq!(g.get(b), 2);
    assert_eq!(g.get(b), 2);
    assert_eq!(n.get(), 1, "cached");
    g.set(a, 5);
    assert_eq!(n.get(), 1, "a write does not evaluate a lazy binding");
    assert_eq!(g.get(b), 6);
    assert_eq!(n.get(), 2);
}

#[test]
fn diamond_is_glitch_free_and_runs_effect_once() {
    let g = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let b = g.binding(r, 0, move |g| g.get(a) * 2).unwrap();
    let c = g.binding(r, 0, move |g| g.get(a) * 3).unwrap();
    let seen = log();
    let s = seen.clone();
    g.effect(r, move |g| s.borrow_mut().push((g.get(b), g.get(c))))
        .unwrap();
    g.set(a, 2);
    assert_eq!(*seen.borrow(), vec![(2, 3), (4, 6)]);
}

#[test]
fn equal_values_do_not_propagate() {
    let g = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let parity = g.binding(r, 0, move |g| g.get(a) % 2).unwrap();
    let n = counter();
    let down = counted_binding(&g, &n, move |g| g.get(parity) + 100);
    let runs = counter();
    let rc = runs.clone();
    g.effect(r, move |g| {
        g.get(down);
        rc.set(rc.get() + 1);
    })
    .unwrap();
    assert_eq!((n.get(), runs.get()), (1, 1));
    g.set(a, 3); // parity unchanged
    assert_eq!((n.get(), runs.get()), (1, 1), "cut off at parity");
    let before = g.stats().propagations;
    g.set(a, 3); // same value
    assert_eq!(g.stats().propagations, before);
    g.set(a, 4);
    assert_eq!((n.get(), runs.get()), (2, 2));
}

#[test]
fn custom_equality_is_used() {
    // Compare modulo 10: 3 -> 13 is "no change".
    let g: Graph<i64> = Graph::with_options(Options {
        equals: |a, b| a % 10 == b % 10,
        ..Options::default()
    });
    let a = g.property(g.root(), 3).unwrap();
    let hits = counter();
    let h = hits.clone();
    g.watch(g.root(), a, move |_, _| h.set(h.get() + 1))
        .unwrap();
    g.set(a, 13);
    assert_eq!(hits.get(), 0);
    assert_eq!(g.get(a), 3, "equal write is not stored");
    g.set(a, 14);
    assert_eq!(hits.get(), 1);
}

#[test]
fn notify_always_propagates() {
    let g = Graph::new();
    let a = g.property(g.root(), 1).unwrap();
    let hits = log();
    let h = hits.clone();
    g.watch(g.root(), a, move |_, v| h.borrow_mut().push(*v))
        .unwrap();
    g.notify(a).unwrap();
    g.notify(a).unwrap();
    assert_eq!(*hits.borrow(), vec![1, 1]);
}

#[test]
fn external_revision_counter_reevaluates_only_its_readers() {
    // qsTr reads I18n::revision; bumping it re-runs translated bindings only.
    let g = Graph::new();
    let r = g.root();
    let revision = g.property(r, 0).unwrap();
    let other = g.property(r, 0).unwrap();
    let tr = counter();
    let plain = counter();
    let translated = counted_binding(&g, &tr, move |g| g.get(revision));
    let untranslated = counted_binding(&g, &plain, move |g| g.get(other));
    g.get(translated);
    g.get(untranslated);
    g.notify(revision).unwrap();
    g.get(translated);
    g.get(untranslated);
    assert_eq!((tr.get(), plain.get()), (2, 1));
}

#[test]
fn unbatched_writes_notify_per_write_batched_once() {
    let g = Graph::new();
    let r = g.root();
    let a = g.property(r, 0).unwrap();
    let b = g.property(r, 0).unwrap();
    let c = g.binding(r, 0, move |g| g.get(a) + g.get(b)).unwrap();
    let seen = log();
    let s = seen.clone();
    g.watch(r, c, move |_, v| s.borrow_mut().push(*v)).unwrap();

    // Qt quirk apps rely on: one handler call per intermediate value.
    g.set(a, 1);
    g.set(b, 2);
    assert_eq!(*seen.borrow(), vec![1, 3]);

    let flushes = g.stats().flushes;
    g.batch(|| {
        g.set(a, 10);
        g.set(b, 20);
        // Reads inside a batch pull current values.
        assert_eq!(g.get(c), 30);
        g.batch(|| g.set(a, 11));
    });
    assert_eq!(*seen.borrow(), vec![1, 3, 31]);
    assert_eq!(g.stats().flushes, flushes + 1);
}

#[test]
fn handlers_are_synchronous_guard_flag_idiom() {
    let g = Graph::new();
    let r = g.root();
    let x = g.property(r, 0).unwrap();
    let guard = Rc::new(Cell::new(false));
    let fired = log();
    let (gd, f) = (guard.clone(), fired.clone());
    g.watch(r, x, move |_, v| {
        if !gd.get() {
            f.borrow_mut().push(*v);
        }
    })
    .unwrap();
    guard.set(true);
    g.set(x, 1);
    guard.set(false);
    g.set(x, 2);
    assert_eq!(*fired.borrow(), vec![2]);
}

#[test]
fn effects_run_in_height_order() {
    let g = Graph::new();
    let r = g.root();
    let a = g.property(r, 0).unwrap();
    let b = g.binding(r, 0, move |g| g.get(a) + 1).unwrap();
    let c = g.binding(r, 0, move |g| g.get(b) + 1).unwrap();
    let order = log();
    // Created deepest first so creation order cannot explain the result.
    for (name, node) in [("c", c), ("b", b), ("a", a)] {
        let o = order.clone();
        g.effect(r, move |g| {
            g.get(node);
            o.borrow_mut().push(name);
        })
        .unwrap();
    }
    order.borrow_mut().clear();
    g.set(a, 5);
    assert_eq!(*order.borrow(), vec!["a", "b", "c"]);
}

#[test]
fn dependencies_follow_the_branch_taken() {
    let g = Graph::new();
    let r = g.root();
    let flag = g.property(r, 1).unwrap();
    let left = g.property(r, 10).unwrap();
    let right = g.property(r, 20).unwrap();
    let n = counter();
    let pick = counted_binding(&g, &n, move |g| {
        if g.get(flag) != 0 {
            g.get(left)
        } else {
            g.get(right)
        }
    });
    assert_eq!(g.get(pick), 10);
    assert_eq!(g.sources(pick), vec![flag, left]);
    g.set(right, 21);
    assert_eq!(
        g.state(pick),
        Some(NodeState::Clean),
        "right not a dependency"
    );
    g.set(flag, 0);
    assert_eq!(g.get(pick), 21);
    assert_eq!(g.sources(pick), vec![flag, right]);
    assert!(g.observers(left).is_empty(), "dead branch unsubscribed");
    g.set(left, 11);
    assert_eq!(g.state(pick), Some(NodeState::Clean));
}

#[test]
fn binding_loop_is_reported_and_broken() {
    let g = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let b = g.property(r, 2).unwrap();
    g.bind(a, move |g| g.get(b) + 1).unwrap();
    g.bind(b, move |g| g.get(a) + 1).unwrap();
    // Reading a evaluates b, which reads a while a is computing.
    let v = g.get(a);
    assert_eq!(v, 3, "b saw a's stale value 1");
    let diags = g.take_diagnostics();
    assert_eq!(
        diags,
        vec![Diagnostic::BindingLoop {
            node: a,
            cycle: vec![a, b]
        }]
    );
    // Further reads terminate too.
    g.get(b);
    g.get(a);
}

#[test]
fn self_reading_binding_is_a_loop() {
    let g = Graph::new();
    let a = g.property(g.root(), 5).unwrap();
    g.bind(a, move |g| g.get(a) + 1).unwrap();
    assert_eq!(g.get(a), 6);
    assert!(matches!(
        g.take_diagnostics()[..],
        [Diagnostic::BindingLoop { node, .. }] if node == a
    ));
    assert!(g.sources(a).is_empty(), "no self edge");
}

#[test]
fn a_self_read_taken_back_is_no_loop() {
    let g = Graph::new();
    let a = g.property(g.root(), 5).unwrap();
    // Reads itself and gives back what it read, beside a part that
    // changes the result.
    g.bind(a, move |g| {
        let own = g.get(a);
        assert!(g.take_self_read());
        own - own % 10 + 7
    })
    .unwrap();
    assert_eq!(g.get(a), 7);
    assert!(g.take_diagnostics().is_empty());
    assert!(g.sources(a).is_empty(), "no self edge");
}

#[test]
fn a_self_read_given_back_is_a_loop() {
    let g = Graph::new();
    let a = g.property(g.root(), 5).unwrap();
    g.bind(a, move |g| {
        let own = g.get(a);
        assert!(g.take_self_read());
        assert!(!g.take_self_read(), "taken");
        g.self_read();
        own + 1
    })
    .unwrap();
    assert_eq!(g.get(a), 6);
    assert!(matches!(
        g.take_diagnostics()[..],
        [Diagnostic::BindingLoop { node, .. }] if node == a
    ));
}

#[test]
fn handler_ping_pong_is_capped() {
    let g = Graph::new();
    let r = g.root();
    let a = g.property(r, 0).unwrap();
    let b = g.property(r, 0).unwrap();
    g.watch(r, a, move |g, v| g.set(b, v + 1)).unwrap();
    g.watch(r, b, move |g, v| g.set(a, v + 1)).unwrap();
    g.set(a, 1);
    let diags = g.take_diagnostics();
    assert!(
        diags
            .iter()
            .any(|d| matches!(d, Diagnostic::RerunLimit { runs: 100, .. })),
        "{diags:?}"
    );
    // The graph still works afterwards.
    g.set(a, 1000);
    assert!(g.get(a) >= 1000);
}

#[test]
fn diagnostic_handler_receives_reports() {
    let g = Graph::new();
    let got = log();
    let s = got.clone();
    g.set_diagnostic_handler(move |d| s.borrow_mut().push(d.clone()));
    let a = g.property(g.root(), 0).unwrap();
    g.bind(a, move |g| g.get(a) + 1).unwrap();
    g.get(a);
    assert_eq!(got.borrow().len(), 1);
    assert!(g.take_diagnostics().is_empty());
}

#[test]
fn assignment_breaks_binding_and_qt_binding_reinstalls() {
    let g = Graph::new();
    let r = g.root();
    let src = g.property(r, 1).unwrap();
    let x = g.property(r, 0).unwrap();
    assert_eq!(g.provenance(x), Some(Provenance::Default));
    g.bind(x, move |g| g.get(src) * 10).unwrap();
    assert_eq!(g.get(x), 10);
    assert_eq!(g.provenance(x), Some(Provenance::Bound));

    g.set(x, 7);
    assert_eq!(g.provenance(x), Some(Provenance::Assigned));
    assert!(!g.is_bound(x));
    assert!(g.observers(src).is_empty());
    g.set(src, 2);
    assert_eq!(g.get(x), 7, "binding is gone");

    g.bind(x, move |g| g.get(src) * 100).unwrap();
    assert_eq!(g.get(x), 200);
    assert_eq!(g.base_provenance(x), Some(Provenance::Bound));
}

/// `x` gives 10, and 50 where `n` is 2, once `replace` has given it
/// something else.
fn replaced_at_two(
    g: &Graph<i64>,
    replace: impl Fn(&Graph<i64>, NodeId, NodeId) -> i64 + 'static,
) -> (NodeId, NodeId, Rc<Cell<u32>>) {
    let n = g.property(g.root(), 1).unwrap();
    let x = g.property(g.root(), 0).unwrap();
    let runs = counter();
    let c = runs.clone();
    g.bind(x, move |g| {
        c.set(c.get() + 1);
        if g.get(n) == 2 { replace(g, x, n) } else { 10 }
    })
    .unwrap();
    (n, x, runs)
}

fn both_modes() -> [Graph<i64>; 2] {
    [false, true].map(|eager| {
        Graph::with_options(Options {
            eager,
            ..Options::default()
        })
    })
}

#[test]
fn a_binding_put_on_by_the_one_it_replaces_is_what_the_reader_gets() {
    for g in both_modes() {
        let (n, x, runs) = replaced_at_two(&g, |g, x, n| {
            g.bind(x, move |g| g.get(n) * 100).unwrap();
            50
        });
        // Read alone, through others, and by an effect.
        let next = g.binding(g.root(), 0, move |g| g.get(x) + 1).unwrap();
        let after = g.binding(g.root(), 0, move |g| g.get(next) + 1).unwrap();
        let seen = log();
        let s = seen.clone();
        g.effect(g.root(), move |g| s.borrow_mut().push(g.get(after)))
            .unwrap();
        for (to, is) in [(1, 10), (2, 200), (3, 300), (9, 900)] {
            g.set(n, to);
            assert_eq!(g.get(after), is + 2, "{to}");
            assert_eq!(g.get(x), is, "{to}");
        }
        assert_eq!(*seen.borrow(), [12, 202, 302, 902]);
        assert_eq!(runs.get(), 2);
        assert_eq!(g.take_diagnostics(), []);
    }
}

#[test]
fn a_binding_that_gives_what_the_one_it_replaced_gave_goes_on_being_followed() {
    for g in both_modes() {
        let (n, x, _) = replaced_at_two(&g, |g, x, n| {
            g.bind(x, move |g| g.get(n) * 5).unwrap();
            50
        });
        let next = g.binding(g.root(), 0, move |g| g.get(x) + 1).unwrap();
        for (to, is) in [(1, 11), (2, 11), (3, 16)] {
            g.set(n, to);
            assert_eq!(g.get(next), is, "{to}");
        }
    }
}

#[test]
fn each_binding_of_a_chain_that_replace_each_other_runs_once() {
    fn chain(g: &Graph<i64>, x: NodeId, n: NodeId, left: i64, runs: Rc<Cell<u32>>) {
        g.bind(x, move |g| {
            runs.set(runs.get() + 1);
            if left > 0 {
                chain(g, x, n, left - 1, runs.clone());
            }
            g.get(n) * 10 + left
        })
        .unwrap();
    }
    for g in both_modes() {
        let n = g.property(g.root(), 2).unwrap();
        let x = g.property(g.root(), 0).unwrap();
        let runs = counter();
        chain(&g, x, n, 4, runs.clone());
        assert_eq!((g.get(x), runs.get()), (20, 5));
        g.set(n, 3);
        assert_eq!((g.get(x), runs.get()), (30, 6));
        assert_eq!(g.take_diagnostics(), []);
    }
}

#[test]
fn bindings_that_replace_each_other_without_end_are_stopped() {
    fn endless(g: &Graph<i64>, x: NodeId, n: NodeId, runs: Rc<Cell<u32>>) {
        g.bind(x, move |g| {
            runs.set(runs.get() + 1);
            let now = g.get(n);
            if now == 2 {
                endless(g, x, n, runs.clone());
            }
            now * 10
        })
        .unwrap();
    }
    // Lazy only: eager, each runs inside the one before.
    let g = Graph::new();
    let n = g.property(g.root(), 1).unwrap();
    let x = g.property(g.root(), 0).unwrap();
    let runs = counter();
    endless(&g, x, n, runs.clone());
    assert_eq!(g.get(x), 10);
    g.set(n, 2);
    assert_eq!(g.get(x), 10, "it keeps what it had");
    let cap = Options::<i64>::default().max_reruns_per_flush;
    assert_eq!(runs.get(), 1 + cap);
    assert!(matches!(
        g.take_diagnostics()[..],
        [Diagnostic::BindingLoop { node, .. }] if node == x
    ));
    assert_eq!(g.get(x), 10);
    assert_eq!(runs.get(), 1 + cap, "a read does not start it again");
    g.set(n, 3);
    assert_eq!(g.get(x), 30, "a change does");
    assert_eq!(g.take_diagnostics(), []);
}

#[test]
fn what_a_replaced_binding_read_is_no_loop_of_the_new_one() {
    for g in both_modes() {
        // It read its own value before it was replaced...
        let (n, before, _) = replaced_at_two(&g, |g, x, n| {
            let old = g.get(x);
            g.bind(x, move |g| g.get(n) * 100).unwrap();
            old
        });
        // ...or after, which is then the new one's.
        let (m, after, _) = replaced_at_two(&g, |g, x, n| {
            g.bind(x, move |g| g.get(n) * 100).unwrap();
            assert_eq!(g.get(x), 200);
            1
        });
        for (to, is) in [(1, 10), (2, 200), (3, 300), (9, 900)] {
            g.set(n, to);
            g.set(m, to);
            assert_eq!((g.get(before), g.get(after)), (is, is), "{to}");
        }
        assert_eq!(g.take_diagnostics(), []);
    }
}

#[test]
fn a_value_a_binding_writes_over_itself_stays() {
    for g in both_modes() {
        let (n, x, runs) = replaced_at_two(&g, |g, x, _| {
            g.set(x, 70);
            50
        });
        let next = g.binding(g.root(), 0, move |g| g.get(x) + 1).unwrap();
        for (to, is) in [(1, 11), (2, 71), (3, 71)] {
            g.set(n, to);
            assert_eq!(g.get(next), is, "{to}");
        }
        assert_eq!(runs.get(), 2);
        assert!(!g.is_bound(x));
    }
}

#[test]
fn a_binding_is_told_whether_it_is_the_one_running() {
    let g = Graph::<i64>::new();
    let x = g.property(g.root(), 0).unwrap();
    let told = log();
    let t = told.clone();
    g.bind(x, move |g| {
        let look = |g: &Graph<i64>| (g.written_is_running(x), g.is_reading(x));
        t.borrow_mut().push(look(g));
        t.borrow_mut().push(g.untrack(|| look(g)));
        g.bind(x, |_| 1).unwrap();
        t.borrow_mut().push(look(g));
        0
    })
    .unwrap();
    assert_eq!((g.written_is_running(x), g.is_reading(x)), (false, false));
    assert_eq!(g.get(x), 1);
    assert_eq!(*told.borrow(), [(true, true), (true, false), (false, true)]);
    assert_eq!((g.written_is_running(x), g.is_reading(x)), (false, false));
}

#[test]
fn animation_write_keeps_binding() {
    let g = Graph::new();
    let r = g.root();
    let target = g.property(r, 100).unwrap();
    let x = g.binding(r, 0, move |g| g.get(target)).unwrap();
    assert_eq!(g.get(x), 100);
    g.write(x, 50, WriteKind::Animation).unwrap();
    assert_eq!(g.get(x), 50);
    assert_eq!(g.provenance(x), Some(Provenance::Animated));
    assert!(g.is_bound(x));
    g.set(target, 200);
    assert_eq!(g.get(x), 200);
    assert_eq!(g.provenance(x), Some(Provenance::Bound));
}

/// Nothing keeps the value an animation of a plain property started from.
#[test]
fn an_animated_plain_property_has_the_animated_value_as_its_own() {
    let g = Graph::new();
    let r = g.root();
    let x = g.property(r, 100).unwrap();
    g.write(x, 50, WriteKind::Animation).unwrap();
    assert_eq!(g.base_value(x), Some(50));
    let o = g.push_override(x, OverrideValue::Value(5)).unwrap();
    assert_eq!(g.base_value(x), Some(50), "its own, under the override");
    g.write(x, 7, WriteKind::Animation).unwrap();
    assert_eq!(g.base_value(x), Some(50), "it is the override's that moves");
    g.remove_override(x, o, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 50);

    let bound = g.binding(r, 0, |_| 100).unwrap();
    assert_eq!(g.get(bound), 100);
    g.write(bound, 50, WriteKind::Animation).unwrap();
    assert_eq!(g.base_value(bound), None, "the binding is its own");
}

#[test]
fn host_write_keeps_binding_and_says_it_was_the_host() {
    let g = Graph::new();
    let r = g.root();
    let target = g.property(r, 100).unwrap();
    let x = g.binding(r, 0, move |g| g.get(target)).unwrap();
    assert_eq!(g.get(x), 100);
    g.write(x, 50, WriteKind::Host).unwrap();
    assert_eq!(g.get(x), 50);
    assert_eq!(g.provenance(x), Some(Provenance::Host));
    g.write(x, 60, WriteKind::Animation).unwrap();
    assert_eq!(g.provenance(x), Some(Provenance::Animated));
    g.write(x, 70, WriteKind::Host).unwrap();
    g.set(target, 200);
    assert_eq!(g.get(x), 200);
    assert_eq!(g.provenance(x), Some(Provenance::Bound));
}

/// A binding that has not run yet holds no value of its own: a host write
/// over it is the property's value from then on, as it is over one that
/// ran, and the binding gives its value again once what it reads changes.
#[test]
fn a_host_write_over_a_binding_that_never_ran_lasts() {
    let g = Graph::new();
    let r = g.root();
    let implicit = g.property(r, 0).unwrap();
    let runs = counter();
    let size = counted_binding(&g, &runs, move |g| g.get(implicit));
    g.batch(|| g.write(size, 240, WriteKind::Host).unwrap());
    assert_eq!(g.get(size), 240);
    assert_eq!(g.provenance(size), Some(Provenance::Host));
    assert!(g.is_bound(size));
    g.set(implicit, 100);
    assert_eq!(g.get(size), 100);
    assert_eq!(g.provenance(size), Some(Provenance::Bound));
    // One run for the write, which a read would have made, and one for the
    // change.
    assert_eq!(runs.get(), 2);
    g.check_invariants().unwrap();
}

/// The same over a binding that was due again: Qt runs a binding when what
/// it reads changes, so a host write after that change is the last word.
#[test]
fn a_host_write_after_a_change_the_binding_had_not_run_for_lasts() {
    let g = Graph::new();
    let r = g.root();
    let implicit = g.property(r, 0).unwrap();
    let size = g.binding(r, 0, move |g| g.get(implicit)).unwrap();
    assert_eq!(g.get(size), 0);
    g.batch(|| {
        g.set(implicit, 50);
        g.write(size, 240, WriteKind::Host).unwrap();
    });
    assert_eq!(g.get(size), 240);
    g.set(implicit, 60);
    assert_eq!(g.get(size), 60);
    g.check_invariants().unwrap();
}

/// The same when the change is a step away, through a binding in between:
/// the binding written over only may be due, and the catch-up walks to the
/// change and runs it, so the write still comes last.
#[test]
fn a_host_write_after_a_change_a_step_away_lasts() {
    let g = Graph::new();
    let r = g.root();
    let implicit = g.property(r, 0).unwrap();
    let mid = g.binding(r, 0, move |g| g.get(implicit)).unwrap();
    let size = g.binding(r, 0, move |g| g.get(mid)).unwrap();
    assert_eq!(g.get(size), 0);
    g.batch(|| {
        g.set(implicit, 50);
        g.write(size, 240, WriteKind::Host).unwrap();
    });
    assert_eq!(g.get(size), 240);
    assert_eq!(g.provenance(size), Some(Provenance::Host));
    g.set(implicit, 60);
    assert_eq!(g.get(size), 60);
    g.check_invariants().unwrap();
}

/// When the binding in between gives the value it gave before, the one
/// written over has nothing new to run for: the catch-up runs it not at
/// all, the write lasts, and a later change that does get through reaches it.
#[test]
fn a_host_write_after_a_change_that_does_not_get_through_lasts() {
    let g = Graph::new();
    let r = g.root();
    let implicit = g.property(r, 0).unwrap();
    let mid = g.binding(r, 0, move |g| g.get(implicit) / 100).unwrap();
    let runs = counter();
    let size = counted_binding(&g, &runs, move |g| g.get(mid));
    assert_eq!(g.get(size), 0);
    assert_eq!(runs.get(), 1);
    g.batch(|| {
        g.set(implicit, 50);
        g.write(size, 240, WriteKind::Host).unwrap();
    });
    assert_eq!(g.get(size), 240);
    assert_eq!(runs.get(), 1);
    g.set(implicit, 300);
    assert_eq!(g.get(size), 3);
    assert_eq!(g.provenance(size), Some(Provenance::Bound));
    g.check_invariants().unwrap();
}

/// The run a host write makes first is a run like a read's: a loop it
/// finds is told to the handler by the time the write returns, not at
/// some later read.
#[test]
fn a_loop_the_run_before_a_host_write_finds_is_told_at_the_write() {
    let g = Graph::new();
    let got = log();
    let s = got.clone();
    g.set_diagnostic_handler(move |d| s.borrow_mut().push(d.clone()));
    let a = g.property(g.root(), 5).unwrap();
    g.bind(a, move |g| g.get(a) + 1).unwrap();
    g.write(a, 240, WriteKind::Host).unwrap();
    assert!(
        matches!(got.borrow()[..], [Diagnostic::BindingLoop { node, .. }] if node == a),
        "{:?}",
        got.borrow()
    );
    assert_eq!(g.get(a), 240);
}

/// Nothing reads a binding nobody wrote over: a host write elsewhere runs
/// nothing.
#[test]
fn a_host_write_runs_no_binding_but_the_one_it_writes() {
    let g = Graph::new();
    let r = g.root();
    let input = g.property(r, 0).unwrap();
    let runs = counter();
    let _other = counted_binding(&g, &runs, move |g| g.get(input));
    g.write(input, 5, WriteKind::Host).unwrap();
    assert_eq!(runs.get(), 0);
}

#[test]
fn override_stack_restore_modes() {
    let g = Graph::new();
    let r = g.root();
    let src = g.property(r, 1).unwrap();
    let x = g.binding(r, 0, move |g| g.get(src)).unwrap();
    let seen = log();
    let s = seen.clone();
    g.watch(r, x, move |_, v| s.borrow_mut().push(*v)).unwrap();

    // State A: constant override.
    let a = g.push_override(x, OverrideValue::Value(5)).unwrap();
    assert_eq!(g.get(x), 5);
    assert_eq!(g.override_count(x), 1);
    g.set(src, 2);
    assert_eq!(g.get(x), 5, "covered binding is inactive");

    // Binding {} on top of the state.
    let b = g
        .push_override(x, OverrideValue::binding(move |g| g.get(src) * 100))
        .unwrap();
    assert_eq!(g.get(x), 200);
    assert_eq!(g.provenance(x), Some(Provenance::Bound));

    // Removing the covered state just drops it.
    g.remove_override(x, a, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 200);

    // Restoring the base binding.
    g.remove_override(x, b, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 2);
    assert_eq!(g.override_count(x), 0);
    g.set(src, 3);
    assert_eq!(g.get(x), 3, "base binding live again");
    assert_eq!(*seen.borrow(), vec![5, 200, 2, 3]);

    // RestoreMode::None keeps the current value and breaks the base binding.
    let c = g.push_override(x, OverrideValue::Value(9)).unwrap();
    g.remove_override(x, c, RestoreMode::None).unwrap();
    assert_eq!(g.get(x), 9);
    assert!(!g.is_bound(x));
    assert_eq!(g.provenance(x), Some(Provenance::Assigned));

    // RestoreMode::Value restores a plain value...
    let d = g.push_override(x, OverrideValue::Value(1)).unwrap();
    g.remove_override(x, d, RestoreMode::Value).unwrap();
    assert_eq!(g.get(x), 9);
    // ...but RestoreMode::Binding does not.
    let e = g.push_override(x, OverrideValue::Value(4)).unwrap();
    g.remove_override(x, e, RestoreMode::Binding).unwrap();
    assert_eq!(g.get(x), 4);

    assert_eq!(
        g.remove_override(x, e, RestoreMode::None),
        Err(ReactiveError::UnknownOverride(x, e))
    );
}

#[test]
fn a_write_goes_to_the_override_the_graph_names() {
    let g = Graph::new();
    let r = g.root();
    let x = g.property(r, 0).unwrap();
    assert_eq!(g.written_override(x), None);
    let c = g.push_cover(x, OverrideValue::Value(1)).unwrap();
    assert_eq!(g.written_override(x), None, "a cover takes no write");
    g.remove_override(x, c, RestoreMode::BindingOrValue)
        .unwrap();

    let a = g.push_override(x, OverrideValue::Value(2)).unwrap();
    assert_eq!(g.written_override(x), Some(a));
    let b = g.push_override(x, OverrideValue::Value(3)).unwrap();
    assert_eq!(g.written_override(x), Some(b));
    let c = g.push_cover(x, OverrideValue::Value(1)).unwrap();
    assert_eq!(g.written_override(x), Some(b), "the one under the cover");
    g.set(x, 7);
    g.remove_override(x, c, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 7, "the write went there");
    g.remove_override(x, b, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.written_override(x), Some(a));
    g.remove_override(x, a, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.written_override(x), None);
    let run = g.effect(r, |_| {}).unwrap();
    assert_eq!(g.written_override(run), None);
}

#[test]
fn whether_a_write_ends_a_binding_is_told_of_the_layer_it_goes_to() {
    let g = Graph::new();
    let r = g.root();
    let src = g.property(r, 1).unwrap();
    let x = g.binding(r, 0, move |g| g.get(src)).unwrap();
    let told = |g: &Graph<i32>| (g.is_bound(x), g.written_is_bound(x), g.is_covered(x));
    assert_eq!(told(&g), (true, true, false));

    let c = g.push_cover(x, OverrideValue::Value(5)).unwrap();
    assert_eq!(told(&g), (false, true, true), "a cover over a binding");
    g.set(x, 7);
    assert_eq!(told(&g), (false, false, true), "the write ended it");
    g.remove_override(x, c, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(told(&g), (false, false, false));
    assert_eq!(g.base_value(x), Some(7));

    let o = g.push_override(x, OverrideValue::binding(|_| 2)).unwrap();
    assert_eq!(g.base_value(x), Some(7), "its own, under the override");
    let h = g.push_hold(x, OverrideValue::Value(5)).unwrap();
    assert_eq!(told(&g), (false, true, true), "a hold over an override");
    g.remove_override(x, h, RestoreMode::None).unwrap();
    g.remove_override(x, o, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(told(&g), (false, false, false));
    let run = g.effect(r, |_| {}).unwrap();
    assert!(!g.written_is_bound(run) && !g.is_covered(run));
}

/// What an owner keeps beside a layer's binding (a value's bound members) is
/// moved to the layer below once the override let go: the binding that was
/// there must not be alive by then.
#[test]
fn a_binding_over_a_let_go_override_ends_the_one_below_it_at_once() {
    let g = Graph::new();
    let r = g.root();
    let held = |v: i64| {
        let kept = Rc::new(v);
        let weak = Rc::downgrade(&kept);
        (move |_: &Graph<i64>| *kept, weak)
    };
    let (own, own_alive) = held(1);
    let (low, low_alive) = held(3);
    let (high, high_alive) = held(5);
    let x = g.binding(r, 0, own).unwrap();
    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(2))
        .unwrap();
    g.bind(x, low).unwrap();
    let b = g
        .push_override_to_let_go(x, OverrideValue::Value(4))
        .unwrap();
    g.bind(x, high).unwrap();
    assert_eq!(g.get(x), 5);
    assert_eq!(own_alive.strong_count(), 1);
    assert_eq!(low_alive.strong_count(), 1);

    g.batch(|| {
        g.let_go_override(x, b, RestoreMode::BindingOrValue)
            .unwrap();
        assert_eq!(low_alive.strong_count(), 0, "gone when the call returns");
        assert_eq!(high_alive.strong_count(), 1);
        g.let_go_override(x, a, RestoreMode::BindingOrValue)
            .unwrap();
        assert_eq!(own_alive.strong_count(), 0);
        assert_eq!(high_alive.strong_count(), 1);
    });
    assert_eq!(g.written_override(x), None);
    assert_eq!(g.get(x), 5);
}

#[test]
fn an_override_as_a_write_leaves_what_was_only_followed_a_value() {
    let g = Graph::new();
    let r = g.root();
    let src = g.property(r, 30).unwrap();
    let following = || {
        let x = g.binding(r, 0, move |g| g.get(src)).unwrap();
        g.mark_following(x).unwrap();
        x
    };

    // Restored, the override gives back the value followed when it came.
    let x = following();
    assert_eq!(g.get(x), 30);
    let o = g
        .push_override_as_write(x, OverrideValue::Value(120))
        .unwrap();
    assert!(!g.is_following(x), "the following binding is gone");
    g.set(src, 40);
    assert_eq!(g.get(x), 120);
    g.remove_override(x, o, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 30);
    g.set(src, 50);
    assert_eq!(g.get(x), 30, "what it followed no longer moves it");
    assert!(!g.is_bound(x));
    assert_eq!(g.provenance(x), Some(Provenance::Assigned));

    // With no binding to restore, the override's value stays.
    let y = following();
    let o = g
        .push_override_as_write(y, OverrideValue::Value(120))
        .unwrap();
    g.remove_override(y, o, RestoreMode::Binding).unwrap();
    g.set(src, 60);
    assert_eq!(g.get(y), 120);

    // A plain override leaves the following binding under it.
    let z = following();
    let o = g.push_override(z, OverrideValue::Value(120)).unwrap();
    g.remove_override(z, o, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(z), 60);
    assert!(g.is_following(z));
    g.set(src, 70);
    assert_eq!(g.get(z), 70);
}

#[test]
fn a_write_under_a_cover_is_kept_below_it_and_seen_once_it_comes_off() {
    let g = Graph::new();
    let r = g.root();
    let src = g.property(r, 1).unwrap();
    let x = g.binding(r, 0, move |g| g.get(src)).unwrap();
    let seen = log();
    let s = seen.clone();
    g.watch(r, x, move |_, v| s.borrow_mut().push(*v)).unwrap();
    assert_eq!(g.get(x), 1);

    let c = g.push_cover(x, OverrideValue::binding(|_| 0)).unwrap();
    assert_eq!(g.get(x), 0);
    g.set(x, 7);
    assert_eq!(g.get(x), 0, "the write went under the cover");
    assert_eq!(g.provenance(x), Some(Provenance::Bound));
    assert_eq!(g.base_provenance(x), Some(Provenance::Assigned));
    g.set(src, 2);
    assert_eq!(g.get(x), 0);

    g.remove_override(x, c, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 7, "the write broke the base binding");
    g.set(src, 3);
    assert_eq!(g.get(x), 7);
    assert_eq!(*seen.borrow(), vec![0, 7]);

    // An override under the cover is kept there and tells no one.
    let c = g.push_cover(x, OverrideValue::binding(|_| 0)).unwrap();
    let o = g.push_override(x, OverrideValue::Value(5)).unwrap();
    assert_eq!(g.get(x), 0);
    g.set(x, 6);
    assert_eq!(g.get(x), 0);
    g.remove_override(x, o, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 0);
    g.remove_override(x, c, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(
        g.get(x),
        7,
        "the write made under the override left with it"
    );
}

#[test]
fn a_write_under_nested_covers_survives_removing_the_lower_cover() {
    let g = Graph::new();
    let r = g.root();
    let x = g.property(r, 0).unwrap();
    let lower = g.push_cover(x, OverrideValue::Value(0)).unwrap();
    let upper = g.push_cover(x, OverrideValue::Value(0)).unwrap();

    g.set(x, 7);
    assert_eq!(g.get(x), 0, "the write went under both covers");
    g.remove_override(x, lower, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 0, "the upper cover is still active");
    g.remove_override(x, upper, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 7, "the property kept its own written value");
}

#[test]
fn an_override_under_nested_covers_waits_for_the_last_cover() {
    let g = Graph::new();
    let r = g.root();
    let x = g.property(r, 0).unwrap();
    let seen = log();
    let s = seen.clone();
    g.watch(r, x, move |_, v| s.borrow_mut().push(*v)).unwrap();
    let lower = g.push_cover(x, OverrideValue::Value(0)).unwrap();
    let upper = g.push_cover(x, OverrideValue::Value(0)).unwrap();
    let o = g.push_override(x, OverrideValue::Value(1)).unwrap();

    assert_eq!(g.get(x), 0);
    g.remove_override(x, lower, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 0);
    assert!(seen.borrow().is_empty());
    g.remove_override(x, upper, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 1);
    g.remove_override(x, o, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 0);
    assert_eq!(*seen.borrow(), vec![1, 0]);
}

#[test]
fn restore_binding_mode_brings_binding_back() {
    let g = Graph::new();
    let r = g.root();
    let src = g.property(r, 1).unwrap();
    let x = g.binding(r, 0, move |g| g.get(src) + 1).unwrap();
    let o = g.push_override(x, OverrideValue::Value(50)).unwrap();
    g.set(src, 10);
    g.remove_override(x, o, RestoreMode::Binding).unwrap();
    assert_eq!(g.get(x), 11);
    // RestoreMode::Value over a binding keeps the override's value.
    let o = g.push_override(x, OverrideValue::Value(50)).unwrap();
    g.remove_override(x, o, RestoreMode::Value).unwrap();
    assert_eq!(g.get(x), 50);
    assert!(!g.is_bound(x));
}

const LET_GO: RestoreMode = RestoreMode::BindingOrValue;

#[test]
fn what_is_given_over_an_owners_value_stays_when_it_lets_go() {
    let g = Graph::new();
    let r = g.root();
    let src = g.property(r, 1).unwrap();
    let own = g.property(r, 10).unwrap();
    let x = g.binding(r, 0, move |g| g.get(own)).unwrap();
    let seen = log();
    let s = seen.clone();
    g.watch(r, x, move |_, v| s.borrow_mut().push(*v)).unwrap();

    // Nothing given over it: the property's own comes back.
    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(5))
        .unwrap();
    assert_eq!(g.let_go_override(x, a, LET_GO), Ok(Leftover::Gone));
    assert_eq!(g.get(x), 10);
    assert!(g.is_bound(x));

    // The owner's own value written back is still the owner's.
    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(5))
        .unwrap();
    g.set(x, 7);
    g.set(x, 5);
    g.let_go_override(x, a, LET_GO).unwrap();
    assert_eq!(g.get(x), 10);
    // So is one a binding gives, whether or not that has run.
    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(5))
        .unwrap();
    g.bind(x, move |g| g.get(src) + 4).unwrap();
    g.let_go_override(x, a, LET_GO).unwrap();
    assert_eq!(g.get(x), 10);

    // What the owner gives anew is what is compared with.
    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(5))
        .unwrap();
    g.set(x, 7);
    g.write(x, 6, WriteKind::Override(a)).unwrap();
    g.set(x, 5);
    g.set(x, 6);
    g.let_go_override(x, a, LET_GO).unwrap();
    assert_eq!(g.get(x), 10);

    // A binding goes on from where it is, and tells nobody it moved.
    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(5))
        .unwrap();
    g.bind(x, move |g| g.get(src) * 100).unwrap();
    assert_eq!(g.get(x), 100);
    seen.borrow_mut().clear();
    g.let_go_override(x, a, LET_GO).unwrap();
    assert_eq!((g.get(x), g.override_count(x)), (100, 0));
    assert!(seen.borrow().is_empty());
    g.set(src, 2);
    assert_eq!(g.get(x), 200);
    assert_eq!(*seen.borrow(), vec![200]);

    // A value written replaces the property's own binding.
    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(5))
        .unwrap();
    g.set(x, 7);
    g.let_go_override(x, a, LET_GO).unwrap();
    g.set(src, 3);
    assert_eq!(g.get(x), 7);
    assert_eq!(g.provenance(x), Some(Provenance::Assigned));

    assert_eq!(
        g.let_go_override(x, a, LET_GO),
        Err(ReactiveError::UnknownOverride(x, a))
    );
}

#[test]
fn any_value_written_over_an_owners_binding_stays() {
    let g = Graph::new();
    let r = g.root();
    let src = g.property(r, 5).unwrap();
    let x = g.property(r, 1).unwrap();
    let a = g
        .push_override_to_let_go(x, OverrideValue::binding(move |g| g.get(src)))
        .unwrap();
    assert_eq!(g.get(x), 5);
    g.set(x, 5);
    g.let_go_override(x, a, LET_GO).unwrap();
    g.set(src, 6);
    assert_eq!(g.get(x), 5);
}

#[test]
fn letting_go_under_another_override_leaves_what_was_given_beneath_it() {
    let g = Graph::new();
    let r = g.root();
    let src = g.property(r, 1).unwrap();
    let x = g.property(r, 10).unwrap();
    let push = |v| {
        g.push_override_to_let_go(x, OverrideValue::Value(v))
            .unwrap()
    };

    // Written, on the property itself.
    let a = push(50);
    g.set(x, 77);
    let b = push(60);
    assert_eq!(g.let_go_override(x, a, LET_GO), Ok(Leftover::Left(None)));
    assert_eq!(g.get(x), 60);
    g.let_go_override(x, b, LET_GO).unwrap();
    assert_eq!(g.get(x), 77);

    // Bound, on the property itself: it runs again once it shows.
    let a = push(50);
    g.bind(x, move |g| g.get(src) * 7).unwrap();
    let b = push(60);
    g.let_go_override(x, a, LET_GO).unwrap();
    g.set(src, 2);
    assert_eq!(g.get(x), 60);
    g.let_go_override(x, b, LET_GO).unwrap();
    assert_eq!(g.get(x), 14);
    g.set(src, 3);
    assert_eq!(g.get(x), 21);

    // Left on another owner's, it is something given over that owner's.
    g.set(x, 10);
    let (a, b) = (push(50), push(60));
    g.set(x, 77);
    let c = push(80);
    assert_eq!(g.let_go_override(x, b, LET_GO), Ok(Leftover::Left(Some(a))));
    assert_eq!(g.let_go_override(x, c, LET_GO), Ok(Leftover::Gone));
    assert_eq!(g.get(x), 77);
    g.let_go_override(x, a, LET_GO).unwrap();
    assert_eq!(g.get(x), 77);

    // Unless it is what that owner gave.
    g.set(x, 10);
    let (a, b) = (push(50), push(60));
    g.set(x, 50);
    g.let_go_override(x, b, LET_GO).unwrap();
    assert_eq!(g.get(x), 50);
    g.let_go_override(x, a, LET_GO).unwrap();
    assert_eq!(g.get(x), 10);

    // A value only an owner gave goes with it, in any order.
    let (a, b) = (push(50), push(60));
    g.let_go_override(x, a, LET_GO).unwrap();
    g.let_go_override(x, b, LET_GO).unwrap();
    assert_eq!(g.get(x), 10);
}

#[test]
fn where_the_mode_brings_nothing_back_an_owners_content_stays() {
    let g = Graph::new();
    let r = g.root();
    let src = g.property(r, 1).unwrap();
    let x = g.property(r, 10).unwrap();

    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(5))
        .unwrap();
    g.let_go_override(x, a, RestoreMode::None).unwrap();
    assert_eq!((g.get(x), g.override_count(x)), (5, 0));

    // A binding goes on, over a value the mode does not restore.
    let a = g
        .push_override_to_let_go(x, OverrideValue::binding(move |g| g.get(src)))
        .unwrap();
    g.let_go_override(x, a, RestoreMode::Binding).unwrap();
    g.set(src, 2);
    assert_eq!(g.get(x), 2);

    // Now there is a binding, which `Binding` restores and `Value` does not.
    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(5))
        .unwrap();
    g.let_go_override(x, a, RestoreMode::Binding).unwrap();
    assert_eq!(g.get(x), 2);
    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(5))
        .unwrap();
    g.let_go_override(x, a, RestoreMode::Value).unwrap();
    g.set(src, 3);
    assert_eq!(g.get(x), 5);

    // Under another override it is left for when that one goes.
    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(50))
        .unwrap();
    let b = g
        .push_override_to_let_go(x, OverrideValue::Value(60))
        .unwrap();
    g.let_go_override(x, a, RestoreMode::None).unwrap();
    assert_eq!(g.get(x), 60);
    g.let_go_override(x, b, LET_GO).unwrap();
    assert_eq!(g.get(x), 50);
}

#[test]
fn a_following_binding_an_owner_leaves_still_only_follows() {
    let g = Graph::new();
    let r = g.root();
    let src = g.property(r, 1).unwrap();
    let push = |x| {
        let a = g
            .push_override_to_let_go(x, OverrideValue::binding(move |g| g.get(src)))
            .unwrap();
        g.mark_following(x).unwrap();
        a
    };

    // On the property itself, on top.
    let x = g.property(r, 10).unwrap();
    let a = push(x);
    assert_eq!(
        g.let_go_override(x, a, RestoreMode::None),
        Ok(Leftover::Left(None))
    );
    assert!(g.is_following(x));
    g.set(src, 2);
    assert_eq!(g.get(x), 2);

    // On another owner's, under a third override.
    let x = g.property(r, 10).unwrap();
    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(50))
        .unwrap();
    let b = push(x);
    let c = g.push_override(x, OverrideValue::Value(60)).unwrap();
    assert!(!g.is_following(x));
    assert_eq!(
        g.let_go_override(x, b, RestoreMode::None),
        Ok(Leftover::Left(Some(a)))
    );
    g.remove_override(x, c, LET_GO).unwrap();
    assert!(g.is_following(x));

    // An author's, left where one follows, does not. Only under a cover does
    // that one outlast the owner's push, which else ends it as a write does.
    let x = g.binding(r, 0, move |g| g.get(src)).unwrap();
    g.mark_following(x).unwrap();
    let cover = g.push_cover(x, OverrideValue::Value(0)).unwrap();
    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(50))
        .unwrap();
    g.bind(x, move |g| g.get(src) * 100).unwrap();
    assert_eq!(g.let_go_override(x, a, LET_GO), Ok(Leftover::Left(None)));
    g.remove_override(x, cover, LET_GO).unwrap();
    assert_eq!(g.get(x), 200);
    assert!(!g.is_following(x));
}

#[test]
fn an_owner_that_lets_go_as_what_was_given_runs_brings_back_the_propertys_own() {
    let g = Graph::new();
    let r = g.root();
    let own = g.property(r, 10).unwrap();
    let x = g.binding(r, 0, move |g| g.get(own)).unwrap();
    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(5))
        .unwrap();
    let left = Rc::new(RefCell::new(None));
    let l = left.clone();
    g.bind(x, move |g| {
        *l.borrow_mut() = Some(g.let_go_override(x, a, LET_GO));
        30
    })
    .unwrap();
    assert_eq!(g.get(x), 10);
    assert_eq!(*left.borrow(), Some(Ok(Leftover::Gone)));
    g.set(own, 11);
    assert_eq!(g.get(x), 11);
}

/// What the owner's value is compared with is what the new binding gives,
/// not the one it replaced as that ran: let go of in that run, or later with
/// the first yet to run.
#[test]
fn an_owner_lets_go_of_a_binding_that_was_replaced_as_it_ran() {
    for g in both_modes() {
        let r = g.root();
        for (gives, in_its_run) in [(7, true), (7, false), (5, true), (5, false)] {
            let case = format!("{gives}, {in_its_run}");
            let src = g.property(r, 1).unwrap();
            let own = g.property(r, 10).unwrap();
            let x = g.binding(r, 0, move |g| g.get(own)).unwrap();
            let a = g
                .push_override_to_let_go(x, OverrideValue::Value(5))
                .unwrap();
            let left = Rc::new(RefCell::new(None));
            let l = left.clone();
            g.bind(x, move |g| {
                g.bind(x, move |g| g.get(src) * gives).unwrap();
                if in_its_run {
                    *l.borrow_mut() = Some(g.let_go_override(x, a, LET_GO));
                }
                30
            })
            .unwrap();
            if !in_its_run {
                *left.borrow_mut() = Some(g.let_go_override(x, a, LET_GO));
            }
            let stays = gives != 5;
            assert_eq!(g.get(x), if stays { 7 } else { 10 }, "{case}");
            let is = match stays {
                true => Leftover::Left(None),
                false => Leftover::Gone,
            };
            assert_eq!(*left.borrow(), Some(Ok(is)), "{case}");
            assert_eq!(g.override_count(x), 0, "{case}");
            g.set(src, 2);
            g.set(own, 11);
            assert_eq!(g.get(x), if stays { 14 } else { 11 }, "{case}");
        }
        assert_eq!(g.take_diagnostics(), []);
    }
}

#[test]
fn a_step_over_an_owners_value_stays_when_it_lets_go() {
    for how in [WriteKind::Animation, WriteKind::Host, WriteKind::Layout] {
        let g = Graph::new();
        let x = g.property(g.root(), 10).unwrap();
        let a = g
            .push_override_to_let_go(x, OverrideValue::Value(5))
            .unwrap();
        g.write(x, 7, how).unwrap();
        g.let_go_override(x, a, LET_GO).unwrap();
        assert_eq!(g.get(x), 7, "{how:?}");
    }
    // Over a binding, which stays, a step is not the property's to keep.
    let g = Graph::new();
    let x = g.property(g.root(), 10).unwrap();
    let a = g
        .push_override_to_let_go(x, OverrideValue::binding(|_| 5))
        .unwrap();
    assert_eq!(g.get(x), 5);
    g.write(x, 7, WriteKind::Animation).unwrap();
    g.let_go_override(x, a, LET_GO).unwrap();
    assert_eq!(g.get(x), 10);
}

#[test]
fn an_owner_leaves_nothing_on_a_cover_or_a_hold() {
    let g = Graph::new();
    let x = g.property(g.root(), 10).unwrap();
    let held = g.push_hold(x, OverrideValue::Value(1)).unwrap();
    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(5))
        .unwrap();
    g.set(x, 7);
    assert_eq!(g.let_go_override(x, a, LET_GO), Ok(Leftover::Gone));
    assert_eq!(g.get(x), 1);
    g.remove_override(x, held, LET_GO).unwrap();
    assert_eq!(g.get(x), 10);

    // Under a cover the owner's place is written to and left as ever.
    let a = g
        .push_override_to_let_go(x, OverrideValue::Value(5))
        .unwrap();
    let cover = g.push_cover(x, OverrideValue::Value(0)).unwrap();
    g.set(x, 7);
    g.let_go_override(x, a, LET_GO).unwrap();
    assert_eq!(g.get(x), 0);
    g.remove_override(x, cover, LET_GO).unwrap();
    assert_eq!(g.get(x), 7);
}

#[test]
fn writes_while_overridden() {
    let g = Graph::new();
    let r = g.root();
    let x = g.property(r, 1).unwrap();
    let o = g.push_override(x, OverrideValue::binding(|_| 42)).unwrap();
    assert_eq!(g.get(x), 42);

    // Initial targets the base, invisible until restored.
    g.write(x, 7, WriteKind::Initial).unwrap();
    assert_eq!(g.get(x), 42);

    // Imperative breaks the override's binding, not the base.
    g.set(x, 3);
    assert_eq!(g.get(x), 3);
    assert_eq!(g.override_count(x), 1);

    // Override(id) rewrites that entry.
    g.write(x, 4, WriteKind::Override(o)).unwrap();
    assert_eq!(g.get(x), 4);

    g.remove_override(x, o, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 7);
}

#[test]
fn frozen_scope_defers_and_coalesces_effects() {
    let g = Graph::new();
    let r = g.root();
    let page = g.create_scope(r).unwrap();
    let inner = g.create_scope(page).unwrap();
    let x = g.property(r, 0).unwrap();
    let doubled = g.binding(inner, 0, move |g| g.get(x) * 2).unwrap();
    let seen = log();
    let s = seen.clone();
    g.watch(inner, x, move |_, v| s.borrow_mut().push(*v))
        .unwrap();

    g.set_frozen(page, true).unwrap();
    assert!(g.is_frozen(inner), "freezing is inherited");
    g.set(x, 1);
    g.set(x, 2);
    g.set(x, 3);
    assert!(seen.borrow().is_empty(), "parked while frozen");
    // Bindings still answer reads while frozen.
    assert_eq!(g.get(doubled), 6);
    // A scope created under a frozen one starts frozen.
    assert!(g.is_frozen(g.create_scope(inner).unwrap()));

    g.set_frozen(page, false).unwrap();
    assert_eq!(*seen.borrow(), vec![3], "one notification, latest value");
    g.set(x, 4);
    assert_eq!(*seen.borrow(), vec![3, 4]);
}

/// A page hidden and frozen in one statement still sees itself hidden: the
/// freeze waits for the effects that change already caused.
#[test]
fn freezing_inside_a_batch_waits_for_the_effects_it_caused() {
    let g = Graph::new();
    let r = g.root();
    let page = g.create_scope(r).unwrap();
    let x = g.property(r, 0).unwrap();
    let seen = log();
    let s = seen.clone();
    g.watch(page, x, move |_, v| s.borrow_mut().push(*v))
        .unwrap();
    g.batch(|| {
        g.set(x, 1);
        g.set_frozen(page, true).unwrap();
        assert!(!g.is_frozen(page), "not before the batch ends");
    });
    assert_eq!(*seen.borrow(), vec![1]);
    assert!(g.is_frozen(page));
    g.set(x, 2);
    assert_eq!(*seen.borrow(), vec![1], "frozen from then on");
    // Thawed before the batch ends: the freeze that waited is dropped.
    g.set_frozen(page, false).unwrap();
    g.batch(|| {
        g.set_frozen(page, true).unwrap();
        g.set_frozen(page, false).unwrap();
    });
    assert!(!g.is_frozen(page));
    assert_eq!(*seen.borrow(), vec![1, 2]);
}

#[test]
fn thawing_a_child_of_a_frozen_parent_stays_frozen() {
    let g: Graph<i64> = Graph::new();
    let parent = g.create_scope(g.root()).unwrap();
    let child = g.create_scope(parent).unwrap();
    g.set_frozen(parent, true).unwrap();
    g.set_frozen(child, false).unwrap();
    assert!(g.is_frozen(child));
    g.set_frozen(child, true).unwrap();
    g.set_frozen(parent, false).unwrap();
    assert!(g.is_frozen(child), "still frozen in its own right");
}

#[test]
fn disposing_a_scope_is_deterministic() {
    let g = Graph::new();
    let r = g.root();
    let order = log();
    let outer = g.create_scope(r).unwrap();
    let child_a = g.create_scope(outer).unwrap();
    let child_b = g.create_scope(outer).unwrap();
    for (s, name) in [(outer, "outer"), (child_a, "a"), (child_b, "b")] {
        let o = order.clone();
        g.on_dispose(s, move || o.borrow_mut().push(name)).unwrap();
    }
    let x = g.property(child_a, 1).unwrap();
    let survivor_src = g.property(r, 1).unwrap();
    let y = g
        .binding(outer, 0, move |g| g.get(x) + g.get(survivor_src))
        .unwrap();
    // An observer outside the scope.
    let watcher = g
        .binding(r, 0, move |g| g.try_get(y).unwrap_or(-1))
        .unwrap();
    assert_eq!(g.get(watcher), 2);

    g.dispose_scope(outer).unwrap();
    assert_eq!(*order.borrow(), vec!["b", "a", "outer"]);
    assert!(!g.is_alive(x) && !g.is_alive(y));
    assert!(!g.scope_alive(child_a));
    assert_eq!(g.get(watcher), -1, "observer re-ran and saw the dead node");
    assert!(g.observers(survivor_src).is_empty());
    assert_eq!(g.dispose_scope(outer), Err(ReactiveError::DeadScope(outer)));
    assert_eq!(g.dispose_scope(r), Err(ReactiveError::RootScope));
    assert_eq!(g.try_get(x), None);
}

#[test]
fn scope_handle_disposes_on_drop() {
    let g: Graph<i64> = Graph::new();
    let n;
    {
        let s = g.scope_handle(g.root()).unwrap();
        n = g.property(s.id(), 1).unwrap();
        assert!(g.is_alive(n));
    }
    assert!(!g.is_alive(n));
    assert!(g.is_empty());
}

#[test]
fn writer_binding_is_promoted_to_effect_root() {
    let g = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let side = g.property(r, 0).unwrap();
    let writer = g
        .binding(r, 0, move |g| {
            let v = g.get(a);
            g.set(side, v * 10);
            v
        })
        .unwrap();
    assert!(!g.is_eager(writer));
    g.get(writer);
    assert!(g.is_eager(writer), "promoted after writing");
    // Now it runs without being read.
    g.set(a, 2);
    assert_eq!(g.state(writer), Some(NodeState::Clean));
    assert_eq!(g.get_untracked(side), 20);
}

#[test]
fn eager_mode_evaluates_without_reads_with_same_results() {
    let build = |eager: bool| {
        let g: Graph<i64> = Graph::with_options(Options {
            eager,
            ..Options::default()
        });
        let r = g.root();
        let a = g.property(r, 1).unwrap();
        let b = g.binding(r, 0, move |g| g.get(a) + 1).unwrap();
        let c = g.binding(r, 0, move |g| g.get(b) * 2).unwrap();
        (g, a, c)
    };
    let (lazy, la, lc) = build(false);
    let (eager, ea, ec) = build(true);
    assert_eq!(lazy.stats().evaluations, 0);
    assert_eq!(eager.stats().evaluations, 2);
    lazy.set(la, 5);
    eager.set(ea, 5);
    assert_eq!(eager.stats().evaluations, 4);
    assert_eq!(lazy.get(lc), eager.get(ec));
}

#[test]
fn set_eager_makes_a_polish_style_root() {
    let g = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let n = counter();
    let b = counted_binding(&g, &n, move |g| g.get(a));
    g.set_eager(b, true).unwrap();
    assert_eq!(n.get(), 1);
    g.set(a, 2);
    assert_eq!(n.get(), 2);
}

#[test]
fn watch_does_not_fire_on_creation_and_can_be_disposed() {
    let g = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let b = g.binding(r, 0, move |g| g.get(a) + 1).unwrap();
    let seen = log();
    let s = seen.clone();
    let w = g.watch(r, b, move |_, v| s.borrow_mut().push(*v)).unwrap();
    assert!(seen.borrow().is_empty());
    g.set(a, 2);
    assert_eq!(*seen.borrow(), vec![3]);
    g.dispose(w).unwrap();
    g.set(a, 3);
    assert_eq!(*seen.borrow(), vec![3]);
    assert!(g.observers(b).is_empty());
}

#[test]
fn panicking_binding_leaves_graph_usable() {
    let g = Graph::new();
    let r = g.root();
    let a = g.property(r, 0).unwrap();
    let b = g
        .binding(r, 0, move |g| {
            let v = g.get(a);
            assert!(v != 1, "boom");
            v + 1
        })
        .unwrap();
    assert_eq!(g.get(b), 1);
    g.set(a, 1);
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g.get(b)));
    assert!(res.is_err());
    assert_eq!(g.state(b), Some(NodeState::Dirty));
    g.set(a, 2);
    assert_eq!(g.get(b), 3, "retried with the closure reinstalled");
}

#[test]
fn effects_can_create_and_dispose_nodes() {
    let g = Graph::new();
    let r = g.root();
    let count = g.property(r, 0).unwrap();
    let made = Rc::new(RefCell::new(Vec::<NodeId>::new()));
    let m = made.clone();
    g.effect(r, move |g| {
        let n = g.get(count);
        for old in m.borrow_mut().drain(..) {
            g.dispose(old).unwrap();
        }
        for i in 0..n {
            let p = g.property(g.root(), i).unwrap();
            m.borrow_mut().push(p);
        }
    })
    .unwrap();
    g.set(count, 3);
    assert_eq!(g.len(), 1 + 1 + 3);
    g.set(count, 1);
    assert_eq!(g.len(), 1 + 1 + 1);
}

#[test]
fn misuse_is_an_error_not_a_panic() {
    let g = Graph::new();
    let r = g.root();
    let e = g.effect(r, |_| {}).unwrap();
    assert_eq!(
        g.write(e, 1, WriteKind::Imperative),
        Err(ReactiveError::NotAProperty(e))
    );
    assert_eq!(g.try_get(e), None);
    let p = g.property(r, 1).unwrap();
    g.dispose(p).unwrap();
    assert_eq!(g.dispose(p), Err(ReactiveError::DeadNode(p)));
    assert_eq!(g.notify(p), Err(ReactiveError::DeadNode(p)));
    assert!(g.bind(p, |_| 1).is_err());
}

#[test]
fn heights_follow_dependencies() {
    let g = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let b = g.binding(r, 0, move |g| g.get(a)).unwrap();
    let c = g.binding(r, 0, move |g| g.get(b) + g.get(a)).unwrap();
    g.get(c);
    assert_eq!(
        (g.height(a), g.height(b), g.height(c)),
        (Some(0), Some(1), Some(2))
    );
}

#[test]
fn a_write_in_an_effect_runs_its_own_observers_before_it_returns() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let s = g.property(r, 0).unwrap();
    let x = g.property(r, 0).unwrap();
    let seen = Rc::new(Cell::new(0));
    let o = seen.clone();
    g.effect(r, move |g| o.set(g.get(x))).unwrap();
    let after_write = Rc::new(Cell::new(-1));
    let a = after_write.clone();
    let o = seen.clone();
    g.effect(r, move |g| {
        let v = g.get(s);
        if v > 0 {
            g.set(x, v * 10);
            a.set(o.get());
        }
    })
    .unwrap();
    g.set(s, 4);
    assert_eq!(after_write.get(), 40);
}

#[test]
fn effects_waiting_in_one_flush_do_not_run_inside_each_other() {
    // Each effect writes a property of its own, and each write flushes. A
    // few nested flushes run every effect still waiting; past that a write
    // flushes only what it changed, so the nesting stays small however many
    // wait.
    const N: usize = 20_000;
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let s = g.property(r, 0).unwrap();
    let depth = Rc::new(Cell::new(0usize));
    let deepest = Rc::new(Cell::new(0usize));
    for _ in 0..N {
        let t = g.property(r, 0).unwrap();
        let (d, m) = (depth.clone(), deepest.clone());
        g.effect(r, move |g| {
            d.set(d.get() + 1);
            m.set(m.get().max(d.get()));
            let v = g.get(s);
            g.batch(|| g.set(t, v));
            d.set(d.get() - 1);
        })
        .unwrap();
    }
    deepest.set(0);
    g.set(s, 1);
    assert!(deepest.get() <= 16, "nested {} deep", deepest.get());
}

/// A run that reads what the last one read keeps its edges as they are;
/// only one that reads something else rebuilds them, and then it follows
/// what it read this time.
#[test]
fn same_reads_keep_their_edges() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let props: Vec<NodeId> = (0..8).map(|i| g.property(r, i).unwrap()).collect();
    let pick = g.property(r, 0).unwrap();
    let extra = g.property(r, 100).unwrap();
    let sum = Rc::new(Cell::new(0));
    let (ps, s) = (props.clone(), sum.clone());
    g.effect(r, move |g| {
        // More sources than fit inline, and one more by choice.
        let mut total: i64 = ps.iter().map(|p| g.get(*p)).sum();
        if g.get(pick) == 1 {
            total += g.get(extra);
        }
        s.set(total);
    })
    .unwrap();
    let total = |g: &Graph<i64>| props.iter().map(|p| g.get(*p)).sum::<i64>();
    let first = g.stats().source_rebuilds;
    let runs = g.stats().effect_runs;
    for i in 0..100 {
        g.set(props[i % 8], i as i64 + 10);
    }
    assert_eq!(g.stats().effect_runs, runs + 100);
    assert_eq!(g.stats().source_rebuilds, first);
    assert_eq!(sum.get(), total(&g));

    // The choice reads one more: rebuilt once, and that one is followed.
    g.set(pick, 1);
    assert_eq!(g.stats().source_rebuilds, first + 1);
    g.set(extra, 7);
    assert_eq!(sum.get(), total(&g) + 7);
    g.set(props[2], 1);
    assert_eq!(g.stats().source_rebuilds, first + 1);
    assert_eq!(sum.get(), total(&g) + 7);

    // And back: it is not followed any more.
    g.set(pick, 0);
    assert_eq!(g.stats().source_rebuilds, first + 2);
    let runs = g.stats().effect_runs;
    g.set(extra, 8);
    assert_eq!(g.stats().effect_runs, runs);
}

#[test]
fn an_effect_that_a_check_finds_dirty_runs_once_though_it_writes() {
    // The effect follows the binding, not the property: the write leaves
    // it to check, and the check finds the binding changed. It then runs
    // there, and its own write flushes what is queued; its place in the
    // queue went with the run.
    let g = Graph::new();
    let a = g.property(g.root(), 0).unwrap();
    let b = g.binding(g.root(), 0, move |g| g.get(a) * 2).unwrap();
    let out = g.property(g.root(), 0).unwrap();
    let n = counter();
    let c = n.clone();
    g.effect(g.root(), move |g| {
        c.set(c.get() + 1);
        let v = g.get(b);
        g.set(out, v);
    })
    .unwrap();
    assert_eq!(n.get(), 1);
    for i in 1..=10 {
        g.set(a, i);
        assert_eq!(n.get(), 1 + i as u32, "write {i}");
    }
    assert_eq!(g.get(out), 20);
}

#[test]
fn an_effect_whose_write_leaves_what_it_read_as_it_was_runs_once() {
    // A text lays itself out (the effect), reads the size that follows its
    // implicit size (the binding), and writes the size of its text, which
    // the binding reads. A binding that gives what it gave is no change:
    // the effect is not run again for it. One that gives more is.
    let g = Graph::new();
    let font = g.property(g.root(), 12).unwrap();
    let content = g.property(g.root(), 0).unwrap();
    let size = g
        .binding(g.root(), 0, move |g| g.get(content).max(24))
        .unwrap();
    let n = counter();
    let c = n.clone();
    g.effect(g.root(), move |g| {
        c.set(c.get() + 1);
        let f = g.get(font);
        let _ = g.get(size);
        g.untrack(|| g.batch(|| g.set(content, f + 2)));
    })
    .unwrap();
    assert_eq!(n.get(), 1);
    g.set(font, 13);
    assert_eq!(n.get(), 2, "the size it read stayed");
    assert_eq!(g.get(size), 24);
    g.set(font, 30);
    assert_eq!(n.get(), 4, "the size it read moved");
    assert_eq!(g.get(size), 32);
}

#[test]
fn an_effect_hears_of_a_change_its_own_write_ran_after_it_first_read() {
    // The first effect reads `src` for the first time in this run, then
    // writes; that write runs the second effect, which changes `src`. The
    // first had no edge to `src` yet, and runs again all the same.
    let g = Graph::new();
    let gate = g.property(g.root(), 0).unwrap();
    let src = g.property(g.root(), 0).unwrap();
    let out = g.property(g.root(), 0).unwrap();
    let seen = Rc::new(Cell::new(-1));
    let s = seen.clone();
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            s.set(g.get(src));
            g.set(out, 1);
        }
    })
    .unwrap();
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            g.set(src, 7);
        }
    })
    .unwrap();
    g.set(gate, 1);
    assert_eq!(seen.get(), 7);
}

#[test]
fn an_effect_hears_of_a_change_to_what_it_read_before_a_nested_run_read_it() {
    // As above, but after the first effect reads `src`, a binding it reads
    // reads `src` too and is done before the write: `src` names that
    // binding's run as its last reader, not the first effect's, which
    // still runs again.
    let g = Graph::new();
    let gate = g.property(g.root(), 0).unwrap();
    let src = g.property(g.root(), 0).unwrap();
    let out = g.property(g.root(), 0).unwrap();
    let also = g.binding(g.root(), 0, move |g| g.get(src)).unwrap();
    let seen = Rc::new(Cell::new(-1));
    let s = seen.clone();
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            s.set(g.get(src));
            g.get(also);
            g.set(out, 1);
        }
    })
    .unwrap();
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            g.set(src, 7);
        }
    })
    .unwrap();
    g.set(gate, 1);
    assert_eq!(seen.get(), 7);
}

#[test]
fn an_effect_hears_of_a_change_through_a_binding_a_nested_run_read_after_it() {
    // As above, through a binding of `src`: the change reaches the effect
    // as a check, from that binding, which names the nested binding's run
    // as its last reader.
    let g = Graph::new();
    let gate = g.property(g.root(), 0).unwrap();
    let src = g.property(g.root(), 0).unwrap();
    let out = g.property(g.root(), 0).unwrap();
    let b = g.binding(g.root(), 0, move |g| g.get(src)).unwrap();
    let also = g.binding(g.root(), 0, move |g| g.get(b)).unwrap();
    let seen = Rc::new(Cell::new(-1));
    let s = seen.clone();
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            s.set(g.get(b));
            g.get(also);
            g.set(out, 1);
        }
    })
    .unwrap();
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            g.set(src, 7);
        }
    })
    .unwrap();
    g.set(gate, 1);
    assert_eq!(seen.get(), 7);
}

#[test]
fn an_effect_hears_of_a_change_to_what_it_read_before_a_nested_run_took_its_read_back() {
    // As above, but the nested binding reads `src` and takes the read back:
    // `src` names no run as its last reader, and the first effect still
    // holds what it read.
    let g = Graph::new();
    let gate = g.property(g.root(), 0).unwrap();
    let src = g.property(g.root(), 0).unwrap();
    let out = g.property(g.root(), 0).unwrap();
    let aside = g
        .binding(g.root(), 0, move |g| {
            let at = g.reads_len().unwrap();
            let v = g.get(src);
            let mut gone: Vec<NodeId> = Vec::new();
            g.take_reads_since(at, &mut gone);
            v
        })
        .unwrap();
    let seen = Rc::new(Cell::new(-1));
    let s = seen.clone();
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            s.set(g.get(src));
            g.get(aside);
            g.set(out, 1);
        }
    })
    .unwrap();
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            g.set(src, 7);
        }
    })
    .unwrap();
    g.set(gate, 1);
    assert_eq!(seen.get(), 7);
}

#[test]
fn an_effect_hears_of_a_change_to_what_it_read_before_a_nested_run_took_its_read_back_and_read_again()
 {
    // As above, and after taking its read back the nested binding reads a
    // binding of `src`: `src` names that binding's run, which ends before
    // it, and the first effect still holds what it read.
    let g = Graph::new();
    let gate = g.property(g.root(), 0).unwrap();
    let src = g.property(g.root(), 0).unwrap();
    let out = g.property(g.root(), 0).unwrap();
    let inner = g.binding(g.root(), 0, move |g| g.get(src)).unwrap();
    let aside = g
        .binding(g.root(), 0, move |g| {
            let at = g.reads_len().unwrap();
            let v = g.get(src);
            let mut gone: Vec<NodeId> = Vec::new();
            g.take_reads_since(at, &mut gone);
            g.get(inner);
            v
        })
        .unwrap();
    let seen = Rc::new(Cell::new(-1));
    let s = seen.clone();
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            s.set(g.get(src));
            g.get(aside);
            g.set(out, 1);
        }
    })
    .unwrap();
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            g.set(src, 7);
        }
    })
    .unwrap();
    g.set(gate, 1);
    assert_eq!(seen.get(), 7);
}

#[test]
fn an_effect_hears_of_a_change_to_what_it_was_adopted_as_reading_beside_a_nested_run() {
    // A node made for what two runs read, one nested in the other, adopts
    // both from inside a third: the nested reader is the last, and the
    // first effect still runs again when the node changes.
    let g = Graph::new();
    let gate = g.property(g.root(), 0).unwrap();
    let n = g.property(g.root(), 0).unwrap();
    let out = g.property(g.root(), 0).unwrap();
    let readers: Rc<RefCell<Vec<Reader>>> = Rc::default();
    let r = readers.clone();
    let adopt = g
        .binding(g.root(), 0, move |g| {
            let rs: Vec<Reader> = r.borrow_mut().drain(..).collect();
            g.adopt_readers(n, rs);
            0
        })
        .unwrap();
    let r = readers.clone();
    let mid = g
        .binding(g.root(), 0, move |g| {
            r.borrow_mut().extend(g.reader());
            g.get(adopt)
        })
        .unwrap();
    let runs = Rc::new(Cell::new(0));
    let (k, r) = (runs.clone(), readers.clone());
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            r.borrow_mut().extend(g.reader());
            g.get(mid);
            g.set(out, 1);
            k.set(k.get() + 1);
        }
    })
    .unwrap();
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            g.set(n, 7);
        }
    })
    .unwrap();
    g.set(gate, 1);
    assert_eq!(runs.get(), 2);
}

#[test]
fn effects_hear_of_a_change_to_what_they_were_adopted_as_reading_inner_first_untracked() {
    // As above, but the nested effect adopts both readers itself, inside
    // `untrack`, its own first: the first effect is the last reader, and
    // the nested one, still going when the node changes, runs again too.
    let g = Graph::new();
    let gate = g.property(g.root(), 0).unwrap();
    let n = g.property(g.root(), 0).unwrap();
    let out = g.property(g.root(), 0).unwrap();
    let out2 = g.property(g.root(), 0).unwrap();
    let readers: Rc<RefCell<Vec<Reader>>> = Rc::default();
    let (outer, nested) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let (k, r) = (outer.clone(), readers.clone());
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            r.borrow_mut().extend(g.reader());
            g.set(out, 1);
            k.set(k.get() + 1);
        }
    })
    .unwrap();
    let (k, r) = (nested.clone(), readers.clone());
    g.effect(g.root(), move |g| {
        if g.get(out) != 0 {
            r.borrow_mut().extend(g.reader());
            let rs: Vec<Reader> = r.borrow_mut().drain(..).rev().collect();
            g.untrack(|| g.adopt_readers(n, rs));
            g.set(out2, 1);
            k.set(k.get() + 1);
        }
    })
    .unwrap();
    g.effect(g.root(), move |g| {
        if g.get(out2) != 0 {
            g.set(n, 7);
        }
    })
    .unwrap();
    g.set(gate, 1);
    assert_eq!((outer.get(), nested.get()), (2, 2));
}

#[test]
fn an_effect_adopted_as_reading_by_a_nested_run_that_takes_its_own_read_back_still_hears() {
    // The nested effect reads the node, adopts the first effect as its
    // reader, then takes its own read back: the first effect runs again
    // when the node changes, and the nested one, which no longer reads
    // it, does not.
    let g = Graph::new();
    let gate = g.property(g.root(), 0).unwrap();
    let n = g.property(g.root(), 0).unwrap();
    let out = g.property(g.root(), 0).unwrap();
    let out2 = g.property(g.root(), 0).unwrap();
    let outer_reader: Rc<Cell<Option<Reader>>> = Rc::default();
    let (outer, nested) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let (k, r) = (outer.clone(), outer_reader.clone());
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            r.set(g.reader());
            g.set(out, 1);
            k.set(k.get() + 1);
        }
    })
    .unwrap();
    let (k, r) = (nested.clone(), outer_reader.clone());
    g.effect(g.root(), move |g| {
        if g.get(out) != 0 {
            let at = g.reads_len().unwrap();
            g.get(n);
            g.adopt_readers(n, r.take());
            let mut gone: Vec<NodeId> = Vec::new();
            g.take_reads_since(at, &mut gone);
            g.set(out2, 1);
            k.set(k.get() + 1);
        }
    })
    .unwrap();
    g.effect(g.root(), move |g| {
        if g.get(out2) != 0 {
            g.set(n, 7);
        }
    })
    .unwrap();
    g.set(gate, 1);
    assert_eq!((outer.get(), nested.get()), (2, 1));
}

#[test]
fn an_effect_hears_of_a_change_a_nested_run_makes_after_taking_its_read_back() {
    // The nested effect reads what the first effect read, takes that read
    // back and, still going, changes it: the first effect, named again as
    // its reader, runs again and sees the change.
    let g = Graph::new();
    let gate = g.property(g.root(), 0).unwrap();
    let src = g.property(g.root(), 0).unwrap();
    let out = g.property(g.root(), 0).unwrap();
    let seen = Rc::new(Cell::new(-1));
    let s = seen.clone();
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            s.set(g.get(src));
            g.set(out, 1);
        }
    })
    .unwrap();
    let nested = Rc::new(Cell::new(0));
    let k = nested.clone();
    g.effect(g.root(), move |g| {
        if g.get(out) != 0 {
            let at = g.reads_len().unwrap();
            g.get(src);
            let mut gone: Vec<NodeId> = Vec::new();
            g.take_reads_since(at, &mut gone);
            g.set(src, 7);
            k.set(k.get() + 1);
        }
    })
    .unwrap();
    g.set(gate, 1);
    assert_eq!((seen.get(), nested.get()), (7, 1));
}

#[test]
fn a_nested_run_that_adopts_a_reader_and_reads_again_keeps_its_first_read_after_taking_back() {
    // The nested effect reads the node, adopts the first effect as its
    // reader, reads the node again and takes that second read back: it
    // still holds its first read, so both effects run again when a third
    // changes the node while they are going.
    let g = Graph::new();
    let gate = g.property(g.root(), 0).unwrap();
    let n = g.property(g.root(), 0).unwrap();
    let out = g.property(g.root(), 0).unwrap();
    let out2 = g.property(g.root(), 0).unwrap();
    let outer_reader: Rc<Cell<Option<Reader>>> = Rc::default();
    let (outer, nested) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let (k, r) = (outer.clone(), outer_reader.clone());
    g.effect(g.root(), move |g| {
        if g.get(gate) != 0 {
            r.set(g.reader());
            g.set(out, 1);
            k.set(k.get() + 1);
        }
    })
    .unwrap();
    let (k, r) = (nested.clone(), outer_reader.clone());
    g.effect(g.root(), move |g| {
        if g.get(out) != 0 {
            g.get(n);
            g.adopt_readers(n, r.take());
            let at = g.reads_len().unwrap();
            g.get(n);
            let mut gone: Vec<NodeId> = Vec::new();
            g.take_reads_since(at, &mut gone);
            g.set(out2, 1);
            k.set(k.get() + 1);
        }
    })
    .unwrap();
    g.effect(g.root(), move |g| {
        if g.get(out2) != 0 && g.untrack(|| g.get(n)) == 0 {
            g.set(n, 7);
        }
    })
    .unwrap();
    g.set(gate, 1);
    assert_eq!((outer.get(), nested.get()), (2, 2));
}

#[test]
fn only_an_assigned_value_holds_what_a_write_would_write() {
    let g = Graph::new();
    let a = g.property(g.root(), 1).unwrap();
    // Never given a value: a write of it still makes it set.
    assert!(!g.holds_assigned(a, &1));
    g.write(a, 2, WriteKind::Imperative).unwrap();
    assert!(g.holds_assigned(a, &2));
    assert!(!g.holds_assigned(a, &3));
    // A binding is replaced by the write, whatever value it gives.
    let b = g.binding(g.root(), 0, move |g| g.get(a)).unwrap();
    assert_eq!(g.get(b), 2);
    assert!(!g.holds_assigned(b, &2));
    // An animation's step is not the value the property was given.
    g.write(a, 5, WriteKind::Animation).unwrap();
    assert!(!g.holds_assigned(a, &5));
}

#[test]
fn a_write_under_a_hold_is_forgotten_with_it_and_later_overrides_go_above() {
    let g = Graph::new();
    let r = g.root();
    let x = g.property(r, 1).unwrap();

    let held = g.push_hold(x, OverrideValue::Value(5)).unwrap();
    assert!(g.is_held_against_writes(x));
    g.set(x, 7);
    assert_eq!(g.get(x), 5, "the write did not move what the hold keeps");

    let state = g.push_override(x, OverrideValue::Value(9)).unwrap();
    assert_eq!(g.get(x), 9, "an override pushed later goes above the hold");
    assert!(!g.is_held_against_writes(x));
    g.remove_override(x, state, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 5);

    g.remove_override(x, held, RestoreMode::None).unwrap();
    assert_eq!(g.get(x), 5, "the write did not come back");
    assert!(!g.is_held_against_writes(x));
    g.set(x, 8);
    assert_eq!(g.get(x), 8);
}

#[test]
fn a_binding_of_the_base_waits_under_an_override() {
    let g = Graph::new();
    let r = g.root();
    let n = g.property(r, 5).unwrap();
    let x = g.property(r, 1).unwrap();
    let seen = Rc::new(Cell::new(0));
    let s = seen.clone();
    g.effect(r, move |g| {
        g.get(x);
        s.set(s.get() + 1);
    })
    .unwrap();
    let state = g.push_override(x, OverrideValue::Value(50)).unwrap();
    let before = seen.get();
    let runs = Rc::new(Cell::new(0));
    let k = runs.clone();
    let counted = move |g: &Graph<i32>| {
        k.set(k.get() + 1);
        g.get(n) + 3
    };
    g.bind_base(x, Box::new(counted)).unwrap();
    assert_eq!(g.get(x), 50, "the override shows still");
    assert_eq!((seen.get(), runs.get()), (before, 0));
    assert_eq!(g.base_provenance(x), Some(Provenance::Bound));
    assert_eq!(g.provenance(x), Some(Provenance::Assigned));

    g.remove_override(x, state, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 8);
    g.set(n, 7);
    assert_eq!(g.get(x), 10, "it goes on following");

    // With nothing over it, it is an ordinary binding.
    g.bind_base(x, Box::new(move |g| g.get(n) * 2)).unwrap();
    assert_eq!(g.get(x), 14);
}

#[test]
fn a_binding_of_the_base_leaves_the_one_of_the_override_running() {
    let g = Graph::new();
    let r = g.root();
    let n = g.property(r, 5).unwrap();
    let x = g.binding(r, 0, move |g| g.get(n)).unwrap();
    let state = g
        .push_override(x, OverrideValue::binding(move |g| g.get(n) * 10))
        .unwrap();
    g.bind_base(x, Box::new(move |g| g.get(n) + 1)).unwrap();
    assert_eq!(g.get(x), 50);
    g.set(n, 6);
    assert_eq!(g.get(x), 60);
    g.remove_override(x, state, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 7);
}

#[test]
fn a_base_taken_back_under_an_override_shows_once_that_is_gone() {
    let g = Graph::new();
    let r = g.root();
    let n = g.property(r, 5).unwrap();
    let x = g.binding(r, 0, move |g| g.get(n)).unwrap();
    let state = g.push_override(x, OverrideValue::Value(50)).unwrap();
    g.reset_base(x, 1).unwrap();
    assert_eq!(g.get(x), 50);
    assert_eq!(g.base_value(x), Some(1));
    g.remove_override(x, state, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 1);
    assert_eq!(g.provenance(x), Some(Provenance::Default));
    g.set(n, 9);
    assert_eq!(g.get(x), 1);

    g.set(x, 4);
    g.reset_base(x, 2).unwrap();
    assert_eq!(g.get(x), 2);
    assert_eq!(g.provenance(x), Some(Provenance::Default));
}

#[test]
fn a_base_that_only_follows_says_so_under_an_override() {
    let g = Graph::new();
    let r = g.root();
    let n = g.property(r, 5).unwrap();
    let x = g.property(r, 1).unwrap();
    let state = g.push_override(x, OverrideValue::Value(50)).unwrap();
    g.bind_base(x, Box::new(move |g| g.get(n))).unwrap();
    g.mark_base_following(x).unwrap();
    assert!(g.is_base_following(x));
    assert!(!g.is_following(x));
    g.remove_override(x, state, RestoreMode::BindingOrValue)
        .unwrap();
    assert!(g.is_following(x));
    // An author's binding takes the mark away.
    g.bind_base(x, Box::new(move |g| g.get(n) + 1)).unwrap();
    assert!(!g.is_base_following(x));
}

#[test]
fn the_last_value_of_a_base_is_never_an_overrides() {
    let g = Graph::new();
    let r = g.root();
    let n = g.property(r, 5).unwrap();
    let x = g.property(r, 1).unwrap();
    assert_eq!(g.base_last(x), Some(1));
    let state = g
        .push_override_as_write(x, OverrideValue::Value(50))
        .unwrap();
    assert_eq!(g.base_last(x), Some(1));
    g.bind_base(x, Box::new(move |g| g.get(n))).unwrap();
    g.bind_base(x, Box::new(move |g| g.get(n) + 1)).unwrap();
    assert_eq!(g.base_last(x), Some(1), "neither binding has run");
    g.remove_override(x, state, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), 6);
    assert_eq!(g.base_last(x), Some(6));

    // Now the base is a binding that ran before it was covered.
    let state = g
        .push_override_as_write(x, OverrideValue::Value(50))
        .unwrap();
    let second = g
        .push_override_as_write(x, OverrideValue::Value(60))
        .unwrap();
    assert_eq!(g.base_last(x), Some(6));
    g.bind_base(x, Box::new(move |g| g.get(n) + 2)).unwrap();
    g.remove_override(x, second, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!((g.get(x), g.base_last(x)), (50, Some(6)));
    g.remove_override(x, state, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!((g.get(x), g.base_last(x)), (7, Some(7)));
}

#[test]
fn the_last_value_of_a_base_takes_room_only_under_what_is_written_over_a_binding() {
    let g = Graph::new();
    let r = g.root();
    let n = g.property(r, Rc::new(5)).unwrap();
    let x = g.property(r, Rc::new(1)).unwrap();
    g.bind(x, move |g| g.get(n)).unwrap();
    g.get(x);
    let none = g.bytes();
    let over = || OverrideValue::Value(Rc::new(50));
    let hold = g.push_hold(x, over()).unwrap();
    let cover = g.push_cover(x, over()).unwrap();
    assert_eq!((g.bytes(), g.base_last(x)), (none, None));
    g.remove_override(x, cover, RestoreMode::BindingOrValue)
        .unwrap();
    g.remove_override(x, hold, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(x), Rc::new(5));

    // What is kept is let go of with the last override, and with the node.
    let five = g.get(n);
    let held = Rc::strong_count(&five);
    let state = g.push_override_as_write(x, over()).unwrap();
    assert!(g.bytes() > none);
    assert_eq!(g.base_last(x), Some(Rc::new(5)));
    assert_eq!(Rc::strong_count(&five), held);
    g.bind_base(x, Box::new(|_| Rc::new(6))).unwrap();
    g.remove_override(x, state, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!((g.get(x), g.base_last(x)), (Rc::new(6), Some(Rc::new(6))));
    assert_eq!(Rc::strong_count(&five), held - 1);

    g.bind(x, move |g| g.get(n)).unwrap();
    g.get(x);
    let binding = g.push_override_to_let_go(x, over()).unwrap();
    assert_eq!(g.base_last(x), Some(Rc::new(5)));
    assert_eq!(Rc::strong_count(&five), held);
    g.let_go_override(x, binding, RestoreMode::None).unwrap();
    assert_eq!(Rc::strong_count(&five), held - 1);

    for whole_scope in [false, true] {
        let s = g.create_scope(r).unwrap();
        let y = g.property(s, Rc::new(1)).unwrap();
        g.bind(y, move |g| g.get(n)).unwrap();
        g.get(y);
        g.push_override_as_write(y, over()).unwrap();
        assert_eq!(Rc::strong_count(&five), held);
        if whole_scope {
            g.dispose_scope(s).unwrap();
        } else {
            g.dispose(y).unwrap();
        }
        assert_eq!(Rc::strong_count(&five), held - 1);
    }
}

#[test]
fn a_base_that_only_follows_counts_as_a_value_to_what_gives_it_back() {
    for (mode, back, later) in [
        (RestoreMode::BindingOrValue, 5, 6),
        (RestoreMode::Value, 5, 6),
        (RestoreMode::Binding, 50, 50),
        (RestoreMode::None, 50, 50),
    ] {
        for lets_go in [false, true] {
            let g = Graph::new();
            let r = g.root();
            let n = g.property(r, 5).unwrap();
            let x = g.property(r, 1).unwrap();
            let over = OverrideValue::Value(50);
            let state = if lets_go {
                g.push_override_to_let_go(x, over).unwrap()
            } else {
                g.push_override(x, over).unwrap()
            };
            g.bind_base(x, Box::new(move |g| g.get(n))).unwrap();
            g.mark_base_following(x).unwrap();
            if lets_go {
                g.let_go_override(x, state, mode).unwrap();
            } else {
                g.remove_override(x, state, mode).unwrap();
            }
            assert_eq!(g.get(x), back, "{mode:?}, lets go: {lets_go}");
            assert_eq!(g.is_following(x), back == 5, "{mode:?}");
            g.set(n, 6);
            assert_eq!(g.get(x), later, "{mode:?}, lets go: {lets_go}");
        }
    }
}
