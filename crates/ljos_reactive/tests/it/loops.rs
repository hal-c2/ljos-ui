//! Binding loops: what counts as one, which node is reported and what the
//! values settle to. The expected numbers are what Qt 6.11.2 (`qml6`, run as
//! a black box) leaves in the same properties.

use std::cell::Cell;
use std::rc::Rc;

use ljos_reactive::{Diagnostic, Graph, NodeId, Options, OverrideValue, RestoreMode, WriteKind};

fn graph(eager: bool) -> Graph<i64> {
    Graph::with_options(Options {
        eager,
        ..Options::default()
    })
}

/// `n` properties starting at 0, created in order.
fn props<const N: usize>(g: &Graph<i64>) -> [NodeId; N] {
    std::array::from_fn(|_| g.property(g.root(), 0).unwrap())
}

fn loops(g: &Graph<i64>) -> Vec<NodeId> {
    g.take_diagnostics()
        .into_iter()
        .map(|d| match d {
            Diagnostic::BindingLoop { node, .. } => node,
            other => panic!("unexpected {other:?}"),
        })
        .collect()
}

/// Reads every node a few times: a broken loop must not move again.
fn settled<const N: usize>(g: &Graph<i64>, nodes: [NodeId; N]) -> [i64; N] {
    let first = nodes.map(|n| g.get(n));
    for _ in 0..3 {
        assert_eq!(nodes.map(|n| g.get(n)), first, "values keep moving");
    }
    first
}

#[test]
fn an_acyclic_chain_is_no_loop_in_any_order() {
    // p = 1, q = p + 1, r = q + 1, bound in every order.
    let orders: [[usize; 3]; 6] = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    for eager in [false, true] {
        for order in orders {
            let g = graph(eager);
            let [p, q, r] = props(&g);
            g.batch(|| {
                for which in order {
                    match which {
                        0 => g.bind(p, |_| 1).unwrap(),
                        1 => g.bind(q, move |g| g.get(p) + 1).unwrap(),
                        _ => g.bind(r, move |g| g.get(q) + 1).unwrap(),
                    }
                }
            });
            assert_eq!(settled(&g, [p, q, r]), [1, 2, 3], "{eager} {order:?}");
            assert_eq!(loops(&g), [], "{eager} {order:?}");
        }
    }
}

#[test]
fn a_flush_nested_in_a_binding_is_no_loop() {
    // While `q` computes, a write flushes the queue and runs `r`, which
    // reads `q`. `q` does not depend on `r`: a stale read, not a loop.
    let g = graph(true);
    let [side, p, q, r] = props(&g);
    g.batch(|| {
        g.bind(q, move |g| {
            g.write(side, 7, WriteKind::Initial).unwrap();
            g.get(p) + 1
        })
        .unwrap();
        g.bind(r, move |g| g.get(q) + 1).unwrap();
    });
    assert_eq!(loops(&g), []);
    assert_eq!(settled(&g, [q, r]), [1, 2]);
    g.set(p, 10);
    assert_eq!(loops(&g), []);
    assert_eq!(settled(&g, [q, r]), [11, 12]);
}

#[test]
fn an_effect_that_reads_a_computing_binding_is_no_loop() {
    let g = graph(false);
    let [side, p, q] = props(&g);
    let seen = Rc::new(Cell::new(-1));
    let s = seen.clone();
    g.bind(q, move |g| {
        g.set(side, g.get_untracked(side) + 1);
        g.get(p) + 1
    })
    .unwrap();
    g.batch(|| {
        g.effect(g.root(), move |g| s.set(g.get(q))).unwrap();
    });
    assert_eq!(loops(&g), []);
    assert_eq!(seen.get(), 1);
    g.set(p, 4);
    assert_eq!(loops(&g), []);
    assert_eq!(seen.get(), 5);
}

#[test]
fn a_two_cycle_reports_the_first_evaluated_and_settles() {
    // Qt: `p: q + 1; q: p + 1` warns for p and leaves p 2, q 3.
    for eager in [false, true] {
        let g = graph(eager);
        let [p, q] = props(&g);
        g.batch(|| {
            g.bind(p, move |g| g.get(q) + 1).unwrap();
            g.bind(q, move |g| g.get(p) + 1).unwrap();
        });
        assert_eq!(settled(&g, [p, q]), [2, 3], "eager {eager}");
        assert_eq!(loops(&g), [p], "eager {eager}");
    }
}

#[test]
fn the_other_declaration_order_reports_the_other_member() {
    // Qt: `q: p + 1; p: q + 1` warns for q and leaves p 3, q 2.
    let g = graph(true);
    let [q, p] = props(&g);
    g.batch(|| {
        g.bind(q, move |g| g.get(p) + 1).unwrap();
        g.bind(p, move |g| g.get(q) + 1).unwrap();
    });
    assert_eq!(settled(&g, [p, q]), [3, 2]);
    assert_eq!(loops(&g), [q]);
}

#[test]
fn a_three_cycle_matches_qt() {
    // Qt: `a: b + 1; b: c + 1; c: a + 1` warns for a; a 3, b 5, c 4.
    for eager in [false, true] {
        let g = graph(eager);
        let [a, b, c] = props(&g);
        g.batch(|| {
            g.bind(a, move |g| g.get(b) + 1).unwrap();
            g.bind(b, move |g| g.get(c) + 1).unwrap();
            g.bind(c, move |g| g.get(a) + 1).unwrap();
        });
        assert_eq!(settled(&g, [a, b, c]), [3, 5, 4], "eager {eager}");
        let diags = g.take_diagnostics();
        assert_eq!(
            diags,
            [Diagnostic::BindingLoop {
                node: a,
                cycle: vec![a, b, c]
            }],
            "eager {eager}"
        );
    }
    // Qt: `a: c + 1; b: a + 1; c: b + 1` warns for a; a 3, b 4, c 5.
    let g = graph(true);
    let [a, b, c] = props(&g);
    g.batch(|| {
        g.bind(a, move |g| g.get(c) + 1).unwrap();
        g.bind(b, move |g| g.get(a) + 1).unwrap();
        g.bind(c, move |g| g.get(b) + 1).unwrap();
    });
    assert_eq!(settled(&g, [a, b, c]), [3, 4, 5]);
    assert_eq!(loops(&g), [a]);
}

