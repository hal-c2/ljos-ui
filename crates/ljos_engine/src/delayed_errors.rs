//! What a binding says while its object is being made waits for the
//! creation to be complete.
//!
//! A binding often reads something only `Component.onCompleted` sets.
//! Its first run fails, and the warning would be noise if it then runs
//! again without one. So the warnings of a binding run during a creation
//! are held, keyed by the property, and replaced or forgotten by its next
//! run. Those still held once the creation's `onCompleted` handlers have
//! run are logged. A creation made inside another one hands what it holds
//! to the outer one; a creation in slices holds across its slices.
//!
//! An exception such a run throws is held with its warning, and is a
//! fault (fault.rs) only if it is still held then: what a boundary is
//! told of, and what the application hears, is what Qt would log. Qt
//! 6.11 logs nothing for a binding that reads `parent` of an item a
//! StackView takes as its `initialItem`, though its first run sees no
//! parent.
//!
//! What would be done again for each object made, and only needs doing
//! once they all are, waits the same way ([`Engine::after_creation`]).
//! What only counts from when the objects of one creation are complete, and
//! has to be there before their `Component.onCompleted` runs, waits for
//! just that ([`Engine::once_completed`]).
//! What judges a tree by its faults waits until they are told
//! ([`Engine::after_creation_told`]), as a creation made inside another
//! one tells nothing itself.

use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use crate::engine::Engine;
use crate::fault::FaultReport;
use crate::ids::{ObjectId, PropIndex};

#[derive(Default)]
pub(crate) struct DelayedErrors {
    next: Cell<u64>,
    /// The creations running now, the innermost last.
    open: RefCell<Vec<u64>>,
    /// Where warnings go instead of the log while a held binding runs.
    capture: RefCell<Option<Vec<Said>>>,
    held: RefCell<Vec<Held>>,
    /// The last [`BindingLayer`] handed out.
    layers: Cell<u64>,
    /// What runs once no creation is running.
    after: RefCell<Vec<AfterCreation>>,
    /// What runs once the creation it names is complete and what it held
    /// is told ([`Engine::after_creation_told`]).
    told: RefCell<Vec<(u64, AfterTold)>>,
    /// What runs once all objects of a creation are complete, for each
    /// creation that is completing its objects now, the innermost last
    /// ([`Engine::once_completed`]).
    completing: RefCell<Vec<Vec<AfterCreation>>>,
}

pub(crate) type AfterCreation = Box<dyn FnOnce(&Engine)>;
type AfterTold = Box<dyn FnOnce(&Engine, &[FaultReport])>;

struct Held {
    creation: u64,
    obj: ObjectId,
    prop: PropIndex,
    layer: BindingLayer,
    said: Vec<Said>,
}

/// What a held binding run said: a warning, or an exception it threw,
/// with the warning that names it.
enum Said {
    Warning(String),
    Fault(String, Box<FaultReport>),
}

/// Which binding of a property holds what it says: the property's own,
/// or one a native type lays over it (a state's), each its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BindingLayer(u64);

impl BindingLayer {
    /// The property's own binding.
    pub const OWN: BindingLayer = BindingLayer(0);
}

/// Puts the outer capture back, also when the binding unwinds.
struct Capture<'a> {
    cell: &'a RefCell<Option<Vec<Said>>>,
    outer: Option<Option<Vec<Said>>>,
}

impl Capture<'_> {
    fn end(mut self) -> Vec<Said> {
        let outer = self.outer.take().flatten();
        self.cell.replace(outer).unwrap_or_default()
    }
}

impl Drop for Capture<'_> {
    fn drop(&mut self) {
        if let Some(outer) = self.outer.take() {
            self.cell.replace(outer);
        }
    }
}

/// A creation completes its objects as long as this is there, also when one
/// of them unwinds.
pub(crate) struct Completing<'a> {
    engine: &'a Engine,
    /// How many creations were completing their objects around it.
    around: usize,
}

impl Completing<'_> {
    /// They are complete, or the slice ends: what waits for them.
    pub(crate) fn end(self) -> Vec<AfterCreation> {
        self.leave()
    }

    fn leave(&self) -> Vec<AfterCreation> {
        let mut completing = self.engine.inner.delayed.completing.borrow_mut();
        completing.truncate(self.around + 1);
        if completing.len() > self.around {
            completing.pop().unwrap_or_default()
        } else {
            Vec::new()
        }
    }
}

impl Drop for Completing<'_> {
    fn drop(&mut self) {
        // What an unwinding creation leaves waiting is for objects that go.
        drop(self.leave());
    }
}

/// A creation whose bindings' warnings are held (see the module).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CreationErrors(u64);

impl Engine {
    /// Starts a creation; [`Engine::close_creation`] ends it.
    pub(crate) fn open_creation(&self) -> CreationErrors {
        let d = &self.inner.delayed;
        let id = d.next.get() + 1;
        d.next.set(id);
        d.open.borrow_mut().push(id);
        CreationErrors(id)
    }

