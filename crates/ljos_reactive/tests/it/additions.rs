//! What the graph grew past bindings and effects: `is_tracking`, node data,
//! `refresh`, diagnostics, `peek`, `hold`, `modify`, quiet replacement,
//! `settled`, effects made now, disposal at once, `ran_this_flush`, due
//! effects run early and the journal.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ljos_reactive::{
    Diagnostic, Graph, NodeId, NodeState, OverrideValue, Provenance, ReactiveError, RestoreMode,
    WriteKind,
};

#[test]
fn is_tracking_follows_the_evaluation_frame() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    assert!(!g.is_tracking(), "top level records nothing");

    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    let a = g.property(r, 1).unwrap();
    let b = g
        .binding(r, 0, move |g| {
            s.borrow_mut().push(("binding", g.is_tracking()));
            let inner = g.untrack(|| g.is_tracking());
            s.borrow_mut().push(("untracked", inner));
            // Tracking resumes once the untracked block ends.
            s.borrow_mut().push(("after", g.is_tracking()));
            g.get(a)
        })
        .unwrap();
    g.get(b);
    let s = seen.clone();
    g.effect(r, move |g| s.borrow_mut().push(("effect", g.is_tracking())))
        .unwrap();
    // `watch` handlers run untracked.
    let s = seen.clone();
    g.watch(r, a, move |g, _| {
        s.borrow_mut().push(("watch", g.is_tracking()));
    })
    .unwrap();
    g.set(a, 2);

    assert_eq!(
        *seen.borrow(),
        vec![
            ("binding", true),
            ("untracked", false),
            ("after", true),
            ("effect", true),
            ("watch", false),
        ]
    );
    assert!(!g.is_tracking());
}

#[test]
fn node_data_round_trips_and_dies_with_the_node() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let p = g.property(r, 0).unwrap();
    let e = g.effect(r, |_| {}).unwrap();
    assert_eq!(g.node_data(p), None);
    g.set_node_data(p, 7).unwrap();
    g.set_node_data(e, u64::MAX).unwrap();
    assert_eq!(g.node_data(p), Some(7));
    assert_eq!(g.node_data(e), Some(u64::MAX));
    g.set_node_data(p, 8).unwrap();
    assert_eq!(g.node_data(p), Some(8));
    g.dispose(p).unwrap();
    assert_eq!(g.node_data(p), None);
    assert_eq!(g.set_node_data(p, 1), Err(ReactiveError::DeadNode(p)));
}

#[test]
fn refresh_reruns_a_binding_and_keeps_provenance() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let outside = Rc::new(Cell::new(10));
    let o = outside.clone();
    let runs = Rc::new(Cell::new(0));
    let rc = runs.clone();
    let b = g
        .binding(r, 0, move |_| {
            rc.set(rc.get() + 1);
            o.get()
        })
        .unwrap();
    assert_eq!(g.get(b), 10);
    assert_eq!(g.provenance(b), Some(Provenance::Bound));

    // The closure reads something the graph cannot see: only refresh helps.
    outside.set(20);
    assert_eq!(g.get(b), 10);
    g.refresh(b).unwrap();
    assert_eq!(g.state(b), Some(NodeState::Dirty), "lazy until read");
    assert_eq!(g.get(b), 20);
    assert_eq!(runs.get(), 2);
    assert_eq!(g.provenance(b), Some(Provenance::Bound));
    assert!(g.is_bound(b));
}

#[test]
fn refresh_notifies_observers_and_cuts_off_on_equal_values() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let outside = Rc::new(Cell::new(1));
    let o = outside.clone();
    let b = g.binding(r, 0, move |_| o.get()).unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    g.watch(r, b, move |_, v| s.borrow_mut().push(*v)).unwrap();

    g.refresh(b).unwrap();
    assert!(seen.borrow().is_empty(), "equal value stops the wave");
    outside.set(2);
    g.refresh(b).unwrap();
    assert_eq!(*seen.borrow(), vec![2]);
}

#[test]
fn refresh_keeps_the_override_stack() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let outside = Rc::new(Cell::new(1));
    let o = outside.clone();
    let base = g.binding(r, 0, move |_| o.get()).unwrap();
    let o = outside.clone();
    let id = g
        .push_override(base, OverrideValue::binding(move |_| o.get() * 100))
        .unwrap();
    assert_eq!(g.get(base), 100);

    outside.set(2);
    g.refresh(base).unwrap();
    assert_eq!(g.get(base), 200, "the override is the active layer");
    assert_eq!(g.override_count(base), 1);
    assert_eq!(g.provenance(base), Some(Provenance::Bound));

    g.remove_override(base, id, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(base), 2, "the base binding is still installed");
}

#[test]
fn refresh_on_a_value_or_dead_node() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let p = g.property(r, 3).unwrap();
    g.set(p, 4);
    g.refresh(p).unwrap();
    assert_eq!(g.get(p), 4);
    assert_eq!(g.provenance(p), Some(Provenance::Assigned));
    g.dispose(p).unwrap();
    assert_eq!(g.refresh(p), Err(ReactiveError::DeadNode(p)));
}

#[test]
fn refresh_runs_an_eager_binding_and_an_effect_now() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let outside = Rc::new(Cell::new(1));
    let o = outside.clone();
    let b = g.binding(r, 0, move |_| o.get()).unwrap();
    g.set_eager(b, true).unwrap();
    let hits = Rc::new(Cell::new(0));
    let h = hits.clone();
    let e = g.effect(r, move |_| h.set(h.get() + 1)).unwrap();
    assert_eq!(hits.get(), 1);

    outside.set(5);
    g.refresh(b).unwrap();
    assert_eq!(g.state(b), Some(NodeState::Clean), "eager roots flush");
    g.refresh(e).unwrap();
    assert_eq!(hits.get(), 2);
    // Batched: one run however often it is refreshed.
    g.batch(|| {
        g.refresh(e).unwrap();
        g.refresh(e).unwrap();
    });
    assert_eq!(hits.get(), 3);
}

#[test]
fn refresh_while_computing_runs_once_more() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let runs = Rc::new(Cell::new(0));
    let rc = runs.clone();
    let slot = Rc::new(Cell::new(None));
    let sl = slot.clone();
    let b = g
        .binding(r, 0, move |g| {
            rc.set(rc.get() + 1);
            if rc.get() == 1
                && let Some(me) = sl.get()
            {
                g.refresh(me).unwrap();
            }
            i64::from(rc.get())
        })
        .unwrap();
    slot.set(Some(b));
    g.set_eager(b, true).unwrap();
    // The first run asked for another one, which a later read observes.
    assert_eq!(g.get(b), 2);
    assert_eq!(runs.get(), 2);
}

/// Two properties that bind to each other, tagged 100 and 200.
fn loop_pair(g: &Graph<i64>) -> (NodeId, NodeId) {
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let b = g.property(r, 2).unwrap();
    g.set_node_data(a, 100).unwrap();
    g.set_node_data(b, 200).unwrap();
    g.bind(a, move |g| g.get(b) + 1).unwrap();
    g.bind(b, move |g| g.get(a) + 1).unwrap();
    (a, b)
}

