//! [`Graph::watch_ahead`] and [`Graph::watch_ahead_unrun`]: a handler that
//! runs before what depends on the property it watches, as a QML object's
//! own `onXChanged` does in Qt.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ljos_reactive::{Graph, WriteKind};

type Log = Rc<RefCell<Vec<(i64, i64)>>>;

fn log() -> Log {
    Rc::new(RefCell::new(Vec::new()))
}

/// `open` → `target: open ? 540 : 0` → `shown: target`, a handler on
/// `target` that reads `shown` (issue #116).
#[test]
fn a_handler_ahead_reads_a_binding_on_its_property_as_it_was() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let open = g.property(r, 0).unwrap();
    let target = g.binding(r, 0, move |g| g.get(open) * 540).unwrap();
    let shown = g.binding(r, 0, move |g| g.get(target)).unwrap();
    assert_eq!(g.get(shown), 0);
    let seen = log();
    let s = seen.clone();
    g.watch_ahead(r, target, move |g, v| {
        s.borrow_mut().push((*v, g.get(shown)))
    })
    .unwrap();
    g.set(open, 1);
    g.set(open, 0);
    g.set(open, 1);
    assert_eq!(*seen.borrow(), vec![(540, 0), (0, 540), (540, 0)]);
    assert_eq!(g.get(shown), 540);
}

#[test]
fn a_plain_watch_reads_the_bindings_brought_up_to_date() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 0).unwrap();
    let b = g.binding(r, 0, move |g| g.get(a) + 1).unwrap();
    assert_eq!(g.get(b), 1);
    let seen = log();
    let s = seen.clone();
    g.watch(r, a, move |g, v| s.borrow_mut().push((*v, g.get(b))))
        .unwrap();
    g.set(a, 5);
    assert_eq!(*seen.borrow(), vec![(5, 6)]);
}

/// `a` → `b: a + 1` → `c: b * 10`: the handler of `b` sees `b` new and
/// `c` as it was; that of `a` sees both as they were.
#[test]
fn along_a_chain_each_handler_ahead_sees_its_own_property_new() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 0).unwrap();
    let b = g.binding(r, 0, move |g| g.get(a) + 1).unwrap();
    let c = g.binding(r, 0, move |g| g.get(b) * 10).unwrap();
    assert_eq!(g.get(c), 10);
    let seen = log();
    let s = seen.clone();
    g.watch_ahead(r, a, move |g, _| s.borrow_mut().push((g.get(b), g.get(c))))
        .unwrap();
    let s = seen.clone();
    g.watch_ahead(r, b, move |g, v| s.borrow_mut().push((*v, g.get(c))))
        .unwrap();
    g.set(a, 1);
    assert_eq!(*seen.borrow(), vec![(1, 10), (2, 10)]);
    assert_eq!(g.get(c), 20);
}

/// What the handler writes is not the change it was told of: a binding
/// that write reaches is read brought up to date.
#[test]
fn a_binding_the_handlers_own_write_reaches_is_read_new() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 0).unwrap();
    let x = g.property(r, 0).unwrap();
    let y = g.binding(r, 0, move |g| g.get(x) + 1).unwrap();
    assert_eq!(g.get(y), 1);
    let seen = log();
    let s = seen.clone();
    g.watch_ahead(r, a, move |g, v| {
        g.set(x, *v * 2);
        s.borrow_mut().push((*v, g.get(y)));
    })
    .unwrap();
    g.set(a, 3);
    assert_eq!(*seen.borrow(), vec![(3, 7)]);
}

/// A write in a handler ahead flushes, and the other handlers waiting run
/// in it: those are not ahead, and read the bindings new.
#[test]
fn a_plain_watch_run_inside_a_handler_ahead_reads_new() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 0).unwrap();
    let b = g.binding(r, 0, move |g| g.get(a) + 1).unwrap();
    let other = g.property(r, 0).unwrap();
    assert_eq!(g.get(b), 1);
    let seen = log();
    let s = seen.clone();
    g.watch_ahead(r, a, move |g, v| {
        s.borrow_mut().push((*v, g.get(b)));
        g.set(other, *v);
    })
    .unwrap();
    let s = seen.clone();
    g.watch(r, a, move |g, v| s.borrow_mut().push((*v, g.get(b))))
        .unwrap();
    g.set(a, 5);
    assert_eq!(*seen.borrow(), vec![(5, 1), (5, 6)]);
}