// The products are the QML under test, written as it is there: each binding
// reads the other and still always gives 0.
#[allow(clippy::erasing_op)]
#[test]
fn a_cycle_whose_values_do_not_change_is_not_reported() {
    // Qt: `p: q * 0; q: p * 0; s: s * 1` logs nothing.
    for eager in [false, true] {
        let g = graph(eager);
        let [p, q, s] = props(&g);
        g.batch(|| {
            g.bind(p, move |g| g.get(q) * 0).unwrap();
            g.bind(q, move |g| g.get(p) * 0).unwrap();
            g.bind(s, move |g| g.get(s)).unwrap();
        });
        assert_eq!(settled(&g, [p, q, s]), [0, 0, 0]);
        assert_eq!(loops(&g), [], "eager {eager}");
    }
}

#[test]
fn a_self_loop_is_reported_once_and_runs_once() {
    // Qt: `s: s + 1` warns for s and leaves 1.
    for eager in [false, true] {
        let g = graph(eager);
        let [s] = props(&g);
        g.bind(s, move |g| g.get(s) + 1).unwrap();
        assert_eq!(settled(&g, [s]), [1]);
        let diags = g.take_diagnostics();
        assert_eq!(
            diags,
            [Diagnostic::BindingLoop {
                node: s,
                cycle: vec![s]
            }]
        );
    }
}

#[test]
fn a_binding_that_writes_what_it_read_runs_once_a_change() {
    // Qt, `n: 0; m: { n = n + 1; return n }`: n 1, m 1 with a warning for m;
    // n = 10 gives n 11, m 11 and warns again. A write of the value n
    // already holds, or of something m did not read, is no loop.
    for eager in [false, true] {
        let g = graph(eager);
        let [n, m, k, other, same] = props(&g);
        let runs = Rc::new(Cell::new(0));
        let r = runs.clone();
        g.bind(m, move |g| {
            r.set(r.get() + 1);
            let v = g.get(n) + 1;
            g.set(n, v);
            g.get(n)
        })
        .unwrap();
        assert_eq!(settled(&g, [m, n]), [1, 1], "eager {eager}");
        assert_eq!(runs.get(), 1, "eager {eager}");
        assert_eq!(loops(&g), [m]);
        g.set(n, 10);
        assert_eq!(settled(&g, [m, n]), [11, 11], "eager {eager}");
        assert_eq!(runs.get(), 2, "eager {eager}");
        assert_eq!(loops(&g), [m]);
        g.bind(other, move |g| {
            g.set(k, g.get(n) * 3);
            g.get(n)
        })
        .unwrap();
        g.bind(same, move |g| {
            g.set(n, g.get(n));
            g.get(n)
        })
        .unwrap();
        assert_eq!(settled(&g, [other, same, k]), [11, 11, 33], "eager {eager}");
        assert_eq!(loops(&g), []);
        g.check_invariants().unwrap();
    }
}

#[test]
fn every_new_trigger_reports_again_and_settles_again() {
    // Qt, `p: q + x; q: p + 1`: p 1, q 2 at first; x = 5 gives p 7, q 8;
    // x = 7 gives p 15, q 16. Each step warns once, for p.
    for eager in [false, true] {
        let g = graph(eager);
        let [x, p, q] = props(&g);
        g.batch(|| {
            g.bind(p, move |g| g.get(q) + g.get(x)).unwrap();
            g.bind(q, move |g| g.get(p) + 1).unwrap();
        });
        assert_eq!(settled(&g, [p, q]), [1, 2], "eager {eager}");
        assert_eq!(loops(&g), [p]);
        g.set(x, 5);
        assert_eq!(settled(&g, [p, q]), [7, 8], "eager {eager}");
        assert_eq!(loops(&g), [p]);
        g.set(x, 7);
        assert_eq!(settled(&g, [p, q]), [15, 16], "eager {eager}");
        assert_eq!(loops(&g), [p]);
        g.check_invariants().unwrap();
    }
}

#[test]
fn a_trigger_on_the_second_member_reports_that_member() {
    // `p: q + 1; q: p + y`. Changing y re-runs q first, so the change
    // comes back to q.
    for eager in [false, true] {
        let g = graph(eager);
        let [y, p, q] = props(&g);
        g.set(y, 1);
        g.batch(|| {
            g.bind(p, move |g| g.get(q) + 1).unwrap();
            g.bind(q, move |g| g.get(p) + g.get(y)).unwrap();
        });
        assert_eq!(settled(&g, [p, q]), [2, 3], "eager {eager}");
        assert_eq!(loops(&g), [p]);
        g.set(y, 10);
        assert_eq!(settled(&g, [q, p]), [12, 13], "eager {eager}");
        assert_eq!(loops(&g), [q]);
    }
}

#[test]
fn closing_a_cycle_at_run_time_reports_the_new_binding() {
    // Qt: `p = Qt.binding(() => q + 1)` gives p 1; then
    // `q = Qt.binding(() => p + 1)` warns for q and leaves p 3, q 2.
    for eager in [false, true] {
        let g = graph(eager);
        let [p, q] = props(&g);
        g.bind(p, move |g| g.get(q) + 1).unwrap();
        assert_eq!(g.get(p), 1);
        g.bind(q, move |g| g.get(p) + 1).unwrap();
        assert_eq!(settled(&g, [q, p]), [2, 3], "eager {eager}");
        assert_eq!(loops(&g), [q]);
    }
}

