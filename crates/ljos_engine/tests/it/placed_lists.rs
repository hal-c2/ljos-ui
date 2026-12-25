//! A list of placed children (`PropertyFlags::PLACED`): it holds only
//! objects whose visual parent its owner is, whoever writes it and however,
//! so that a walk of the lists goes where a walk of the tree does. And
//! what gives such a list its entries for a while (`Engine::cover_list`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ljos_engine::{
    Cx, Engine, EngineError, LjosList, LjosObject, LjosType, ObjectId, OverrideContent, QtObject,
    RestoreMode, Value, WriteKind,
};

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Test", name = "Holder", extends = QtObject)]
struct Holder {
    #[ljos(base)]
    object: QtObject,
    #[ljos(notify, list, placed, append = kid_append, remove = kid_remove, holds = "Holder")]
    kids: LjosList,
    #[ljos(notify, object = "Holder")]
    wanted: Option<ObjectId>,
}

const KIDS: ljos_engine::PropIndex = Holder::KIDS.index;

fn kid_append(cx: &Cx, kid: ObjectId) -> Result<(), EngineError> {
    let e = cx.engine;
    if let Some(old) = e.visual_parent(kid) {
        e.list_remove(old, KIDS, kid)?;
    }
    e.set_visual_parent(kid, Some(cx.this))?;
    e.list_push(cx.this, KIDS, kid)
}

fn kid_remove(cx: &Cx, kid: ObjectId) -> Result<(), EngineError> {
    cx.engine.list_remove(cx.this, KIDS, kid)?;
    cx.engine.set_visual_parent(kid, None)
}

fn holders<const N: usize>(e: &Engine) -> [ObjectId; N] {
    [(); N].map(|()| e.create(Holder::static_meta(), None).expect("a Holder"))
}

fn kids(e: &Engine, o: ObjectId) -> Vec<ObjectId> {
    match e.read(o, KIDS) {
        Value::List(l) => l.iter().filter_map(Value::as_object).collect(),
        other => panic!("kids is {other:?}"),
    }
}

fn list(of: &[ObjectId]) -> Value {
    Value::list(of.iter().copied().map(Value::Object).collect::<Vec<_>>())
}

#[test]
fn only_a_child_is_put_straight_in() {
    let e = Engine::new();
    let [a, b, c] = holders(&e);
    for (at, item) in [(a, b), (b, a), (a, a)] {
        let got = e.list_push(at, KIDS, item);
        assert!(matches!(got, Err(EngineError::NotPlaced(_))), "{got:?}");
    }
    e.list_append(a, KIDS, b).unwrap();
    let got = e.list_insert_before(a, KIDS, c, b);
    assert!(matches!(got, Err(EngineError::NotPlaced(_))), "{got:?}");
    let change = e.list_difference(a, KIDS, [b, c].into_iter()).unwrap();
    let got = e.list_splice(a, KIDS, &change);
    assert!(matches!(got, Err(EngineError::NotPlaced(_))), "{got:?}");
    assert_eq!((kids(&e, a), kids(&e, b)), (vec![b], vec![]));

    // Written whole, watched or not: what is no child is left out.
    for watched in [false, true] {
        if watched {
            let seen = Rc::new(RefCell::new(Vec::new()));
            let s = seen.clone();
            e.effect_in(c, move |e| *s.borrow_mut() = kids(e, a))
                .unwrap();
        }
        for kind in [WriteKind::Initial, WriteKind::Host, WriteKind::Layout] {
            e.write_internal(a, KIDS, list(&[a, b, c]), kind).unwrap();
            assert_eq!(kids(&e, a), [b], "{kind:?}, watched {watched}");
        }
    }
}