#[test]
fn binding_loop_diagnostic_names_the_property_through_node_data() {
    let g: Graph<i64> = Graph::new();
    let (a, _) = loop_pair(&g);
    g.get(a);
    let diags = g.take_diagnostics();
    let [d @ Diagnostic::BindingLoop { .. }] = &diags[..] else {
        panic!("expected one loop, got {diags:?}");
    };
    assert_eq!(d.node(), a);
    assert_eq!(g.node_data(d.node()), Some(100));
    let cycle: Vec<_> = d.cycle().iter().map(|n| g.node_data(*n)).collect();
    assert_eq!(cycle, vec![Some(100), Some(200)]);
}

#[test]
fn a_diagnostic_handler_can_read_node_data() {
    let g: Rc<Graph<i64>> = Rc::new(Graph::new());
    let tags = Rc::new(RefCell::new(Vec::new()));
    let (gh, t) = (g.clone(), tags.clone());
    g.set_diagnostic_handler(move |d| t.borrow_mut().push(gh.node_data(d.node())));
    let (a, _) = loop_pair(&g);
    g.get(a);
    assert_eq!(*tags.borrow(), vec![Some(100)]);
}

#[test]
fn rerun_limit_diagnostic_carries_the_node() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 0).unwrap();
    let b = g.property(r, 0).unwrap();
    let wa = g.watch(r, a, move |g, v| g.set(b, v + 1)).unwrap();
    g.set_node_data(wa, 42).unwrap();
    let wb = g.watch(r, b, move |g, v| g.set(a, v + 1)).unwrap();
    g.set_node_data(wb, 43).unwrap();
    g.set(a, 1);
    let diags = g.take_diagnostics();
    assert!(
        diags
            .iter()
            .any(|d| matches!(d, Diagnostic::RerunLimit { .. })
                && matches!(g.node_data(d.node()), Some(42 | 43))
                && d.cycle().is_empty())
    );
}

#[test]
fn peek_runs_nothing_and_records_nothing() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let runs = Rc::new(Cell::new(0));
    let c = runs.clone();
    let b = g
        .binding(r, 7, move |g| {
            c.set(c.get() + 1);
            g.get(a) + 1
        })
        .unwrap();
    assert_eq!(g.peek(b), Some(7), "the value it was installed over");
    assert_eq!(runs.get(), 0);
    assert_eq!(g.state(b), Some(NodeState::Dirty));

    let reader = g.binding(r, 0, move |g| g.peek(b).unwrap_or(0)).unwrap();
    assert_eq!(g.get(reader), 7);
    assert!(g.sources(reader).is_empty(), "a peek is not a dependency");

    assert_eq!(g.get(b), 2);
    assert_eq!(g.peek(b), Some(2));
    let e = g.effect(r, |_| {}).unwrap();
    assert_eq!(g.peek(e), None);
    g.dispose(b).unwrap();
    assert_eq!(g.peek(b), None);
}

#[test]
fn a_held_binding_reads_as_the_old_value_until_it_is_released() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let runs = Rc::new(Cell::new(0));
    let c = runs.clone();
    let b = g
        .binding(r, 7, move |g| {
            c.set(c.get() + 1);
            g.get(a) + 1
        })
        .unwrap();
    g.hold(b).unwrap();
    assert!(g.is_held(b));
    assert!(g.is_bound(b));

    let reader = g.binding(r, 0, move |g| g.get(b) * 10).unwrap();
    assert_eq!(g.get(reader), 70);
    assert_eq!(runs.get(), 0, "reading a held binding does not run it");
    g.set(a, 5);
    assert_eq!(g.get(reader), 70, "it has no sources yet");

    g.release(b).unwrap();
    assert!(!g.is_held(b));
    assert_eq!(g.get(reader), 60, "what read it runs again");
    assert_eq!(runs.get(), 1);
    g.check_invariants().unwrap();
}

#[test]
fn releasing_runs_an_eager_reader_now() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let b = g.binding(r, 7, |_| 3).unwrap();
    g.hold(b).unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    g.effect(r, move |g| s.borrow_mut().push(g.get(b))).unwrap();
    assert_eq!(*seen.borrow(), vec![7]);
    g.release(b).unwrap();
    assert_eq!(*seen.borrow(), vec![7, 3]);
}

#[test]
fn a_write_or_a_new_binding_ends_a_hold() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let b = g.binding(r, 7, |_| 3).unwrap();
    g.hold(b).unwrap();
    g.set(b, 9);
    assert!(!g.is_held(b));
    g.release(b).unwrap();
    assert_eq!(g.get(b), 9, "the binding that was held is gone");

    g.bind(b, |_| 4).unwrap();
    g.hold(b).unwrap();
    g.bind(b, |_| 5).unwrap();
    assert!(!g.is_held(b), "the new binding is not held");
    assert_eq!(g.get(b), 5);
}

#[test]
fn hold_only_takes_a_binding_that_has_not_run() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let p = g.property(r, 1).unwrap();
    g.hold(p).unwrap();
    assert!(!g.is_held(p), "a plain value has nothing to hold");

    let b = g.binding(r, 0, move |g| g.get(p) + 1).unwrap();
    assert_eq!(g.get(b), 2);
    g.hold(b).unwrap();
    assert!(!g.is_held(b), "it is clean: there is nothing to hold back");

    let e = g.effect(r, |_| {}).unwrap();
    assert!(matches!(g.hold(e), Err(ReactiveError::NotAProperty(_))));
    g.dispose(b).unwrap();
    assert!(matches!(g.hold(b), Err(ReactiveError::DeadNode(_))));
    assert!(matches!(g.release(b), Err(ReactiveError::DeadNode(_))));
    assert!(!g.is_held(b));
}

#[test]
fn modify_changes_a_plain_value_where_it_is_and_notifies() {
    let g: Graph<Vec<i64>> = Graph::new();
    let r = g.root();
    let list = g.property(r, vec![1, 2]).unwrap();
    let total = g
        .binding(r, Vec::new(), move |g| vec![g.get(list).iter().sum()])
        .unwrap();
    let runs = Rc::new(Cell::new(0));
    let seen = runs.clone();
    g.effect(r, move |g| {
        g.get(list);
        seen.set(seen.get() + 1);
    })
    .unwrap();
    assert_eq!((g.get(total), runs.get()), (vec![3], 1));

    assert_eq!(g.modify(list, |v| v.push(4)), Ok(true));
    assert_eq!(g.get(list), vec![1, 2, 4]);
    assert_eq!((g.get(total), runs.get()), (vec![7], 2));
    assert_eq!(g.provenance(list), Some(Provenance::Assigned));

    // Several in a batch are one run of the effect.
    g.batch(|| {
        for x in 5..8 {
            g.modify(list, |v| v.push(x)).unwrap();
        }
    });
    assert_eq!((g.get(list).len(), runs.get()), (6, 3));
    g.check_invariants().unwrap();
}

#[test]
fn a_change_in_place_is_journaled_as_a_write_is() {
    let g: Graph<Vec<i64>> = Graph::new();
    let list = g.property(g.root(), vec![1]).unwrap();
    g.set_journaled(true);
    assert_eq!(g.modify(list, |v| v.push(2)), Ok(true));
    assert_eq!(g.modify_quietly(list, |v| v.push(3)), Ok(true));
    let kept: Vec<_> = g
        .take_journal()
        .0
        .into_iter()
        .map(|c| (c.node, c.old, c.new))
        .collect();
    let told = (list, Some(vec![1]), vec![1, 2]);
    let quiet = (list, Some(vec![1, 2]), vec![1, 2, 3]);
    assert_eq!(kept, [told, quiet]);
}