#[test]
fn a_watcher_sees_each_settled_value_once() {
    let g = graph(false);
    let [x, p, q] = props(&g);
    g.batch(|| {
        g.bind(p, move |g| g.get(q) + g.get(x)).unwrap();
        g.bind(q, move |g| g.get(p) + 1).unwrap();
    });
    assert_eq!(settled(&g, [p, q]), [1, 2]);
    assert_eq!(loops(&g), [p]);
    let seen = Rc::new(std::cell::RefCell::new(Vec::new()));
    let s = seen.clone();
    g.watch(g.root(), q, move |_, v| s.borrow_mut().push(*v))
        .unwrap();
    g.set(x, 5);
    assert_eq!(*seen.borrow(), [8]);
    assert_eq!(loops(&g), [p]);
    assert_eq!(g.get(p), 7);
}

#[test]
fn a_panicking_member_leaves_the_graph_usable() {
    let g = graph(false);
    let [x, p, q] = props(&g);
    g.bind(p, move |g| g.get(q) + g.get(x)).unwrap();
    let armed = Rc::new(Cell::new(false));
    let fuse = armed.clone();
    g.bind(q, move |g| {
        let v = g.get(p);
        assert!(!fuse.replace(false), "boom");
        v + 1
    })
    .unwrap();
    assert_eq!(settled(&g, [p, q]), [1, 2]);
    g.take_diagnostics();
    // q panics while p's cycle settles.
    armed.set(true);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        g.set(x, 5);
        g.get(p)
    }));
    assert!(r.is_err());
    g.check_invariants().unwrap();
    // q gave no value, so p's change never came back round: no loop yet.
    assert_eq!(loops(&g), []);
    // p is not left settling: q's retry is a new trigger, which comes
    // back to q and moves p once more.
    assert_eq!(g.get(q), 8);
    assert_eq!(settled(&g, [p, q]), [13, 8]);
    assert_eq!(loops(&g), [q]);
    g.set(x, 20);
    assert_eq!(settled(&g, [p, q]), [28, 29]);
}

#[test]
fn a_loop_through_bindings_stops_at_the_binding_the_change_entered() {
    // A narrow layout picks a smaller least width; the side follows the
    // larger of what it is given and the least; the layout is narrow while
    // the side is wide. Given 380 the side takes 380, the layout goes wide
    // and the least goes to 484, which would move the side again: Qt stops
    // at `side`, the binding the change came in through, and leaves every
    // other property as it was when it changed.
    for eager in [false, true] {
        let g = graph(eager);
        let [layout, mobile, least, given, side] = props(&g);
        g.set(given, 300);
        g.bind(mobile, move |g| (g.get(layout) == 1) as i64)
            .unwrap();
        g.bind(least, move |g| if g.get(mobile) == 1 { 364 } else { 484 })
            .unwrap();
        g.bind(side, move |g| g.get(given).max(g.get(least)))
            .unwrap();
        g.take_diagnostics();
        g.bind(layout, move |g| (g.get(side) > 400) as i64).unwrap();
        let all = [layout, mobile, least, side];
        assert_eq!(settled(&g, all), [1, 1, 364, 364], "eager {eager}");
        g.take_diagnostics();
        g.set(given, 600);
        assert_eq!(settled(&g, all), [1, 1, 364, 600], "eager {eager}");
        assert_eq!(loops(&g), [], "eager {eager}");
        g.set(given, 380);
        assert_eq!(settled(&g, all), [0, 0, 484, 380], "eager {eager}");
        assert_eq!(loops(&g), [side], "eager {eager}");
        g.set(given, 100);
        assert_eq!(settled(&g, all), [1, 1, 364, 484], "eager {eager}");
    }
}

#[test]
fn a_handler_of_a_bound_property_runs_inside_its_update() {
    // A picture: its implicit height is placed by the type (here a watch on
    // the source size), not bound. The height follows the implicit height
    // and the source size follows the height. Loading places 60; asking for
    // 60 places 40, which the height would take: it is in its update still,
    // for its change is what the source size took. The loop ends there, with
    // both kept at 60, as Qt 6.11.2 ends it.
    for eager in [false, true] {
        let g = graph(eager);
        let [implicit, height, source] = props(&g);
        g.bind(height, move |g| g.get(implicit)).unwrap();
        g.bind(source, move |g| g.get(height)).unwrap();
        g.watch(g.root(), source, move |g, v| g.set(implicit, v * 2 / 3))
            .unwrap();
        g.set(implicit, 60);
        assert_eq!(
            settled(&g, [implicit, height, source]),
            [40, 60, 60],
            "eager {eager}"
        );
        assert_eq!(loops(&g), [height], "eager {eager}");
    }
}

/// `n`'s handler: adds one to `to` until it is `most`.
fn stepping(g: &Graph<i64>, n: NodeId, to: NodeId, most: i64) {
    g.watch(g.root(), n, move |g, _| {
        let v = g.get(to);
        if v < most {
            g.set(to, v + 1);
        }
    })
    .unwrap();
}

#[test]
fn a_loop_a_handler_closes_over_a_chain_ends_where_its_change_comes_in() {
    // x → a → b → c, and c's handler writes what the first, the second or
    // the last of them reads too. Each is in its update while the handler
    // runs: the one that reads it keeps its value, the rest agree with it.
    for eager in [false, true] {
        for (reads, want) in [(0, [10, 10, 10]), (1, [10, 10, 10]), (2, [10, 10, 10])] {
            let g = graph(eager);
            let [x, more, a, b, c] = props(&g);
            let of =
                move |g: &Graph<i64>, at, n| g.get(n) + if at == reads { g.get(more) } else { 0 };
            g.bind(a, move |g| of(g, 0, x)).unwrap();
            g.bind(b, move |g| of(g, 1, a)).unwrap();
            g.bind(c, move |g| of(g, 2, b)).unwrap();
            settled(&g, [a, b, c]);
            stepping(&g, c, more, 5);
            g.set(x, 10);
            assert_eq!(settled(&g, [a, b, c]), want, "eager {eager} reads {reads}");
            assert_eq!(g.get(more), 1, "eager {eager} reads {reads}");
            assert_eq!(loops(&g), [[a, b, c][reads]], "eager {eager} reads {reads}");
            // It follows the next change again.
            g.set(x, 20);
            assert_eq!(settled(&g, [a, b, c])[2], 21, "eager {eager} reads {reads}");
            g.check_invariants().unwrap();
        }
    }
}

