//! The item a window keeps its items in, for a window type of another crate.

use std::cell::Cell;

use crate::common;

use common::*;
use ljos_engine::{Engine, EngineError, LjosObject, LjosType, MetaRef, ObjectId, Value};
use ljos_quick::{
    Item, WindowRootHooks, ensure_window_root, register_window_root, set_parent_item, window_root,
};

/// A window whose own part of the setup fails or panics as often as it is
/// told to.
#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Example", name = "Pane", extends = Item)]
struct Pane {
    #[ljos(base)]
    item: Item,
    #[ljos(skip)]
    errors: Cell<u32>,
    #[ljos(skip)]
    panics: Cell<u32>,
    #[ljos(skip)]
    asked: Cell<u32>,
}

fn one_less(left: &Cell<u32>) -> bool {
    let n = left.get();
    left.set(n.saturating_sub(1));
    n > 0
}

fn pane_got_root(e: &Engine, win: ObjectId, root: ObjectId) -> Result<(), EngineError> {
    // Asked for on the way, it is this one, and nothing is done twice.
    assert_eq!(ensure_window_root(e, win)?, root);
    let (fails, panics) = e.with(win, |p: &Pane| {
        p.asked.set(p.asked.get() + 1);
        (one_less(&p.errors), one_less(&p.panics))
    })?;
    assert!(!panics, "the pane panics");
    if fails {
        return Err(EngineError::Invoke("the pane fails".into()));
    }
    Ok(())
}

fn pane(e: &Engine, errors: u32, panics: u32) -> ObjectId {
    register_window_root(
        e,
        MetaRef::Static(Pane::static_meta()),
        WindowRootHooks {
            made: pane_got_root,
            content: ensure_window_root,
        },
    );
    let pane = Pane {
        errors: Cell::new(errors),
        panics: Cell::new(panics),
        ..Pane::default()
    };
    e.create_native(pane, None).unwrap()
}

fn asked(e: &Engine, win: ObjectId) -> u32 {
    e.with(win, |p: &Pane| p.asked.get()).unwrap()
}

#[test]
fn a_window_whose_setup_failed_is_set_up_by_the_next_that_asks() {
    let e = engine();
    let win = pane(&e, 2, 0);
    let child = e.create_native(Item::default(), Some(win)).unwrap();
    assert!(ensure_window_root(&e, win).is_err());
    let root = window_root(&e, win).unwrap();
    // It fails again, and says so again.
    assert!(set_parent_item(&e, child, Some(win)).is_err());
    assert_eq!(asked(&e, win), 2);

    set_parent_item(&e, child, Some(win)).unwrap();
    assert_eq!(asked(&e, win), 3);
    assert_eq!(e.visual_parent(child), Some(root));
    assert_eq!(e.visual_parent(root), Some(win));
    e.set(win, Item::WIDTH, 120.0).unwrap();
    assert_eq!(e.read(root, Item::WIDTH.index), Value::Real(120.0));

    // Set up once, it is not done again.
    assert_eq!(ensure_window_root(&e, win).unwrap(), root);
    assert_eq!(asked(&e, win), 3);
}

#[test]
fn a_window_whose_setup_panicked_is_set_up_by_the_next_that_asks() {
    let e = engine();
    let win = pane(&e, 0, 1);
    let first = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ensure_window_root(&e, win).is_ok()
    }));
    assert!(first.is_err());
    let root = ensure_window_root(&e, win).unwrap();
    assert_eq!(asked(&e, win), 2);
    assert_eq!(window_root(&e, win), Some(root));
}
