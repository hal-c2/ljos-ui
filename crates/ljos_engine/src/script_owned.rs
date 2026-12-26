//! Objects that belong to the script holding them (ARCHITECTURE.md §9:
//! "a JS-owned object is destroyed by its finaliser").
//!
//! Such an object has no owner in the object tree. Its wrapper is not
//! kept by the engine, so the JS collector frees it when no script holds
//! it any more, and the object goes with it.
//!
//! A script can also put the object in a property (`property var
//! incubator`). There it is an id, which keeps no wrapper alive, so the
//! engine holds the wrapper for the property: [`Engine::for_slot`] says
//! when one is written, and the properties are looked through now and
//! then for the ones that have let go since. Looking through them is the
//! price of not counting every write to every property; it is paid only
//! by an application that has such objects, and only when it stores or
//! drops one.
//!
//! Whether one goes is asked when the turn ends, not when a script lets go
//! of it: more than one handler may be given the same object, and the next
//! may keep what the one before only read.

#[cfg(feature = "js")]
use crate::collections::{HashMap, HashSet};
use core::cell::Cell;
#[cfg(feature = "js")]
use core::cell::RefCell;

#[cfg(feature = "js")]
use ljos_js::JsRef;
use ljos_runtime::Fault;

use crate::engine::Engine;
use crate::fault::FaultReport;
use crate::ids::ObjectId;
#[cfg(feature = "js")]
use crate::js::{obj_to_u64, u64_to_obj};
#[cfg(feature = "js")]
use crate::object::ObjectFlags;
#[cfg(feature = "js")]
use crate::records::Records;
#[cfg(feature = "js")]
use crate::value::Value;

#[cfg(feature = "js")]
/// How many objects properties hold before the properties are first
/// looked through for those that let go.
const FIRST_REVIEW: usize = 16;

#[cfg(feature = "js")]
#[derive(Default)]
struct ScriptOwned {
    /// The script-owned objects a property holds, each with its wrapper:
    /// the object is the same object to scripts for as long.
    held: RefCell<HashMap<ObjectId, JsRef>>,
    /// `held` is looked through when it has grown to this.
    review_at: Cell<usize>,
}

impl Engine {
    #[cfg(feature = "js")]
    /// Gives `obj` to the scripts: it lives as long as one holds it or a
    /// property does. Only before `obj` first crosses to JS; false, and
    /// nothing changes, after that or without a JS host.
    pub fn give_to_script(&self, obj: ObjectId) -> bool {
        let Ok(js) = self.js() else { return false };
        if !js.host.give_to_script(obj_to_u64(obj)) {
            return false;
        }
        let mut store = self.inner.store.borrow_mut();
        let Some(h) = store.objects.get_mut(obj) else {
            return false;
        };
        h.flags |= ObjectFlags::JS_OWNED;
        true
    }

    #[cfg(feature = "js")]
    /// `obj`, given to the scripts by [`Engine::give_to_script`], was
    /// handed to them (a signal's argument): it lives on while a script
    /// keeps it, as a value a handler is given does, and goes at the end
    /// of the turn when none took it up, since then none ever will. One
    /// put in the `data` of an object meanwhile is that object's own
    /// ([`Engine::adopt`]), and goes with it.
    pub fn leave_to_scripts(&self, obj: ObjectId) {
        let held = self.is_script_owned(obj)
            && self
                .js()
                .is_ok_and(|js| js.host.script_holds(obj_to_u64(obj)));
        if held {
            return;
        }
        if self.is_script_owned(obj) {
            self.inner.turns.let_go.borrow_mut().push(obj);
            // Outside a turn, one has to come to settle it.
            self.wake_host();
        } else if self.owner(obj).is_none() {
            self.destroy_at_turn_end(obj);
        }
    }

    #[cfg(feature = "js")]
    fn is_script_owned(&self, obj: ObjectId) -> bool {
        self.flags(obj).is_some_and(|f| {
            f.contains(ObjectFlags::JS_OWNED) && !f.contains(ObjectFlags::PENDING_DELETE)
        })
    }

    #[cfg(feature = "js")]
    /// `obj` is about to be the value of a property: a script-owned
    /// object is held for it from now on.
    pub(crate) fn held_by_property(&self, obj: ObjectId) {
        if !self.is_script_owned(obj) {
            return;
        }
        let owned = self.extension::<ScriptOwned>();
        if owned.held.borrow().contains_key(&obj) {
            return;
        }
        let n = owned.held.borrow().len();
        if n >= owned.review_at.get().max(FIRST_REVIEW) {
            self.review_held(&owned);
            // Twice what is left, so a property that is given one object
            // after another costs a look only now and then.
            let left = owned.held.borrow().len();
            owned.review_at.set((left * 2).max(FIRST_REVIEW));
        }
        self.hold(&owned, obj);
    }