#[test]
fn a_loop_a_handler_closes_ends_at_the_one_of_two_ways_its_change_comes_to() {
    // x → a → b and x → d → b: b's handler writes what d reads. (Qt runs b,
    // and its handler, once for each of the two; the loop is d's there too.)
    for eager in [false, true] {
        let g = graph(eager);
        let [x, more, a, d, b] = props(&g);
        g.bind(a, move |g| g.get(x)).unwrap();
        g.bind(d, move |g| g.get(x) * 2 + g.get(more)).unwrap();
        g.bind(b, move |g| g.get(a) + g.get(d)).unwrap();
        settled(&g, [a, d, b]);
        stepping(&g, b, more, 5);
        g.set(x, 10);
        assert_eq!(settled(&g, [a, d, b]), [10, 20, 30], "eager {eager}");
        assert_eq!(loops(&g), [d], "eager {eager}");
    }
}

#[test]
fn a_binding_that_changed_before_the_handlers_change_is_not_held() {
    // b reads a and y. y changes; a had its change before, or gives what it
    // gave (`y` in it, taken away again), and is in no update: what b's
    // handler writes that a reads goes through it, and comes back to b.
    for eager in [false, true] {
        for same in [false, true] {
            let g = graph(eager);
            let [x, y, a, b] = props(&g);
            g.bind(a, move |g| {
                g.get(x) + if same { g.get(y).min(0) } else { 0 }
            })
            .unwrap();
            g.bind(b, move |g| g.get(a) + g.get(y)).unwrap();
            settled(&g, [a, b]);
            g.set(x, 1);
            assert_eq!(settled(&g, [a, b]), [1, 1], "eager {eager} same {same}");
            stepping(&g, b, x, 5);
            g.set(y, 1);
            assert_eq!(settled(&g, [a, b]), [2, 2], "eager {eager} same {same}");
            assert_eq!(loops(&g), [b], "eager {eager} same {same}");
        }
    }
}

#[test]
fn a_binding_put_on_is_held_while_a_handler_of_what_follows_it_runs() {
    // Put on at run time its change is what the handler is called for; put
    // on in a batch, as a document's bindings are, each is a change of its
    // own, and only the one whose handler runs is in its update.
    for eager in [false, true] {
        for batch in [false, true] {
            let g = graph(eager);
            let [x, more, a, b] = props(&g);
            g.set(x, 10);
            let of_a = move |g: &Graph<i64>| g.get(x) + g.get(more);
            let of_b = move |g: &Graph<i64>| g.get(a);
            if batch {
                g.watch(g.root(), b, move |g, _| g.set(more, 1)).unwrap();
                g.batch(|| {
                    g.bind(a, of_a).unwrap();
                    g.bind(b, of_b).unwrap();
                });
                assert_eq!(settled(&g, [a, b]), [11, 10], "eager {eager}");
                assert_eq!(loops(&g), [b], "eager {eager}");
            } else {
                g.bind(b, of_b).unwrap();
                settled(&g, [b]);
                g.watch(g.root(), b, move |g, _| g.set(more, 1)).unwrap();
                g.bind(a, of_a).unwrap();
                assert_eq!(settled(&g, [a, b]), [10, 10], "eager {eager}");
                assert_eq!(loops(&g), [a], "eager {eager}");
            }
        }
    }
}

#[test]
fn a_change_a_type_tells_itself_holds_the_bindings_it_came_through() {
    // on = want && !item, and active: on. A type that takes the value of
    // `active` on its way in (a Loader) has written nothing yet when it
    // makes its item: the loop is where the item is read, not at `active`.
    for eager in [false, true] {
        let g = Rc::new(graph(eager));
        let [want, item, on, active] = props(&g);
        let weak = Rc::downgrade(&g);
        g.bind(on, move |g| i64::from(g.get(want) == 1 && g.get(item) == 0))
            .unwrap();
        g.bind(active, move |g| {
            if g.get(on) == 1 {
                let weak = weak.clone();
                g.after_evaluation(move || {
                    let g = weak.upgrade().unwrap();
                    g.as_change_of(active, || g.set(item, 1));
                });
            }
            // As it was: what it gives goes in from the type.
            0
        })
        .unwrap();
        settled(&g, [on, active]);
        g.set(want, 1);
        assert_eq!(settled(&g, [active, on, item]), [0, 1, 1], "eager {eager}");
        assert_eq!(loops(&g), [on], "eager {eager}");
        g.check_invariants().unwrap();
    }
}

#[test]
fn a_loop_through_what_a_type_works_out_ends_at_an_authors_binding() {
    // x → rect → rows, and the handler of rows changes what rect reads. An
    // author's rect is where that ends; one its type works out (an item's
    // childrenRect) is written by it in Qt, and the loop goes on to rows.
    for eager in [false, true] {
        for made in [false, true] {
            let g = graph(eager);
            let [x, more, rect, rows] = props(&g);
            let sum = move |g: &Graph<i64>| g.get(x) + g.get(more);
            if made {
                g.bind_made(rect, sum).unwrap();
            } else {
                g.bind(rect, sum).unwrap();
            }
            g.bind(rows, move |g| g.get(rect)).unwrap();
            settled(&g, [rect, rows]);
            stepping(&g, rows, more, 5);
            g.set(x, 10);
            let (want, at) = if made {
                ([11, 10], rows)
            } else {
                ([10, 10], rect)
            };
            assert_eq!(settled(&g, [rect, rows]), want, "eager {eager} made {made}");
            assert_eq!(g.get(more), 1, "eager {eager} made {made}");
            assert_eq!(loops(&g), [at], "eager {eager} made {made}");
            // An author's binding in its place is one again.
            g.bind(rect, sum).unwrap();
            settled(&g, [rect, rows]);
            g.set(more, 0);
            g.take_diagnostics();
            g.set(x, 20);
            settled(&g, [rect, rows]);
            assert_eq!(loops(&g), [rect], "eager {eager} made {made}");
        }
    }
}

