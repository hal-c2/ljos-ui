//! Compiled code in the engine (`crate::aot`): which file's code is
//! whose, the [`Frame`] the code runs with, and the cross-check.
//!
//! # Matched by content
//!
//! A loaded file is matched to compiled code once, the first time one of
//! its expressions runs: by [`ljos_ir::aot::content_key`] of its IR, so
//! code is never run for any file but the one it was made from.
//!
//! # Looked up, then run
//!
//! The code names objects by where they are in the file and members by
//! name. Each of those is looked up through the frame before the code does
//! anything, and a member is checked to be of the kind the build took it
//! to be, once per type (an inline cache per site). What is not as the
//! build saw it stops the code with nothing done, and the dynamic tiers run
//! the expression whole.
//!
//! # Held, then run
//!
//! Code first runs with its effects held back: a write, an emit and a call
//! are listed instead of made. Code that stops there has done nothing. One
//! that gets to its end is run again for real, which must not stop then: an
//! effect cannot be taken back, so there is no script to give the rest to.
//! The second run goes where the first went as long as nothing it reads was
//! changed by an effect the first held. So after an effect:
//!
//! - a read of what the code itself wrote gives what it wrote;
//! - after writes that woke nothing (no handler, no hook, nothing that
//!   depends on them: `Engine::is_quiet_script_write`) a read of a property
//!   that holds its value (`Engine::reads_settled`) gives that;
//! - any other read is not known ([`Stop::Unknown`]), as what a call gives
//!   is not, and the script runs the expression.
//!
//! Code whose types the build knew is the exception. It has looked up every
//! object and member before its first effect, and a declared type does not
//! change, so it has no operation left to meet that is the script's: it
//! runs for real whatever it read.
//!
//! What a native method gives is known without a run for real where the
//! method only looks something up (`MethodInfo::reads_only`): the run ahead
//! calls it, as it reads a property. Any other may have done something by
//! the time the code meets what is the script's, and an evaluation by the
//! script would do it again: code that needs what such a method gives is the
//! script's from the start, a binding's as any other.
//!
//! # The cross-check
//!
//! A binding is compared by its value. A handler has effects, which cannot
//! be made twice: it is run dry first, its writes and emits held and
//! listed, and then dynamically with those of the script spied on. The
//! compiled ones have to be among the dynamic ones, in their order (the
//! dynamic list also has what the handlers of an emitted signal did). A
//! dry run that reads after a write it held back is not compared.

use alloc::borrow::Cow;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::{Cell, OnceCell, RefCell};
use core::fmt::Write as _;
use core::time::Duration;
use ljos_runtime::Fault;
use ljos_runtime::sync::OnceLock;
use ljos_runtime::time::Instant;

use crate::collections::FxHashMap;
use ljos_ir::{BindingKind, CompIdx, ExprId, ObjIdx, ObjRef};
use smallvec::SmallVec;

use ljos_reactive::{NodeId, Reader};

use crate::LocalTime;
use crate::WriteKind;
use crate::aot::{File, Kind, Stop};
use crate::atom::Atom;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::{MethodIndex, ObjectId, PropIndex, SignalIndex};
use crate::incubator::Instance;
use crate::incubator::lists_read::ListsRead;
use crate::incubator::tier1::{
    Doubles, Noted, Sink, Whole, checked_same, holds_whole, js_text, normal,
};
use crate::loader::LoadedFile;
use crate::meta::{MemberIndex, MetaObject, MetaRef, PropertyFlags};
use crate::rarely::Rarely;
use crate::types::TypeTag;
use crate::value::Value;

mod values;

pub use values::{Own, make};

/// Loop turns between two looks at the clock: a look is a system call, a
/// turn of compiled code is a few nanoseconds.
const TURNS_A_LOOK: u32 = 256;

/// The time compiled code gets where there is no JS host to ask, as
/// `ljos_js::Slice`'s hard limit by default: a debug build runs code
/// several times slower.
const SLICE: Duration = Duration::from_millis(if cfg!(debug_assertions) { 800 } else { 100 });

/// How deep compiled code runs inside its own calls, a function that calls
/// itself, before the rest is not its own: each level is a native frame,
/// and a small device's stack is a few of a script's levels.
const MAX_CALLS: u32 = 32;

/// What compiled code has done in one engine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AotStats {
    /// Evaluations compiled code completed.
    pub runs: u64,
    /// Evaluations it began and gave to the dynamic tiers, having done
    /// nothing.
    pub fallbacks: u64,
    /// Evaluations it stopped after an effect: as a script that throws.
    pub thrown: u64,
    /// Completed evaluations compared with the dynamic tiers.
    pub checked: u64,
    /// Of those, the ones where the two differed.
    pub mismatches: u64,
    /// Dry runs of the cross-check that could not be compared.
    pub inconclusive: u64,
}

struct Env {
    enabled: bool,
    check: Option<bool>,
}

fn env() -> &'static Env {
    static ENV: OnceLock<Env> = OnceLock::new();
    ENV.get_or_init(|| {
        let flag = |name: &str| {
            crate::env::var(name).map(|v| !matches!(v.trim(), "0" | "off" | "false" | "no" | ""))
        };
        Env {
            enabled: flag("LJOS_AOT").unwrap_or(true),
            check: flag("LJOS_AOT_CHECK"),
        }
    })
}

/// A write, an emit or a native method's call, as the cross-check
/// compares them.
#[derive(Clone, Debug)]
pub(crate) enum Effect {
    Write(ObjectId, PropIndex, Value),
    Emit(ObjectId, SignalIndex, Vec<Value>),
    Call(ObjectId, MethodIndex, Vec<Value>),
}

/// The engine's compiled code and its switches.
pub(crate) struct State {
    enabled: Cell<bool>,
    /// Enabled, with code registered: the one look an expression of an
    /// application without compiled code pays.
    active: Cell<bool>,
    check: Cell<bool>,
    table: RefCell<FxHashMap<[u8; 32], &'static File>>,
    /// The cross-check asking for the dynamic tiers: as tier 1's.
    skip: RefCell<Vec<(usize, u32)>>,
    stats: Cell<AotStats>,
    spy: RefCell<Option<Vec<Effect>>>,
    spying: Cell<bool>,
    /// How deep in a recorded write or emit the dynamic run is: the
    /// effects of the handlers those wake are theirs, not the run's.
    nest: Cell<u32>,
    /// The tracked reads of properties without a node by the run of a
    /// binding the cross-check looks at.
    field_reads: RefCell<Vec<(ObjectId, PropIndex)>>,
    reading: Cell<Option<Reader>>,
    /// Runs of compiled code under way, one inside another's call.
    calls: Cell<u32>,
    /// The lists of properties those runs read ([`State::lists`]).
    lists: Rarely<ListsRead>,
}

/// One run of compiled code under way, for as long as it is.
struct Calls<'a>(&'a Cell<u32>);

impl<'a> Calls<'a> {
    fn enter(c: &'a Cell<u32>) -> Self {
        c.set(c.get() + 1);
        Calls(c)
    }
}

impl Drop for Calls<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}

