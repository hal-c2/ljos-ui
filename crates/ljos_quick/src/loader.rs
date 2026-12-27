//! `Loader`: makes one item from a `Component` or a file, and drops or
//! replaces it when `active`, `source` or `sourceComponent` change.
//!
//! A plain Loader makes its item on the spot. An `asynchronous` one hands
//! a [`ljos_engine::CreationJob`] to the engine ([`Engine::incubate`]); the scene's
//! incubation step runs it in slices, so a large component does not cost
//! a whole frame (ARCHITECTURE §6.3). While the job runs the half-made
//! root is already a child of the Loader, because `parent` must read
//! right inside it, but the scene leaves it out ([`shown_children`]).
//!
//! Sizes go the way Qt documents: a Loader that was given no size takes
//! its item's, and a Loader with a size of its own gives it to the item.
//!
//! An unloaded item is taken off the Loader at once and destroyed at the
//! next frame, since the handler that unloads it is often the item's own.
//!
//! A Loader is a UI boundary (ARCHITECTURE §3.4, §9.4): a fault below its
//! item (a panic in a native type, a JS run cut short) unloads the item
//! and leaves the Loader at `Loader.Error`, and the rest of the
//! application runs on. Loading again makes a new item from the source.
//! A JS run cut short, or a script heap that ran out, is not the item's
//! fault: what it did before may have finished the work, the data may have
//! changed, and the garbage a collection frees may make room. So after one
//! the Loader loads again by itself, and the log says so. It never gives
//! up for good, unlike Qt, which has neither limit (a script that never
//! returns hangs it, and running out of memory ends it). A fault soon after
//! the Loader loaded again ([`SECOND_CHANCE`]) makes it wait before the
//! next load, twice as long each time up to a minute ([`Backoff`]),
//! so an item that runs out each time costs one load in that long, and one
//! that ran out while something else filled the heap comes back when that
//! has let go. Told to load (a change of `active`, `source` or
//! `sourceComponent`), it loads at once.
//! That count is for a run that loading again could cut short again: one
//! while the item is made, or in the item's own code. A short handler of a
//! made item whose dispatch was cut short in other objects' code (a click
//! that sets off long work elsewhere) was set off by whatever ran the
//! handler, not by the loading, so the Loader loads again each time at
//! once. When the interrupted dispatch was not input someone gave (a press,
//! a key, a wheel: [`crate::input::filed_acting`]) but a timer's or other
//! work's, the item set the work off by itself: [`ELSEWHERE_STREAK`] such
//! interrupts in a row, each of an item the last one loaded again and soon
//! after it, make it wait as above before each load after that.
//! Before loading again for a full heap the Loader collects the garbage;
//! faults are delivered between runs, where it can.
//! An exception in a handler is not such a fault: Qt logs it and keeps
//! the item, and so does this. The work of making the item is charged to
//! the Loader as its owner.

use std::marker::PhantomData;
use std::rc::Rc;
use std::time::Duration;

use ljos_engine::backoff::{Backoff, SECOND_CHANCE, seconds, wait_for};
use ljos_engine::{
    Allocated, Atom, Boundary, BoundaryConfig, CreationHandle, Cx, Engine, EngineError,
    FaultReport, Initial, Interception, LjosObject, LjosType, LogLevel, MetaRef, Migrate, ObjectId,
    PropIndex, Request, Url, Value, WriteKind, ljos_impl,
};
use ljos_runtime::{Fault, Intensity, Lane, Restart, Time};

use crate::enums::loader_status;
use crate::item::{Item, is_a, is_item, size_follows_implicit, write_computed};
use crate::tree;

/// How many interrupts in a row of scripts an item set off elsewhere by
/// itself (a timer of its own, not input someone gave it) a Loader takes,
/// each within [`SECOND_CHANCE`] of the one before and of the item it
/// loaded again, before it waits between loads as [`Backoff`] does. An item
/// that sets the work off again each time it is made would chain them for
/// good, however long the cut-off scripts ran.
const ELSEWHERE_STREAK: u32 = 8;

/// `Loader` (QtQuick).
#[derive(Debug, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "Loader",
    extends = Item,
    enums = crate::enums::loader_enums,
    readonly_inherited(implicit_width, implicit_height)
)]
pub struct Loader {
    #[ljos(base)]
    pub item_base: Item,
    #[ljos(notify)]
    pub source: Url,
    #[ljos(notify, reset, object = "Component")]
    pub source_component: Option<ObjectId>,
    #[ljos(notify)]
    pub active: bool,
    #[ljos(notify)]
    pub asynchronous: bool,
    #[ljos(notify, readonly, change = crate::scene::restructured)]
    pub item: Option<ObjectId>,
    /// [`crate::enums::loader_status`].
    #[ljos(notify, readonly, enumeration = "Status", change = crate::scene::restructured)]
    pub status: i32,
    /// 0 while there is nothing to load or the item is being made, 1 once
    /// it is made or has failed.
    #[ljos(notify, readonly)]
    pub progress: f64,
    #[ljos(skip)]
    run: LoaderRun,
}