#[test]
fn an_object_given_inside_itself_is_warned_about_and_the_rest_go_in() {
    let e = Engine::new();
    let [outer, inner, other] = holders(&e);
    e.list_append(outer, KIDS, inner).unwrap();
    assert!(matches!(
        e.list_append(inner, KIDS, outer),
        Err(EngineError::InsideItself)
    ));
    e.take_log();
    e.list_assign(inner, KIDS, &list(&[outer, other])).unwrap();
    let warned = (e.take_log().iter())
        .filter(|l| l.message.contains("Cannot set parent"))
        .count();
    assert_eq!(warned, 1);
    assert_eq!(
        (kids(&e, outer), kids(&e, inner)),
        (vec![inner], vec![other])
    );
    assert_eq!(e.visual_parent(outer), None);
}

/// The lists are written once the object has its parent and before anybody
/// hears of it; not at all when it is refused.
#[test]
fn lists_go_with_the_visual_parent_they_are_written_for() {
    let e = Engine::new();
    let [a, b, c] = holders(&e);
    e.list_append(a, KIDS, b).unwrap();
    let heard = Rc::new(RefCell::new(Vec::new()));
    let h = heard.clone();
    e.on_visual_parent_changed(move |e, _, _| h.borrow_mut().push(kids(e, a)));
    e.set_visual_parent_listed(c, a, b, |e| e.list_insert_before(a, KIDS, c, b).map(drop))
        .unwrap();
    assert_eq!(*heard.borrow(), [vec![c, b]]);
    assert_eq!(e.visual_children(a), [c, b]);

    let ran = Cell::new(false);
    let got = e.set_visual_parent_listed(a, b, c, |_| {
        ran.set(true);
        Ok(())
    });
    assert!(matches!(got, Err(EngineError::InsideItself)), "{got:?}");
    assert!(!ran.get());

    // One that fails leaves the object where it was, to a new parent and
    // among its siblings alike, and nobody hears of it.
    let fails = |_: &Engine| Err(EngineError::NotPlaced("kids".into()));
    let told = heard.borrow().len();
    for (child, parent, anchor) in [(c, b, a), (b, a, c)] {
        let got = e.set_visual_parent_listed(child, parent, anchor, fails);
        assert!(matches!(got, Err(EngineError::NotPlaced(_))), "{got:?}");
        assert_eq!(e.visual_parent(child), Some(a));
        assert_eq!(e.visual_children(a), [c, b]);
        assert!(e.visual_children(b).is_empty());
    }
    assert_eq!(heard.borrow().len(), told);
}

/// A list whose entries its hook places has no value a layer could hide
/// and show again; a cover gives it others instead.
#[test]
fn a_list_with_a_hook_is_covered_not_layered() {
    let e = Engine::new();
    let [a, b, c, d] = holders(&e);
    e.list_append(a, KIDS, b).unwrap();
    let got = e.push_override(a, KIDS, OverrideContent::Value(list(&[c])));
    assert!(matches!(got, Err(EngineError::HeldList(_))), "{got:?}");
    assert_eq!(kids(&e, a), [b]);

    // No binding under it: it keeps what it was given.
    let cover = e
        .cover_list(a, KIDS, OverrideContent::Value(list(&[c])))
        .unwrap();
    assert_eq!((kids(&e, a), e.visual_parent(b)), (vec![c], None));
    e.uncover_list(cover, RestoreMode::BindingOrValue).unwrap();
    assert_eq!(kids(&e, a), [c]);

    // One that follows something does so until it is taken off, and the
    // binding under it comes back with what it gives now.
    let wanted = |o: ObjectId| {
        move |e: &Engine| {
            let w = e.read(o, Holder::WANTED.index).as_object();
            list(w.as_slice())
        }
    };
    let want = |o: ObjectId, it: ObjectId| {
        e.write_by_name(o, "wanted", Value::Object(it)).unwrap();
    };
    want(a, b);
    e.bind(a, KIDS, wanted(a)).unwrap();
    assert_eq!(kids(&e, a), [b], "bound");
    want(d, c);
    let cover = e
        .cover_list(a, KIDS, OverrideContent::Binding(Box::new(wanted(d))))
        .unwrap();
    assert_eq!(kids(&e, a), [c], "covered");
    want(a, c);
    want(d, b);
    assert_eq!(kids(&e, a), [b], "the cover's");
    e.uncover_list(cover, RestoreMode::Binding).unwrap();
    assert_eq!(kids(&e, a), [c], "the binding's");
    want(a, b);
    assert_eq!(kids(&e, a), [b], "followed again");
}