/// The feature's shape: handlers ahead on `open`, `target` and `shown`
/// that write, and a watch behind on `target`, which runs last.
#[test]
fn a_watch_behind_runs_after_the_handlers_ahead_below_it() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let open = g.property(r, 0).unwrap();
    let target = g.binding(r, 0, move |g| g.get(open) * 540).unwrap();
    let shown = g.binding(r, 0, move |g| g.get(target)).unwrap();
    let chain = g.binding(r, 0, move |g| g.get(shown) + 1).unwrap();
    let out = g.property(r, 0).unwrap();
    assert_eq!(g.get(chain), 1);
    let seen = log();
    let s = seen.clone();
    g.watch_ahead(r, open, move |g, _| {
        s.borrow_mut().push((g.get(target), g.get(shown)));
        g.set(out, g.get_untracked(out) + 1);
    })
    .unwrap();
    let s = seen.clone();
    g.watch_ahead(r, target, move |g, _| {
        s.borrow_mut().push((g.get(shown), g.get(chain)));
        g.set(out, g.get_untracked(out) + 1);
    })
    .unwrap();
    let s = seen.clone();
    g.watch_ahead(r, shown, move |g, v| {
        s.borrow_mut().push((*v, g.get(chain)));
        g.set(out, g.get_untracked(out) + 1);
    })
    .unwrap();
    let s = seen.clone();
    g.watch_behind(r, target, move |g, _| {
        s.borrow_mut().push((g.get(shown), g.get(chain)));
    })
    .unwrap();
    g.set(open, 1);
    assert_eq!(*seen.borrow(), vec![(0, 0), (0, 1), (540, 1), (540, 541)],);
}

/// A binding nothing has read yet is evaluated by the first handler that
/// reads it, against what that handler sees; a change of a binding it
/// read, brought up to date later, is still the same change to the next.
#[test]
fn a_binding_first_read_in_a_handler_ahead_stays_part_of_the_change() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 0).unwrap();
    let b = g.binding(r, 0, move |g| g.get(a) * 10).unwrap();
    let c = g.binding(r, 0, move |g| g.get(b) + 1).unwrap();
    assert_eq!(g.get(b), 0);
    let seen = log();
    let s = seen.clone();
    g.watch_ahead(r, a, move |g, v| s.borrow_mut().push((*v, g.get(c))))
        .unwrap();
    let s = seen.clone();
    g.watch_ahead(r, b, move |g, v| s.borrow_mut().push((*v, g.get(c))))
        .unwrap();
    g.set(a, 1);
    assert_eq!(*seen.borrow(), vec![(1, 1), (10, 1)]);
    assert_eq!(g.get(c), 11);
}

/// A handler ahead runs before the bindings its change reaches, as
/// `onXChanged` runs in Qt before the bindings that read `x`: a host write
/// there over one of them comes before that binding's run for the change,
/// and the run takes it back. `source` → `twice: source * 2` →
/// `size: source + twice`, a handler on `source` that writes `size`.
#[test]
fn a_host_write_ahead_of_a_binding_the_change_reaches_is_taken_back() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let source = g.property(r, 0).unwrap();
    let twice = g.binding(r, 0, move |g| g.get(source) * 2).unwrap();
    let size = g
        .binding(r, 0, move |g| g.get(source) + g.get(twice))
        .unwrap();
    assert_eq!(g.get(size), 0);
    g.watch_ahead(r, source, move |g, _| {
        g.write(size, 240, WriteKind::Host).unwrap();
    })
    .unwrap();
    g.set(source, 10);
    assert_eq!(g.get(size), 30);
    g.check_invariants().unwrap();
}

/// The same write from a handler ahead of a change that does not reach
/// the binding lasts: nothing it reads changed.
#[test]
fn a_host_write_ahead_of_a_change_the_binding_does_not_read_lasts() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let source = g.property(r, 0).unwrap();
    let other = g.property(r, 0).unwrap();
    let twice = g.binding(r, 0, move |g| g.get(source) * 2).unwrap();
    let size = g
        .binding(r, 0, move |g| g.get(source) + g.get(twice))
        .unwrap();
    g.watch_ahead(r, other, move |g, _| {
        g.write(size, 240, WriteKind::Host).unwrap();
    })
    .unwrap();
    g.set(other, 1);
    assert_eq!(g.get(size), 240);
    g.set(source, 10);
    assert_eq!(g.get(size), 30);
    g.check_invariants().unwrap();
}

