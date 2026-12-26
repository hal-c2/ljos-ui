//! Effects and untracked reads. The runtime's kernel is what tracks, so
//! both are functions of its, given as a face is bound (`web/face.js`):
//!
//! - `untrack(run)` calls `run` once, tracking nothing it reads.
//! - `effect(face, run, tell)` calls `run` while tracking, now and again
//!   when something it read changed, and `tell` after each run, where
//!   signals may be written. It returns what stops it, and stops by itself
//!   with `face`; once stopped it calls neither.
//!
//! What a run may do, when that is told and how long an effect lives is
//! `tells.rs`.

use std::cell::{Cell, OnceCell, RefCell};
use std::thread::LocalKey;

use js_sys::{Function, Reflect};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use crate::tells::Effects;

use super::store::{
    ENGINE, Engine, EngineError, ObjectId, face_of, tell_all, tracking, untracked, while_reading,
};

/// What [`Engine::effect_in`] returns, for [`Engine::stop_effect`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NodeId(u32);

/// One in the kernel. It may end in a call of its own `tell`: the glue frees
/// a closure as its last call returns.
struct Effect {
    stop: Function,
    _run: Closure<dyn Fn()>,
    _tell: Closure<dyn Fn()>,
}

impl Effect {
    fn end(self) {
        let _ = self.stop.call0(&JsValue::NULL);
    }
}

type Tool = OnceCell<Option<Function>>;

// Every type binds and frees, so what those two reach is in every module's
// wasm. They reach neither the effects nor the lookup of a tool: a module
// that makes no effect has none of it.
thread_local! {
    static TOOLS: OnceCell<JsValue> = const { OnceCell::new() };
    static UNTRACK: Tool = const { OnceCell::new() };
    static EFFECT: Tool = const { OnceCell::new() };
    static EFFECTS: Effects<ObjectId, Effect> = const { Effects::new() };
    /// What ends the effects of an object: something from the first effect on.
    static FREE: Cell<Option<fn(ObjectId)>> = const { Cell::new(None) };
}

/// Every bind of a page gives the same ones, so the first that has them does.
pub(super) fn install(tools: &JsValue) {
    TOOLS.with(|known| {
        if known.get().is_none() && tools.is_object() {
            let _ = known.set(tools.clone());
        }
    });
}

fn tool(known: &'static LocalKey<Tool>, name: &str) -> Option<Function> {
    let tools = TOOLS.with(|tools| tools.get().cloned())?;
    let find = || {
        let f = Reflect::get(&tools, &JsValue::from_str(name)).ok()?;
        f.dyn_into().ok()
    };
    known.with(|known| known.get_or_init(find).clone())
}

/// The struct's own go with it: its face may outlive it by a flush.
pub(super) fn free(owner: ObjectId) {
    if let Some(free) = FREE.get() {
        free(owner);
    }
}

fn free_effects(owner: ObjectId) {
    for effect in EFFECTS.with(|e| e.free(owner)) {
        effect.end();
    }
}

impl Engine {
    /// Runs `f` without tracking what it reads, as natively. With a runtime
    /// that gives no `untrack`, a type's own properties are not tracked and
    /// those of its base (`width`) still are.
    pub fn untrack<R>(&self, f: impl FnOnce() -> R) -> R {
        let Some(through) = tool(&UNTRACK, "untrack") else {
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
    /// - `f` reads; what it writes to an object's base (`implicitWidth`), a
    ///   repaint it asks for, and who hears of what it writes to a type's
    ///   own properties, wait until it returned.
    /// - `obj` needs its face, so an effect in a constructor is an error. So
    ///   is one with a runtime that is too old to give effects.
    pub fn effect_in(
        &self,
        obj: ObjectId,
        f: impl FnMut(&Engine) + 'static,
    ) -> Result<NodeId, EngineError> {
        let face = face_of(obj).ok_or(EngineError::DeadObject(obj))?;
        let make = tool(&EFFECT, "effect")
            .ok_or_else(|| EngineError::Invoke("this runtime has no effects".to_owned()))?;
        FREE.set(Some(free_effects));
        let (node, runs) = EFFECTS.with(|e| e.start(obj));
        let f = RefCell::new(f);
        let run = Closure::<dyn Fn()>::new(move || {
            runs.run(|| while_reading(|| tracking(|| (f.borrow_mut())(&ENGINE))));
        });
        let tell = Closure::<dyn Fn()>::new(move || {
            tell_all();
            if let Some(effect) = EFFECTS.with(|e| e.told(node)) {
                effect.end();
            }
        });
        let stop = make
            .call3(&JsValue::NULL, &face, run.as_ref(), tell.as_ref())
            .and_then(|stop| stop.dyn_into::<Function>())
            .map_err(|_| {
                EFFECTS.with(|e| e.stop(node));
                EngineError::Invoke("the runtime made no effect".to_owned())
            })?;
        let effect = Effect {
            stop,
            _run: run,
            _tell: tell,
        };
        if let Some(effect) = EFFECTS.with(|e| e.hold(node, effect)) {
            effect.end();
            return Err(EngineError::DeadObject(obj));
        }
        Ok(NodeId(node))
    }

    /// Stops an effect made by [`Engine::effect_in`]: it runs no more. What
    /// one that stops itself did in this run is still told.
    pub fn stop_effect(&self, effect: NodeId) {
        if let Some(effect) = EFFECTS.with(|e| e.stop(effect.0)) {
            effect.end();
        }
    }
}