impl Default for State {
    fn default() -> Self {
        let env = env();
        State {
            enabled: Cell::new(env.enabled),
            active: Cell::new(false),
            // Without a JS engine the dynamic run the check compares
            // against is not there for what only compiled code runs.
            check: Cell::new(cfg!(feature = "js") && env.check.unwrap_or(cfg!(debug_assertions))),
            table: RefCell::default(),
            skip: RefCell::default(),
            stats: Cell::default(),
            spy: RefCell::default(),
            spying: Cell::new(false),
            nest: Cell::new(0),
            field_reads: RefCell::default(),
            reading: Cell::new(None),
            calls: Cell::new(0),
            lists: Rarely::default(),
        }
    }
}

impl State {
    /// Where the runs under way note the lists they read, made by the first
    /// one: what only asks takes [`State::lists_noted`].
    pub(crate) fn lists(&self) -> &ListsRead {
        self.lists.made()
    }

    /// [`State::lists`], `None` where nothing has run yet.
    pub(crate) fn lists_noted(&self) -> Option<&ListsRead> {
        self.lists.get()
    }

    fn update_active(&self) {
        self.active
            .set(self.enabled.get() && !self.table.borrow().is_empty());
    }

    fn count(&self, f: impl FnOnce(&mut AotStats)) {
        let mut s = self.stats.get();
        f(&mut s);
        self.stats.set(s);
    }
}

/// What one site was found to be on the types it was met on.
type Looks<T> = SmallVec<[(MetaRef, Option<T>); 2]>;

/// The types a site is remembered for.
const LOOKED_TYPES: usize = 4;

/// A loaded file's compiled code, with its sites' caches.
pub(crate) struct Linked {
    file: &'static File,
    props: Box<[RefCell<Looks<PropIndex>>]>,
    signals: Box<[RefCell<Looks<SignalIndex>>]>,
}

impl Linked {
    fn new(file: &'static File) -> Linked {
        Linked {
            file,
            props: file.props.iter().map(|_| RefCell::default()).collect(),
            signals: file.signals.iter().map(|_| RefCell::default()).collect(),
        }
    }

    /// Whether code of the file has the function `expr` inlined.
    fn inlines(&self, expr: ExprId) -> bool {
        self.file.methods.iter().any(|m| m.expr == expr.0)
    }
}

/// Where loaded files keep what they were matched to.
pub(crate) type LinkedCell = OnceCell<Option<Linked>>;

fn cached<T: Copy>(
    cell: &RefCell<Looks<T>>,
    meta: &MetaRef,
    find: impl FnOnce() -> Option<T>,
) -> Option<T> {
    if let Some((_, found)) = cell.borrow().iter().find(|(m, _)| MetaRef::ptr_eq(m, meta)) {
        return *found;
    }
    // A site's cache is the runtime's, filled while the app's code runs.
    let _work = ljos_runtime::RuntimeWork::begin();
    let found = find();
    let mut seen = cell.borrow_mut();
    if seen.len() >= LOOKED_TYPES {
        seen.remove(0);
    }
    seen.push((meta.clone(), found));
    found
}

/// An object of the file, found for the code.
#[derive(Clone, Copy, Debug)]
pub struct Obj {
    id: ObjectId,
    by: By,
}

/// Whose code names an object. A file goes on seeing the properties it
/// declares where one derived from it declares them again.
#[derive(Clone, Copy, Debug)]
enum By {
    /// The code that runs.
    Code,
    /// That of a component around it: the name was found there, or a
    /// function of the component runs in place.
    Outer(CompIdx),
    /// A script's, which is no part of any component: it sees what everyone
    /// does.
    Script,
}

/// What [`Frame::look`] read: a QML property's declared list, read as a
/// copy, with how much the code had made when it was.
#[derive(Clone, Copy, Debug)]
pub struct Look(Option<u32>);

/// A property of an object, checked to be of the kind the code takes it
/// to be.
#[derive(Clone, Copy, Debug)]
pub struct Prop(PropIndex);

/// A signal of an object, declared in QML.
#[derive(Clone, Copy, Debug)]
pub struct Sig(SignalIndex);

/// What compiled code reads, writes and emits through: one evaluation of
/// one expression.
pub struct Frame<'a> {
    e: &'a Engine,
    inst: &'a Instance,
    linked: &'a Linked,
    args: &'a [Value],
    /// The expression it runs: its parameters are that one's.
    expr: ExprId,
    /// How many functions it runs inside, in a dry run.
    depth: u8,
    /// Whether it has written or emitted.
    effects: Cell<bool>,
    /// How many writes, emits and calls it has made: a call that hands a
    /// declared list on is the script's when any was made while it ran.
    writes: Cell<u32>,
    /// The copies of declared lists handed to the script function running
    /// now ([`Frame::hand`]).
    handed: RefCell<Vec<Value>>,
    /// The lists of properties read to be handed on ([`State::lists`]).
    lists: &'a ListsRead,
    /// A run with its effects held: the cross-check's dry run, or the run
    /// ahead of a real one ([`Engine::aot_eval`]).
    held: Option<RefCell<Held>>,
    /// The held run is the cross-check's: a read after a held effect
    /// cannot be compared. Ahead of a real run, it reads what was held.
    checking: bool,
    /// Whether a number it read was a double.
    doubles: Doubles,
    /// Loop turns, and when the first look at the clock was.
    turns: Cell<u32>,
    since: Cell<Option<Instant>>,
}

impl core::fmt::Debug for Frame<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Frame")
            .field("file", &self.linked.file.name)
            .field("args", &self.args)
            .field("effects", &self.effects.get())
            .field("dry", &self.held.is_some())
            .finish_non_exhaustive()
    }
}

/// What a run with its effects held back would do.
#[derive(Debug, Default)]
struct Held {
    effects: Vec<Effect>,
    /// How many of `effects` have been looked at for `stirred`.
    seen: usize,
    /// One of them may change something besides the property it writes.
    stirred: bool,
}