/// `current` → `shown: current * 10`, and a handler ahead on `current`
/// that writes `count` → `twice: count * 2` (issue #746): the write tells
/// the handlers of `count` and `twice` at once, and that of `shown` waits
/// until the handler of `current` ends, as in Qt.
#[test]
fn a_write_in_a_handler_ahead_runs_only_what_it_reached() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let current = g.property(r, 0).unwrap();
    let shown = g.binding(r, 0, move |g| g.get(current) * 10).unwrap();
    let count = g.property(r, 0).unwrap();
    let twice = g.binding(r, 0, move |g| g.get(count) * 2).unwrap();
    assert_eq!(g.get(shown), 0);
    assert_eq!(g.get(twice), 0);
    let order: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let o = order.clone();
    g.watch_ahead(r, current, move |g, _| {
        o.borrow_mut().push("handler starts");
        let n = g.get(count);
        g.set(count, n + 1);
        o.borrow_mut().push("handler ends");
    })
    .unwrap();
    let o = order.clone();
    g.watch_ahead(r, shown, move |_, _| o.borrow_mut().push("shown changed"))
        .unwrap();
    let o = order.clone();
    g.watch_ahead(r, count, move |_, _| o.borrow_mut().push("count changed"))
        .unwrap();
    let o = order.clone();
    g.watch_ahead(r, twice, move |_, _| o.borrow_mut().push("twice changed"))
        .unwrap();
    g.set(current, 1);
    assert_eq!(
        *order.borrow(),
        [
            "handler starts",
            "count changed",
            "twice changed",
            "handler ends",
            "shown changed"
        ]
    );
    assert_eq!(g.get(shown), 10);
    assert_eq!(g.get(twice), 2);
    g.check_invariants().unwrap();
}

/// Two handlers of a property whose binding has yet to run, as the files
/// an object is made by each have one: `watch_ahead` runs the binding, and
/// then neither is told of its first value.
#[test]
fn handlers_ahead_unrun_are_told_of_a_bindings_first_value_in_order() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 5).unwrap();
    let runs = Rc::new(Cell::new(0));
    let b = g.property(r, 0).unwrap();
    let seen = log();
    g.batch(|| {
        let ran = runs.clone();
        g.bind(b, move |g| {
            ran.set(ran.get() + 1);
            g.get(a) * 2
        })
        .unwrap();
        for who in 1..=3 {
            let s = seen.clone();
            g.watch_ahead_unrun(r, b, move |_, v| s.borrow_mut().push((who, *v)))
                .unwrap();
        }
        assert_eq!(runs.get(), 0);
        // What the object is given last is what the binding reads.
        g.set(a, 6);
    });
    assert_eq!(*seen.borrow(), vec![(1, 12), (2, 12), (3, 12)]);
    assert_eq!(runs.get(), 1);
    seen.borrow_mut().clear();
    g.set(a, 7);
    assert_eq!(*seen.borrow(), vec![(1, 14), (2, 14), (3, 14)]);
    g.check_invariants().unwrap();
}

#[test]
fn a_handler_ahead_unrun_is_not_told_of_the_value_there_was() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 5).unwrap();
    let b = g.property(r, 5).unwrap();
    let plain = g.property(r, 3).unwrap();
    let seen = log();
    g.batch(|| {
        g.bind(b, move |g| g.get(a)).unwrap();
        for n in [b, plain] {
            let s = seen.clone();
            g.watch_ahead_unrun(r, n, move |_, v| s.borrow_mut().push((0, *v)))
                .unwrap();
        }
    });
    assert!(seen.borrow().is_empty());
    g.set(a, 6);
    g.set(plain, 4);
    assert_eq!(*seen.borrow(), vec![(0, 6), (0, 4)]);
    g.check_invariants().unwrap();
}

/// With no batch to wait for, the binding and the handler run at once.
#[test]
fn a_handler_ahead_unrun_with_no_batch_open_is_told_before_the_call_returns() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 5).unwrap();
    let b = g.property(r, 0).unwrap();
    let runs = Rc::new(Cell::new(0));
    let ran = runs.clone();
    g.bind(b, move |g| {
        ran.set(ran.get() + 1);
        g.get(a) * 2
    })
    .unwrap();
    assert_eq!(runs.get(), 0);
    let seen = log();
    let s = seen.clone();
    g.watch_ahead_unrun(r, b, move |_, v| s.borrow_mut().push((0, *v)))
        .unwrap();
    assert_eq!(runs.get(), 1);
    assert_eq!(*seen.borrow(), vec![(0, 10)]);
    g.set(a, 6);
    assert_eq!(*seen.borrow(), vec![(0, 10), (0, 12)]);
    g.check_invariants().unwrap();
}