#[test]
fn modify_leaves_what_is_not_a_plain_value_alone() {
    let g: Graph<Vec<i64>> = Graph::new();
    let r = g.root();
    let a = g.property(r, vec![1]).unwrap();
    let bound = g.binding(r, Vec::new(), move |g| g.get(a)).unwrap();
    // A binding: the caller has to decide what a write means for it.
    assert_eq!(g.modify(bound, |v| v.push(9)), Ok(false));
    assert_eq!(g.get(bound), vec![1]);
    assert!(g.is_bound(bound));

    let fx = g.effect(r, |_| {}).unwrap();
    assert_eq!(
        g.modify(fx, |v| v.push(9)),
        Err(ReactiveError::NotAProperty(fx))
    );
    g.dispose(a).unwrap();
    assert_eq!(g.modify(a, |v| v.push(9)), Err(ReactiveError::DeadNode(a)));
}

#[test]
fn a_quiet_replacement_is_read_later_and_runs_nothing() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let other = g.property(r, 10).unwrap();
    let sum = g.binding(r, 0, move |g| g.get(a) + g.get(other)).unwrap();
    let runs = Rc::new(Cell::new(0));
    let seen = runs.clone();
    g.effect(r, move |g| {
        g.get(a);
        seen.set(seen.get() + 1);
    })
    .unwrap();
    assert_eq!((g.get(sum), runs.get()), (11, 1));

    assert_eq!(g.replace_quietly(a, 5), Ok(true));
    // A new read finds it; what read the old value keeps its result.
    assert_eq!(g.get(a), 5);
    assert_eq!((g.get(sum), runs.get()), (11, 1));
    // Whatever runs again for another reason reads the new value.
    g.set(other, 20);
    assert_eq!((g.get(sum), runs.get()), (25, 1));
    g.check_invariants().unwrap();

    // Not for a binding, an effect or a dead node.
    assert_eq!(g.replace_quietly(sum, 0), Ok(false));
    assert_eq!(g.get(sum), 25);
    let fx = g.effect(r, |_| {}).unwrap();
    assert_eq!(
        g.replace_quietly(fx, 0),
        Err(ReactiveError::NotAProperty(fx))
    );
    let gone = g.property(r, 0).unwrap();
    g.dispose(gone).unwrap();
    assert_eq!(
        g.replace_quietly(gone, 1),
        Err(ReactiveError::DeadNode(gone))
    );
}

#[test]
fn what_the_host_shows_quietly_is_read_at_once_and_told_later() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let pressed = g.property(r, 0).unwrap();
    let active = g.binding(r, 0, move |g| g.get(pressed)).unwrap();
    let told = Rc::new(RefCell::new(Vec::new()));
    let t = told.clone();
    g.effect(r, move |g| t.borrow_mut().push(g.get(active)))
        .unwrap();

    assert_eq!(g.show_quietly(active, 7), Ok(true));
    assert_eq!((g.get(active), told.borrow().clone()), (7, vec![0]));
    g.write(active, 7, WriteKind::Host).unwrap();
    g.notify(active).unwrap();
    assert_eq!(*told.borrow(), [0, 7]);
    // Over what the host wrote before, too, and the binding is there yet.
    assert_eq!(g.show_quietly(active, 8), Ok(true));
    assert_eq!((g.get(active), told.borrow().clone()), (8, vec![0, 7]));
    g.set(pressed, 1);
    assert_eq!((g.get(active), told.borrow().clone()), (1, vec![0, 7, 1]));

    // Not over an animation, which gives the next value itself.
    g.write(active, 2, WriteKind::Animation).unwrap();
    assert_eq!(g.show_quietly(active, 3), Ok(false));
    assert_eq!(g.get(active), 2);
    g.check_invariants().unwrap();
}

#[test]
fn a_layout_write_leaves_the_binding_and_is_an_assignment_without_one() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let input = g.property(r, 50).unwrap();
    let width = g.binding(r, 0, move |g| g.get(input)).unwrap();
    let told = Rc::new(RefCell::new(Vec::new()));
    let t = told.clone();
    g.effect(r, move |g| t.borrow_mut().push(g.get(width)))
        .unwrap();

    g.write(width, 80, WriteKind::Layout).unwrap();
    assert_eq!(g.get(width), 80);
    assert!(g.is_bound(width));
    assert_eq!(g.provenance(width), Some(Provenance::Bound));
    // The binding gives the value again when its input changes,
    g.set(input, 60);
    assert_eq!(g.get(width), 60);
    // also a value it had before the layout wrote,
    g.write(width, 80, WriteKind::Layout).unwrap();
    g.set(input, 50);
    g.set(input, 60);
    assert_eq!(g.get(width), 60);
    assert_eq!(*told.borrow(), [50, 80, 60, 80, 50, 60]);
    // and a run that was due when the layout wrote still comes.
    g.batch(|| {
        g.set(input, 70);
        g.write(width, 80, WriteKind::Layout).unwrap();
    });
    assert_eq!(g.get(width), 70);
    g.check_invariants().unwrap();

    // An assignment removes the binding, a layout write after it too.
    let plain = g.binding(r, 0, move |g| g.get(input)).unwrap();
    g.set(plain, 1);
    g.write(plain, 33, WriteKind::Layout).unwrap();
    g.set(input, 90);
    assert_eq!(g.get(plain), 33);
    assert_eq!(g.provenance(plain), Some(Provenance::Assigned));

    // Nothing bound and never written: afterwards it reads as assigned.
    let fresh = g.property(r, 0).unwrap();
    assert_eq!(g.provenance(fresh), Some(Provenance::Default));
    g.write(fresh, 4, WriteKind::Layout).unwrap();
    assert_eq!(g.get(fresh), 4);
    assert_eq!(g.provenance(fresh), Some(Provenance::Assigned));
    g.check_invariants().unwrap();
}

#[test]
fn work_put_off_runs_when_the_computing_node_has_its_value() {
    let g: Rc<Graph<i64>> = Rc::new(Graph::new());
    let r = g.root();
    let input = g.property(r, 1).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));

    // Nothing computes: it runs where it is asked for.
    let l = log.clone();
    g.after_evaluation(move || l.borrow_mut().push("now".to_string()));
    assert_eq!(*log.borrow(), ["now"]);
    log.borrow_mut().clear();

    // Put off from inside a binding, the work may write that binding's
    // own property, and has run when the read that ran the binding ends.
    let slot: Rc<Cell<Option<NodeId>>> = Rc::new(Cell::new(None));
    let (l, s, weak) = (log.clone(), slot.clone(), Rc::downgrade(&g));
    let inner = g
        .binding(r, 0, move |g| {
            let v = g.get(input);
            let (later, s, g2) = (l.clone(), s.clone(), weak.upgrade().unwrap());
            g.after_evaluation(move || {
                let n = s.get().unwrap();
                later
                    .borrow_mut()
                    .push(format!("after inner, it is {}", g2.get(n)));
                if v == 2 {
                    g2.write(n, 20, ljos_reactive::WriteKind::Animation)
                        .unwrap();
                }
            });
            l.borrow_mut().push(format!("inner gives {v}"));
            v
        })
        .unwrap();
    slot.set(Some(inner));
    // A binding that reads it is still computing when that work runs.
    let l = log.clone();
    let outer = g
        .binding(r, 0, move |g| {
            let v = g.get(inner);
            l.borrow_mut().push(format!("outer read {v}"));
            v
        })
        .unwrap();
    assert_eq!(g.get(outer), 1);
    assert_eq!(
        *log.borrow(),
        ["inner gives 1", "after inner, it is 1", "outer read 1"]
    );
    log.borrow_mut().clear();

    g.set(input, 2);
    assert_eq!(g.get(inner), 20);
    assert_eq!(*log.borrow(), ["inner gives 2", "after inner, it is 2"]);
    assert!(g.is_bound(inner));
    g.check_invariants().unwrap();
}