    #[cfg(feature = "js")]
    fn hold(&self, owned: &ScriptOwned, obj: ObjectId) {
        let face = self.run_js("hold", |s| {
            Ok(s.keep(s.wrapper(obj_to_u64(obj))?.into_value()))
        });
        if let Some(face) = face {
            owned.held.borrow_mut().insert(obj, face);
        }
    }

    #[cfg(feature = "js")]
    /// Lets go of the held objects no property holds any more. Their
    /// wrappers go at the next collection, unless a script holds them.
    /// Whether it let go of any.
    fn review_held(&self, owned: &ScriptOwned) -> bool {
        let ids: HashSet<ObjectId> = owned.held.borrow().keys().copied().collect();
        if ids.is_empty() {
            return false;
        }
        let still = self.held_in_properties(&ids);
        // Dropped outside the borrow: a reference let go may be the last.
        let dropped: Vec<JsRef> = {
            let mut held = owned.held.borrow_mut();
            let gone: Vec<ObjectId> = held
                .keys()
                .filter(|o| !still.contains(o))
                .copied()
                .collect();
            gone.iter().filter_map(|o| held.remove(o)).collect()
        };
        let any = !dropped.is_empty();
        drop(dropped);
        any
    }

    #[cfg(feature = "js")]
    /// The wrappers of `released` were freed: destroys those that nothing
    /// holds any more, once the turn is over. One handler that is done
    /// with a value says nothing of the next one that hears the same
    /// signal, which may keep it or put it in the `data` of an object.
    pub(crate) fn scripts_let_go(&self, released: &[u64]) {
        let gone = released.iter().map(|o| u64_to_obj(*o));
        if self.in_turn() {
            let gone = gone.filter(|o| self.is_script_owned(*o));
            self.inner.turns.let_go.borrow_mut().extend(gone);
        } else {
            self.destroy_unheld(gone);
        }
    }

    #[cfg(feature = "js")]
    /// Settles what the scripts let go of in the turn that ends now.
    pub(crate) fn settle_let_go(&self) {
        loop {
            // Taken first: to hold one may free wrappers of others.
            let gone = core::mem::take(&mut *self.inner.turns.let_go.borrow_mut());
            if gone.is_empty() {
                return;
            }
            self.destroy_unheld(gone.into_iter());
        }
    }

    #[cfg(feature = "js")]
    /// Destroys those of `gone` that are the scripts' still, and that no
    /// script and no property holds.
    fn destroy_unheld(&self, gone: impl Iterator<Item = ObjectId>) {
        let Ok(js) = self.js() else { return };
        let candidates: HashSet<ObjectId> = gone
            .filter(|o| self.is_script_owned(*o))
            // A script took it up again: its new wrapper will be heard of.
            .filter(|o| !js.host.script_holds(obj_to_u64(*o)))
            .collect();
        if candidates.is_empty() {
            return;
        }
        // A property can hold one without `held_by_property` having
        // heard of it (inside a list): that one stays.
        let held = self.held_in_properties(&candidates);
        let owned = self.extension::<ScriptOwned>();
        for o in candidates {
            if held.contains(&o) {
                self.hold(&owned, o);
            } else {
                self.destroy(o);
            }
        }
    }

    #[cfg(feature = "js")]
    /// Which of `of` a QML-declared property of a living object holds.
    fn held_in_properties(&self, of: &HashSet<ObjectId>) -> HashSet<ObjectId> {
        fn note(v: &Value, of: &HashSet<ObjectId>, held: &mut HashSet<ObjectId>) {
            match v {
                Value::Object(o) if of.contains(o) => {
                    held.insert(*o);
                }
                Value::List(items) => {
                    for v in items.iter() {
                        note(v, of, held);
                    }
                }
                _ => {}
            }
        }
        let store = self.inner.store.borrow();
        let mut held = HashSet::new();
        for h in store.objects.values() {
            if h.flags.contains(ObjectFlags::PENDING_DELETE) {
                continue;
            }
            for v in h.dynamic.iter() {
                note(v, of, &mut held);
            }
        }
        held.retain(|o| store.objects.contains_key(*o));
        held
    }