    /// A creation in slices carries on in this one.
    pub(crate) fn resume_creation(&self, c: CreationErrors) {
        self.inner.delayed.open.borrow_mut().push(c.0);
    }

    /// The slice of a creation in slices ends; what it holds stays held.
    pub(crate) fn pause_creation(&self, c: CreationErrors) {
        self.leave_creation(c);
        self.run_after_creation();
    }

    fn leave_creation(&self, c: CreationErrors) {
        let mut open = self.inner.delayed.open.borrow_mut();
        if let Some(i) = open.iter().rposition(|&o| o == c.0) {
            open.remove(i);
        }
    }

    /// Runs `f` once no creation is running: at once when none is, else
    /// when the outermost one is complete or its slice ends. For what
    /// each object made would set off again for every object made before
    /// it, so that a creation of many costs one run, not one per object.
    pub fn after_creation(&self, f: impl FnOnce(&Engine) + 'static) {
        if self.inner.delayed.open.borrow().is_empty() {
            f(self);
        } else {
            self.inner.delayed.after.borrow_mut().push(Box::new(f));
        }
    }

    /// Runs `f` once every object of the creation that is completing its
    /// objects now is complete, before any `Component.onCompleted` of it
    /// runs: at once when none is. For a native type's completion hook
    /// that has to tell what was made with its object from what comes
    /// later.
    pub fn once_completed(&self, f: impl FnOnce(&Engine) + 'static) {
        let mut completing = self.inner.delayed.completing.borrow_mut();
        match completing.last_mut() {
            Some(waiting) => waiting.push(Box::new(f)),
            None => {
                drop(completing);
                f(self);
            }
        }
    }