impl Default for Loader {
    fn default() -> Self {
        Self {
            item_base: Item::default(),
            source: Url::default(),
            source_component: None,
            active: true,
            asynchronous: false,
            item: None,
            status: loader_status::NULL,
            progress: 0.0,
            run: LoaderRun::default(),
        }
    }
}

/// What the item, or the job making it, was made from.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Origin {
    Url(Atom),
    Component(ObjectId),
}

/// The part of a loader that QML does not see: a field of each type that
/// [`Loads`].
#[derive(Debug, Default)]
pub struct LoaderRun {
    /// Nothing loads before the Loader is complete.
    completed: bool,
    origin: Option<Origin>,
    job: Option<CreationHandle>,
    /// The half-made root of the running job.
    incubating: Option<ObjectId>,
    /// The root of what is being made, at once or by the job, until it is
    /// the `item`. Not `incubating`, which is the first child to come.
    making: Option<ObjectId>,
    /// `setSource`'s property values and the source they belong to: they
    /// last until the source changes.
    props: Vec<(String, Value)>,
    props_for: Atom,
    /// How `props` are set: as `incubateObject` sets its own (qml6), told
    /// at the `setSource` call.
    props_how: Initial,
    /// Counts reloads, so a creation that comes back after another reload
    /// began knows its object is not wanted.
    generation: u64,
    /// The item whose `Component.onDestruction` is running.
    leaving: Option<ObjectId>,
    /// The `active` the Loader last followed, which a written one is
    /// followed before it is stored.
    active: Option<bool>,
    /// An item was emptied without telling while the next one is made: a
    /// failure tells the empty item, as no item replaces it.
    emptied_quietly: bool,
    /// When the Loader loads again after interrupted scripts or a full
    /// heap.
    backoff: Backoff,
    /// The load [`Backoff`] waits for, to be dropped when the Loader is
    /// told to load before it: its timer, when it is due, and how it is
    /// counted.
    waiting: Option<(ljos_runtime::TimerId, Time, Count)>,
    /// What stopped the script of the last fault [`Backoff`] counted.
    last_cut: Option<Cut>,
    /// When a script an item set off elsewhere by itself was last
    /// interrupted, how many were in a row, and the generation of the item
    /// that loaded again for it: an item any other load made starts anew.
    elsewhere: Option<(Time, u32, u64)>,
    /// [`Engine::faults_reported`] when the item was last made: a fault
    /// reported by then came from making it. `u64::MAX` while it is being
    /// published.
    made_through: u64,
}

impl LoaderRun {
    /// Takes out what is being made, which is not wanted any more.
    fn unwanted(&mut self) -> Unwanted {
        Unwanted {
            job: self.job.take(),
            half: self.incubating.take(),
            making: self.making.take(),
        }
    }
}

/// What a loader was making when it was told to make something else, or
/// nothing.
struct Unwanted {
    job: Option<CreationHandle>,
    half: Option<ObjectId>,
    making: Option<ObjectId>,
}

impl Unwanted {
    /// Whoever asks may be called by what is being made. As in Qt, nothing
    /// more of that is completed then; it goes once the creation has
    /// returned.
    fn call_off<K: Loads>(self, e: &Engine, me: ObjectId) {
        if let Some(job) = self.job {
            job.cancel();
            if job.is_stepping() {
                return;
            }
        } else if let Some(root) = self.making {
            e.call_off(root);
        }
        if let Some(half) = self.half {
            discard::<K>(e, me, half);
        }
    }
}

#[ljos_impl]
impl Loader {
    #[ljos(signal)]
    fn loaded();

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        let (e, me) = (cx.engine, cx.this);
        watch::<Loader>(cx)?;
        e.effect_in(me, move |e| {
            for horizontal in [true, false] {
                if let Err(err) = resize(e, me, horizontal) {
                    warn(e, format!("Loader: cannot size the item: {err}"));
                }
            }
        })?;
        start::<Loader>(cx);
        Ok(())
    }

    /// `setSource(source, properties)`: loads `source` and gives the new
    /// item `properties` before it completes. The values are used again
    /// when the Loader is switched off and on.
    #[ljos(invokable, name = "setSource")]
    fn set_source(cx: &Cx, source: Url, properties: Value) {
        set_source::<Loader>(cx, source, properties);
    }
}

/// A type that makes one object from a `Component` or a file as `Loader`
/// does, with its properties, its boundary and its loading again after a
/// fault: `Loader` itself, and a loader of another kind of object (a node
/// of a 3D scene). Its own `on_complete` calls [`watch`] then [`start`],
/// its `setSource` [`set_source`], and [`register_loader`] registers it.
/// It declares a `loaded()` signal.
pub trait Loads: LjosType {
    /// Its QML name, for what the log says.
    const NAME: &'static str;
    const SOURCE: PropIndex;
    const SOURCE_COMPONENT: PropIndex;
    const ACTIVE: PropIndex;
    const ASYNCHRONOUS: PropIndex;
    /// What it made, read only: written by the loader alone.
    const ITEM: PropIndex;
    /// [`crate::enums::loader_status`], read only.
    const STATUS: PropIndex;
    const PROGRESS: PropIndex;