impl Frame<'_> {
    /// It has written, emitted or called something that may have.
    fn made(&self) {
        self.effects.set(true);
        self.writes.set(self.writes.get().wrapping_add(1));
    }

    fn stop(&self) -> Stop {
        match (self.effects.get(), self.held.is_some(), self.checking) {
            (false, _, _) => Stop::Fallback,
            (true, true, true) => Stop::Inconclusive,
            // Ahead of a real run: nothing it held has been made.
            (true, true, false) => Stop::Fallback,
            (true, false, _) => Stop::Stuck,
        }
    }

    /// Whether an effect held so far may have changed more than the
    /// property it writes. Asked when something is read after it, so code
    /// that writes last pays nothing.
    fn stirred(&self, held: &mut Held) -> bool {
        while !held.stirred && held.seen < held.effects.len() {
            held.stirred = match &held.effects[held.seen] {
                Effect::Write(o, p, v) => !self.e.is_quiet_script_write(*o, *p, v),
                Effect::Emit(..) | Effect::Call(..) => true,
            };
            held.seen += 1;
        }
        held.stirred
    }

    /// Whether the script is to read what an effect this run held may have
    /// changed. Without JavaScript nothing below compiled code could: it
    /// goes on with what is there, so that an operation it does not have
    /// is still met before anything is made.
    fn asks_script(&self) -> bool {
        self.held.is_some() && self.effects.get() && !self.e.without_js()
    }

    /// Whether a held effect may have changed what the code is about to
    /// ask of the engine rather than of one property.
    fn may_have_stirred(&self) -> bool {
        self.asks_script()
            && (self.held.as_ref()).is_some_and(|h| self.stirred(&mut h.borrow_mut()))
    }

    /// A loop's turn, between two of which compiled code may spin for good
    /// as a script may: it gets the time a script gets.
    pub fn tick(&self) -> Result<(), Stop> {
        let n = self.turns.get().wrapping_add(1);
        self.turns.set(n);
        if !n.is_multiple_of(TURNS_A_LOOK) {
            return Ok(());
        }
        let now = Instant::now();
        let Some(since) = self.since.get() else {
            self.since.set(Some(now));
            return Ok(());
        };
        if now.saturating_duration_since(since) > self.e.aot_slice() {
            Err(Stop::Interrupted)
        } else {
            Ok(())
        }
    }

    /// What a read of `p` on `o` gives after an effect this run held:
    /// `None` reads the object. The cross-check cannot compare it; a run
    /// ahead reads its own held write, coerced as the write would be, and
    /// what no held effect can have changed. The rest is not known before
    /// the effects are made.
    ///
    /// `typed`: code whose types the build knew, which nothing it reads can
    /// stop once it runs for real. It goes on past a write, as a loop that
    /// waits on one has to end somewhere; past an emit or a call it reads
    /// nothing: the handlers that would have run may have written anything,
    /// and a loop that waits on what they change would wait for good.
    fn held_read(&self, o: ObjectId, p: PropIndex, typed: bool) -> Result<Option<Value>, Stop> {
        let Some(held) = &self.held else {
            return Ok(None);
        };
        if !self.effects.get() {
            return Ok(None);
        }
        if self.checking {
            return Err(Stop::Inconclusive);
        }
        let mut held = held.borrow_mut();
        let last = held.effects.iter().rev().find_map(|e| match e {
            Effect::Write(q, r, v) if *q == o && *r == p => Some(v.clone()),
            _ => None,
        });
        // What called a typed function may be code that can stop.
        if typed && self.depth == 0 || self.e.without_js() {
            if held.effects.iter().any(|e| !matches!(e, Effect::Write(..))) {
                return Err(Stop::Inconclusive);
            }
        } else if self.stirred(&mut held) || last.is_none() && !self.e.reads_settled(o, p) {
            return Err(Stop::Unknown);
        }
        drop(held);
        let Some(v) = last else {
            return Ok(None);
        };
        let meta = self.meta(o)?;
        let coerced = meta.property(p).and_then(|info| info.ty.coerce(&v).ok());
        coerced.map(Some).ok_or(Stop::Inconclusive)
    }

    fn meta(&self, o: ObjectId) -> Result<MetaRef, Stop> {
        let store = self.e.inner.store.borrow();
        match store.objects.get(o) {
            Some(h) => Ok(h.meta.clone()),
            None => Err(self.stop()),
        }
    }

    /// The object at `object` of the component `component` of the file.
    pub fn object(&self, component: u32, object: u32) -> Result<Obj, Stop> {
        let r = ObjRef {
            component: CompIdx(component),
            object: ObjIdx(object),
        };
        match self.inst.resolve(r) {
            Some(id) if self.e.is_alive(id) => Ok(Obj { id, by: By::Code }),
            _ => Err(self.stop()),
        }
    }

    /// [`Frame::object`] as the component's own code sees it: for a name
    /// written without an object and found on an outer component's root, and
    /// for the code of an outer component's function.
    pub fn own_object(&self, component: u32, object: u32) -> Result<Obj, Stop> {
        let by = By::Outer(CompIdx(component));
        Ok(Obj {
            by,
            ..self.object(component, object)?
        })
    }

    /// The type the code sees `o`, of the type `meta`, as.
    fn level<'m>(&self, o: Obj, meta: &'m MetaObject) -> Option<&'m MetaObject> {
        self.reader(o.by)?.level(o.id, meta)
    }

    /// The instance whose code `by` is.
    fn reader(&self, by: By) -> Option<&Instance> {
        match by {
            By::Code => Some(self.inst),
            By::Outer(c) => Some(self.inst.named_in(c)),
            By::Script => None,
        }
    }

    /// [`cached`], for what is the same to every code: a type that
    /// declares a base's property again shows it to some and not to
    /// others.
    fn looked<T: Copy>(
        cell: &RefCell<Looks<T>>,
        meta: &MetaRef,
        find: impl FnOnce() -> Option<T>,
    ) -> Option<T> {
        if meta.shadowed().is_empty() {
            cached(cell, meta, find)
        } else {
            find()
        }
    }

    /// The property site `site` on `o`.
    pub fn prop(&self, o: Obj, site: usize) -> Result<Prop, Stop> {
        let s = self.linked.file.props.get(site).ok_or(Stop::Fallback)?;
        let meta = self.meta(o.id)?;
        let found = Self::looked(&self.linked.props[site], &meta, || {
            // As a script finds a member: another of the name may hide it.
            let p = meta.member_seen(self.level(o, &meta), s.name)?.property()?;
            let info = meta.property(p)?;
            let kind = match info.ty {
                TypeTag::Real | TypeTag::Int => Kind::Number,
                TypeTag::Bool => Kind::Bool,
                TypeTag::String => Kind::String,
                _ => return None,
            };
            let usable = kind == s.kind
                && !info.flags.contains(PropertyFlags::GROUP)
                && !(s.write && info.flags.contains(PropertyFlags::READONLY));
            usable.then_some(p)
        });
        found.map(Prop).ok_or_else(|| self.stop())
    }

    /// The signal site `site` on `o`.
    pub fn signal(&self, o: Obj, site: usize) -> Result<Sig, Stop> {
        let name = *self.linked.file.signals.get(site).ok_or(Stop::Fallback)?;
        let meta = self.meta(o.id)?;
        let found = cached(&self.linked.signals[site], &meta, || {
            let Some(MemberIndex::Signal(s)) = meta.member(name) else {
                return None;
            };
            meta.signal_is_script(s).then_some(s)
        });
        found.map(Sig).ok_or_else(|| self.stop())
    }

    /// That `o` still has the function the code has inlined.
    pub fn guard(&self, o: Obj, site: usize) -> Result<(), Stop> {
        let m = self.linked.file.methods.get(site).ok_or(Stop::Fallback)?;
        if (self.e).runs_inlined((self.inst, self.reader(o.by)), o.id, m.name, ExprId(m.expr)) {
            Ok(())
        } else {
            Err(self.stop())
        }
    }

    fn arg(&self, i: usize) -> Result<&Value, Stop> {
        self.args.get(i).ok_or_else(|| self.stop())
    }

    pub fn arg_num(&self, i: usize) -> Result<f64, Stop> {
        self.number_of(self.arg(i)?)
    }

    pub fn arg_bool(&self, i: usize) -> Result<bool, Stop> {
        match self.arg(i)? {
            Value::Bool(b) => Ok(*b),
            _ => Err(self.stop()),
        }
    }

    pub fn arg_str(&self, i: usize) -> Result<Atom, Stop> {
        match self.arg(i)? {
            Value::String(s) => Ok(s.clone()),
            _ => Err(self.stop()),
        }
    }

    /// A read, tracked as the binding's dependency as any other
    /// ([`Frame::held_read`] after a held effect).
    fn read(&self, o: Obj, p: Prop) -> Result<Value, Stop> {
        if let Some(v) = self.held_read(o.id, p.0, true)? {
            return Ok(v);
        }
        self.e.try_read(o.id, p.0).map_err(|_| self.stop())
    }

    pub fn num(&self, o: Obj, p: Prop) -> Result<f64, Stop> {
        self.number_of(&self.read(o, p)?)
    }

    fn number_of(&self, v: &Value) -> Result<f64, Stop> {
        self.doubles.note(v);
        number(v).ok_or_else(|| self.stop())
    }

    /// `v` as the code works with it ([`normal`]), its number's kind noted.
    pub(super) fn taken_in(&self, v: Value) -> Value {
        self.doubles.taken_in(self.e, v)
    }

    pub fn bool(&self, o: Obj, p: Prop) -> Result<bool, Stop> {
        match self.read(o, p)? {
            Value::Bool(b) => Ok(b),
            _ => Err(self.stop()),
        }
    }

    pub fn str(&self, o: Obj, p: Prop) -> Result<Atom, Stop> {
        match self.read(o, p)? {
            Value::String(s) => Ok(s),
            _ => Err(self.stop()),
        }
    }

    /// `v` as a script would hand it to `to`. One only the script can tell
    /// ([`Sink::take`]) stops a run with its effects held. A real run is
    /// past asking: the held one before it may have stopped at a read after
    /// an effect, and never got this far.
    fn leaving(&self, to: Sink, v: Value) -> Result<Value, Stop> {
        let whole = match self.held.is_none() || self.e.without_js() {
            true => self.doubles.known(),
            false => Whole::Ask,
        };
        let from = self.lists.from(&v);
        let v = to.take(v, whole).ok_or_else(|| self.stop())?;
        self.lists.follow(&v, from);
        Ok(v)
    }

    /// `v` on its way to a `ty`, where an object is the value its members
    /// make. After an effect this run held they are not known, as nothing
    /// a run ahead reads is.
    fn made_of_object(&self, v: Value, ty: &TypeTag) -> Result<Value, Stop> {
        if !matches!(v, Value::Object(_)) || !ty.made_of_members() {
            return Ok(v);
        }
        if self.asks_script() {
            return Err(self.stop());
        }
        Ok(self.e.made_of_object(v, ty))
    }

    /// The arguments of a call or an emit, as [`Frame::leaving`] has them.
    pub(super) fn handed_on<'v>(&self, args: &'v [Value]) -> Result<Cow<'v, [Value]>, Stop> {
        if !args.iter().any(holds_whole) {
            return Ok(Cow::Borrowed(args));
        }
        args.iter()
            .map(|v| self.leaving(Sink::Kept, v.clone()))
            .collect::<Result<Vec<_>, _>>()
            .map(Cow::Owned)
    }

    /// `o.p = v`, made as a script's write is.
    pub fn set(&self, o: Obj, p: Prop, v: Value) -> Result<(), Stop> {
        let v = match v {
            // Most writes: what no text can come of in two ways.
            v if !holds_whole(&v) => v,
            v => self.leaving(self.e.sink_of(o.id, p.0), v)?,
        };
        let v = match v {
            v @ Value::Object(_) => match self.e.fields_type(o.id, p.0) {
                Some(ty) => self.made_of_object(v, &ty)?,
                None => v,
            },
            v => v,
        };
        let v = self.e.held_for(self.lists, o.id, p.0, v);
        if let Some(held) = &self.held {
            held.borrow_mut().effects.push(Effect::Write(o.id, p.0, v));
            self.made();
            return Ok(());
        }
        self.e.note_written(o.id);
        self.e.tier1_spy(o.id, p.0, &v);
        let _nested = self.e.aot_nested();
        let plain = self.e.plain_script_write(o.id, p.0, &v);
        if !matches!(plain, Ok(true))
            && (plain.is_err() || self.e.write(o.id, p.0, v, WriteKind::Imperative).is_err())
        {
            return Err(self.stop());
        }
        if self.e.inner.reload.tracking.get() {
            self.e.reload_note_assigned(o.id, p.0);
        }
        self.made();
        Ok(())
    }

    /// `o.s(args)`: its handlers run now.
    pub fn emit(&self, o: Obj, s: Sig, args: &[Value]) -> Result<(), Stop> {
        let args = &self.handed_on(args)?[..];
        let script = {
            let store = self.e.inner.store.borrow();
            (store.objects.get(o.id)).is_some_and(|h| h.meta.signal_is_script(s.0))
        };
        let held_args = script.then(|| self.held_args(args));
        let args = held_args.as_deref().unwrap_or(args);
        if let Some(held) = &self.held {
            let mut args = args.to_vec();
            // As a write's object is ([`Frame::made_of_object`]).
            if self.e.objects_in_args(o.id, s.0, &mut args) && self.asks_script() {
                return Err(self.stop());
            }
            held.borrow_mut()
                .effects
                .push(Effect::Emit(o.id, s.0, args));
            self.made();
            return Ok(());
        }
        self.e.aot_spy_emit(o.id, s.0, args);
        let nested = self.e.aot_nested();
        let sending = script.then(|| self.lists.sending(args));
        let done = self.e.emit(o.id, s.0, args);
        drop(sending);
        drop(nested);
        // The handlers may have run, and that is an effect, also when
        // one of them failed.
        let stop = self.stop();
        self.made();
        match done {
            Ok(()) => Ok(()),
            Err(EngineError::DeadObject(_)) => Err(stop),
            Err(_) => Err(self.stop()),
        }
    }

    /// `Clock.now(r)`'s milliseconds, the binding then depending on the
    /// step's end. A resolution that is no `Clock.Resolution` throws in a
    /// script, so the dynamic tiers run it and say so.
    pub fn clock_now(&self, r: f64) -> Result<f64, Stop> {
        if (0.0..=3.0).contains(&r) && r == libm::trunc(r) {
            Ok(self.e.clock_now(r as usize))
        } else {
            Err(self.stop())
        }
    }

    /// `Instant.of(ms)`'s milliseconds; no finite number throws in a
    /// script.
    pub fn instant(&self, ms: f64) -> Result<f64, Stop> {
        if ms.is_finite() {
            Ok(ms)
        } else {
            Err(self.stop())
        }
    }

    /// `instant.local`: the instant's fields on the local clock.
    pub fn local(&self, ms: f64) -> LocalTime {
        self.e.local_time(ms)
    }

    /// `qsTr` of the text `at`, in the file's context.
    pub fn tr(&self, at: usize) -> Atom {
        let file = self.linked.file;
        let source = file.texts.get(at).copied().unwrap_or("");
        Atom::from(self.e.translate(file.context, source, "", None))
    }
}

fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Real(r) => Some(*r),
        Value::Int(i) => Some(f64::from(*i)),
        _ => None,
    }
}

/// [`Engine::aot_nested`]'s guard.
pub(crate) struct Nested<'a>(&'a State);

impl Drop for Nested<'_> {
    fn drop(&mut self) {
        self.0.nest.set(self.0.nest.get() - 1);
    }
}

/// `v` as a script observes it: a number keeps its sign, so `-0` is not
/// `0`, and `NaN` is itself.
fn observed(e: &Engine, v: Value) -> Value {
    match v {
        Value::Real(_) => v,
        v => normal(e, v),
    }
}

/// Whether two values are the same as a script tells them apart. Compiled
/// code builds a record where a script builds an object, at any depth: in
/// a list, in a record's field, or at the top. As tier 1's cross-check
/// does, the script's values are read as data, without running any of its
/// code ([`checked_same`]). None: the check cannot tell.
fn exact(e: &Engine, a: &Value, b: &Value) -> Option<bool> {
    checked_same(e, a, b, |v| observed(e, v))
}

/// Of two parts of one comparison, what both say: a difference anywhere
/// is one, and a part that cannot tell leaves the whole unable to.
fn both(a: Option<bool>, b: impl FnOnce() -> Option<bool>) -> Option<bool> {
    match a {
        Some(false) => Some(false),
        Some(true) => b(),
        None => match b() {
            Some(false) => Some(false),
            _ => None,
        },
    }
}