    #[cfg(feature = "js")]
    /// Runs the JS collector now, lets go of the script objects of records
    /// nobody holds any more and destroys the script-owned objects no
    /// script and no property holds any more. For memory pressure and for
    /// tests; false inside a script or before any script ran.
    pub fn collect_garbage(&self) -> bool {
        if !self.js_started() {
            return false;
        }
        let Ok(js) = self.js() else { return false };
        let owned = self.extension::<ScriptOwned>();
        // A fault the review or the flush files (a wrapper rebuilt on a
        // full heap) came during this collection, not before it: it stays
        // owed one.
        let covered = self.faults_reported();
        self.review_held(&owned);
        self.extension::<Records>().sweep();
        // What Rust let go of since the last script ran is still held
        // until this.
        js.host.flush_released();
        if !js.host.collect_now() {
            return false;
        }
        self.collected(covered);
        true
    }

    #[cfg(feature = "js")]
    /// A collection ran: it covers every time the heap ran out before it,
    /// for each gate on [`HeapRanOut`], and the faults reported by
    /// `covered`, taken before its review. Every path that collects comes
    /// through [`Engine::collect_garbage`] or
    /// [`Engine::collect_for_full_heap`], so it is called there only.
    fn collected(&self, covered: u64) {
        let full = self.extension::<HeapRanOut>();
        full.collected_through.set(full.times.get());
        full.collected_after.set(covered);
        full.collections.set(full.collections.get() + 1);
    }

    #[cfg(feature = "js")]
    /// For the fault numbered `seq` ([`crate::FaultReport::seq`]), that
    /// the script heap ran out: collects, as [`Engine::collect_garbage`]
    /// does, unless a collection already came after it. Faults that come
    /// together share one collection: one the Engine ran after they were
    /// reported, or one the JS host ran after the last run that ran out,
    /// when nothing was let go of since (held objects no property holds
    /// any more, values Rust dropped, runs that changed a count) and the
    /// heap does not look like it holds garbage
    /// ([`ljos_js::JsHost::may_hold_garbage`]). That look alone never
    /// skips it: what a run let go of before it ran out need not show.
    /// Whether it collected.
    pub fn collect_for_full_heap(&self, seq: u64) -> bool {
        if !self.js_started() {
            return false;
        }
        let full = self.extension::<HeapRanOut>();
        if seq <= full.collected_after.get() {
            return false;
        }
        let Ok(js) = self.js() else { return false };
        if js.host.in_run() {
            return false;
        }
        let owned = self.extension::<ScriptOwned>();
        let covered = self.faults_reported();
        let let_go = self.review_held(&owned);
        // Before the flush, which frees what it lets go of and so has
        // `may_hold_garbage` see it.
        self.extension::<Records>().sweep();
        js.host.flush_released();
        if js.host.collected_since_ran_out() && !let_go && !js.host.may_hold_garbage() {
            full.collected_after.set(covered);
            return false;
        }
        if !js.host.collect_now() {
            return false;
        }
        self.collected(covered);
        true
    }

    /// The script heap had no room for what a run allocated: the next
    /// [`Engine::collect_garbage_for_full_heap`] collects.
    pub(crate) fn note_heap_ran_out(&self) {
        let full = self.extension::<HeapRanOut>();
        full.times.set(full.times.get() + 1);
    }

    /// [`Engine::collect_garbage`] for what ran out of script heap, unless
    /// a collection since the heap last ran out already ran. Items that
    /// run out together, a column of boundaries on one full heap, recover
    /// through one collection rather than a full pause each. True when it
    /// collected.
    pub fn collect_garbage_for_full_heap(&self) -> bool {
        let full = self.extension::<HeapRanOut>();
        full.times.get() > full.collected_through.get() && self.collect_garbage()
    }

    /// [`Engine::collect_garbage_for_full_heap`] for one fault: collects
    /// unless a collection already came after `report`, even if the heap
    /// ran out again since. What ran out since is reported too, and its
    /// own report collects; gating on the count instead would have a
    /// column of items that reload at once, each running out again,
    /// collect once per item. False for a fault that is not a full heap.
    pub fn collect_garbage_for_fault(&self, report: &FaultReport) -> bool {
        matches!(report.fault, Fault::JsOutOfMemory) && self.collect_for_full_heap(report.seq)
    }