#[test]
fn work_put_off_until_a_change_is_heard_runs_after_its_effects() {
    let g: Rc<Graph<i64>> = Rc::new(Graph::new());
    let r = g.root();
    let input = g.property(r, 1).unwrap();
    let log = Rc::new(RefCell::new(Vec::new()));

    // No change is spreading: it runs where it is asked for.
    let l = log.clone();
    g.after_flush(move || l.borrow_mut().push("now".to_string()));
    assert_eq!(*log.borrow(), ["now"]);

    // Put off by the binding, for whoever listens to it.
    let (l, weak) = (log.clone(), Rc::downgrade(&g));
    let bound = g
        .binding(r, 0, move |g| {
            let v = g.get(input);
            let l = l.clone();
            let put_off = move || l.borrow_mut().push(format!("{v} is heard"));
            weak.upgrade().unwrap().after_flush(put_off);
            v
        })
        .unwrap();
    let l = log.clone();
    g.effect(r, move |g| {
        l.borrow_mut().push(format!("first hears {}", g.get(bound)));
    })
    .unwrap();
    // The last listener changes the input itself, once: that change is
    // heard before the one it was made in is over.
    let (l, weak) = (log.clone(), Rc::downgrade(&g));
    g.effect(r, move |g| {
        let v = g.get(bound);
        l.borrow_mut().push(format!("last hears {v}"));
        if v == 2 {
            weak.upgrade().unwrap().set(input, 3);
            l.borrow_mut().push("last is done".to_string());
        }
    })
    .unwrap();
    log.borrow_mut().clear();

    g.set(input, 2);
    let log = log.borrow();
    let at = |what: &str| {
        let mut all = log.iter().enumerate().filter(|(_, l)| *l == what);
        let (i, _) = all.next().unwrap_or_else(|| panic!("no {what}: {log:?}"));
        assert!(all.next().is_none(), "{what} twice: {log:?}");
        i
    };
    assert!(at("first hears 3") < at("3 is heard"), "{log:?}");
    // The one that made it hears once its own run is over.
    assert!(at("last hears 3") < at("2 is heard"), "{log:?}");
    assert!(at("first hears 2") < at("2 is heard"), "{log:?}");
    assert!(at("last is done") < at("2 is heard"), "{log:?}");
    assert_eq!(log.last().map(String::as_str), Some("2 is heard"));
    g.check_invariants().unwrap();
}

type Log = Rc<RefCell<Vec<String>>>;

/// A binding that follows `input` and says when its value has been heard.
fn says_when_heard(g: &Rc<Graph<i64>>, input: NodeId, log: &Log) -> NodeId {
    let (l, weak) = (log.clone(), Rc::downgrade(g));
    g.binding(g.root(), 0, move |g| {
        let v = g.get(input);
        let l = l.clone();
        let put_off = move || l.borrow_mut().push(format!("{v} is heard"));
        weak.upgrade().unwrap().after_flush(put_off);
        v
    })
    .unwrap()
}

fn listens(g: &Graph<i64>, to: NodeId, name: &'static str, log: &Log) {
    let l = log.clone();
    g.watch(g.root(), to, move |_, v| {
        l.borrow_mut().push(format!("{name} hears {v}"));
    })
    .unwrap();
}

/// A binding that follows `input` and puts off work in a batch of its own,
/// if `batched`, that ends before the binding has given its value.
fn puts_off_in_a_batch(g: &Rc<Graph<i64>>, input: NodeId, batched: bool, log: &Log) -> NodeId {
    let (l, weak) = (log.clone(), Rc::downgrade(g));
    g.binding(g.root(), 0, move |g| {
        let v = g.get(input);
        let l = l.clone();
        let put_off = move || l.borrow_mut().push(format!("{v} is heard"));
        let ask = || weak.upgrade().unwrap().after_flush(put_off);
        if batched {
            g.batch(ask)
        } else {
            ask()
        }
        v
    })
    .unwrap()
}

#[test]
fn work_put_off_in_a_binding_s_own_batch_waits_for_who_listens_to_it() {
    let g: Rc<Graph<i64>> = Rc::new(Graph::new());
    let input = g.property(g.root(), 1).unwrap();
    let log = Log::default();
    let bound = puts_off_in_a_batch(&g, input, true, &log);
    listens(&g, bound, "listener", &log);
    log.take();
    g.set(input, 2);
    assert_eq!(*log.borrow(), ["listener hears 2", "2 is heard"]);
    g.check_invariants().unwrap();
}

/// The one that reads the binding which put the work off is still to give
/// its value too, whether a change runs it or a read does.
#[test]
fn work_put_off_waits_for_every_binding_that_computes() {
    for batched in [false, true] {
        let g: Rc<Graph<i64>> = Rc::new(Graph::new());
        let input = g.property(g.root(), 1).unwrap();
        let log = Log::default();
        let bound = puts_off_in_a_batch(&g, input, batched, &log);
        let l = log.clone();
        let through = g
            .binding(g.root(), 0, move |g| {
                let read = || g.get(bound);
                let v = if batched { g.batch(read) } else { read() };
                l.borrow_mut().push(format!("through gives {v}"));
                v
            })
            .unwrap();
        assert_eq!(g.get(through), 1);
        assert_eq!(log.take(), ["through gives 1", "1 is heard"]);
        listens(&g, through, "listener", &log);
        log.take();
        g.set(input, 2);
        let said = ["through gives 2", "listener hears 2", "2 is heard"];
        assert_eq!(*log.borrow(), said, "batched {batched}");
        g.check_invariants().unwrap();
    }
}

/// A change a binding makes is heard while the binding computes.
#[test]
fn work_put_off_by_a_change_a_binding_makes_waits_for_the_binding() {
    let g: Rc<Graph<i64>> = Rc::new(Graph::new());
    let [input, own] = [1, 1].map(|v| g.property(g.root(), v).unwrap());
    let log = Log::default();
    let bound = says_when_heard(&g, own, &log);
    listens(&g, bound, "listener", &log);
    let l = log.clone();
    let writer = g
        .binding(g.root(), 0, move |g| {
            let v = g.get(input);
            g.set(own, v);
            l.borrow_mut().push(format!("writer gives {v}"));
            v
        })
        .unwrap();
    g.get(writer);
    log.take();
    g.set(input, 2);
    assert_eq!(g.get(writer), 2);
    let said = ["listener hears 2", "writer gives 2", "2 is heard"];
    assert_eq!(*log.borrow(), said);
    g.check_invariants().unwrap();
}

