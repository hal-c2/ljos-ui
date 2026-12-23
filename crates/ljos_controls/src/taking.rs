//! A control that keeps a list of children of its own (a `Container`, a
//! `DialogButtonBox`, a `MenuBar`) takes in an item that becomes its child,
//! however it does: `createObject(control)`, `item.parent = control`. An
//! item that is destroyed leaves the list.
//!
//! What was declared beside the control and names it as its parent stays
//! out: only what comes once the creation the control is part of has
//! completed its objects is taken in. Which items a control takes, and
//! when, was measured on Qt 6.12.1;
//! `features/components/create-object-in-control.feature` pins it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use ljos_engine::{ConnectionId, Engine, EngineError, ObjectId, SignalIndex};
use ljos_quick::is_item;

use crate::util::{check, is_complete};

/// Takes the item, a new child of the control, into the control's list if
/// it is one of the kind the list holds.
type Take = fn(&Engine, ObjectId, ObjectId) -> Result<(), EngineError>;

/// Takes the item, which is being destroyed, out of the control's list.
type Lose = fn(&Engine, ObjectId, ObjectId) -> Result<(), EngineError>;

type Waiting = Vec<Box<dyn FnOnce(&Engine)>>;

#[derive(Clone, Copy)]
struct Taker {
    name: &'static str,
    take: Take,
}

#[derive(Default)]
struct Takers {
    controls: RefCell<HashMap<ObjectId, Taker>>,
    /// The control that is putting a part of its own in itself.
    placing: Cell<Option<ObjectId>>,
    /// What waits for a button that is still being made.
    waiting: RefCell<HashMap<ObjectId, Waiting>>,
}

pub(crate) fn register(engine: &Engine) {
    let takers = engine.extension::<Takers>();
    engine.on_visual_parent_changed(move |e, child, parent| {
        let Some(control) = parent else { return };
        let taker = takers.controls.borrow().get(&control).copied();
        let Some(taker) = taker else { return };
        if takers.placing.get() == Some(control)
            || !is_item(e, child)
            // Someone told before may have moved it on.
            || e.untrack(|| e.visual_parent(child)) != Some(control)
        {
            return;
        }
        check(e, taker.name, e.untrack(|| (taker.take)(e, control, child)));
    });
    let takers = engine.extension::<Takers>();
    engine.on_destroyed(move |_, gone| {
        let mut controls = takers.controls.borrow_mut();
        if !controls.is_empty() {
            controls.retain(|c, _| !gone.contains(c));
        }
        let mut waiting = takers.waiting.borrow_mut();
        let never: Vec<Waiting> = if waiting.is_empty() {
            Vec::new()
        } else {
            gone.iter().filter_map(|o| waiting.remove(o)).collect()
        };
        // Not while they are borrowed: a closure may own anything.
        drop((controls, waiting));
        drop(never);
    });
}

/// From now on `control` takes in the items that become its children.
/// Called as the control completes.
pub(crate) fn accept(e: &Engine, control: ObjectId, name: &'static str, take: Take) {
    e.once_completed(move |e| {
        if e.is_alive(control) {
            e.extension::<Takers>()
                .controls
                .borrow_mut()
                .insert(control, Taker { name, take });
        }
    });
}

/// Runs `f`, which puts a part of `control` in it: no item of its list.
pub(crate) fn without<R>(e: &Engine, control: ObjectId, f: impl FnOnce() -> R) -> R {
    /// Puts the outer one back, also when `f` unwinds.
    struct Outer(Rc<Takers>, Option<ObjectId>);
    impl Drop for Outer {
        fn drop(&mut self) {
            self.0.placing.set(self.1);
        }
    }
    let takers = e.extension::<Takers>();
    let around = takers.placing.replace(Some(control));
    let _outer = Outer(takers, around);
    f()
}

/// Runs `f` once `button` has what it was made with (its text, its size,
/// its role), before its own `Component.onCompleted`: at once when it has.
pub(crate) fn when_complete(e: &Engine, button: ObjectId, f: impl FnOnce(&Engine) + 'static) {
    if is_complete(e, button) {
        f(e);
        return;
    }
    e.extension::<Takers>()
        .waiting
        .borrow_mut()
        .entry(button)
        .or_default()
        .push(Box::new(f));
}

/// `button` is complete.
pub(crate) fn completed(e: &Engine, button: ObjectId) {
    let waiting = e.extension::<Takers>().waiting.borrow_mut().remove(&button);
    for f in waiting.into_iter().flatten() {
        f(e);
    }
}

/// The items of a control that is told when one is destroyed.
#[derive(Debug, Default)]
pub(crate) struct Watched {
    items: RefCell<HashMap<ObjectId, ConnectionId>>,
    /// The control itself is destroyed, and its list goes with it.
    going: Cell<bool>,
    told: Cell<bool>,
}

impl Watched {
    /// `lose` takes `item` out of `control` when it is destroyed, while it
    /// is alive.
    pub(crate) fn watch(
        self: &Rc<Self>,
        e: &Engine,
        control: ObjectId,
        item: ObjectId,
        name: &'static str,
        lose: Lose,
    ) -> Result<(), EngineError> {
        if !self.told.replace(true) {
            let this = Rc::clone(self);
            e.connect_to(control, SignalIndex::DESTROYED, control, move |_, _| {
                this.going.set(true);
            })?;
        }
        if self.items.borrow().contains_key(&item) {
            return Ok(());
        }
        let this = Rc::clone(self);
        let conn = e.connect_to(item, SignalIndex::DESTROYED, control, move |e, _| {
            this.items.borrow_mut().remove(&item);
            if !this.going.get() {
                check(e, name, e.untrack(|| lose(e, control, item)));
            }
        })?;
        self.items.borrow_mut().insert(item, conn);
        Ok(())
    }

    /// `item` left the control.
    pub(crate) fn unwatch(&self, e: &Engine, item: ObjectId) {
        let conn = self.items.borrow_mut().remove(&item);
        if let Some(conn) = conn {
            e.disconnect(conn);
        }
    }
}