/// A binding that has run is one like any other.
#[test]
fn a_handler_ahead_unrun_of_a_binding_that_ran_hears_of_changes_only() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 5).unwrap();
    let b = g.binding(r, 0, move |g| g.get(a) * 2).unwrap();
    assert_eq!(g.get(b), 10);
    let seen = log();
    let s = seen.clone();
    g.watch_ahead_unrun(r, b, move |_, v| s.borrow_mut().push((0, *v)))
        .unwrap();
    assert!(seen.borrow().is_empty());
    g.set(a, 6);
    assert_eq!(*seen.borrow(), vec![(0, 12)]);
}

/// Connected while the change waits for its batch to end, a handler reads
/// what the change reached as one connected before it does.
#[test]
fn a_handler_ahead_unrun_of_a_change_under_way_reads_the_rest_as_it_was() {
    for late in [false, true] {
        let g: Graph<i64> = Graph::new();
        let r = g.root();
        let a = g.property(r, 1).unwrap();
        let b = g.binding(r, 0, move |g| g.get(a) * 2).unwrap();
        let c = g.binding(r, 0, move |g| g.get(b) + 1).unwrap();
        assert_eq!(g.get(c), 3);
        let seen = log();
        let connect = || {
            let s = seen.clone();
            g.watch_ahead_unrun(r, b, move |g, v| s.borrow_mut().push((*v, g.get(c))))
                .unwrap();
        };
        if !late {
            connect();
        }
        g.batch(|| {
            g.set(a, 2);
            if late {
                connect();
            }
        });
        assert_eq!(*seen.borrow(), vec![(4, 3)], "late: {late}");
        assert_eq!(g.get(c), 5);
        g.check_invariants().unwrap();
    }
}

/// What is left half made between two batches: `set_frozen` lets the
/// batch's own queue run, `set_parked` keeps it for later.
#[test]
fn a_parked_scope_keeps_what_the_batch_has_queued() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let half = g.create_scope(r).unwrap();
    let a = g.property(r, 5).unwrap();
    let b = g.property(half, 0).unwrap();
    let seen = log();
    g.batch(|| {
        g.bind(b, move |g| g.get(a) * 2).unwrap();
        for who in 1..=2 {
            let s = seen.clone();
            g.watch_ahead_unrun(half, b, move |_, v| s.borrow_mut().push((who, *v)))
                .unwrap();
        }
        g.set_parked(half, true).unwrap();
    });
    assert!(seen.borrow().is_empty());
    // Outside goes on.
    g.set(a, 6);
    assert!(seen.borrow().is_empty());
    g.batch(|| {
        g.set_parked(half, false).unwrap();
        let s = seen.clone();
        g.watch_ahead_unrun(half, b, move |_, v| s.borrow_mut().push((3, *v)))
            .unwrap();
        assert!(seen.borrow().is_empty());
    });
    assert_eq!(*seen.borrow(), vec![(1, 12), (2, 12), (3, 12)]);
    g.check_invariants().unwrap();
}

/// Who makes a scope parks it and who shows it freezes it: neither undoes
/// what the other asked for.
#[test]
fn a_thaw_lets_nothing_parked_run_and_a_frozen_scope_stays_so_when_parked_no_more() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let half = g.create_scope(r).unwrap();
    let a = g.property(r, 0).unwrap();
    let seen = log();
    let s = seen.clone();
    g.watch(half, a, move |_, v| s.borrow_mut().push((0, *v)))
        .unwrap();
    g.set_parked(half, true).unwrap();
    g.set(a, 1);
    g.set_frozen(half, true).unwrap();
    g.set_frozen(half, false).unwrap();
    assert!(seen.borrow().is_empty(), "still parked");

    g.set_frozen(half, true).unwrap();
    g.batch(|| g.set_parked(half, false).unwrap());
    assert!(seen.borrow().is_empty(), "still frozen");
    g.set_frozen(half, false).unwrap();
    assert_eq!(*seen.borrow(), vec![(0, 1)]);

    // Under another parent too.
    g.set_parked(half, true).unwrap();
    let other = g.create_scope(r).unwrap();
    g.reparent_scope(half, other).unwrap();
    g.set(a, 2);
    assert_eq!(*seen.borrow(), vec![(0, 1)]);
    g.set_parked(half, false).unwrap();
    assert_eq!(*seen.borrow(), vec![(0, 1), (0, 2)]);
    g.check_invariants().unwrap();
}