/// A flush that unwinds keeps what waited for it, with the effects it did
/// not come to: the next that is done runs them, then it.
#[test]
fn work_put_off_for_a_flush_that_unwinds_runs_after_the_next() {
    let g: Rc<Graph<i64>> = Rc::new(Graph::new());
    let [input, other] = [1, 1].map(|v| g.property(g.root(), v).unwrap());
    let log = Log::default();
    let bound = says_when_heard(&g, input, &log);
    g.watch(g.root(), bound, |_, v| assert_ne!(*v, 2, "on purpose"))
        .unwrap();
    listens(&g, bound, "listener", &log);
    let read = g.binding(g.root(), 0, move |g| g.get(other)).unwrap();
    log.take();
    let set = std::panic::AssertUnwindSafe(|| g.set(input, 2));
    assert!(std::panic::catch_unwind(set).is_err());
    assert_eq!(g.get(read), 1);
    assert!(log.borrow().is_empty(), "{log:?}");
    g.set(other, 2);
    assert_eq!(*log.borrow(), ["listener hears 2", "2 is heard"]);
    g.check_invariants().unwrap();
}

/// A read in a batch evaluates a binding whose listeners the batch holds
/// back.
#[test]
fn work_put_off_by_a_binding_read_in_a_batch_waits_for_the_batch() {
    let g: Rc<Graph<i64>> = Rc::new(Graph::new());
    let input = g.property(g.root(), 1).unwrap();
    let log = Log::default();
    let bound = says_when_heard(&g, input, &log);
    // Read by the evaluation of another.
    let through = g.binding(g.root(), 0, move |g| g.get(bound)).unwrap();
    listens(&g, bound, "listener", &log);
    for (read, v) in [(bound, 2), (through, 3)] {
        log.take();
        g.batch(|| {
            g.batch(|| {
                g.set(input, v);
                assert_eq!(g.get(read), v);
            });
            assert!(log.borrow().is_empty(), "{log:?}");
        });
        let said = [format!("listener hears {v}"), format!("{v} is heard")];
        assert_eq!(*log.borrow(), said);
    }
    g.check_invariants().unwrap();
}

/// With no one to hear, no flush runs as the batch ends.
#[test]
fn work_put_off_in_a_batch_nobody_listens_to_runs_as_it_ends() {
    let g: Rc<Graph<i64>> = Rc::new(Graph::new());
    let input = g.property(g.root(), 1).unwrap();
    let log = Log::default();
    let bound = says_when_heard(&g, input, &log);
    assert_eq!(g.get(bound), 1);
    assert_eq!(log.take(), ["1 is heard"]);
    g.batch(|| {
        g.set(input, 2);
        assert_eq!(g.get(bound), 2);
        assert!(log.borrow().is_empty(), "{log:?}");
    });
    assert_eq!(log.take(), ["2 is heard"]);
    // One that no binding asks for waits for the batch as well.
    let l = log.clone();
    g.batch(|| {
        g.after_flush(move || l.borrow_mut().push("over".to_owned()));
        assert!(log.borrow().is_empty(), "{log:?}");
    });
    assert_eq!(log.take(), ["over"]);
}

/// A handler's own change runs what waits behind the handler too, until
/// flushes nest so deep that it runs only what it queued itself: the
/// listener is heard after it then.
#[test]
fn work_put_off_by_a_binding_read_in_a_handlers_change_waits_for_its_listeners() {
    for (changes, batched) in [(1, false), (1, true), (12, false), (12, true)] {
        let g: Rc<Graph<i64>> = Rc::new(Graph::new());
        let r = g.root();
        let steps: Vec<NodeId> = (0..=changes).map(|_| g.property(r, 0).unwrap()).collect();
        let log = Log::default();
        let bound = says_when_heard(&g, steps[0], &log);
        for (at, step) in steps.windows(2).enumerate() {
            let (from, to) = (step[0], step[1]);
            let last = at + 1 == changes;
            g.watch(r, from, move |g, v| {
                let change = || {
                    g.set(to, *v);
                    if batched && last {
                        g.get(bound);
                    }
                };
                if batched { g.batch(change) } else { change() }
            })
            .unwrap();
        }
        g.watch(r, steps[changes], move |g, _| {
            g.get(bound);
        })
        .unwrap();
        listens(&g, bound, "listener", &log);
        log.take();
        g.set(steps[0], 2);
        let said = ["listener hears 2", "2 is heard"];
        assert_eq!(*log.borrow(), said, "{changes} changes, batched {batched}");
        g.check_invariants().unwrap();
    }
}

/// A listener that lifted batches hold back hears with what runs over them
/// once the read has reached it, and never after the work put off.
#[test]
fn work_put_off_over_lifted_batches_waits_for_listeners_they_hold_back() {
    let g: Rc<Graph<i64>> = Rc::new(Graph::new());
    let [input, own] = [1, 1].map(|v| g.property(g.root(), v).unwrap());
    let log = Log::default();
    let [bound, bound_own] = [input, own].map(|p| says_when_heard(&g, p, &log));
    listens(&g, bound, "listener", &log);
    listens(&g, bound_own, "own", &log);
    log.take();
    g.batch(|| {
        g.set(input, 2);
        let queue = g.own_queue(g.changes_so_far());
        let _lift = g.lift_batches(&queue);
        assert_eq!(g.get(bound), 2);
        assert!(log.borrow().is_empty(), "{log:?}");
        g.set(own, 3);
        let said = ["listener hears 2", "own hears 3", "3 is heard"];
        assert_eq!(log.take(), said);
        g.batch(|| {
            g.set(own, 4);
            g.get(bound_own);
        });
        assert_eq!(log.take(), ["own hears 4", "4 is heard"]);
    });
    assert_eq!(log.take(), ["2 is heard"]);
    g.check_invariants().unwrap();
}

#[test]
fn asking_whether_a_property_is_set_is_a_tracked_read() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let margin = g.property(r, 0).unwrap();
    let other = g.property(r, 0).unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    g.effect(r, move |g| {
        let v = g.get(margin);
        let set = g.provenance_tracked(margin) != Some(Provenance::Default);
        s.borrow_mut().push((v, set));
    })
    .unwrap();
    // A reader of the value alone is not run for it.
    let runs = Rc::new(Cell::new(0));
    let c = runs.clone();
    g.effect(r, move |g| {
        g.get(other);
        c.set(c.get() + 1);
    })
    .unwrap();

    // The value it had by default, given on purpose: the reader hears.
    g.set(margin, 0);
    assert_eq!(*seen.borrow(), [(0, false), (0, true)]);
    // Given again there is nothing new.
    g.set(margin, 0);
    assert_eq!(seen.borrow().len(), 2);
    g.set(other, 0);
    assert_eq!(runs.get(), 1, "nobody asked about this one");

    // A binding and an override are a value given too.
    for which in 0..2 {
        let p = g.property(r, 7).unwrap();
        let told = Rc::new(RefCell::new(Vec::new()));
        let t = told.clone();
        g.effect(r, move |g| t.borrow_mut().push(g.provenance_tracked(p)))
            .unwrap();
        let after = if which == 0 {
            g.bind(p, |_| 7).unwrap();
            Provenance::Bound
        } else {
            g.push_override(p, OverrideValue::Value(7)).unwrap();
            Provenance::Assigned
        };
        assert_eq!(
            *told.borrow(),
            [Some(Provenance::Default), Some(after)],
            "case {which}"
        );
    }

    // An override that goes leaves the property as unset as it was.
    let p = g.property(r, 7).unwrap();
    let told = Rc::new(RefCell::new(Vec::new()));
    let t = told.clone();
    g.effect(r, move |g| t.borrow_mut().push(g.provenance_tracked(p)))
        .unwrap();
    let id = g.push_override(p, OverrideValue::Value(7)).unwrap();
    g.remove_override(p, id, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(
        *told.borrow(),
        [
            Some(Provenance::Default),
            Some(Provenance::Assigned),
            Some(Provenance::Default)
        ]
    );
    g.check_invariants().unwrap();
}