#[test]
fn a_binding_given_under_an_override_is_known_for_whose_it_is() {
    // The loop above, where rect was given its binding while an override was
    // over it.
    for eager in [false, true] {
        for made in [false, true] {
            let g = graph(eager);
            let [x, more, rect, rows] = props(&g);
            let sum = move |g: &Graph<i64>| g.get(x) + g.get(more);
            let state = g.push_override(rect, OverrideValue::Value(7)).unwrap();
            if made {
                g.bind_base_made(rect, Box::new(sum)).unwrap();
            } else {
                g.bind_base(rect, Box::new(sum)).unwrap();
            }
            g.bind(rows, move |g| g.get(rect)).unwrap();
            assert_eq!(settled(&g, [rect, rows]), [7, 7], "eager {eager}");
            g.remove_override(rect, state, RestoreMode::BindingOrValue)
                .unwrap();
            assert_eq!(settled(&g, [rect, rows]), [0, 0], "eager {eager}");
            stepping(&g, rows, more, 5);
            g.set(x, 10);
            settled(&g, [rect, rows]);
            let at = if made { rows } else { rect };
            assert_eq!(loops(&g), [at], "eager {eager} made {made}");
        }
    }
}

#[test]
fn a_panicking_handler_lets_go_of_every_binding_it_held() {
    for eager in [false, true] {
        let g = graph(eager);
        let [x, a, b] = props(&g);
        g.bind(a, move |g| g.get(x)).unwrap();
        g.bind(b, move |g| g.get(a)).unwrap();
        settled(&g, [a, b]);
        g.watch(g.root(), b, |_, v| assert_ne!(*v, 1, "as asked"))
            .unwrap();
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g.set(x, 1)));
        assert!(ran.is_err(), "eager {eager}");
        g.set(x, 2);
        assert_eq!(settled(&g, [a, b]), [2, 2], "eager {eager}");
        assert_eq!(loops(&g), [], "eager {eager}");
        g.check_invariants().unwrap();
    }
}

#[test]
fn a_loop_through_a_placed_value_goes_on_to_the_next_binding() {
    // The same picture with its sizes worked out by the type as bindings
    // of its own: the implicit height from the source size it is loaded
    // at (60 by default, two thirds of the width asked for), the height
    // from that. Only the source size is the author's. Whichever is read
    // first, the loop ends at the source size, kept at 60, and the placed
    // values agree with it.
    for eager in [false, true] {
        for first in 0..3 {
            let g = graph(eager);
            let [implicit, height, source] = props(&g);
            // A type marks what it places when it makes it.
            g.set_placed(implicit, true).unwrap();
            g.set_placed(height, true).unwrap();
            g.batch(|| {
                g.bind(implicit, move |g| match g.get(source) {
                    0 => 60,
                    wide => wide * 2 / 3,
                })
                .unwrap();
                g.bind(height, move |g| g.get(implicit)).unwrap();
                g.bind(source, move |g| g.get(height)).unwrap();
            });
            g.get([implicit, height, source][first]);
            let at = format!("eager {eager}, {first} first");
            assert_eq!(
                settled(&g, [implicit, height, source]),
                [40, 40, 60],
                "{at}"
            );
            assert_eq!(loops(&g), [source], "{at}");
        }
    }
}

#[test]
fn a_handler_queued_before_a_held_one_runs_after_it_and_is_no_loop() {
    // A combo box's current index is bound to where the chosen row is in a
    // list; its handler writes the text, and the write flushes. A
    // `Connections` handler of the list, queued by the same change, chooses
    // the first row when the chosen one leaves. Qt runs it after the index's
    // handler, when nothing holds the index, which then follows it: no loop.
    for eager in [false, true] {
        let g = graph(eager);
        let [rows, chosen, index, text] = props(&g);
        g.set(rows, 2);
        g.set(chosen, 1);
        g.bind(index, move |g| {
            let c = g.get(chosen);
            if c < g.get(rows) { c } else { -1 }
        })
        .unwrap();
        g.watch(g.root(), index, move |g, v| g.set(text, *v))
            .unwrap();
        g.watch_behind(g.root(), rows, move |g, v| {
            if g.get_untracked(chosen) >= *v {
                g.set(chosen, 0);
            }
        })
        .unwrap();
        g.get(index);
        g.set(rows, 1);
        assert_eq!(
            settled(&g, [chosen, index, text]),
            [0, 0, 0],
            "eager {eager}"
        );
        assert_eq!(loops(&g), [], "eager {eager}");
    }
}

#[test]
fn a_held_handler_sees_an_effect_its_write_reaches_through_a_dirty_binding() {
    // b = a; d = a + x; watch(d) writes y; watch(b) writes x = 10 * b and
    // reads y. Setting a leaves d dirty and its watcher queued before the
    // handler's own flush level: the handler's write reaches that watcher
    // through d all the same, so it runs before the write returns, as on Qt.
    for eager in [false, true] {
        let g = graph(eager);
        let [a, x, b, d, y, seen] = props(&g);
        g.set(a, 1);
        g.bind(b, move |g| g.get(a)).unwrap();
        g.bind(d, move |g| g.get(a) + g.get(x)).unwrap();
        g.watch(g.root(), b, move |g, v| {
            g.set(x, 10 * *v);
            g.set(seen, g.get_untracked(y));
        })
        .unwrap();
        g.watch(g.root(), d, move |g, v| g.set(y, *v)).unwrap();
        g.get(b);
        g.get(d);
        g.set(a, 2);
        assert_eq!(settled(&g, [x, y, seen]), [20, 22, 22], "eager {eager}");
        assert_eq!(loops(&g), [], "eager {eager}");
    }
}