    fn run(&mut self) -> &mut LoaderRun;
    fn run_ref(&self) -> &LoaderRun;
    /// Empties the `item` field without a change told, as
    /// `replace_quietly` empties its value.
    fn forget_item(&mut self);

    /// Takes `obj`, which `me` made, off `me` before it is destroyed.
    fn detach(e: &Engine, me: ObjectId, obj: ObjectId);

    /// What `me` does with the object it made before it is its item.
    fn adopt(_e: &Engine, _me: ObjectId, _obj: ObjectId) {}
}

impl Loads for Loader {
    const NAME: &'static str = "Loader";
    const SOURCE: PropIndex = Loader::SOURCE.index;
    const SOURCE_COMPONENT: PropIndex = Loader::SOURCE_COMPONENT.index;
    const ACTIVE: PropIndex = Loader::ACTIVE.index;
    const ASYNCHRONOUS: PropIndex = Loader::ASYNCHRONOUS.index;
    const ITEM: PropIndex = Loader::ITEM.index;
    const STATUS: PropIndex = Loader::STATUS.index;
    const PROGRESS: PropIndex = Loader::PROGRESS.index;

    fn run(&mut self) -> &mut LoaderRun {
        &mut self.run
    }

    fn run_ref(&self) -> &LoaderRun {
        &self.run
    }

    fn forget_item(&mut self) {
        self.item = None;
    }

    fn detach(e: &Engine, _me: ObjectId, obj: ObjectId) {
        if is_item(e, obj) {
            let _ = tree::set_parent_item(e, obj, None);
        }
    }

    fn adopt(e: &Engine, me: ObjectId, obj: ObjectId) {
        if !is_item(e, obj) {
            // Qt keeps a loaded non-visual object out of the lists.
            let _ = tree::forget_resource(e, me, obj);
        }
    }
}

/// Follows `K`'s `source`, `sourceComponent`, `active` and
/// `asynchronous`, from its `on_complete`.
pub fn watch<K: Loads>(cx: &Cx) -> Result<(), EngineError> {
    let (e, me) = (cx.engine, cx.this);
    e.watch(me, K::SOURCE, move |e, v| {
        let source = v.to_js_string();
        // A source and a component cannot both stand: the newer wins.
        if !source.is_empty() {
            set::<K>(e, me, K::SOURCE_COMPONENT, Value::Null);
        }
        with_run::<K, _>(e, me, |r| {
            if r.props_for != source {
                r.props.clear();
                r.props_for = Atom::default();
                r.props_how = Initial::Native;
            }
        });
        reload::<K>(e, me, false);
    })?;
    e.watch(me, K::SOURCE_COMPONENT, move |e, v| {
        if v.as_object().is_some() {
            set::<K>(e, me, K::SOURCE, Value::Url(Atom::default()));
        }
        reload::<K>(e, me, false);
    })?;
    // A written or bound `active` is loaded or unloaded before its
    // change is told (qml6); the watch sees what else reaches it.
    e.set_interceptor(
        me,
        K::ACTIVE,
        Some(Rc::new(move |e, v, how| {
            let on = v.to_boolean();
            match how {
                Interception::Write => {
                    turned::<K>(e, me, on);
                    // A handler run by turning it may have written a
                    // newer value; the outer write must not restore its
                    // stale one.
                    if with_run::<K, _>(e, me, |r| r.active).flatten() == Some(on) {
                        let _ = e.write_internal(me, K::ACTIVE, on.into(), WriteKind::Imperative);
                    }
                }
                // The binding stays; what it gave goes in once it has. An
                // item made or given back for it is part of its change, as
                // in Qt: a binding that reads `item` is a loop, which ends
                // here.
                Interception::Binding => e.after_binding(move |e| {
                    e.as_change_of(me, K::ACTIVE, || {
                        turned::<K>(e, me, on);
                        let _ = e.write_internal(me, K::ACTIVE, on.into(), WriteKind::Host);
                    });
                }),
            }
            true
        })),
    );
    e.watch(me, K::ACTIVE, move |e, v| {
        turned::<K>(e, me, v.to_boolean())
    })?;
    e.watch(me, K::ASYNCHRONOUS, move |e, v| {
        // As Qt documents: switching it off while loading finishes the
        // load at once.
        let loading = with_run::<K, _>(e, me, |r| r.job.is_some()) == Some(true);
        if loading && !v.to_boolean() {
            reload::<K>(e, me, true);
        }
    })?;
    Ok(())
}

/// Loads what `K` names, once it is complete: the end of its
/// `on_complete`.
pub fn start<K: Loads>(cx: &Cx) {
    let (e, me) = (cx.engine, cx.this);
    let active = e.untrack(|| e.read(me, K::ACTIVE).to_boolean());
    with_run::<K, _>(e, me, |r| {
        r.completed = true;
        r.active = Some(active);
    });
    reload::<K>(e, me, false);
}