/// The toolkit's value given again by the author, the same value: what
/// asked how it was given is told, as it may tell the two apart (an
/// appearance the toolkit worked out, then one an item sets for what is
/// in it).
#[test]
fn the_toolkit_s_value_given_by_the_author_is_told() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let p = g.property(r, 0).unwrap();
    let told = Rc::new(RefCell::new(Vec::new()));
    let t = told.clone();
    g.effect(r, move |g| t.borrow_mut().push(g.provenance_tracked(p)))
        .unwrap();
    g.write(p, 1, WriteKind::Host).unwrap();
    g.set(p, 1);
    // Given again by the author, nothing is new.
    g.set(p, 1);
    assert_eq!(
        *told.borrow(),
        [
            Some(Provenance::Default),
            Some(Provenance::Host),
            Some(Provenance::Assigned)
        ]
    );
    // Given by the author another way, a binding for the value, it is
    // still the author's: nothing is new either.
    g.bind(p, |_| 1).unwrap();
    assert_eq!(told.borrow().len(), 3, "a binding for the author's value");
    assert_eq!(g.provenance(p), Some(Provenance::Bound));
    g.check_invariants().unwrap();
}

/// A property made with an animation's value, written the same by an
/// animation again: nobody gave it otherwise, so what asked how it was
/// given is not told, in a batch as outside one (issue #1366).
#[test]
fn an_animated_property_animated_again_to_the_same_value_tells_nobody() {
    for batched in [false, true] {
        let g: Graph<i64> = Graph::new();
        let r = g.root();
        let p = g.property_with(r, 1, Provenance::Animated).unwrap();
        let runs = Rc::new(Cell::new(0));
        let n = runs.clone();
        g.effect(r, move |g| {
            n.set(n.get() + 1);
            g.provenance_tracked(p);
        })
        .unwrap();
        assert_eq!(runs.get(), 1);
        if batched {
            g.batch(|| g.write_animated(p, 1, |_| {}).unwrap());
        } else {
            g.write_animated(p, 1, |_| {}).unwrap();
        }
        assert_eq!(runs.get(), 1, "batched: {batched}");
        assert_eq!(g.provenance(p), Some(Provenance::Animated));
        g.check_invariants().unwrap();
    }
}

#[test]
fn a_reset_property_is_unset_again() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let source = g.property(r, 1).unwrap();
    let p = g.property(r, 0).unwrap();
    let told = Rc::new(RefCell::new(Vec::new()));
    let t = told.clone();
    g.effect(r, move |g| {
        t.borrow_mut().push((g.get(p), g.provenance_tracked(p)));
    })
    .unwrap();

    // A given value goes, and with it that the value was given.
    g.set(p, 5);
    g.reset(p, 0).unwrap();
    assert_eq!(g.provenance(p), Some(Provenance::Default));
    assert_eq!(
        *told.borrow(),
        [
            (0, Some(Provenance::Default)),
            (5, Some(Provenance::Assigned)),
            (0, Some(Provenance::Default)),
        ]
    );

    // A binding goes too: its source no longer moves the property.
    g.bind(p, move |g| g.get(source) * 10).unwrap();
    assert_eq!(g.get(p), 10);
    g.reset(p, 0).unwrap();
    assert!(!g.is_bound(p));
    g.set(source, 2);
    assert_eq!(g.get(p), 0);
    assert!(g.sources(p).is_empty());

    // The value it had, given back by a reset: observers hear that it is
    // unset though the value is the same.
    told.borrow_mut().clear();
    g.set(p, 0);
    g.reset(p, 0).unwrap();
    assert_eq!(
        *told.borrow(),
        [
            (0, Some(Provenance::Assigned)),
            (0, Some(Provenance::Default))
        ]
    );

    // Under an override the reset is of the override, as a write is.
    let id = g.push_override(p, OverrideValue::Value(9)).unwrap();
    g.reset(p, 4).unwrap();
    assert_eq!(g.get(p), 4);
    g.remove_override(p, id, RestoreMode::BindingOrValue)
        .unwrap();
    assert_eq!(g.get(p), 0);

    let e = g.effect(r, |_| {}).unwrap();
    assert_eq!(g.reset(e, 0), Err(ReactiveError::NotAProperty(e)));
    g.check_invariants().unwrap();
}

#[test]
fn settled_reads_what_try_get_does_and_records_nothing() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let b = g.binding(r, 0, move |g| g.get(a) * 10).unwrap();
    let runs = Rc::new(Cell::new(0));
    let seen = Rc::new(Cell::new(0));
    let (n, s) = (runs.clone(), seen.clone());
    g.effect(r, move |g| {
        n.set(n.get() + 1);
        s.set(g.settled(a).unwrap() + g.settled(b).unwrap());
    })
    .unwrap();
    assert_eq!(
        (runs.get(), seen.get()),
        (1, 11),
        "a dirty binding is brought up to date"
    );

    // An up-to-date node is a copy of its value: no evaluation, no read.
    let before = g.stats();
    assert_eq!(g.settled(a), Some(1));
    assert_eq!(g.settled(b), Some(10));
    let after = g.stats();
    assert_eq!(after.reads, before.reads);
    assert_eq!(after.evaluations, before.evaluations);

    // The effect read through `settled`, so it follows neither.
    g.set(a, 2);
    assert_eq!(runs.get(), 1);
    assert_eq!(g.settled(b), Some(20));
    let e = g.effect(r, |_| {}).unwrap();
    assert_eq!(g.settled(e), None, "an effect has no value");
}

#[test]
fn an_effect_made_now_runs_before_it_returns_even_in_a_batch() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    g.batch(|| {
        g.effect_now(r, move |g| s.borrow_mut().push(g.get(a)))
            .unwrap();
        // Its first run is done here, where `effect` would wait for the
        // batch to end.
        assert_eq!(*seen.borrow(), vec![1]);
    });
    assert_eq!(*seen.borrow(), vec![1], "it does not run a second time");
    // What the first run read is followed.
    g.set(a, 2);
    assert_eq!(*seen.borrow(), vec![1, 2]);
}

#[test]
fn an_effect_made_now_inside_a_run_tracks_its_own_reads() {
    let g: Rc<Graph<i64>> = Rc::new(Graph::new());
    let r = g.root();
    let (a, b) = (g.property(r, 1).unwrap(), g.property(r, 10).unwrap());
    let outer = Rc::new(Cell::new(0));
    let inner = Rc::new(RefCell::new(Vec::new()));
    let made = Rc::new(Cell::new(false));
    let (o, i, m) = (outer.clone(), inner.clone(), made.clone());
    g.effect(r, move |g| {
        o.set(o.get() + 1);
        let _ = g.get(a);
        if !m.replace(true) {
            let i = i.clone();
            g.effect_now(r, move |g| i.borrow_mut().push(g.get(b)))
                .unwrap();
        }
    })
    .unwrap();
    assert_eq!((outer.get(), inner.borrow().clone()), (1, vec![10]));
    // The outer run did not read `b`: only the inner effect runs.
    g.set(b, 11);
    assert_eq!((outer.get(), inner.borrow().clone()), (1, vec![10, 11]));
    g.set(a, 2);
    assert_eq!((outer.get(), inner.borrow().clone()), (2, vec![10, 11]));
}