#[test]
fn a_held_binding_settles_before_a_handler_queued_ahead_of_it_runs() {
    // a_handler_queued_before_a_held_one_runs_after_it_and_is_no_loop,
    // and the index also reads a lazy binding that the handler leaves dirty
    // (it writes `wake`), one the change did not come through, for it gave
    // what it had; brought up to date as the hold ends, that binding
    // writes `side` for the first time, which flushes. The handler queued
    // ahead must not run in that flush: it writes chosen while the index
    // still settles, which would read as the change coming back.
    for eager in [false, true] {
        let g = graph(eager);
        let [rows, chosen, index, text, wake, side, count, same] = props(&g);
        g.set(rows, 2);
        g.set(chosen, 1);
        g.bind(count, move |g| g.get(rows)).unwrap();
        g.bind(same, move |g| {
            if g.get(wake) > 0 {
                g.set(side, 1);
            }
            g.get(rows).min(0)
        })
        .unwrap();
        g.bind(index, move |g| {
            let c = g.get(chosen) + g.get(same);
            if c < g.get(count) { c } else { -1 }
        })
        .unwrap();
        g.watch(g.root(), index, move |g, v| {
            g.set(text, *v);
            g.set(wake, 1);
        })
        .unwrap();
        g.watch_behind(g.root(), rows, move |g, v| {
            if g.get_untracked(chosen) >= *v {
                g.set(chosen, 0);
            }
        })
        .unwrap();
        g.get(index);
        g.set(rows, 1);
        assert_eq!(
            settled(&g, [chosen, index, side]),
            [0, 0, 1],
            "eager {eager}"
        );
        assert_eq!(loops(&g), [], "eager {eager}");
    }
}

#[test]
fn a_held_handler_writing_into_one_dirty_region_walks_it_once() {
    // d0..d63 = a + x read by one sum, watched; watch(b) writes x many
    // times in a batch: each write stops at d0..d63, already dirty, and
    // the region past them is walked for waiting effects once, not once
    // per write.
    const WIDE: usize = 64;
    const WRITES: i64 = 32;
    let g = graph(false);
    let [a, x, b, sum, y] = props(&g);
    let ds: Vec<NodeId> = (0..WIDE)
        .map(|_| {
            let d = g.property(g.root(), 0).unwrap();
            g.bind(d, move |g| g.get(a) + g.get(x)).unwrap();
            d
        })
        .collect();
    g.bind(sum, move |g| ds.iter().map(|d| g.get(*d)).sum())
        .unwrap();
    g.bind(b, move |g| g.get(a)).unwrap();
    g.watch(g.root(), b, move |g, _| {
        // In one batch, so no write's flush brings the region up to date
        // before the next write reaches it.
        g.batch(|| {
            for k in 1..=WRITES {
                g.set(x, k);
            }
        });
    })
    .unwrap();
    g.watch(g.root(), sum, move |g, v| g.set(y, *v)).unwrap();
    g.get(b);
    g.get(sum);
    let before = g.stats().pull_steps;
    g.set(a, 1);
    let steps = g.stats().pull_steps - before;
    assert_eq!(g.get(y), (1 + WRITES) * WIDE as i64);
    assert!(
        steps <= 4 * WIDE as u64,
        "{steps} steps for {WRITES} writes into {WIDE} dirty bindings"
    );
}

/// What a layout pass is to the graph: an effect that reads `from` and
/// writes what it works out to `to`.
fn pass(g: &Graph<i64>, from: NodeId, to: NodeId, f: impl Fn(i64) -> i64 + 'static) {
    g.effect(g.root(), move |g| g.set(to, f(g.get(from))))
        .unwrap();
}

/// The loops reported, each with its way round.
fn cycles(g: &Graph<i64>) -> Vec<(NodeId, Vec<NodeId>)> {
    g.take_diagnostics()
        .into_iter()
        .map(|d| match d {
            Diagnostic::BindingLoop { node, cycle } => (node, cycle),
            other => panic!("unexpected {other:?}"),
        })
        .collect()
}

#[test]
fn a_loop_through_an_effect_ends_at_its_binding() {
    // `spacing: contentHeight > 200 ? 0 : contentHeight` of a view: no edge
    // leads from the spacing to the height its pass writes.
    for eager in [false, true] {
        let g = graph(eager);
        let [spacing, height, outside] = props(&g);
        g.batch(|| {
            g.bind(spacing, move |g| {
                let h = g.get(height) + g.get(outside);
                if h > 200 { 0 } else { h }
            })
            .unwrap();
            pass(&g, spacing, height, |s| s + 10);
        });
        assert_eq!(
            cycles(&g),
            [(spacing, vec![spacing, height])],
            "eager {eager}"
        );
        let [s, h, _] = settled(&g, [spacing, height, outside]);
        assert_eq!(h, s + 10, "the pass followed the value kept, eager {eager}");
        assert_eq!(cycles(&g), [], "eager {eager}");
        // The binding is held for that flush only.
        g.set(outside, 300);
        assert_eq!(settled(&g, [spacing, height]), [0, 10], "eager {eager}");
        assert_eq!(cycles(&g), [], "eager {eager}");
    }
}

#[test]
fn a_loop_through_an_effect_names_the_binding_its_change_comes_to_first() {
    // The pass reads `step`, which only hands on what `wide` gives; what the
    // pass writes is read by `wide`.
    let g = graph(false);
    let [wide, step, size] = props(&g);
    g.batch(|| {
        g.bind(wide, move |g| (g.get(size) + 1) % 7).unwrap();
        g.bind(step, move |g| g.get(wide) * 2).unwrap();
        pass(&g, step, size, |s| s + 3);
    });
    assert_eq!(cycles(&g), [(wide, vec![wide, size, step])]);
    let [w, s, z] = settled(&g, [wide, step, size]);
    assert_eq!([s, z], [w * 2, w * 2 + 3]);
    assert_eq!(cycles(&g), []);
}