/// `setSource(source, properties)` of `K`.
pub fn set_source<K: Loads>(cx: &Cx, source: Url, properties: Value) {
    let (e, me) = (cx.engine, cx.this);
    let props = e.js_initial_values(&properties);
    // What the item cannot take is the caller's error and the item is
    // made all the same (qml6), where a native caller's stops it.
    let how = Initial::incubated_here(e, &props);
    let url = source.0;
    with_run::<K, _>(e, me, |r| {
        r.props = props;
        r.props_for = url.clone();
        r.props_how = how;
    });
    let before = with_run::<K, _>(e, me, |r| r.generation);
    e.batch(|| {
        set::<K>(e, me, K::SOURCE_COMPONENT, Value::Null);
        set::<K>(e, me, K::SOURCE, Value::Url(url));
    });
    // A new source has loaded already, from its watch: loading it again
    // would make a second item, whose first stays alive until the next
    // frame and acts on its own. Qt reloads an unchanged source too.
    if with_run::<K, _>(e, me, |r| r.generation) == before {
        reload::<K>(e, me, true);
    }
}

fn with_run<K: Loads, R>(
    e: &Engine,
    me: ObjectId,
    f: impl FnOnce(&mut LoaderRun) -> R,
) -> Option<R> {
    e.with_mut(me, |l: &mut K| f(l.run())).ok()
}

fn warn(e: &Engine, message: String) {
    e.log(LogLevel::Warning, "qml", message);
}

/// Writes one of the Loader's own properties; a change runs its handlers
/// before this returns.
fn set<K: Loads>(e: &Engine, me: ObjectId, p: PropIndex, v: Value) {
    if e.is_alive(me)
        && let Err(err) = write_computed(e, me, p, v)
    {
        warn(e, format!("{}: {err}", K::NAME));
    }
}

/// The visual children the scene shows: all of them, except a Loader's
/// item, or one `Component.incubateObject` makes, while it is still being
/// made.
pub(crate) fn shown_children(e: &Engine, obj: ObjectId) -> Vec<ObjectId> {
    // A window shows the item its items are in, which is in no list.
    if let Some(root) = crate::window_root::window_root(e, obj) {
        return vec![root];
    }
    let mut kids = tree::child_items(e, obj);
    if is_a::<Loader>(e, obj)
        && let Ok(Some(hidden)) = e.with(obj, |l: &Loader| l.run.incubating)
    {
        kids.retain(|c| *c != hidden);
    }
    if e.has_half_made() {
        kids.retain(|c| !e.is_half_made(*c));
    }
    kids
}

/// Makes every Loader a boundary and a focus scope.
pub(crate) fn register(engine: &Engine) {
    register_loader::<Loader>(engine);
    // As in Qt, so that each loaded item's `focus` stays inside its own
    // Loader: two loaded items that both ask for focus keep it, and one
    // has active focus only while its Loader has focus.
    crate::focus::register_focus_scope(engine, MetaRef::Static(Loader::static_meta()));
}

/// Makes every `K` a boundary of what it loads, which carries what its
/// `setSource` call gave across a dev reload.
pub fn register_loader<K: Loads + Migrate<State = CarriedCall>>(engine: &Engine) {
    engine.register_boundary::<K>(Rc::new(LoaderBoundary::<K>(PhantomData)));
    // Only asked while a reload is tracked (`ljos run --watch`).
    engine.register_migrate::<K>();
}

/// What a `setSource` call gave the item, carried across a dev reload:
/// the Loader made from the new file makes its item as the call did. The
/// source itself is a value the reload carries on its own.
#[derive(Debug)]
pub struct CarriedCall {
    props: Vec<(String, Value)>,
    props_for: Atom,
    how: Initial,
}

impl Migrate for Loader {
    const VERSION: u32 = 1;
    type State = CarriedCall;

    fn snapshot(engine: &Engine, obj: ObjectId) -> Option<CarriedCall> {
        snapshot::<Loader>(engine, obj)
    }

    fn migrate(
        engine: &Engine,
        obj: ObjectId,
        _from: u32,
        state: CarriedCall,
    ) -> Result<(), String> {
        migrate::<Loader>(engine, obj, state)
    }
}

/// [`Migrate::snapshot`] of a `K`.
pub fn snapshot<K: Loads>(engine: &Engine, obj: ObjectId) -> Option<CarriedCall> {
    // Not for an error boundary's restart in a shipped app: what the
    // call gave may be what failed.
    if !engine.reload_tracking() {
        return None;
    }
    with_run::<K, _>(engine, obj, |r| {
        (!r.props.is_empty()).then(|| CarriedCall {
            props: r.props.clone(),
            props_for: r.props_for.clone(),
            how: r.props_how.clone(),
        })
    })
    .flatten()
}

/// [`Migrate::migrate`] of a `K`.
pub fn migrate<K: Loads>(engine: &Engine, obj: ObjectId, state: CarriedCall) -> Result<(), String> {
    // Translated now: the old tree's objects have counterparts only
    // until the reload is finished.
    let props = state
        .props
        .into_iter()
        .filter_map(|(name, v)| Some((name, engine.reload_translate(v)?)))
        .collect();
    let loaded = with_run::<K, _>(engine, obj, |r| {
        r.props = props;
        r.props_for = state.props_for;
        r.props_how = state.how;
        r.completed && r.origin == Some(Origin::Url(r.props_for.clone()))
    })
    .ok_or_else(|| format!("not a {}", K::NAME))?;
    // A Loader that names the file itself has loaded it without them by
    // now: a migrator runs once the remade tree is complete, so that
    // item, its handlers run, goes and is made again with them. For
    // one that loads in the background, `item` is null in between.
    if loaded {
        reload::<K>(engine, obj, true);
    }
    Ok(())
}