    /// A creation starts completing its objects, or goes on with it;
    /// `waiting` is what [`Completing::end`] gave at the end of its last
    /// slice.
    pub(crate) fn completing(&self, waiting: Vec<AfterCreation>) -> Completing<'_> {
        let mut completing = self.inner.delayed.completing.borrow_mut();
        let around = completing.len();
        completing.push(waiting);
        Completing {
            engine: self,
            around,
        }
    }

    fn run_after_creation(&self) {
        let d = &self.inner.delayed;
        // What runs may make objects in creations of its own, and those
        // may put off more.
        while d.open.borrow().is_empty() {
            let due = core::mem::take(&mut *d.after.borrow_mut());
            if due.is_empty() {
                break;
            }
            for f in due {
                f(self);
            }
        }
    }

    /// Runs `f` once what the creations running now hold is logged or
    /// filed as a fault, with the faults that were held, however many:
    /// at once, with none, when no creation is running, else when the
    /// outermost one is complete. Unlike
    /// [`Engine::after_creation`], the end of a slice is not enough, as a
    /// slice ends with its bindings' faults still held. For what judges a
    /// tree by its faults, as a loader that falls back does: a binding
    /// that throws while the tree is made may recover before the creation
    /// around it is complete. A fault filed at once, as a handler's
    /// exception is, is not among them: it was told when it was raised.
    pub fn after_creation_told(&self, f: impl FnOnce(&Engine, &[FaultReport]) + 'static) {
        let outermost = self.inner.delayed.open.borrow().first().copied();
        match outermost {
            None => f(self, &[]),
            Some(c) => self.inner.delayed.told.borrow_mut().push((c, Box::new(f))),
        }
    }

    /// The creation is complete: what its bindings still say is logged,
    /// or held by the creation around it.
    pub(crate) fn close_creation(&self, c: CreationErrors) {
        self.leave_creation(c);
        let d = &self.inner.delayed;
        let outer = d.open.borrow().last().copied();
        let said: Vec<Said> = {
            let mut held = d.held.borrow_mut();
            if let Some(outer) = outer {
                for h in held.iter_mut().filter(|h| h.creation == c.0) {
                    h.creation = outer;
                }
                // A creation in slices resumed inside another one hands
                // on what waits for it with what it holds.
                for (w, _) in d.told.borrow_mut().iter_mut().filter(|(w, _)| *w == c.0) {
                    *w = outer;
                }
                return;
            }
            let (mine, rest) = core::mem::take(&mut *held)
                .into_iter()
                .partition::<Vec<_>, _>(|h| h.creation == c.0);
            *held = rest;
            mine.into_iter().flat_map(|h| h.said).collect()
        };
        let ((), told) = self.noting_faults(|| {
            for said in said {
                match said {
                    Said::Warning(msg) => self.warn(msg),
                    Said::Fault(msg, report) => {
                        self.warn(msg);
                        self.file_fault(*report);
                    }
                }
            }
        });
        let due: Vec<AfterTold> = {
            let mut told = d.told.borrow_mut();
            let (due, rest) = core::mem::take(&mut *told)
                .into_iter()
                .partition::<Vec<_>, _>(|(w, _)| *w == c.0);
            *told = rest;
            due.into_iter().map(|(_, f)| f).collect()
        };
        for f in due {
            f(self, &told);
        }
        self.run_after_creation();
    }

    /// Runs the binding on `prop` of `obj`, holding what it says while a
    /// creation is running or an earlier run of it is still held.
    pub(crate) fn run_binding<R>(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        f: impl FnOnce() -> R,
    ) -> R {
        self.run_layer_binding(obj, prop, BindingLayer::OWN, f)
    }

    /// A layer of its own for a binding a native type lays over a property.
    pub fn new_binding_layer(&self) -> BindingLayer {
        let d = &self.inner.delayed;
        d.layers.set(d.layers.get() + 1);
        BindingLayer(d.layers.get())
    }

    /// [`Engine::run_binding`] for a binding a native type keeps itself,
    /// which warns with [`Engine::warn`].
    pub fn run_layer_binding<R>(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        layer: BindingLayer,
        f: impl FnOnce() -> R,
    ) -> R {
        let d = &self.inner.delayed;
        let earlier = d
            .held
            .borrow()
            .iter()
            .find(|h| h.obj == obj && h.prop == prop && h.layer == layer)
            .map(|h| h.creation);
        let Some(creation) = earlier.or_else(|| d.open.borrow().last().copied()) else {
            return f();
        };
        let guard = Capture {
            cell: &d.capture,
            outer: Some(d.capture.replace(Some(Vec::new()))),
        };
        let out = f();
        let said = guard.end();
        let mut held = d.held.borrow_mut();
        held.retain(|h| h.obj != obj || h.prop != prop || h.layer != layer);
        if !said.is_empty() {
            held.push(Held {
                creation,
                obj,
                prop,
                layer,
                said,
            });
        }
        out
    }

    /// Whether the binding `layer` of `prop` of `obj` said something that
    /// is held still. Its next run replaces that
    /// ([`Engine::run_layer_binding`]), so one that says a thing only once
    /// says it again while this is so.
    pub fn holds_binding_warnings(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        layer: BindingLayer,
    ) -> bool {
        let held = self.inner.delayed.held.borrow();
        held.iter()
            .any(|h| h.obj == obj && h.prop == prop && h.layer == layer)
    }

    /// The binding `layer` of `prop` of `obj` is gone for good (a state
    /// that does not give the own one back took its place, or was left):
    /// what it holds is not logged.
    pub fn forget_held_warnings(&self, obj: ObjectId, prop: PropIndex, layer: BindingLayer) {
        self.inner
            .delayed
            .held
            .borrow_mut()
            .retain(|h| h.obj != obj || h.prop != prop || h.layer != layer);
    }

    /// A script wrote `prop` of `obj`, which takes away its own binding
    /// unless something is laid over it: what that binding holds is not
    /// logged.
    pub(crate) fn binding_written_over(&self, obj: ObjectId, prop: PropIndex) {
        if self.inner.delayed.held.borrow().is_empty() {
            return;
        }
        let overridden = self
            .inner
            .store
            .borrow()
            .objects
            .get(obj)
            .and_then(|h| h.node(prop))
            .is_some_and(|n| self.inner.graph.override_count(n) > 0);
        if !overridden {
            self.forget_held_warnings(obj, prop, BindingLayer::OWN);
        }
    }

    /// What the property says of the value its binding on `obj`'s `prop`
    /// gave, after the run: held with what the run said while that is.
    pub(crate) fn warn_of_binding(&self, obj: ObjectId, prop: PropIndex, msg: String) {
        let d = &self.inner.delayed;
        let mut held = d.held.borrow_mut();
        let own = |h: &&mut Held| h.obj == obj && h.prop == prop && h.layer == BindingLayer::OWN;
        if let Some(h) = held.iter_mut().find(own) {
            h.said.push(Said::Warning(msg));
            return;
        }
        if let Some(&creation) = d.open.borrow().last() {
            held.push(Held {
                creation,
                obj,
                prop,
                layer: BindingLayer::OWN,
                said: vec![Said::Warning(msg)],
            });
            return;
        }
        drop(held);
        self.warn(msg);
    }

    /// Takes a warning that a held binding run says; false otherwise.
    pub(crate) fn hold_warning(&self, msg: &str) -> bool {
        match self.inner.delayed.capture.borrow_mut().as_mut() {
            Some(said) => {
                said.push(Said::Warning(msg.to_owned()));
                true
            }
            None => false,
        }
    }

    /// Takes an exception a held binding run throws, with the warning
    /// that names it; gives them back otherwise.
    pub(crate) fn hold_fault(
        &self,
        msg: String,
        report: FaultReport,
    ) -> Option<(String, FaultReport)> {
        match self.inner.delayed.capture.borrow_mut().as_mut() {
            Some(said) => {
                said.push(Said::Fault(msg, Box::new(report)));
                None
            }
            None => Some((msg, report)),
        }
    }
}