/// Whether all of `parts` are alike, as [`both`] combines two.
fn all(parts: impl IntoIterator<Item = Option<bool>>) -> Option<bool> {
    // Not `try_fold`: a part that cannot tell must not hide a later
    // difference.
    let mut known = true;
    for part in parts {
        match part {
            Some(false) => return Some(false),
            Some(true) => {}
            None => known = false,
        }
    }
    known.then_some(true)
}

/// Whether the compiled effects are the dynamic run's own, one for one and
/// in order, once both are [`Engine::settled`].
fn alike(e: &Engine, compiled: &[Effect], dynamic: &[Effect]) -> Option<bool> {
    let args = |a: &[Value], b: &[Value]| {
        if a.len() != b.len() {
            return Some(false);
        }
        all(a.iter().zip(b).map(|(x, y)| exact(e, x, y)))
    };
    let matches = |c: &Effect, d: &Effect| match (c, d) {
        (Effect::Write(o, p, v), Effect::Write(q, r, w)) => {
            if o == q && p == r {
                exact(e, v, w)
            } else {
                Some(false)
            }
        }
        (Effect::Emit(o, s, a), Effect::Emit(q, t, b)) => {
            if o == q && s == t {
                args(a, b)
            } else {
                Some(false)
            }
        }
        (Effect::Call(o, m, a), Effect::Call(q, n, b)) => {
            if o == q && m == n {
                args(a, b)
            } else {
                Some(false)
            }
        }
        _ => Some(false),
    };
    if compiled.len() != dynamic.len() {
        return Some(false);
    }
    all(compiled.iter().zip(dynamic).map(|(c, d)| matches(c, d)))
}

/// What one run of an expression read: the nodes, and the properties
/// without one. Inline: the cross-check notes them on every run a debug
/// build makes, and what a binding reads is mostly a few.
#[derive(Default)]
pub(super) struct Reads {
    nodes: SmallVec<[NodeId; 8]>,
    fields: SmallVec<[(ObjectId, PropIndex); 4]>,
}

/// A cross-check noting what the running binding reads, while it runs an
/// expression two ways in one run ([`Engine::spy_reads`]).
pub(super) struct ReadSpy {
    reader: Reader,
    at: usize,
    outer_reading: Option<Reader>,
    /// Where this spy's reads of properties without a node begin: those
    /// before are an outer spy's.
    fields_at: usize,
}