struct LoaderBoundary<K>(PhantomData<fn() -> K>);

impl<K: Loads> Boundary for LoaderBoundary<K> {
    fn config(&self, _: &Engine, _: ObjectId) -> BoundaryConfig {
        BoundaryConfig {
            // The supervisor restarts nothing: only an interrupted script
            // or a full heap has the Loader load again (`stop`), and it
            // counts those itself.
            restart: Restart::Temporary,
            // Nothing is restarted, so nothing is counted.
            intensity: Intensity::new(0, std::time::Duration::ZERO),
            // As in Qt, an exception is logged and the item stays.
            catch_exceptions: false,
        }
    }

    fn discards(&self, e: &Engine, me: ObjectId, child: ObjectId) -> bool {
        e.with(me, |l: &K| l.run_ref().making) == Ok(Some(child))
            || e.read(me, K::ITEM).as_object() == Some(child)
    }

    fn stop(&self, e: &Engine, me: ObjectId, report: &FaultReport) {
        let begun = with_run::<K, _>(e, me, |r| {
            // What a running job makes is not wanted any more.
            let made_in = r.generation;
            r.generation += 1;
            let unwanted = r.unwanted();
            let making = unwanted.job.is_some() || report.seq <= r.made_through;
            let again = if making || !report.stopped_outside(me) {
                Again::Counted
            } else if crate::input::filed_acting(e, report.seq) {
                Again::Acted
            } else {
                Again::Elsewhere { made_in }
            };
            (unwanted, again)
        });
        let Some((unwanted, again)) = begun else {
            return;
        };
        unwanted.call_off::<K>(e, me);
        let old = e.read(me, K::ITEM).as_object();
        set::<K>(e, me, K::ITEM, Value::Null);
        drop_old::<K>(e, me, old);
        set::<K>(e, me, K::STATUS, loader_status::ERROR.into());
        set::<K>(e, me, K::PROGRESS, 1.0.into());
        match report.fault {
            Fault::JsInterrupted { .. } => {
                load_again::<K>(e, me, report.at, again, Cut::Interrupted)
            }
            // The heap may have room once the garbage is collected; faults
            // are delivered between runs, where it can be. Loading again
            // could run out again, so it is counted as an interrupt made
            // while the item was made.
            Fault::JsOutOfMemory => {
                // Rows run out together: the first Loader told collects,
                // and the rest, whose faults came before it, load into
                // what it freed, even when a reload since ran out again.
                e.collect_garbage_for_fault(report);
                load_again::<K>(e, me, report.at, Again::Counted, Cut::OutOfMemory);
            }
            _ => {}
        }
    }

    fn start(&self, _: &Engine, _: ObjectId) -> Result<(), Fault> {
        // Never asked of a temporary child.
        Ok(())
    }

    fn failed(&self, e: &Engine, me: ObjectId) -> bool {
        e.untrack(|| e.read(me, K::STATUS).to_number()) == f64::from(loader_status::ERROR)
    }
}

/// Whether an interrupt counts toward a Loader's giving up on its item.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Again {
    /// Loading again could be cut short again: the run was the item's own
    /// code, or ran while the item was made.
    Counted,
    /// The item's handler set off other objects' code after it was made,
    /// the interrupt stopped that, and the dispatch was input someone
    /// gave: they set it off, and may well again.
    Acted,
    /// As [`Again::Acted`], for a dispatch no input was: the item set it
    /// off by itself. `made_in` is the generation of the item.
    Elsewhere { made_in: u64 },
}

/// What stopped a script a Loader loads again for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cut {
    /// The run was interrupted.
    Interrupted,
    /// The script heap had no room for what it allocated.
    OutOfMemory,
}

/// What the Loader notes when it loads again for a fault.
#[derive(Clone, Copy, Debug)]
enum Count {
    /// [`LoaderRun::backoff`].
    Backoff,
    /// [`LoaderRun::elsewhere`]: the `n`th interrupt in a row of work the item
    /// set off by itself.
    Elsewhere(u32),
    /// Nothing: someone's input set the work off.
    Acted,
}