/// `a`, then `b`, then `passes` effects one behind another, the last of which
/// writes the size `a` reads: a text wide enough for `a` to give the short
/// one, which makes it narrow again, and so on for ever.
struct Swing {
    g: Graph<i64>,
    a: NodeId,
    b: NodeId,
    size: NodeId,
    /// Makes `a` ask for less, or `b` give more: either starts the swing.
    asks: NodeId,
    gives: NodeId,
}

impl Swing {
    fn new(eager: bool, passes: usize) -> Self {
        let g = graph(eager);
        let [a, b, size, asks, gives] = props(&g);
        let mut from = b;
        for left in (0..passes).rev() {
            let [to] = if left == 0 { [size] } else { props(&g) };
            pass(&g, from, to, move |v| if left == 0 { v * 10 } else { v });
            from = to;
        }
        Swing {
            g,
            a,
            b,
            size,
            asks,
            gives,
        }
    }

    fn a(&self, most: i64) -> impl Fn(&Graph<i64>) -> i64 + 'static {
        let (size, asks) = (self.size, self.asks);
        move |g| {
            if g.get(size) > most - g.get(asks) {
                1
            } else {
                2
            }
        }
    }

    fn b(&self, more: i64) -> impl Fn(&Graph<i64>) -> i64 + 'static {
        let (a, gives) = (self.a, self.gives);
        move |g| g.get(a) + more + g.get(gives)
    }

    /// The binding the loop is reported at, then `a`, `b` and the size.
    fn end(&self) -> (Vec<NodeId>, [i64; 3]) {
        let end = settled(&self.g, [self.a, self.b, self.size]);
        (cycles(&self.g).into_iter().map(|c| c.0).collect(), end)
    }
}

/// Runs `f` for a loop through one effect and more, lazily and eagerly: how
/// many runs a round takes must not decide which value stays.
fn swings(f: impl Fn(Swing, &str)) {
    for eager in [false, true] {
        for passes in 1..=4 {
            f(
                Swing::new(eager, passes),
                &format!("{passes} passes, eager {eager}"),
            );
        }
    }
}

#[test]
fn a_loop_through_effects_keeps_what_its_first_binding_gave_first() {
    swings(|s, at| {
        let g = &s.g;
        g.batch(|| {
            g.bind(s.a, s.a(30)).unwrap();
            g.bind(s.b, s.b(0)).unwrap();
        });
        assert_eq!(s.end(), (vec![], [2, 2, 20]), "{at}");
        // `a` hears first, and gives 1.
        g.set(s.asks, 15);
        assert_eq!(s.end(), (vec![s.a], [1, 1, 10]), "{at}");
        g.set(s.asks, 0);
        assert_eq!(s.end(), (vec![], [2, 2, 20]), "{at}");
        // `b` does, and gives 4, for which `a` gives 1.
        g.set(s.gives, 2);
        assert_eq!(s.end(), (vec![s.b], [1, 4, 40]), "{at}");
    });
}

#[test]
fn a_loop_through_effects_put_on_at_run_time_ends_at_the_new_binding() {
    swings(|s, at| {
        let g = &s.g;
        g.set(s.a, 2);
        g.bind(s.b, s.b(0)).unwrap();
        assert_eq!(s.end(), (vec![], [2, 2, 20]), "{at}");
        g.bind(s.a, s.a(15)).unwrap();
        assert_eq!(s.end(), (vec![s.a], [1, 1, 10]), "{at}");
    });
    swings(|s, at| {
        let g = &s.g;
        g.set(s.b, 2);
        g.bind(s.a, s.a(30)).unwrap();
        assert_eq!(s.end(), (vec![], [2, 2, 20]), "{at}");
        g.bind(s.b, s.b(2)).unwrap();
        assert_eq!(s.end(), (vec![s.b], [1, 4, 40]), "{at}");
    });
}

#[test]
fn what_only_hears_a_loop_through_effects_hears_the_value_it_ends_at() {
    // Each runs as often as the loop's own effects do, so it is at the cap
    // when they are, and is not cut off for a loop it has no part in.
    swings(|s, at| {
        let g = &s.g;
        let [heard, seen, both] = props(g);
        g.batch(|| {
            g.bind(s.a, s.a(30)).unwrap();
            g.bind(s.b, s.b(0)).unwrap();
            let (a, b, size) = (s.a, s.b, s.size);
            g.watch(g.root(), a, move |g, v| g.set(heard, *v)).unwrap();
            pass(g, size, seen, |v| v);
            g.effect(g.root(), move |g| {
                let v = g.get(a) * 100 + g.get(b) * 10 + g.get(size);
                g.set(both, v);
            })
            .unwrap();
        });
        assert_eq!(s.end(), (vec![], [2, 2, 20]), "{at}");
        g.set(s.asks, 15);
        assert_eq!(s.end(), (vec![s.a], [1, 1, 10]), "{at}");
        assert_eq!(settled(g, [heard, seen, both]), [1, 10, 120], "{at}");
    });
}

#[test]
fn a_loop_through_effects_made_with_its_bindings_ends_where_the_first_answer_comes() {
    // Whichever is put on first. What they first give is what the effects
    // start from: `a` gives 2, and 1 for the size that has.
    for b_first in [false, true] {
        swings(|s, at| {
            let g = &s.g;
            g.batch(|| {
                if b_first {
                    g.bind(s.b, s.b(0)).unwrap();
                }
                g.bind(s.a, s.a(15)).unwrap();
                if !b_first {
                    g.bind(s.b, s.b(0)).unwrap();
                }
            });
            assert_eq!(s.end(), (vec![s.a], [1, 1, 10]), "{at}, {b_first}");
        });
    }
}

#[test]
fn a_loop_through_effects_that_comes_to_rest_does_so_at_its_resting_value() {
    // Up to a size of 90, for which `a` gives what it gave.
    swings(|s, at| {
        let (g, size, asks) = (&s.g, s.size, s.asks);
        g.batch(|| {
            g.bind(s.a, move |g| (g.get(size) / 10 + g.get(asks)).min(9))
                .unwrap();
            g.bind(s.b, s.b(0)).unwrap();
        });
        assert_eq!(s.end(), (vec![], [0, 0, 0]), "{at}");
        g.set(s.asks, 1);
        assert_eq!(s.end(), (vec![], [9, 9, 90]), "{at}");
    });
}