#[test]
fn an_effect_made_now_in_a_frozen_scope_waits_for_the_thaw() {
    let g: Graph<i64> = Graph::new();
    let s = g.create_scope(g.root()).unwrap();
    g.set_frozen(s, true).unwrap();
    let runs = Rc::new(Cell::new(0));
    let r = runs.clone();
    g.effect_now(s, move |_| r.set(r.get() + 1)).unwrap();
    assert_eq!(runs.get(), 0);
    g.set_frozen(s, false).unwrap();
    assert_eq!(runs.get(), 1);
}

#[test]
fn a_scope_disposed_in_one_pass_leaves_the_edges_of_what_stays_whole() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let s = g.create_scope(r).unwrap();
    // Observers of `a` that stay and that go, interleaved, so removing the
    // ones that go swaps entries of both kinds about.
    let stay = Rc::new(RefCell::new(Vec::new()));
    let mut inside = Vec::new();
    for k in 0..4 {
        let seen = stay.clone();
        g.effect(r, move |g| seen.borrow_mut().push((k, g.get(a))))
            .unwrap();
        let x = g.binding(s, 0, move |g| g.get(a) + k).unwrap();
        let y = g.binding(s, 0, move |g| g.get(x) + g.get(a)).unwrap();
        inside.push(y);
    }
    let ys = inside.clone();
    g.effect(s, move |g| {
        for &y in &ys {
            let _ = g.get(y);
        }
    })
    .unwrap();
    // One that stays reads what goes: it is told once, and reads nothing.
    let told = Rc::new(RefCell::new(Vec::new()));
    let (t, last) = (told.clone(), inside[3]);
    g.effect(r, move |g| t.borrow_mut().push(g.try_get(last)))
        .unwrap();
    assert_eq!(*told.borrow(), vec![Some(5)]);

    g.dispose_scope(s).unwrap();
    g.check_invariants().unwrap();
    assert_eq!(*told.borrow(), vec![Some(5), None]);
    assert!(inside.iter().all(|&y| !g.is_alive(y)));
    stay.borrow_mut().clear();
    g.set(a, 2);
    g.check_invariants().unwrap();
    assert_eq!(*stay.borrow(), vec![(0, 2), (1, 2), (2, 2), (3, 2)]);
    assert_eq!(told.borrow().len(), 2, "it no longer reads the scope");
}

#[test]
fn nodes_disposed_all_at_once_are_disposed_as_one_by_one() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let s = g.create_scope(r).unwrap();
    let x = g.binding(s, 0, move |g| g.get(a) * 2).unwrap();
    let runs = Rc::new(RefCell::new(Vec::new()));
    let mut effects = Vec::new();
    for k in 0..3 {
        let seen = runs.clone();
        effects.push(
            g.effect(s, move |g| seen.borrow_mut().push((k, g.try_get(x))))
                .unwrap(),
        );
    }
    let seen = runs.clone();
    g.effect(r, move |g| seen.borrow_mut().push((9, g.try_get(x))))
        .unwrap();
    runs.borrow_mut().clear();
    // Twice over, and with `x` that the one that stays reads.
    let mut going = effects.clone();
    going.extend([effects[1], x]);
    g.dispose_all(&going);
    g.check_invariants().unwrap();
    assert_eq!(*runs.borrow(), vec![(9, None)]);
    assert!(going.iter().all(|&n| !g.is_alive(n)));
    g.set(a, 5);
    assert_eq!(runs.borrow().len(), 1, "nothing reads `a` any more");
    // The scope is still whole.
    let y = g.property(s, 3).unwrap();
    g.dispose_scope(s).unwrap();
    assert!(!g.is_alive(y));
    g.check_invariants().unwrap();
}

#[test]
fn ran_this_flush_tells_a_run_the_change_reached_from_one_it_did_not() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let b = g.property(r, 1).unwrap();
    let by_a = g.binding(r, 0, move |g| g.get(a) * 2).unwrap();
    // Lazy: nothing reads it, so it is still due when the watch runs.
    let by_b = g.binding(r, 0, move |g| g.get(b) * 3).unwrap();
    g.get(by_b);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s = seen.clone();
    g.watch(r, by_a, move |g, _| {
        s.borrow_mut().push(g.ran_this_flush(by_b))
    })
    .unwrap();

    g.set(a, 2);
    g.batch(|| {
        g.set(a, 3);
        g.set(b, 2);
    });
    assert_eq!(*seen.borrow(), [false, true]);
    assert_eq!(g.peek(by_b), Some(6), "the due run was made");
    assert!(!g.ran_this_flush(by_b), "no flush is under way");
}

#[test]
fn a_scopes_due_effects_run_early_in_a_batch_and_once() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let owner = g.create_scope(r).unwrap();
    let other = g.create_scope(r).unwrap();
    let a = g.property(r, 1).unwrap();
    let made = g.property(r, 0).unwrap();
    let runs = Rc::new(Cell::new(0));
    let n = runs.clone();
    g.effect(owner, move |g| {
        n.set(n.get() + 1);
        let v = g.get(a) * 10;
        g.untrack(|| g.set(made, v));
    })
    .unwrap();
    let elsewhere = Rc::new(Cell::new(0));
    let m = elsewhere.clone();
    g.effect(other, move |g| {
        g.get(a);
        m.set(m.get() + 1);
    })
    .unwrap();
    assert_eq!((runs.get(), elsewhere.get()), (1, 1));

    let seen = g.batch(|| {
        g.set(a, 2);
        let before = g.get_untracked(made);
        g.run_due_in(owner);
        (before, g.get_untracked(made))
    });
    assert_eq!(
        seen,
        (10, 20),
        "the owner's effect ran before the batch ended"
    );
    assert_eq!(runs.get(), 2, "and the flush did not run it again");
    assert_eq!(
        elsewhere.get(),
        2,
        "another scope's effect waited for the flush"
    );

    g.run_due_in(owner);
    assert_eq!(runs.get(), 2, "an effect nothing reached does not run");
    g.check_invariants().unwrap();
}

#[test]
fn run_if_due_runs_one_effect_a_change_reached() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let runs = Rc::new(Cell::new(0));
    let n = runs.clone();
    let effect = g
        .effect(r, move |g| {
            g.get(a);
            n.set(n.get() + 1);
        })
        .unwrap();
    g.run_if_due(effect);
    assert_eq!(runs.get(), 1, "a clean effect does not run");
    g.batch(|| {
        g.set(a, 2);
        g.run_if_due(effect);
        assert_eq!(runs.get(), 2);
    });
    assert_eq!(runs.get(), 2);
    g.check_invariants().unwrap();
}

#[test]
fn an_effect_whose_sources_only_might_have_changed_runs_early_only_if_one_did() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let owner = g.create_scope(r).unwrap();
    let a = g.property(r, 1).unwrap();
    let odd = g.binding(r, 0, move |g| g.get(a) % 2).unwrap();
    let runs = Rc::new(Cell::new(0));
    let n = runs.clone();
    let effect = g
        .effect(owner, move |g| {
            g.get(odd);
            n.set(n.get() + 1);
        })
        .unwrap();
    assert_eq!(runs.get(), 1);

    // 1 to 3: the binding it reads gives what it gave, so it does not run.
    g.batch(|| {
        g.set(a, 3);
        g.run_if_due(effect);
        g.run_due_in(owner);
        assert_eq!(runs.get(), 1, "a source that gave the same is no change");
    });
    assert_eq!(runs.get(), 1, "nor does the flush run it");

    // 3 to 4: it gives something else now, so it runs, once.
    g.batch(|| {
        g.set(a, 4);
        g.run_if_due(effect);
        assert_eq!(runs.get(), 2, "run_if_due ran it");
    });
    assert_eq!(runs.get(), 2, "and the flush did not run it again");
    g.batch(|| {
        g.set(a, 5);
        g.run_due_in(owner);
        assert_eq!(runs.get(), 3, "run_due_in ran it");
    });
    assert_eq!(runs.get(), 3);
    g.check_invariants().unwrap();
}