/// After a script was stopped at `at`: loads again, now or after a wait.
/// The log has the fault already; this says what becomes of the item.
fn load_again<K: Loads>(e: &Engine, me: ObjectId, at: Time, again: Again, cut: Cut) {
    // A fault while it waits (in the Loader's own code: it holds no item)
    // is not another load's: the wait stands, for the generation the
    // fault moved on to.
    if let Some(Some((old, due, count))) = with_run::<K, _>(e, me, |r| r.waiting.take()) {
        e.cancel_call(old);
        wait_until::<K>(e, me, due, count);
        return;
    }
    let place = e.declared_at(me).unwrap_or_default();
    let name = K::NAME;
    let what = |cut| match cut {
        Cut::Interrupted => "a script was interrupted",
        Cut::OutOfMemory => "its item ran out of script memory",
    };
    let (wait, count, message) = if again == Again::Counted {
        let Some((wait, was)) =
            with_run::<K, _>(e, me, |r| (r.backoff.fault(at), r.last_cut.replace(cut)))
        else {
            return;
        };
        let message = if wait.is_zero() {
            format!("{place}{name}: {}, loading again", what(cut))
        } else {
            // The fault before it was another kind: not "again".
            let after = match was {
                Some(was) if was != cut => format!(" soon after {}", what(was)),
                _ => " again".to_owned(),
            };
            format!(
                "{place}{name}: {}{after}, so it stays at Loader.Error and loads again in {}",
                what(cut),
                seconds(wait)
            )
        };
        (wait, Count::Backoff, message)
    } else {
        let streak = with_run::<K, _>(e, me, |r| match (again, r.elsewhere) {
            (Again::Elsewhere { made_in }, Some((t, n, g)))
                if g == made_in && at.saturating_since(t) < SECOND_CHANCE =>
            {
                n + 1
            }
            (Again::Elsewhere { .. }, _) => 1,
            _ => 0,
        });
        let Some(n) = streak else { return };
        let count = if n == 0 {
            Count::Acted
        } else {
            Count::Elsewhere(n)
        };
        if n < ELSEWHERE_STREAK {
            let message = format!(
                "{place}{name}: a script its item set off in another object was interrupted, loading again"
            );
            (Duration::ZERO, count, message)
        } else {
            let wait = wait_for(n - ELSEWHERE_STREAK + 1);
            let message = format!(
                "{place}{name}: scripts its item set off in other objects were interrupted {n} times in a row, so it stays at Loader.Error and loads again in {}",
                seconds(wait)
            );
            (wait, count, message)
        }
    };
    warn(e, message);
    if wait.is_zero() {
        load_counted::<K>(e, me, at, count);
        return;
    }
    wait_until::<K>(e, me, at + wait, count);
}

/// Loads again at `due`, unless told to load before.
fn wait_until<K: Loads>(e: &Engine, me: ObjectId, due: Time, count: Count) {
    let Some(generation) = with_run::<K, _>(e, me, |r| r.generation) else {
        return;
    };
    let timer = e.call_at(due, move |e| {
        // Told to load, or gone, since: that load stands.
        if !is_current::<K>(e, me, generation) {
            return;
        }
        with_run::<K, _>(e, me, |r| r.waiting = None);
        load_counted::<K>(e, me, e.now(), count);
    });
    if let Some(Some((old, ..))) =
        with_run::<K, _>(e, me, |r| r.waiting.replace((timer, due, count)))
    {
        e.cancel_call(old);
    }
}

/// Loads again for a fault, noting it as `count` says. `at` dates an
/// Elsewhere streak; the backoff notes when the load is, which is later
/// than the fault when the fault was heard late.
fn load_counted<K: Loads>(e: &Engine, me: ObjectId, at: Time, count: Count) {
    let before = with_run::<K, _>(e, me, |r| {
        if let Count::Backoff = count {
            r.backoff.trying(e.now());
        }
        r.generation
    });
    reload::<K>(e, me, true);
    if let Count::Elsewhere(n) = count {
        // A load asked for while the item was made (by a `loaded` handler)
        // starts anew.
        with_run::<K, _>(e, me, |r| {
            let mine = before.map(|g| g + 1);
            r.elsewhere = (mine == Some(r.generation)).then_some((at, n, r.generation));
        });
    } else if let Count::Acted = count {
        with_run::<K, _>(e, me, |r| r.elsewhere = None);
    }
}

/// Called when `child` is appended to `parent`'s `data`: a Loader with a
/// running job learns which child the job is making.
pub fn note_child<K: Loads>(e: &Engine, parent: ObjectId, child: ObjectId) {
    if e.is::<K>(parent) {
        with_run::<K, _>(e, parent, |r| {
            if r.job.as_ref().is_some_and(|j| !j.is_done()) && r.incubating.is_none() {
                r.incubating = Some(child);
            }
        });
    }
}

/// Follows `active` turned `on`, once for each change.
fn turned<K: Loads>(e: &Engine, me: ObjectId, on: bool) {
    let was = with_run::<K, _>(e, me, |r| r.active.replace(on)).flatten();
    if was.is_none_or(|w| w == on) {
        return;
    }
    reload::<K>(e, me, false);
    // Turned on with nothing to load, it still tells that its progress
    // and its item changed (qml6).
    if on && with_run::<K, _>(e, me, |r| r.origin.is_none()) == Some(true) {
        let progress = e.untrack(|| e.read(me, K::PROGRESS).to_number());
        if progress == 0.0 {
            let _ = e.notify(me, K::PROGRESS);
        } else {
            set::<K>(e, me, K::PROGRESS, 0.0.into());
        }
        let _ = e.notify(me, K::ITEM);
    }
}