/// A cover taken off as a `Binding` lets go: what the list was given since
/// stays, and one that had no binding may get the entries it had.
#[test]
fn a_cover_that_lets_go_gives_way_to_what_came_since() {
    use RestoreMode::{Binding, BindingOrValue, None as Nothing, Value as Values};
    let e = Engine::new();
    let [b, c, d] = holders(&e);
    let want = |of: ObjectId, it: ObjectId| {
        e.write_by_name(of, "wanted", Value::Object(it)).unwrap();
    };
    let wanted = |of: ObjectId| {
        move |e: &Engine| {
            let it = e.read(of, Holder::WANTED.index).as_object();
            list(it.as_slice())
        }
    };
    let assign = |a: ObjectId, it: ObjectId| {
        e.write(a, KIDS, list(&[it]), WriteKind::Imperative)
            .unwrap();
    };
    // A list with `b` in it, bound to what `w` wants or not, under a cover
    // that gives it `c`.
    let covered = |bound: bool| {
        let [a, w] = holders(&e);
        want(w, b);
        if bound {
            e.bind(a, KIDS, wanted(w)).unwrap();
        } else {
            assign(a, b);
        }
        let cover = e
            .cover_list(a, KIDS, OverrideContent::Value(list(&[c])))
            .unwrap();
        assert_eq!((kids(&e, a), e.visual_parent(b)), (vec![c], None));
        (a, w, cover)
    };

    for (mode, plain, bound) in [
        (Nothing, c, c),
        (Binding, c, b),
        (Values, b, c),
        (BindingOrValue, b, b),
    ] {
        for (is_bound, left) in [(false, plain), (true, bound)] {
            let (a, _, cover) = covered(is_bound);
            e.let_go_list(cover, mode).unwrap();
            assert_eq!(kids(&e, a), [left], "{mode:?}, bound: {is_bound}");
            assert_eq!(e.visual_children(a), [left]);

            // Assigned since: it stays, and nothing is followed any more.
            let (a, w, cover) = covered(is_bound);
            assign(a, d);
            e.let_go_list(cover, mode).unwrap();
            want(w, c);
            assert_eq!(kids(&e, a), [d], "assigned, {mode:?}, {is_bound}");

            // Bound since: it goes on following.
            let (a, w, cover) = covered(is_bound);
            e.bind(a, KIDS, wanted(w)).unwrap();
            e.let_go_list(cover, mode).unwrap();
            assert_eq!(kids(&e, a), [b], "bound since, {mode:?}, {is_bound}");
            want(w, d);
            assert_eq!(kids(&e, a), [d], "it follows, {mode:?}, {is_bound}");
        }
    }

    // What the cover gives next shows again over what came since.
    let (a, _, cover) = covered(false);
    assign(a, d);
    e.write_cover(cover, list(&[c])).unwrap();
    assert_eq!(kids(&e, a), [c]);
    e.let_go_list(cover, BindingOrValue).unwrap();
    assert_eq!(kids(&e, a), [b], "what it had");
}

/// Of two covers the later one shows, whatever the other is given.
#[test]
fn a_cover_under_another_waits_for_it_to_go() {
    let e = Engine::new();
    let [a, b, c, d, f] = holders(&e);
    let given = |o: ObjectId| OverrideContent::Value(list(&[o]));
    e.list_append(a, KIDS, b).unwrap();
    let first = e.cover_list(a, KIDS, given(c)).unwrap();
    let second = e.cover_list(a, KIDS, given(d)).unwrap();
    e.write_cover(first, list(&[f])).unwrap();
    assert_eq!((kids(&e, a), e.visual_parent(f)), (vec![d], None));
    e.let_go_list(second, RestoreMode::BindingOrValue).unwrap();
    assert_eq!(kids(&e, a), [f], "the first one's");
    e.let_go_list(first, RestoreMode::BindingOrValue).unwrap();
    assert_eq!(kids(&e, a), [b], "what it had");

    // The first to go from under the second leaves what that one gives.
    let first = e.cover_list(a, KIDS, given(c)).unwrap();
    let second = e.cover_list(a, KIDS, given(d)).unwrap();
    e.let_go_list(first, RestoreMode::Binding).unwrap();
    assert_eq!(kids(&e, a), [d]);
    e.let_go_list(second, RestoreMode::Binding).unwrap();
    assert_eq!(kids(&e, a), [d]);
    // One that is gone has nothing more to let go of.
    e.let_go_list(second, RestoreMode::Value).unwrap();
    assert_eq!(kids(&e, a), [d]);
}

