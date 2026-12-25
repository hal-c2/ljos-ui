//! Effects and untracked reads. The runtime's kernel is what tracks, so
//! both are functions of its, given as a face is bound (`web/face.js`):
//!
//! - `untrack(run)` calls `run` once, tracking nothing it reads.
//! - `effect(face, run, tell)` calls `run` while tracking, now and again
//!   when something it read changed, and `tell` after each run, where
//!   signals may be written. It returns what stops it, and stops by itself
//!   with `face`.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use js_sys::{Function, Reflect};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use super::store::{
    ENGINE, Engine, EngineError, ObjectId, face_of, tell_all, tracking, untracked, while_reading,
};

/// What [`Engine::effect_in`] returns, for [`Engine::stop_effect`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NodeId(u32);

struct Effect {
    owner: ObjectId,
    alive: Rc<Cell<bool>>,
    stop: Function,
    _run: Closure<dyn Fn()>,
    _tell: Closure<dyn Fn()>,
}

#[derive(Default)]
struct Effects {
    made: u32,
    running: BTreeMap<u32, Effect>,
}

struct Tools {
    untrack: Option<Function>,
    effect: Option<Function>,
}

thread_local! {
    static TOOLS: RefCell<Tools> = const {
        RefCell::new(Tools {
            untrack: None,
            effect: None,
        })
    };
    static EFFECTS: RefCell<Effects> = RefCell::default();
}

/// Every bind of a page gives the same ones, so the first that has them does.
pub(super) fn install(tools: &JsValue) {
    if !tools.is_object() || TOOLS.with_borrow(|t| t.effect.is_some()) {
        return;
    }
    let tool = |name| {
        let f = Reflect::get(tools, &JsValue::from_str(name)).ok()?;
        f.dyn_into().ok()
    };
    TOOLS.set(Tools {
        untrack: tool("untrack"),
        effect: tool("effect"),
    });
}

/// The struct's own go with it: its face may outlive it by a flush.
pub(super) fn free(owner: ObjectId) {
    let gone: Vec<u32> = EFFECTS.with_borrow(|e| {
        let theirs = e.running.iter().filter(|(_, e)| e.owner == owner);
        theirs.map(|(node, _)| *node).collect()
    });
    for node in gone {
        stop(NodeId(node));
    }
}

fn stop(node: NodeId) {
    let Some(effect) = EFFECTS.with_borrow_mut(|e| e.running.remove(&node.0)) else {
        return;
    };
    effect.alive.set(false);
    let _ = effect.stop.call0(&JsValue::NULL);
}

impl Engine {
    /// Runs `f` without tracking what it reads, as natively. With a runtime
    /// that gives no `untrack`, a type's own properties are not tracked and
    /// those of its base (`width`) still are.
    pub fn untrack<R>(&self, f: impl FnOnce() -> R) -> R {
        let Some(through) = TOOLS.with_borrow(|t| t.untrack.clone()) else {
            return untracked(f);
        };
        let mut f = Some(f);
        let mut out = None;
        {
            let mut run = || out = f.take().map(untracked);
            // Lent for the call: `through` runs it before it returns.
            let run = Closure::<dyn FnMut()>::borrow_mut_aborting(&mut run);
            let _ = through.call1(&JsValue::NULL, run.as_ref());
        }
        match (out, f) {
            (Some(out), _) => out,
            // It threw before it got to `f`.
            (None, Some(f)) => untracked(f),
            (None, None) => unreachable!("`f` ran and made `out`"),
        }
    }

    /// Runs `f` now, and again when something it read changed, until `obj`
    /// is gone or [`Engine::stop_effect`], as natively. In the page:
    ///
    /// - While `obj` is being made, the first run is once it is complete.
    /// - `f` reads; what it writes to an object's base (`implicitWidth`),
    ///   and who hears of what it writes to a type's own properties, waits
    ///   until it returns.
    /// - `obj` needs its face, so an effect in a constructor is an error. So
    ///   is one with a runtime that is too old to give effects.
    pub fn effect_in(
        &self,
        obj: ObjectId,
        f: impl FnMut(&Engine) + 'static,
    ) -> Result<NodeId, EngineError> {
        let face = face_of(obj).ok_or(EngineError::DeadObject(obj))?;
        let make = TOOLS
            .with_borrow(|t| t.effect.clone())
            .ok_or_else(|| EngineError::Invoke("this runtime has no effects".to_owned()))?;
        let alive = Rc::new(Cell::new(true));
        let f = RefCell::new(f);
        let runs = Rc::clone(&alive);
        let run = Closure::<dyn Fn()>::new(move || {
            // One a run of itself asks for is the kernel's to give later.
            if runs.get()
                && let Ok(mut f) = f.try_borrow_mut()
            {
                while_reading(|| tracking(|| f(&ENGINE)));
            }
        });
        let tell = Closure::<dyn Fn()>::new(tell_all);
        let stop = make
            .call3(&JsValue::NULL, &face, run.as_ref(), tell.as_ref())
            .and_then(|stop| stop.dyn_into::<Function>())
            .map_err(|_| EngineError::Invoke("the runtime made no effect".to_owned()))?;
        Ok(EFFECTS.with_borrow_mut(|e| {
            e.made += 1;
            let effect = Effect {
                owner: obj,
                alive,
                stop,
                _run: run,
                _tell: tell,
            };
            e.running.insert(e.made, effect);
            NodeId(e.made)
        }))
    }

    /// Stops an effect made by [`Engine::effect_in`]: it runs no more.
    pub fn stop_effect(&self, effect: NodeId) {
        stop(effect);
    }
}