    /// Where collections are now, for what ran out of script heap and
    /// tries again later: [`Engine::collect_garbage_unless_since`] with it
    /// collects unless one ran in between. Taken when the retry is set, so
    /// retries set together share the first one's collection, and a retry
    /// that ran out again after it sets a new mark, which collects again.
    pub(crate) fn full_heap_mark(&self) -> u64 {
        self.extension::<HeapRanOut>().collections.get()
    }

    /// [`Engine::collect_garbage`] unless a collection ran since `mark`,
    /// from [`Engine::full_heap_mark`]. True when it collected.
    pub(crate) fn collect_garbage_unless_since(&self, mark: u64) -> bool {
        self.extension::<HeapRanOut>().collections.get() == mark && self.collect_garbage()
    }
}

/// How many times the script heap ran out, and how many of those the last
/// collection came after; how many faults had been reported before its
/// review; and how many collections there have been.
#[derive(Default)]
struct HeapRanOut {
    times: Cell<u64>,
    collected_through: Cell<u64>,
    collected_after: Cell<u64>,
    collections: Cell<u64>,
}

/// What the script engine holds, as [`Engine::script_memory`] tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptMemory {
    /// Bytes allocated for scripts.
    pub bytes: usize,
    /// Script objects alive, functions included.
    pub objects: usize,
    /// Full collections run since the script engine started.
    pub collections: u64,
}

impl Engine {
    /// [`Engine::collect_garbage`] if the scripts allocated enough since
    /// the collector last ran, for a host about to rest. False inside a
    /// script, before any ran, and when the heap did not grow. It covers
    /// what ran out of heap before it, as any collection does.
    pub fn collect_if_idle(&self) -> bool {
        self.wants_idle_collect() && self.collect_garbage()
    }

    #[cfg(feature = "js")]
    /// Whether [`Engine::collect_if_idle`] would collect now; a host that
    /// is about to rest asks this to decide whether to wake for it.
    pub fn wants_idle_collect(&self) -> bool {
        self.js_started() && self.js().is_ok_and(|js| js.host.wants_idle_collect())
    }

    #[cfg(feature = "js")]
    /// What the script engine holds now, for a tool that watches memory;
    /// None before any script ran and while one runs.
    pub fn script_memory(&self) -> Option<ScriptMemory> {
        if !self.js_started() {
            return None;
        }
        let host = &self.js().ok()?.host;
        let stats = host.memory_stats()?;
        Some(ScriptMemory {
            bytes: stats.malloc_size,
            objects: stats.object_count,
            collections: host.collections(),
        })
    }

    #[cfg(feature = "js")]
    /// The script work done so far, in the interpreter's polls (one per
    /// about 10k jumps and calls): the same on every run of the same scripts, so
    /// two readings measure the work between them on any clock. Zero
    /// before a script ran.
    pub fn script_work(&self) -> u64 {
        if !self.js_started() {
            return 0;
        }
        self.js().map_or(0, |js| js.host.work())
    }

    #[cfg(feature = "js")]
    /// The most the script heap may hold, if it is capped.
    pub fn script_memory_limit(&self) -> Option<usize> {
        if !self.js_started() {
            return None;
        }
        self.js().ok()?.host.memory_limit()
    }
}

/// Without the JS engine there are no scripts to give objects to, no
/// script heap to collect and nothing in one to tell of.
#[cfg(not(feature = "js"))]
impl Engine {
    /// False: without the JS engine there is no script to give `obj` to.
    pub fn give_to_script(&self, _obj: ObjectId) -> bool {
        false
    }

    /// No script holds `obj`, so it goes at the end of the turn, as one
    /// none took up does, unless an object has adopted it.
    pub fn leave_to_scripts(&self, obj: ObjectId) {
        if self.owner(obj).is_none() {
            self.destroy_at_turn_end(obj);
        }
    }

    /// No object belongs to a script, so a property holds it as any other.
    pub(crate) fn held_by_property(&self, _obj: ObjectId) {}

    /// False: there is no script heap to collect.
    pub fn collect_garbage(&self) -> bool {
        false
    }

    /// False: there is no script heap to collect.
    pub fn collect_for_full_heap(&self, _seq: u64) -> bool {
        false
    }

    /// False: there is no script heap to collect.
    pub fn wants_idle_collect(&self) -> bool {
        false
    }

    /// None: there is no script engine to hold anything.
    pub fn script_memory(&self) -> Option<ScriptMemory> {
        None
    }

    /// Zero: no script runs.
    pub fn script_work(&self) -> u64 {
        0
    }

    /// None: there is no script heap to cap.
    pub fn script_memory_limit(&self) -> Option<usize> {
        None
    }
}