#[test]
fn two_loops_through_effects_in_one_flush_are_each_reported() {
    let g = graph(false);
    let [a, b, x, y, start] = props(&g);
    g.batch(|| {
        g.bind(a, move |g| (g.get(b) + g.get(start)) % 1000)
            .unwrap();
        g.bind(x, move |g| (g.get(y) + g.get(start)) % 1000)
            .unwrap();
        pass(&g, a, b, |v| v);
        pass(&g, x, y, |v| v);
    });
    assert_eq!(cycles(&g), []);
    g.set(start, 1);
    let mut found = cycles(&g);
    found.sort();
    assert_eq!(found, [(a, vec![a, b]), (x, vec![x, y])]);
    assert_eq!(g.get(a), g.get(b));
    assert_eq!(g.get(x), g.get(y));
}

#[test]
fn effects_that_settle_before_the_cap_are_no_loop() {
    // 98 rounds of 100: near enough to the cap to be traced.
    let g = graph(false);
    let [bound, follows, start] = props(&g);
    g.batch(|| {
        g.bind(bound, move |g| (g.get(follows) + g.get(start)).min(97))
            .unwrap();
        pass(&g, bound, follows, |v| v);
    });
    g.set(start, 1);
    assert_eq!(settled(&g, [bound, follows]), [97, 97]);
    assert_eq!(cycles(&g), []);
}

#[test]
fn effects_no_binding_ties_together_are_dropped_at_the_cap() {
    // `beside` is read by the effect that is dropped and takes no part.
    let g = graph(false);
    let [a, b, beside] = props(&g);
    g.bind(beside, |_| 5).unwrap();
    g.batch(|| {
        g.effect(g.root(), move |g| {
            let v = g.get(beside) + g.get(a);
            if v > 5 {
                g.set(b, v);
            }
        })
        .unwrap();
        g.effect(g.root(), move |g| {
            let v = g.get(b);
            if v > 0 {
                g.set(a, v);
            }
        })
        .unwrap();
    });
    assert!(g.take_diagnostics().is_empty());
    g.set(a, 1);
    let found = g.take_diagnostics();
    let [
        Diagnostic::RerunLimit {
            runs: 100, changed, ..
        },
    ] = &found[..]
    else {
        panic!("{found:?}");
    };
    assert!(*changed == [a] || *changed == [b], "{changed:?}");
}

#[test]
fn a_cap_of_no_runs_drops_each_effect_and_says_so() {
    let g: Graph<i64> = Graph::with_options(Options {
        max_reruns_per_flush: 0,
        ..Options::default()
    });
    let ran = Rc::new(Cell::new(0));
    for _ in 0..2 {
        let count = ran.clone();
        let effect = g
            .effect(g.root(), move |_| count.set(count.get() + 1))
            .unwrap();
        let found = g.take_diagnostics();
        let [
            Diagnostic::RerunLimit {
                node,
                runs: 0,
                changed,
            },
        ] = &found[..]
        else {
            panic!("{found:?}");
        };
        assert_eq!(*node, effect);
        assert!(changed.is_empty(), "{changed:?}");
    }
    assert_eq!(ran.get(), 0);
    // A plain value is none of it.
    let [a] = props(&g);
    g.set(a, 3);
    assert_eq!(g.get(a), 3);
}

#[test]
fn a_panic_while_a_loop_is_held_leaves_its_binding_free() {
    let g = graph(false);
    let [spacing, height, start] = props(&g);
    let rounds = Rc::new(Cell::new(0));
    let r = rounds.clone();
    g.batch(|| {
        g.bind(spacing, move |g| (g.get(height) + g.get(start)) % 1000)
            .unwrap();
        g.effect(g.root(), move |g| {
            let v = g.get(spacing);
            r.set(r.get() + 1);
            // Past the cap, where the binding is held already.
            assert_ne!(r.get(), 102, "a pass that fails");
            g.set(height, v);
        })
        .unwrap();
    });
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g.set(start, 1)));
    assert!(failed.is_err(), "{} rounds", rounds.get());
    g.take_diagnostics();
    g.set(start, 0);
    g.set(height, 7);
    assert_eq!(g.get(spacing), 7);
}

#[test]
fn what_a_looping_binding_read_going_away_does_not_start_the_loop_over() {
    // A Loader's `active: item === null`: the binding reads the item, and
    // turning off gives it back, which is the loop. That the item is then
    // deleted, at the end of the turn, is no change of what the binding
    // reads: Qt leaves `active` false and warns once.
    for eager in [false, true] {
        let g = graph(eager);
        let [go, held, thing, active] = props(&g);
        let runs = Rc::new(Cell::new(0));
        let ran = runs.clone();
        g.bind(active, move |g| {
            ran.set(ran.get() + 1);
            let off = g.get(go) != 0 && g.get(held) != 0;
            if off {
                // Gone, it reads as nothing.
                let _ = g.try_get(thing);
            }
            i64::from(!off)
        })
        .unwrap();
        assert_eq!(g.get(active), 1, "{eager}");
        g.watch(g.root(), active, move |g, on| {
            g.set(held, *on);
        })
        .unwrap();
        g.set(held, 1);
        assert_eq!(loops(&g), [], "{eager}");

        g.set(go, 1);
        assert_eq!(g.get(active), 0, "{eager}");
        assert_eq!(loops(&g), [active], "{eager}");

        let before = runs.get();
        g.dispose(thing).unwrap();
        assert_eq!(g.get(active), 0, "{eager}");
        assert_eq!(runs.get(), before, "{eager}");
        assert_eq!(loops(&g), [], "{eager}");

        // A change of what it reads runs it, as ever.
        g.set(go, 0);
        assert_eq!(g.get(active), 1, "{eager}");
        assert!(runs.get() > before, "{eager}");
    }
}