/// An effect run early from a handler ahead of its change's bindings reads
/// those bindings as they are now, as the flush runs it: the handler's
/// "as it was" is for what the handler itself reads.
#[test]
fn an_effect_run_early_in_a_handler_ahead_reads_the_bindings_as_they_are() {
    for by_scope in [false, true] {
        let g: Graph<i64> = Graph::new();
        let r = g.root();
        let owner = g.create_scope(r).unwrap();
        let p = g.property(r, 1).unwrap();
        let b = g.binding(r, 0, move |g| g.get(p) * 10).unwrap();
        let made = g.property(r, 0).unwrap();
        let captured = Rc::new(Cell::new(0));
        let effect = Rc::new(Cell::new(None));
        let (c, e) = (captured.clone(), effect.clone());
        g.watch_ahead(r, p, move |g, _| {
            if by_scope {
                g.run_due_in(owner);
            } else if let Some(n) = e.get() {
                g.run_if_due(n);
            }
            c.set(g.peek(made).unwrap());
        })
        .unwrap();
        let n = g
            .effect(owner, move |g| {
                let v = g.get(p) + g.get(b);
                g.untrack(|| g.set(made, v));
            })
            .unwrap();
        effect.set(Some(n));
        assert_eq!(g.peek(made), Some(11));

        g.set(p, 2);
        assert_eq!(captured.get(), 22, "by_scope: {by_scope}");
        assert_eq!(g.peek(made), Some(22));
        g.check_invariants().unwrap();
    }
}

#[test]
fn a_scope_frozen_by_an_effect_run_early_leaves_its_other_effects_for_the_thaw() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let asleep = g.create_scope(r).unwrap();
    g.set_frozen(asleep, true).unwrap();
    let owner = g.create_scope(r).unwrap();
    let a = g.property(r, 1).unwrap();
    g.effect(owner, move |g| {
        if g.get(a) == 2 {
            g.untrack(|| g.reparent_scope(owner, asleep).unwrap());
        }
    })
    .unwrap();
    let runs = Rc::new(Cell::new(0));
    let n = runs.clone();
    g.effect(owner, move |g| {
        g.get(a);
        n.set(n.get() + 1);
    })
    .unwrap();
    assert_eq!(runs.get(), 1);

    g.batch(|| {
        g.set(a, 2);
        g.run_due_in(owner);
        assert!(g.is_frozen(owner), "the first effect froze its scope");
        assert_eq!(runs.get(), 1, "the second waits for the thaw");
    });
    assert_eq!(runs.get(), 1, "the flush parks it too");
    g.set_frozen(asleep, false).unwrap();
    assert_eq!(runs.get(), 2, "the thaw runs it, once");
    g.check_invariants().unwrap();
}

#[test]
fn a_journaled_graph_keeps_each_change_old_and_new_in_order() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    let b = g.binding(r, 0, move |g| g.get(a) * 10).unwrap();
    assert_eq!(g.get(b), 10);
    g.set(a, 2);
    assert_eq!(g.get(b), 20);
    assert_eq!(g.take_journal(), (Vec::new(), 0), "off, nothing is kept");
    g.set_journaled(true);
    g.set(a, 3);
    g.set(a, 3);
    assert_eq!(
        g.journal_len(),
        1,
        "a write of the same value changes nothing"
    );
    assert_eq!(g.get(b), 30);
    let (changes, dropped) = g.take_journal();
    assert_eq!(dropped, 0);
    let seen: Vec<(NodeId, Option<i64>, i64)> = changes
        .into_iter()
        .map(|c| (c.node, c.old, c.new))
        .collect();
    assert_eq!(seen, [(a, Some(2), 3), (b, Some(20), 30)]);
    assert_eq!(g.journal_len(), 0, "taken, they are gone");
    for v in 0..ljos_reactive::MAX_JOURNAL as i64 + 5 {
        g.set(a, 100 + v);
    }
    assert_eq!(g.take_journal().1, 5);
    g.set_journaled(false);
    g.set(a, 0);
    assert!(!g.is_journaled());
    assert_eq!(g.journal_len(), 0);
}

#[test]
fn an_animated_value_is_given_quietly_only_where_nothing_could_miss_it() {
    let g: Graph<i64> = Graph::new();
    let r = g.root();
    let a = g.property(r, 1).unwrap();
    assert_eq!(g.give_animated_quietly(a, 2), Ok(true));
    assert_eq!(g.get(a), 2);

    // A run that read `a` and is still going has no edge to it yet: a quiet
    // value would leave it with the old one and nothing to run it again.
    let refused = Rc::new(RefCell::new(None));
    let seen = refused.clone();
    let b = g.property(r, 10).unwrap();
    let sum = g
        .binding(r, 0, move |g| {
            let first = g.get(b);
            if seen.borrow().is_none() {
                let given = g.give_animated_quietly(b, 20);
                *seen.borrow_mut() = Some(given);
            }
            first
        })
        .unwrap();
    g.get(sum);
    assert_eq!(*refused.borrow(), Some(Ok(false)));
    assert_eq!(g.get(b), 10);

    // A nested run that read the property and is over leaves the outer run
    // still holding it, under another stamp.
    let refused = Rc::new(RefCell::new(None));
    let seen = refused.clone();
    let c = g.property(r, 30).unwrap();
    let inner = g.binding(r, 0, move |g| g.get(c)).unwrap();
    let outer = g
        .binding(r, 0, move |g| {
            let first = g.get(c);
            let nested = g.get(inner);
            if seen.borrow().is_none() {
                let given = g.give_animated_quietly(c, 40);
                *seen.borrow_mut() = Some(given);
            }
            first + nested
        })
        .unwrap();
    g.get(outer);
    assert_eq!(*refused.borrow(), Some(Ok(false)));
    assert_eq!(g.get(c), 30);

    // A nested run that takes its reads back leaves the property with no
    // stamp at all, while the outer run still holds it.
    let refused = Rc::new(RefCell::new(None));
    let seen = refused.clone();
    let d = g.property(r, 50).unwrap();
    let inner = g
        .binding(r, 0, move |g| {
            let v = g.get(d);
            g.take_reads_since(0, &mut Vec::<NodeId>::new());
            v
        })
        .unwrap();
    let outer = g
        .binding(r, 0, move |g| {
            let first = g.get(d);
            let nested = g.get(inner);
            if seen.borrow().is_none() {
                let given = g.give_animated_quietly(d, 60);
                *seen.borrow_mut() = Some(given);
            }
            first + nested
        })
        .unwrap();
    g.get(outer);
    assert_eq!(*refused.borrow(), Some(Ok(false)));
    assert_eq!(g.get(d), 50);

    // A noted property's owner is told of each change.
    let noted = g.property(r, 0).unwrap();
    g.set_noted(noted).unwrap();
    assert_eq!(g.give_animated_quietly(noted, 5), Ok(false));
    assert_eq!(g.get(noted), 0);
    g.check_invariants().unwrap();
}