/// Brings the Loader in step with `active`, `source` and
/// `sourceComponent`. `force` loads again even when the origin is the one
/// already loaded.
fn reload<K: Loads>(e: &Engine, me: ObjectId, force: bool) {
    if !e.is_alive(me) {
        return;
    }
    let (active, component, source, asynchronous) = e.untrack(|| {
        (
            with_run::<K, _>(e, me, |r| r.active)
                .flatten()
                .unwrap_or_else(|| e.read(me, K::ACTIVE).to_boolean()),
            e.read(me, K::SOURCE_COMPONENT).as_object(),
            e.read(me, K::SOURCE).to_js_string(),
            e.read(me, K::ASYNCHRONOUS).to_boolean(),
        )
    });
    let named = component.is_some() || !source.is_empty();
    let want = if !active {
        None
    } else if let Some(c) = component {
        Some(Origin::Component(c))
    } else if !source.is_empty() {
        Some(Origin::Url(source))
    } else {
        None
    };
    let begun = with_run::<K, _>(e, me, |r| {
        if !r.completed || (!force && r.origin == want) {
            return None;
        }
        r.generation += 1;
        r.origin = want.clone();
        Some((r.generation, r.unwanted(), r.waiting.take()))
    })
    .flatten();
    let Some((generation, unwanted, waiting)) = begun else {
        return;
    };
    // This load is the one a fault's wait was for.
    if let Some((timer, ..)) = waiting {
        e.cancel_call(timer);
    }
    unwanted.call_off::<K>(e, me);

    let old = e.untrack(|| e.read(me, K::ITEM).as_object());
    if let Some(old) = old.filter(|o| e.is_alive(*o)) {
        // The item hears of its end while it is still the Loader's.
        if with_run::<K, _>(e, me, |r| r.leaving.replace(old) != Some(old)) == Some(true) {
            e.announce_destruction(old);
        }
    }
    let Some(origin) = want else {
        if named {
            // Switched off: Qt keeps `progress`.
            set::<K>(e, me, K::ITEM, Value::Null);
            set::<K>(e, me, K::STATUS, loader_status::NULL.into());
        } else {
            set::<K>(e, me, K::STATUS, loader_status::NULL.into());
            set::<K>(e, me, K::PROGRESS, 0.0.into());
            set::<K>(e, me, K::ITEM, Value::Null);
        }
        drop_old::<K>(e, me, old);
        return;
    };
    // An asynchronous Loader tells the empty item while the next one is
    // made; a synchronous one goes from the old item straight to the new.
    if asynchronous {
        set::<K>(e, me, K::ITEM, Value::Null);
    } else if old.is_some() {
        clear_item_quietly::<K>(e, me);
    }
    drop_old::<K>(e, me, old);
    if !is_current::<K>(e, me, generation) {
        return;
    }
    // Refused here as making it would be, so that an asynchronous Loader
    // does not say it loads what it never will.
    let refused = match origin {
        Origin::Url(_) => e.past_making(me),
        Origin::Component(c) => e.is_alive(c) && e.component_let_go(c),
    };
    if refused {
        finish::<K>(e, me, generation, Err(EngineError::InvalidContext));
        return;
    }
    // setSource's properties are for the source: a sourceComponent set
    // after `setSource("", props)` is made without them (qml6).
    let (props, how) = match origin {
        Origin::Url(_) => {
            with_run::<K, _>(e, me, |r| (r.props.clone(), r.props_how.clone())).unwrap_or_default()
        }
        Origin::Component(_) => Default::default(),
    };
    let req = match &origin {
        Origin::Url(url) => Request::url(e.resolve_url(me, url)).in_scope(me),
        Origin::Component(c) => Request::component(*c),
    }
    .parent(Some(me))
    .props(props, how)
    .placed(move |e, root| {
        if is_current::<K>(e, me, generation) {
            with_run::<K, _>(e, me, |r| r.making = Some(root));
        }
    });
    if asynchronous {
        start_job::<K>(e, me, generation, req);
        return;
    }
    // Made at once, the new item takes the old one's place with no empty
    // item told between (qml6).
    finish::<K>(e, me, generation, e.make(req).map(|(item, _)| item));
}

/// Empties `item` while the next one is made, without a change: in Qt
/// `itemChanged` goes from the old item straight to the new one, and what
/// reads `item` in between reads null (checked on qml6).
fn clear_item_quietly<K: Loads>(e: &Engine, me: ObjectId) {
    let quiet = e
        .property_node(me, K::ITEM)
        .is_ok_and(|n| e.graph().replace_quietly(n, Value::Null).unwrap_or(false));
    if quiet {
        // The field too, so what reads it or tells it later agrees.
        let _ = e.with_mut(me, |l: &mut K| {
            l.forget_item();
            l.run().emptied_quietly = true;
        });
    } else {
        set::<K>(e, me, K::ITEM, Value::Null);
    }
}

fn is_current<K: Loads>(e: &Engine, me: ObjectId, generation: u64) -> bool {
    e.is_alive(me) && with_run::<K, _>(e, me, |r| r.generation) == Some(generation)
}

fn start_job<K: Loads>(
    e: &Engine,
    me: ObjectId,
    generation: u64,
    req: Request<impl Allocated + 'static>,
) {
    // The Loader is the boundary of what it makes, and so its owner.
    let owner = e.boundary_proc(me);
    let (job, handle) = e.make_later(req, Lane::Visible, owner);
    with_run::<K, _>(e, me, |r| r.job = Some(handle));
    set::<K>(e, me, K::STATUS, loader_status::LOADING.into());
    set::<K>(e, me, K::PROGRESS, 0.0.into());
    // A status handler may have changed the Loader's mind.
    if !is_current::<K>(e, me, generation) {
        return;
    }
    e.incubate(job.on_done(move |e, made| {
        // The Loader went, or was told it goes, and what it was making with
        // it: it has nothing to say of that (qml6).
        if made.is_ok() || !e.past_making(me) {
            finish::<K>(e, me, generation, made.clone());
        }
    }));
}