impl Engine {
    /// Gives the engine an application's compiled code (`ljos_aot`): the
    /// table its build generated. Files loaded after this whose content is
    /// one the code was made from run it; a file is matched once, when it
    /// first runs an expression.
    ///
    /// # Errors
    ///
    /// [`EngineError::Load`], with nothing registered, when a file the
    /// code is for has already run an expression without it: the match is
    /// made once, so the code would never run there.
    pub fn register_compiled(&self, files: &'static [&'static File]) -> Result<(), EngineError> {
        {
            let loader = self.inner.loader.borrow();
            for loaded in loader.files.values() {
                let Some(matched) = loaded.aot.get() else {
                    continue;
                };
                let key = ljos_ir::aot::content_key(&loaded.ir);
                let Some(new) = files.iter().find(|f| f.content == key) else {
                    continue;
                };
                if matched
                    .as_ref()
                    .is_some_and(|l| core::ptr::eq(l.file, *new))
                {
                    continue;
                }
                return Err(EngineError::Load(format!(
                    "compiled code for {} is given after {} already ran without it, and \
                     a file is matched to its code once, when it first runs: register \
                     compiled code before loading the file",
                    new.name, loaded.url
                )));
            }
        }
        let st = &self.inner.aot;
        let mut table = st.table.borrow_mut();
        for f in files {
            table.insert(f.content, f);
        }
        drop(table);
        st.update_active();
        Ok(())
    }

    /// Turns compiled code on or off. On unless `LJOS_AOT=0`.
    pub fn set_aot(&self, on: bool) {
        self.inner.aot.enabled.set(on);
        self.inner.aot.update_active();
    }

    pub fn aot(&self) -> bool {
        self.inner.aot.enabled.get()
    }

    /// Turns the cross-check of compiled code on or off. On in debug
    /// builds; `LJOS_AOT_CHECK` (`1` or `0`) sets it for every engine of a
    /// process.
    pub fn set_aot_check(&self, on: bool) {
        // Kept off with the JS engine it compares against.
        self.inner.aot.check.set(on && !self.without_js());
    }

    pub fn aot_check(&self) -> bool {
        self.inner.aot.check.get()
    }

    pub fn aot_stats(&self) -> AotStats {
        self.inner.aot.stats.get()
    }

    /// Whether the file `url` (as the engine names it) runs compiled code.
    /// `None` when it has not run an expression yet.
    pub fn aot_file(&self, url: &str) -> Option<bool> {
        let loader = self.inner.loader.borrow();
        let file = loader.files.values().find(|f| &*f.url == url)?;
        Some(file.aot.get()?.is_some())
    }

    /// Whether compiled code registered by now runs the expression at
    /// `index` of `file`: what is left to a script once tiers 0 and 1 are
    /// not either (`Engine::refuse_scripts`).
    pub(crate) fn aot_covers(&self, file: &LoadedFile, index: usize) -> bool {
        self.inner.aot.active.get()
            && self
                .aot_linked(file)
                .and_then(|l| l.file.exprs.get(index).copied().flatten())
                .is_some()
    }

    /// Whether compiled code registered by now has every function and
    /// constant of the script `key` that `file` imports.
    pub(crate) fn aot_has_script(&self, file: &LoadedFile, key: &str) -> bool {
        self.inner.aot.active.get()
            && self
                .aot_linked(file)
                .is_some_and(|l| l.file.scripts.contains(&key))
    }

    /// Why compiled code registered by now does not have the script `key`
    /// of `file`: a refusal that only said "needs JS" left a build whose
    /// code was there but did not match with nothing to go on.
    pub(crate) fn aot_script_miss(&self, file: &LoadedFile, key: &str) -> String {
        let st = &self.inner.aot;
        if !st.enabled.get() {
            return "compiled code is turned off".to_string();
        }
        let table = st.table.borrow();
        if table.is_empty() {
            return "no compiled code is registered".to_string();
        }
        let content = ljos_ir::aot::content_key(&file.ir);
        let Some(found) = table.get(&content) else {
            let short: String = content[..4].iter().map(|b| format!("{b:02x}")).collect();
            return format!(
                "none of the {} compiled files registered was made from this file as it \
                 loaded (content key {short}…)",
                table.len()
            );
        };
        if found.exprs.len() != file.ir.exprs.len() {
            return format!(
                "its compiled code has {} expressions, the file {}",
                found.exprs.len(),
                file.ir.exprs.len()
            );
        }
        if !found.scripts.contains(&key) {
            return "its compiled code left the script out".to_string();
        }
        "compiled code was registered after the file first ran".to_string()
    }

    fn aot_linked<'f>(&self, file: &'f LoadedFile) -> Option<&'f Linked> {
        file.aot
            .get_or_init(|| {
                // The compiled code's tables are the runtime's, linked when
                // the app's code first runs.
                let _work = ljos_runtime::RuntimeWork::begin();
                let table = self.inner.aot.table.borrow();
                if table.is_empty() {
                    return None;
                }
                let key = ljos_ir::aot::content_key(&file.ir);
                let found = table.get(&key)?;
                (found.exprs.len() == file.ir.exprs.len()).then(|| Linked::new(found))
            })
            .as_ref()
    }

    /// A function about to be installed that compiled code has inlined.
    pub(super) fn aot_noted(&self, inst: &alloc::rc::Rc<Instance>, expr: ExprId) -> Option<Noted> {
        if !self.inner.aot.active.get() {
            return None;
        }
        // A function with code of its own is noted too: a dry run of the
        // cross-check runs that code where another file's calls it.
        let linked = self.aot_linked(&inst.file)?;
        let compiled = linked.file.exprs.get(expr.index()).copied().flatten();
        (linked.inlines(expr) || compiled.is_some()).then(|| Noted::new(inst, expr))
    }

    #[inline]
    pub(crate) fn aot_spying(&self) -> bool {
        self.inner.aot.spying.get()
    }

    #[inline]
    pub(crate) fn aot_spy_write(&self, o: ObjectId, p: PropIndex, v: &Value) {
        let st = &self.inner.aot;
        if st.spying.get()
            && st.nest.get() == 0
            && let Some(list) = st.spy.borrow_mut().as_mut()
        {
            list.push(Effect::Write(o, p, v.clone()));
        }
    }

    #[inline]
    pub(crate) fn aot_spy_emit(&self, o: ObjectId, s: SignalIndex, args: &[Value]) {
        let st = &self.inner.aot;
        if st.spying.get()
            && st.nest.get() == 0
            && let Some(list) = st.spy.borrow_mut().as_mut()
        {
            let mut args = args.to_vec();
            self.objects_in_args(o, s, &mut args);
            list.push(Effect::Emit(o, s, args));
        }
    }

    /// A call of the native method `m` of `o` by a script: an effect of
    /// its own to the cross-check, and what it does inside is the
    /// method's ([`Engine::aot_nested`]).
    #[inline]
    pub(crate) fn aot_spy_call(&self, o: ObjectId, m: MethodIndex, args: &[Value]) {
        let st = &self.inner.aot;
        if st.spying.get()
            && st.nest.get() == 0
            && let Some(list) = st.spy.borrow_mut().as_mut()
        {
            list.push(Effect::Call(o, m, args.to_vec()));
        }
    }

    /// Takes back the write [`Engine::aot_spy_write`] was told of last:
    /// it was not made, and the tier that makes it tells of it again.
    pub(crate) fn aot_unspy_write(&self) {
        let st = &self.inner.aot;
        if st.spying.get()
            && st.nest.get() == 0
            && let Some(list) = st.spy.borrow_mut().as_mut()
            && matches!(list.last(), Some(Effect::Write(..)))
        {
            list.pop();
        }
    }

    /// Held over a write or an emit [`Engine::aot_spy_write`] or
    /// [`Engine::aot_spy_emit`] was told of: what the handlers it wakes do
    /// is not the run's own.
    #[inline]
    pub(crate) fn aot_nested(&self) -> Option<Nested<'_>> {
        let st = &self.inner.aot;
        st.spying.get().then(|| {
            st.nest.set(st.nest.get() + 1);
            Nested(st)
        })
    }

    /// The time compiled code gets before it is cut off: a script's.
    pub(super) fn aot_slice(&self) -> Duration {
        self.js_dispatch_slice().unwrap_or(SLICE)
    }

    /// Compiled code that throws `msg`: to the script that called it, which
    /// may catch it, or said.
    fn aot_throw(&self, msg: String, propagate: bool) {
        if propagate {
            let faults = &self.inner.faults;
            faults.thrown.set(true);
            faults.thrown_message.replace(Some(msg));
            self.note_thrown_through(self.running_origin());
        } else {
            self.warn(msg);
        }
    }

    /// Compiled code of `inst` at `line`:`column` cut off: reported as an
    /// interrupted script is.
    fn aot_interrupted(&self, inst: &Instance, line: u32, column: u32) {
        let slice = self.aot_slice();
        let at = format!("{}:{line}:{column}: compiled code", inst.url());
        self.report_fault_in(self.running_origin(), Fault::JsInterrupted { slice }, &at);
    }

    /// A read by `r` of `prop` of `obj`, which has no node.
    #[inline]
    pub(crate) fn aot_spy_field_read(&self, r: Reader, obj: ObjectId, prop: PropIndex) {
        let st = &self.inner.aot;
        if st.reading.get() == Some(r) {
            st.field_reads.borrow_mut().push((obj, prop));
        }
    }

    /// Whether two runs of one expression read alike. A property read
    /// without a node and given one since, by a write the other run made
    /// at once where this one held it, is a read of that node: the node
    /// took the read over.
    pub(super) fn reads_alike(&self, one: &Reads, two: &Reads) -> bool {
        // Two runs of one expression mostly read in one order.
        if one.nodes == two.nodes && one.fields == two.fields {
            return true;
        }
        let set = |r: &Reads| {
            let store = self.inner.store.borrow();
            let mut nodes = r.nodes.to_vec();
            let mut fields = Vec::new();
            for &(o, p) in &r.fields {
                match store.objects.get(o).and_then(|h| h.node(p)) {
                    Some(n) => nodes.push(n),
                    None => fields.push((o, p)),
                }
            }
            nodes.sort_unstable();
            nodes.dedup();
            fields.sort_unstable();
            fields.dedup();
            (nodes, fields)
        };
        set(one) == set(two)
    }

    /// Starts noting what the running binding or effect reads, for a
    /// cross-check that runs an expression two ways in one run: `None`
    /// outside a tracked run, where a read is no dependency.
    pub(super) fn spy_reads(&self) -> Option<ReadSpy> {
        let g = &self.inner.graph;
        let (reader, at) = g.reader().zip(g.reads_len())?;
        let st = &self.inner.aot;
        Some(ReadSpy {
            reader,
            at,
            outer_reading: st.reading.replace(Some(reader)),
            fields_at: st.field_reads.borrow().len(),
        })
    }

    /// What was read since [`Engine::spy_reads`], or since the last
    /// taking. `take`: the nodes are taken back, as if not read, so that
    /// the run that follows is the one whose reads are kept.
    pub(super) fn spied_reads(&self, spy: &ReadSpy, take: bool) -> Reads {
        let g = &self.inner.graph;
        let mut reads = Reads::default();
        if take {
            g.take_reads_since(spy.at, &mut reads.nodes);
        } else {
            g.reads_since(spy.at, &mut reads.nodes);
        }
        // The buffer keeps its room: a run reading no field makes none.
        let mut fields = self.inner.aot.field_reads.borrow_mut();
        let from = spy.fields_at.min(fields.len());
        reads.fields.extend(fields.drain(from..));
        reads
    }

    /// Ends `spy`. `kept` are the reads of the run that counts: a check
    /// further out, of the same run, read them too.
    pub(super) fn end_spy(&self, spy: ReadSpy, kept: Option<&Reads>) {
        let st = &self.inner.aot;
        st.reading.set(spy.outer_reading);
        let mut fields = st.field_reads.borrow_mut();
        fields.truncate(spy.fields_at);
        if let Some(kept) = kept
            && spy.outer_reading == Some(spy.reader)
        {
            fields.extend_from_slice(&kept.fields);
        }
    }

    /// Runs `expr` as compiled code. `None`: it has none, or the code
    /// stopped with nothing done; the dynamic tiers are to run it.
    /// `propagate`: code that stops as a script throws throws to the
    /// script that called it ([`crate::fault`]).
    pub(super) fn aot_eval(
        &self,
        inst: &Instance,
        expr: ExprId,
        hint: &TypeTag,
        args: &[Value],
        propagate: bool,
        kept: bool,
    ) -> Option<Option<Value>> {
        let st = &self.inner.aot;
        if !st.active.get() {
            return None;
        }
        let linked = self.aot_linked(&inst.file)?;
        let code = (*linked.file.exprs.get(expr.index())?)?;
        let check = st.check.get();
        let key = (core::ptr::from_ref(inst) as usize, expr.0);
        // The cross-check's own dynamic run, all the way down: tier 1's
        // cross-check runs it once more below this one.
        if check && st.skip.borrow().contains(&key) {
            return None;
        }
        let b = inst.file.ir.expr(expr);
        let handler = b.kind == BindingKind::Handler;
        if st.calls.get() >= MAX_CALLS {
            // QuickJS guards its own stack, deeper than this one goes.
            if !self.without_js() {
                return None;
            }
            st.count(|s| s.thrown += 1);
            let msg = format!(
                "{}:{}:{}: compiled code ran {MAX_CALLS} calls deep, inside its own: \
                 called again, it throws as a script past its stack does",
                inst.url(),
                b.span.line,
                b.span.column
            );
            self.aot_throw(msg, propagate);
            return Some(None);
        }
        let _calls = Calls::enter(&st.calls);
        let lists = st.lists();
        let scope = lists.scope();
        let new_frame = |held: bool| Frame {
            e: self,
            inst,
            linked,
            args,
            expr,
            depth: 0,
            effects: Cell::new(false),
            writes: Cell::new(0),
            handed: RefCell::default(),
            lists,
            held: held.then(RefCell::default),
            checking: check,
            doubles: Doubles::default(),
            turns: Cell::new(0),
            since: Cell::new(None),
        };
        let keeps = kept && matches!(hint, TypeTag::Var);
        // The run that called a function goes on with the list as its own
        // code reads one, and is told where it is from.
        let gives_back = b.kind == BindingKind::Function && scope.called() && !check;
        let code = |frame: &Frame<'_>| {
            let v = code(frame)?;
            let v = match handler {
                true => v,
                false => frame.made_of_object(v, hint)?,
            };
            Ok(match keeps {
                true if gives_back => frame.lists.held(self, v),
                true => frame.lists.kept(self, v),
                false => v,
            })
        };
        // What a script would hand on of the number compiled code has
        // (tier1.rs, `Sink`); a handler gives nothing.
        let given = |v: Value, whole: Whole| match handler {
            true => Some(v),
            false => {
                let from = lists.from(&v);
                let v = Sink::of(hint).take(v, whole)?;
                lists.follow(&v, from);
                Some(v)
            }
        };
        // Always held first: what stops ahead has done nothing.
        let mut frame = new_frame(true);
        // The run that counts, once the one ahead has shown it may go on.
        let for_real = || {
            let frame = new_frame(false);
            code(&frame).and_then(|v| given(v, frame.doubles.known()).ok_or(Stop::Fallback))
        };
        if !check {
            let ahead = code(&frame);
            let held = frame
                .held
                .take()
                .is_some_and(|h| !h.into_inner().effects.is_empty());
            let done = match ahead {
                Ok(v) if !held => {
                    let whole = match self.without_js() {
                        true => frame.doubles.known(),
                        false => Whole::Ask,
                    };
                    given(v, whole).ok_or(Stop::Fallback)
                }
                // Its effects made for real, by a run of its own; one that
                // throws makes what it made before it threw, as a script
                // does, and throws again.
                Ok(_) | Err(Stop::Inconclusive | Stop::Thrown) => for_real(),
                // Without a script to give it to, it goes as far as it can.
                Err(Stop::Unknown) if self.without_js() => for_real(),
                // A write it held fired no handler and moved no binding, so
                // what it read after it may never change while it waits:
                // the real run, with them made, is the one to cut off.
                Err(Stop::Interrupted) if held => for_real(),
                Err(stop) => Err(stop),
            };
            return match done {
                Ok(v) => {
                    st.count(|s| s.runs += 1);
                    if gives_back {
                        scope.give_back(&v);
                    }
                    Some(Some(if handler { Value::Undefined } else { v }))
                }
                Err(Stop::Fallback | Stop::Inconclusive | Stop::Unknown) => {
                    st.count(|s| s.fallbacks += 1);
                    None
                }
                Err(Stop::Interrupted) => {
                    // Not given to the dynamic tiers: a script of the same
                    // expression spins the same way.
                    st.count(|s| s.thrown += 1);
                    self.aot_interrupted(inst, b.span.line, b.span.column);
                    Some(None)
                }
                Err(Stop::Thrown | Stop::Stuck) => {
                    st.count(|s| s.thrown += 1);
                    // What a function it called threw, said where it was
                    // thrown; or the run ahead got past where this one
                    // stopped: what it read changed between the two, as an
                    // effect of this one's (a handler of what it emitted)
                    // or of time.
                    let msg = self.inner.faults.thrown_message.take().unwrap_or_else(|| {
                        format!(
                            "{}:{}:{}: compiled code stopped after a write or an emit, \
                             where its run with them held went on",
                            inst.url(),
                            b.span.line,
                            b.span.column
                        )
                    });
                    self.aot_throw(msg, propagate);
                    Some(None)
                }
            };
        }

        // What a binding reads is what it depends on: the two runs read
        // alike, and the dynamic run's reads are the ones it keeps.
        let spy = if handler { None } else { self.spy_reads() };
        let done = code(&frame).and_then(|v| given(v, Whole::Ask).ok_or_else(|| frame.stop()));
        let compiled_reads = spy.as_ref().map(|s| self.spied_reads(s, true));
        let held = frame
            .held
            .take()
            .map(|h| h.into_inner().effects)
            .unwrap_or_default();
        let value = match done {
            Ok(v) => v,
            Err(Stop::Fallback) => {
                if let Some(spy) = spy {
                    self.end_spy(spy, None);
                }
                st.count(|s| s.fallbacks += 1);
                return None;
            }
            // A dry run that spins is a script that spins: the dynamic
            // tiers' own interrupt cuts it and says so.
            Err(
                Stop::Thrown | Stop::Stuck | Stop::Inconclusive | Stop::Unknown | Stop::Interrupted,
            ) => {
                if let Some(spy) = spy {
                    self.end_spy(spy, None);
                }
                st.count(|s| s.inconclusive += 1);
                return None;
            }
        };

        // The same in the dynamic tiers, which make the effects.
        let depth = {
            let mut skip = st.skip.borrow_mut();
            skip.push(key);
            skip.len() - 1
        };
        let outer = st.spy.replace(Some(Vec::new()));
        let outer_nest = st.nest.replace(0);
        st.spying.set(true);
        let js = {
            let _check = self.profile_cross_check();
            self.eval_expr_as(inst, expr, hint, args, propagate, kept)
        };
        st.skip.borrow_mut().truncate(depth);
        let dynamic_reads = spy.map(|spy| {
            let reads = self.spied_reads(&spy, false);
            self.end_spy(spy, Some(&reads));
            reads
        });
        st.nest.set(outer_nest);
        let seen = st.spy.replace(outer).unwrap_or_default();
        {
            let mut spy = st.spy.borrow_mut();
            match spy.as_mut() {
                // Of an outer check's run only when this one is not in an
                // effect of that run's.
                Some(list) if outer_nest == 0 => list.extend(seen.iter().cloned()),
                Some(_) => {}
                None => st.spying.set(false),
            }
        }
        let held: Vec<Effect> = held.iter().map(|h| self.settled(h)).collect();
        let seen: Vec<Effect> = seen.iter().map(|s| self.settled(s)).collect();
        let reads_agree = match (&compiled_reads, &dynamic_reads) {
            (Some(c), Some(d)) => self.reads_alike(c, d),
            _ => true,
        };
        let as_held = |v: &Value| hint.coerce(v).unwrap_or_else(|_| v.clone());
        let agree = match &js {
            Some(v) => {
                let value = if handler {
                    Some(true)
                } else {
                    exact(self, &as_held(&value), &as_held(v))
                };
                both(both(value, || alike(self, &held, &seen)), || {
                    Some(reads_agree)
                })
            }
            // A script that threw at an effect has made those before it,
            // and the one it threw at.
            None if self.js_interrupted() => Some(true),
            None if held.is_empty() => Some(false),
            None => alike(self, &held, &seen),
        };
        // What could not be read without running the script once more is
        // not compared, as a dry run that could not tell.
        let Some(agree) = agree else {
            st.count(|s| {
                s.runs += 1;
                s.inconclusive += 1;
            });
            return Some(js);
        };
        st.count(|s| {
            s.runs += 1;
            s.checked += 1;
            if !agree {
                s.mismatches += 1;
            }
        });
        if !agree {
            let mut msg = format!(
                "{}:{}:{}: compiled code and the dynamic tiers differ on `{}`: compiled gave {value:?}",
                inst.url(),
                b.span.line,
                b.span.column,
                js_text(&inst.file.ir, b),
            );
            for h in &held {
                let _ = write!(msg, " and would make {}", self.effect_text(h));
            }
            match &js {
                Some(v) => {
                    let _ = write!(msg, "; dynamic gave {v:?}");
                }
                None => msg.push_str("; dynamic threw"),
            }
            for s in &seen {
                let _ = write!(msg, " and made {}", self.effect_text(s));
            }
            if !reads_agree && let (Some(c), Some(d)) = (&compiled_reads, &dynamic_reads) {
                let _ = write!(
                    msg,
                    "; compiled read {} and dynamic read {}",
                    self.reads_text(c),
                    self.reads_text(d)
                );
            }
            self.warn(msg);
        }
        Some(js)
    }

    /// `effect` as the engine makes it: a write is to what an alias stands
    /// for, of the value the property takes, and an emit's arguments are
    /// what the signal declares. A script's write and compiled code's are
    /// told of at different points of making them. A script's own values
    /// stay as they are: reading them could run its code, and [`exact`]
    /// reads them as data.
    fn settled(&self, effect: &Effect) -> Effect {
        match effect {
            Effect::Write(o, p, v) => {
                let (o, p) = crate::js::forwarded_prop(self, *o, p.0);
                let (o, p) = self.redirect(o, PropIndex(p));
                let ty = self
                    .meta_of(o)
                    .and_then(|m| m.property(p).map(|i| i.ty.clone()));
                let v = ty
                    .and_then(|t| t.coerce(v).ok())
                    .unwrap_or_else(|| v.clone());
                Effect::Write(o, p, v)
            }
            Effect::Emit(o, s, args) => {
                let params = self
                    .meta_of(*o)
                    .and_then(|m| m.signal(*s).map(|i| i.params.clone()))
                    .unwrap_or_default();
                let args = args
                    .iter()
                    .enumerate()
                    .map(|(i, a)| {
                        params
                            .get(i)
                            .and_then(|(_, t)| t.coerce_argument(a).ok())
                            .unwrap_or_else(|| a.clone())
                    })
                    .collect();
                Effect::Emit(*o, *s, args)
            }
            // The arguments as the method takes them: its thunk converts.
            // A script's array among them is read as data when compared
            // ([`exact`]), without running the script's code.
            Effect::Call(..) => effect.clone(),
        }
    }

    pub(super) fn reads_text(&self, reads: &Reads) -> String {
        let mut out = format!("{} nodes", reads.nodes.len());
        // A second read of one follows nothing more.
        let mut fields = reads.fields.clone();
        fields.sort_unstable();
        fields.dedup();
        for (o, p) in &fields {
            let (ty, name) = self.describe(*o, *p);
            let _ = write!(out, ", {ty}.{name}");
        }
        out
    }

    fn effect_text(&self, effect: &Effect) -> String {
        match effect {
            Effect::Write(o, p, v) => {
                let (ty, name) = self.describe(*o, *p);
                format!("{v:?} to {ty}.{name}")
            }
            Effect::Emit(o, s, args) => {
                let name = self
                    .meta_of(*o)
                    .and_then(|m| m.signal(*s).map(|i| i.name.to_string()))
                    .unwrap_or_else(|| format!("#{}", s.0));
                format!("{name}{args:?}")
            }
            Effect::Call(o, m, args) => {
                let name = self
                    .meta_of(*o)
                    .and_then(|meta| meta.method(*m).map(|i| i.name.to_string()))
                    .unwrap_or_else(|| format!("#{}", m.0));
                format!("a call of {name}{args:?}")
            }
        }
    }
}