/// Of two `Binding`s on a list, whichever lets go first, what the list ends
/// with: that a `Binding` gives entries or follows something decides it, and
/// whether the list had a binding.
#[test]
fn two_covers_let_go_in_either_order() {
    use RestoreMode::{Binding, BindingOrValue, None as Nothing, Value as Values};

    #[derive(Clone, Copy, Debug)]
    enum Goes {
        Under,
        Top,
    }
    let e = Engine::new();
    // The list has `own`, the first cover gives `a`, the second `b`.
    let run = |plain: bool, is_bound: bool, first_to_go: Goes, mode: RestoreMode| {
        let [list_of, own, a, b] = holders(&e);
        let given = |o: ObjectId| {
            if plain {
                OverrideContent::Value(list(&[o]))
            } else {
                OverrideContent::Binding(Box::new(move |_| list(&[o])))
            }
        };
        if is_bound {
            e.bind(list_of, KIDS, move |_| list(&[own])).unwrap();
        } else {
            e.list_append(list_of, KIDS, own).unwrap();
        }
        let under = e.cover_list(list_of, KIDS, given(a)).unwrap();
        let top = e.cover_list(list_of, KIDS, given(b)).unwrap();
        let order = match first_to_go {
            Goes::Under => [under, top],
            Goes::Top => [top, under],
        };
        order.map(|cover| {
            e.let_go_list(cover, mode).unwrap();
            let now = kids(&e, list_of);
            assert_eq!(e.visual_children(list_of), now);
            match now[..] {
                [o] if o == own => "own",
                [o] if o == a => "a",
                [o] if o == b => "b",
                _ => panic!("the list has {now:?}"),
            }
        })
    };

    for (plain, first, mode, unbound, bound) in [
        (true, Goes::Under, Nothing, ["b", "b"], ["b", "b"]),
        (true, Goes::Under, Binding, ["b", "b"], ["b", "b"]),
        (true, Goes::Under, Values, ["b", "a"], ["b", "a"]),
        (true, Goes::Under, BindingOrValue, ["b", "a"], ["b", "a"]),
        (false, Goes::Under, Nothing, ["b", "b"], ["b", "b"]),
        (false, Goes::Under, Binding, ["b", "a"], ["b", "a"]),
        (false, Goes::Under, Values, ["b", "b"], ["b", "b"]),
        (false, Goes::Under, BindingOrValue, ["b", "a"], ["b", "a"]),
        (true, Goes::Top, Nothing, ["b", "b"], ["b", "b"]),
        (true, Goes::Top, Binding, ["b", "b"], ["b", "b"]),
        (true, Goes::Top, Values, ["a", "own"], ["a", "a"]),
        (true, Goes::Top, BindingOrValue, ["a", "own"], ["a", "own"]),
        (false, Goes::Top, Nothing, ["b", "b"], ["b", "b"]),
        (false, Goes::Top, Binding, ["a", "a"], ["a", "own"]),
        (false, Goes::Top, Values, ["b", "b"], ["b", "b"]),
        (false, Goes::Top, BindingOrValue, ["a", "own"], ["a", "own"]),
    ] {
        for (is_bound, seen) in [(false, unbound), (true, bound)] {
            assert_eq!(
                run(plain, is_bound, first, mode),
                seen,
                "plain: {plain}, {first:?} goes first, {mode:?}, bound: {is_bound}"
            );
        }
    }
}