/// Publishes what a creation made, or its error.
fn finish<K: Loads>(
    e: &Engine,
    me: ObjectId,
    generation: u64,
    made: Result<ObjectId, EngineError>,
) {
    if !is_current::<K>(e, me, generation) {
        // Something in the new object reloaded or destroyed the Loader.
        if let Ok(obj) = made {
            discard::<K>(e, me, obj);
        }
        return;
    }
    let (sliced, emptied_quietly) = with_run::<K, _>(e, me, |r| {
        r.incubating = None;
        // What `loaded` or a change of `item` sets off is still making it.
        r.made_through = u64::MAX;
        (
            r.job.take().is_some(),
            std::mem::take(&mut r.emptied_quietly),
        )
    })
    .unwrap_or_default();
    // A handler of any of these may have the Loader load something else,
    // which then says what the rest of them are.
    let current = || is_current::<K>(e, me, generation);
    let end_empty = |status: i32, progress: f64| {
        set::<K>(e, me, K::STATUS, status.into());
        if current() {
            set::<K>(e, me, K::ITEM, Value::Null);
        }
        if emptied_quietly && e.untrack(|| e.read(me, K::ITEM)).is_nullish() {
            let _ = e.notify(me, K::ITEM);
        }
        if current() {
            set::<K>(e, me, K::PROGRESS, progress.into());
        }
    };
    match made {
        Ok(obj) => {
            e.goes_with_maker(obj, me);
            K::adopt(e, me, obj);
            set::<K>(e, me, K::ITEM, Value::Object(obj));
            if current() {
                set::<K>(e, me, K::STATUS, loader_status::READY.into());
            }
            if current() {
                set::<K>(e, me, K::PROGRESS, 1.0.into());
            }
            if current() {
                let _ = e.emit_by_name(me, "loaded", &[]);
            }
        }
        // The tree it is written in went while it was being made, which
        // only the status says (qml6).
        Err(EngineError::InvalidContext) if sliced => {
            end_empty(loader_status::ERROR, 0.0);
        }
        Err(err @ EngineError::InvalidContext) => {
            // What it would load went with the tree it is written in: the
            // Loader holds nothing, which is no error of the item's (qml6).
            warn(e, err.to_string());
            let written =
                with_run::<K, _>(e, me, |r| matches!(r.origin, Some(Origin::Component(_))));
            let progress = if written == Some(true) { 1.0 } else { 0.0 };
            end_empty(loader_status::NULL, progress);
        }
        Err(err) => {
            // A script cut short while the item is made is no error here:
            // making it goes on, and its fault reaches `stop`.
            warn(e, err.to_string());
            end_empty(loader_status::ERROR, 1.0);
        }
    }
    if is_current::<K>(e, me, generation) {
        with_run::<K, _>(e, me, |r| {
            r.making = None;
            r.made_through = e.faults_reported();
        });
    }
}

fn drop_old<K: Loads>(e: &Engine, me: ObjectId, old: Option<ObjectId>) {
    let Some(old) = old else { return };
    with_run::<K, _>(e, me, |r| {
        if r.leaving == Some(old) {
            r.leaving = None;
        }
    });
    discard::<K>(e, me, old);
}

/// Takes `obj` off its parent now and destroys it at the next frame: a
/// handler of its own may be what is running. It hears of its end first,
/// while it is still the Loader's (once: a switch has told it already).
fn discard<K: Loads>(e: &Engine, me: ObjectId, obj: ObjectId) {
    if !e.is_alive(obj) {
        return;
    }
    e.announce_destruction(obj);
    K::detach(e, me, obj);
    e.destroy(obj);
}

/// Keeps the Loader's and the item's sizes together along one axis.
fn resize(e: &Engine, me: ObjectId, horizontal: bool) -> Result<(), EngineError> {
    let (size, implicit) = if horizontal {
        (Item::WIDTH.index, Item::IMPLICIT_WIDTH.index)
    } else {
        (Item::HEIGHT.index, Item::IMPLICIT_HEIGHT.index)
    };
    let own = e.read(me, size).to_number();
    let follows = size_follows_implicit(e, me, horizontal);
    let Some(item) = e.read(me, Loader::ITEM.index).as_object() else {
        // An unloaded Loader keeps the size it had, as in Qt.
        return Ok(());
    };
    if !e.is_alive(item) || !is_item(e, item) {
        return Ok(());
    }
    if follows {
        let v = e.read(item, size);
        return write_computed(e, me, implicit, v);
    }
    if e.untrack(|| e.read(item, size)).to_number() != own {
        e.write_internal(item, size, own.into(), WriteKind::Imperative)?;
    }
    let v = e.read(item, implicit);
    write_computed(e, me, implicit, v)
}
