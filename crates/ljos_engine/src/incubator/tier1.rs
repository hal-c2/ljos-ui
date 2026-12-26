//! Tier 1: bindings as register bytecode, run in Rust (ARCHITECTURE.md
//! §5.4).
//!
//! The compiler writes a [`Tier1`] program beside the JavaScript function
//! of every expression that is wholly inside the subset (`ljos_ir::tier1`).
//! [`Engine::tier1_eval`] runs it between tier 0 (a bare property path) and
//! tier 2 (the JS function): [`vm`] is the machine, [`ops`] the operators
//! with JavaScript's coercions, [`builtins`] the functions it has in Rust.
//!
//! # Exact or not at all
//!
//! A program means what its JS function means. Where the machine cannot be
//! sure of doing exactly what JavaScript would (an object where a
//! coercion is needed, a member the object does not declare, a builtin
//! given something it would throw for), it stops and the expression runs
//! as JavaScript, whole, as if tier 1 had not been tried. That is safe
//! because a program has no effect before its end: what it read, tier 2
//! reads again in the same order, and the one write a program may make is
//! handed back to be made after the program is done.
//!
//! # Dependencies
//!
//! The machine reads through the same engine calls the JS host does
//! ([`Engine::try_read`], [`Engine::visual_parent`], the context lookups),
//! so a binding depends on exactly what it would in tier 2: a branch not
//! taken reads nothing.
//!
//! # The cross-check
//!
//! With the check on (debug builds, or `LJOS_TIER1_CHECK=1`) every
//! evaluation that tier 1 completes is run in tier 2 as well. The two
//! values, the two writes and, for a binding, what the two read are
//! compared: a read only one tier keeps is a dependency the other misses.
//! A difference is reported as a warning with the expression and both,
//! and tier 2's result, and its reads, are the ones used. `LJOS_TIER1=0`
//! (or [`Engine::set_tier1`]) turns tier 1 off.
//!
//! # What it takes for granted
//!
//! That the globals a program's builtins stand for are the engine's: a
//! script that assigns `Math.max` or `qsTr` is not followed.

use crate::collections::HashSet;
use alloc::borrow::ToOwned as _;
use alloc::boxed::Box;
use alloc::format;
use alloc::rc::{Rc, Weak};
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::{Cell, OnceCell, RefCell};
use core::fmt::Write as _;
use ljos_runtime::sync::OnceLock;

use crate::collections::FxHashMap;
use ljos_ir::{Binding, BindingKind, CompiledFile, Const, ExprId, Op, Reg, Tier1};
use smallvec::SmallVec;

use crate::WriteKind;
use crate::atom::Atom;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::{MethodIndex, ObjectId, PropIndex};
use crate::incubator::Instance;
use crate::incubator::aot::Reads;
use crate::incubator::lists_read::ListsRead;
use crate::loader::LoadedFile;
use crate::meta::MetaRef;
use crate::types::TypeTag;
use crate::value::Value;

mod builtins;
mod ops;
mod vm;

pub(crate) use builtins::round;
pub(crate) use builtins::{call as builtin, check as builtin_takes};
pub(crate) use builtins::{hsla, hsva};
pub(crate) use ops::{binary, concat, equals, number as to_number, unary};
pub(crate) use ops::{compare, pow, utf16_len};
pub(super) use vm::resolve_arg;
pub(crate) use vm::{
    Member, element, field, field as member_of, member_of as member_named, record_field,
    writable_of,
};

/// What tier 1 has done in one engine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tier1Stats {
    /// Evaluations tier 1 completed.
    pub runs: u64,
    /// Evaluations it began and gave to tier 2.
    pub bails: u64,
    /// Completed evaluations that were run in tier 2 as well and compared.
    pub checked: u64,
    /// Of those, the ones where the two tiers differed.
    pub mismatches: u64,
    /// Completed evaluations not compared: a value the script made could
    /// not be read without running its code again (an accessor, a proxy).
    pub inconclusive: u64,
}

/// The environment's say, read once: tests set these for a whole run.
struct Env {
    enabled: bool,
    check: Option<bool>,
    #[cfg(feature = "std")]
    log: Option<std::path::PathBuf>,
}

fn env() -> &'static Env {
    static ENV: OnceLock<Env> = OnceLock::new();
    ENV.get_or_init(|| {
        let flag = |name: &str| {
            crate::env::var(name).map(|v| !matches!(v.trim(), "0" | "off" | "false" | "no" | ""))
        };
        Env {
            enabled: flag("LJOS_TIER1").unwrap_or(true),
            check: flag("LJOS_TIER1_CHECK"),
            #[cfg(feature = "std")]
            log: std::env::var_os("LJOS_TIER1_LOG")
                .filter(|p| !p.is_empty())
                .map(Into::into),
        }
    })
}

/// Without the standard library there is no file to write the line to.
#[cfg(not(feature = "std"))]
fn log_line(_line: &str) {}

/// A line for the file `LJOS_TIER1_LOG` names, which collects what the
/// cross-check found over a run of many engines.
#[cfg(feature = "std")]
fn log_line(line: &str) {
    use std::io::Write as _;
    let Some(path) = &env().log else {
        return;
    };
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        // One write, so lines of engines on other threads stay whole.
        let _ = f.write_all(format!("{line}\n").as_bytes());
    }
}

/// A write a JS function made, as the cross-check sees it.
type Written = (ObjectId, PropIndex, Value);

/// The engine's tier-1 state.
pub(crate) struct State {
    enabled: Cell<bool>,
    check: Cell<bool>,
    /// The cross-check runs an expression again for tier 2: the one on
    /// top is to skip tier 1 when it comes by.
    skip: RefCell<Vec<(usize, u32)>>,
    stats: Cell<Tier1Stats>,
    /// The functions programs have inlined, by the object and method they
    /// were installed as: what [`Op::Guard`] asks.
    methods: RefCell<FxHashMap<(ObjectId, MethodIndex), MethodRecord>>,
    /// The size of `methods` at which records of dead closures are next
    /// dropped.
    sweep_at: Cell<usize>,
    /// While the cross-check runs tier 2: the writes its JS made.
    spy: RefCell<Option<Vec<Written>>>,
    spying: Cell<bool>,
    /// How many programs are running inside one another ([`Op::Invoke`]).
    invoking: Cell<u8>,
}

impl Default for State {
    fn default() -> Self {
        let env = env();
        State {
            enabled: Cell::new(env.enabled),
            // Tier 2, which the check compares against, is the JS engine.
            check: Cell::new(cfg!(feature = "js") && env.check.unwrap_or(cfg!(debug_assertions))),
            skip: RefCell::new(Vec::new()),
            stats: Cell::new(Tier1Stats::default()),
            methods: RefCell::new(FxHashMap::default()),
            sweep_at: Cell::new(64),
            spy: RefCell::new(None),
            spying: Cell::new(false),
            invoking: Cell::new(0),
        }
    }
}

impl Drop for State {
    fn drop(&mut self) {
        let s = self.stats.get();
        if s != Tier1Stats::default() {
            log_line(&format!(
                "stats runs={} bails={} checked={} mismatches={}",
                s.runs, s.bails, s.checked, s.mismatches
            ));
        }
    }
}

impl State {
    fn count(&self, f: impl FnOnce(&mut Tier1Stats)) {
        let mut s = self.stats.get();
        f(&mut s);
        self.stats.set(s);
    }
}

/// What a [`crate::object::ScriptMethod`] points to.
type MethodFn = dyn Fn(&Engine, ObjectId, &[Value]) -> Result<Value, EngineError>;

/// A function as it was installed on an object.
struct MethodRecord {
    /// The closure the object calls. Weak: the record does not keep the
    /// instance alive, and a closure that is gone matches nothing.
    f: Weak<MethodFn>,
    /// The instance the closure runs the function in. Only compared: the
    /// closure owns it, so while the closure lives the address is its.
    inst: *const Instance,
    file: *const LoadedFile,
    expr: ExprId,
    /// The same instance, for a program of another file that runs the
    /// function's own ([`Op::Invoke`]).
    weak: Weak<Instance>,
}

/// A function about to be installed that some program has inlined, or
/// that a program of another file may run.
pub(crate) struct Noted {
    inst: *const Instance,
    file: *const LoadedFile,
    expr: ExprId,
    weak: Weak<Instance>,
}

impl Noted {
    /// A record of `expr` installed for `inst`, whoever inlined it.
    pub(crate) fn new(inst: &Rc<Instance>, expr: ExprId) -> Noted {
        Noted {
            inst: Rc::as_ptr(inst),
            file: Rc::as_ptr(&inst.file),
            expr,
            weak: Rc::downgrade(inst),
        }
    }

    /// `Some` when a program of the file guards `expr`, or `expr` has a
    /// program another may run in place: only those are worth a record.
    pub(crate) fn of(inst: &Rc<Instance>, expr: ExprId) -> Option<Noted> {
        let programs = &inst.file.tier1;
        let pure = |b: &Binding| b.tier1.as_ref().is_some_and(|t| !t.writes());
        let worth = programs.guarded.contains(&expr)
            || (programs.has(expr.index()) && pure(inst.file.ir.expr(expr)));
        worth.then(|| Noted::new(inst, expr))
    }
}

/// Of each expression of `ir`, whether a load runs it with tier 0 or tier
/// 1: what a run without the JavaScript engine needs no AOT code for. The
/// rule [`Engine::refuse_scripts`](crate::Engine) applies, before AOT code,
/// for a tool that says what a run would refuse (`ljos check --stats`).
pub fn lowered(ir: &CompiledFile) -> Vec<bool> {
    let tier0 = crate::loader::tier0_table(ir);
    ir.exprs
        .iter()
        .map(|b| {
            let by_tier0 = b.kind == ljos_ir::BindingKind::Property && tier0.get(b.js_fn).is_some();
            by_tier0
                || b.tier1
                    .as_ref()
                    .is_some_and(|t| is_sound(b, t, ir.exprs.len()))
        })
        .collect()
}

/// The programs of a file. Each is made ready when it first runs: most
/// of what a file compiled to Rust has never runs here, and a device has
/// no room for what it does not run.
pub(crate) struct Programs {
    /// By expression, the bit of each that has a sound program.
    sound: Box<[u32]>,
    /// By expression, its program once it has run.
    ready: Box<[OnceCell<Box<Program>>]>,
    /// The functions some program has inlined.
    guarded: HashSet<ExprId>,
}

impl Programs {
    pub(crate) fn new(ir: &CompiledFile) -> Self {
        let count = ir.exprs.len();
        let mut sound = alloc::vec![0u32; count.div_ceil(32)].into_boxed_slice();
        let mut guarded = HashSet::new();
        let mut any = false;
        for (i, b) in ir.exprs.iter().enumerate() {
            let Some(t) = b.tier1.as_ref().filter(|t| is_sound(b, t, count)) else {
                continue;
            };
            any = true;
            sound[i / 32] |= 1 << (i % 32);
            for op in &t.code {
                if let Op::Guard { expr, .. } = op {
                    guarded.insert(*expr);
                }
            }
        }
        let ready = if any { count } else { 0 };
        Programs {
            sound,
            ready: (0..ready).map(|_| OnceCell::new()).collect(),
            guarded,
        }
    }

    /// Whether the expression at `index` has a program that can run.
    fn has(&self, index: usize) -> bool {
        self.sound
            .get(index / 32)
            .is_some_and(|w| w & (1 << (index % 32)) != 0)
    }

    /// The program of `expr`, an expression of `ir`, the file these are
    /// the programs of.
    fn get(&self, ir: &CompiledFile, expr: ExprId) -> Option<&Program> {
        let ready = self.ready.get(expr.index())?;
        if let Some(p) = ready.get() {
            return Some(p);
        }
        if !self.has(expr.index()) {
            return None;
        }
        let t = ir.expr(expr).tier1.as_ref()?;
        // Kept for as long as the file is, whichever object ran it first.
        let _work = ljos_runtime::RuntimeWork::begin();
        Some(ready.get_or_init(|| Box::new(Program::new(t))))
    }
}

/// Whether the bytecode of `b` can be run: every register is in the frame,
/// every name, constant and parameter exists, no jump goes backwards. It
/// is data read from a file, and the machine indexes by it.
fn is_sound(b: &Binding, t: &Tier1, exprs: usize) -> bool {
    let registers = usize::from(t.registers);
    let reg = |r: Reg| usize::from(r) < registers;
    let span = |base: Reg, count: usize| usize::from(base) + count <= registers;
    let name = |n: u16| usize::from(n) < t.names.len();
    let param = |n: u16| usize::from(n) < b.params.len() + t.args.len();
    t.code.iter().enumerate().all(|(at, op)| {
        let jump = |to: u32| (to as usize) > at && (to as usize) < t.code.len();
        match *op {
            Op::Const { dst, k } => reg(dst) && usize::from(k) < t.consts.len(),
            Op::Move { dst, src } => reg(dst) && reg(src),
            Op::Param { dst, param: n } => reg(dst) && param(n),
            Op::Local { dst, .. } | Op::This { dst } | Op::Pass { reg: dst } => reg(dst),
            Op::Get {
                dst,
                obj,
                path,
                len,
            } => {
                reg(dst)
                    && reg(obj)
                    && len > 0
                    && usize::from(path) + usize::from(len) <= t.names.len()
            }
            Op::Index { dst, obj, index } => reg(dst) && reg(obj) && reg(index),
            Op::EnumKey { dst, param: n, key } => reg(dst) && param(n) && name(key),
            Op::QtKey { dst, key } => reg(dst) && name(key),
            Op::Binary { dst, a, b, .. } => reg(dst) && reg(a) && reg(b),
            Op::Unary { dst, src, .. } => reg(dst) && reg(src),
            Op::Jump { to } => jump(to),
            Op::JumpIf { cond, to } | Op::JumpIfNot { cond, to } => reg(cond) && jump(to),
            Op::JumpIfNullish { src, to } => reg(src) && jump(to),
            Op::Concat { dst, base, count } | Op::Array { dst, base, count } => {
                reg(dst) && span(base, usize::from(count))
            }
            Op::Call {
                dst, base, count, ..
            } => reg(dst) && span(base, usize::from(count)),
            Op::Check { src, .. } | Op::Nullish { src } => reg(src),
            Op::Guard { obj, name: n, expr } => reg(obj) && name(n) && expr.index() < exprs,
            Op::Target {
                dst,
                grouped,
                obj,
                name: n,
            } => reg(dst) && reg(grouped) && reg(obj) && name(n),
            Op::Set {
                obj,
                name: n,
                val,
                group,
            } => {
                let group_ok = match group {
                    Some((flag, through)) => reg(flag) && name(through),
                    None => true,
                };
                reg(obj) && name(n) && reg(val) && group_ok
            }
            Op::Return { src } => reg(src),
            Op::Invoke {
                dst,
                obj,
                name: n,
                base,
                count,
            } => reg(dst) && reg(obj) && name(n) && span(base, usize::from(count)),
        }
    })
}

/// What the machine needs of one program besides its code, worked out
/// when it first runs.
pub(crate) struct Program {
    consts: Vec<Value>,
    /// `names[i].names[i + 1]`: the name of the property a member of a
    /// grouped property is.
    pairs: Vec<Box<str>>,
    /// Per [`Op::Set`] that may write to a group's member, by the index
    /// of the instruction: the name of the property that is.
    sets: Vec<(u32, Box<str>)>,
    /// The value of each `Qt.<key>` the program reads, by the index of the
    /// name. `None`: not a key this knows, which may be anything in JS.
    qt: Vec<(u16, Option<f64>)>,
    /// It writes nothing: a program may run it in the middle of its own.
    pure: bool,
    oks: Cell<u32>,
    bails: Cell<u32>,
    /// Per name, what it was found to be on the last types it was looked
    /// up on: a lookup by name costs more than the read it is for.
    looked: Box<[RefCell<Looks>]>,
}

/// The types one name was last looked up on, and what it was on each: a
/// name is mostly read off one or two types.
type Looks = SmallVec<[(MetaRef, Key, Looked); 2]>;

/// What a name was looked up as.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Key {
    /// A member, with or without a property it is grouped with.
    Member(bool),
    Method,
    /// The property a write of the name goes to.
    Write,
}

#[derive(Clone, Copy)]
enum Looked {
    Member(Option<vm::Member>),
    Method(Option<MethodIndex>),
    Write(Option<PropIndex>),
}

/// The types a name is remembered for: a program is shared by the
/// instances of its file, which a derived type's objects are too.
const LOOKED_TYPES: usize = 4;

impl Program {
    /// The program of `t`, whose bytecode is sound ([`is_sound`]).
    fn new(t: &Tier1) -> Program {
        let name = |n: u16| &*t.names[usize::from(n)];
        let mut sets = Vec::new();
        let mut qt: Vec<(u16, Option<f64>)> = Vec::new();
        for (at, op) in t.code.iter().enumerate() {
            match *op {
                Op::QtKey { key, .. } if !qt.iter().any(|(k, _)| *k == key) => {
                    qt.push((key, qt_key(name(key))));
                }
                Op::Set {
                    name: n,
                    group: Some((_, through)),
                    ..
                } => {
                    let joined = format!("{}.{}", name(through), name(n));
                    sets.push((at as u32, joined.into_boxed_str()));
                }
                _ => {}
            }
        }
        let consts = t
            .consts
            .iter()
            .map(|c| match c {
                Const::Undefined => Value::Undefined,
                Const::Null => Value::Null,
                Const::Bool(b) => Value::Bool(*b),
                Const::Number(bits) => Value::Real(f64::from_bits(*bits)),
                Const::String(s) => Value::String(Atom::new(s)),
            })
            .collect();
        let pairs = t
            .names
            .windows(2)
            .map(|w| format!("{}.{}", w[0], w[1]).into_boxed_str())
            .collect();
        Program {
            consts,
            pairs,
            sets,
            qt,
            pure: !t.writes(),
            oks: Cell::new(0),
            bails: Cell::new(0),
            looked: t.names.iter().map(|_| RefCell::default()).collect(),
        }
    }

    /// The property a [`Op::Set`] at `at` writes when its target is a
    /// group.
    fn grouped(&self, at: usize) -> Option<&str> {
        let i = self
            .sets
            .binary_search_by_key(&(at as u32), |(pc, _)| *pc)
            .ok()?;
        Some(&self.sets[i].1)
    }

    /// What the name `name` was found to be on objects of the type `meta`.
    fn looked(&self, name: u16, meta: &MetaRef, key: Key) -> Option<Looked> {
        let seen = self.looked.get(usize::from(name))?.borrow();
        seen.iter()
            .find(|(m, k, _)| *k == key && MetaRef::ptr_eq(m, meta))
            .map(|(_, _, l)| *l)
    }

    fn keep(&self, name: u16, meta: &MetaRef, key: Key, looked: Looked) {
        let Some(seen) = self.looked.get(usize::from(name)) else {
            return;
        };
        let mut seen = seen.borrow_mut();
        if seen.len() >= LOOKED_TYPES {
            seen.remove(0);
        }
        seen.push((meta.clone(), key, looked));
    }

    fn qt_key(&self, key: u16) -> Option<f64> {
        self.qt.iter().find(|(k, _)| *k == key)?.1
    }

    /// A program that keeps stopping costs its reads twice each time: it
    /// is left to tier 2 once that is what it mostly does.
    /// Without a JS engine there is no tier 2 to leave it to.
    fn gave_up(&self) -> bool {
        let bails = self.bails.get();
        cfg!(feature = "js") && bails >= 8 && bails > 2 * self.oks.get()
    }

    fn bailed(&self) {
        self.bails.set(self.bails.get().saturating_add(1));
    }

    fn done(&self) {
        self.oks.set(self.oks.get().saturating_add(1));
    }
}

/// `Qt.<key>` when it is a number: an enum key, or one of the colours Qt
/// names by number. Where two share a name the later is the one the `Qt`
/// object ends up with, and the keys are assigned after the colours.
fn qt_key(key: &str) -> Option<f64> {
    const COLORS: &[&str] = &[
        "color0",
        "color1",
        "black",
        "white",
        "darkGray",
        "gray",
        "lightGray",
        "red",
        "green",
        "blue",
        "cyan",
        "magenta",
        "yellow",
        "darkRed",
        "darkGreen",
        "darkBlue",
        "darkCyan",
        "darkMagenta",
        "darkYellow",
        "transparent",
    ];
    crate::js::QT_ENUM_KEYS
        .iter()
        .chain(crate::qt_keys::QT_KEY_ENUMS)
        .rev()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v as f64)
        .or_else(|| COLORS.iter().position(|c| *c == key).map(|i| i as f64))
}

/// Whether a field is the zero JavaScript's `x + 0` does away with.
fn negative_zero(x: f64) -> bool {
    x == 0.0 && x.is_sign_negative()
}

/// A value as a register holds it: what it is once it has gone to
/// JavaScript and come back as a `var`. Numbers are doubles, a URL is its
/// string, a destroyed object is `null`, an array is a new array, and a
/// zero has lost its sign, by itself or as the field of a value type.
pub(super) fn normal(e: &Engine, v: Value) -> Value {
    match v {
        Value::Undefined
        | Value::Null
        | Value::Bool(_)
        | Value::String(_)
        | Value::Color(_)
        | Value::IntPoint(_)
        | Value::IntSize(_)
        | Value::Custom(_)
        | Value::Js(_) => v,
        // A number that is an integer goes to JavaScript as one, and an
        // integer zero has no sign.
        Value::Real(r) => Value::Real(r + 0.0),
        Value::Int(i) => Value::Real(f64::from(i)),
        Value::Enum(x) => Value::Real(f64::from(x.value)),
        Value::Url(s) => Value::String(s),
        Value::Object(o) => {
            if e.is_alive(o) {
                v
            } else {
                Value::Null
            }
        }
        Value::List(items) => Value::list(items.iter().map(|i| normal(e, i.clone())).collect()),
        Value::Map(fields) => Value::map(
            fields
                .iter()
                .map(|(k, v)| (k.clone(), normal(e, v.clone()))),
        ),
        Value::Point(p) => {
            if negative_zero(p.x) || negative_zero(p.y) {
                Value::point(p.x + 0.0, p.y + 0.0)
            } else {
                Value::Point(p)
            }
        }
        Value::Size(s) => {
            if negative_zero(s.width) || negative_zero(s.height) {
                Value::size(s.width + 0.0, s.height + 0.0)
            } else {
                Value::Size(s)
            }
        }
        Value::Rect(r) => {
            if [r.x, r.y, r.width, r.height].into_iter().any(negative_zero) {
                Value::rect(r.x + 0.0, r.y + 0.0, r.width + 0.0, r.height + 0.0)
            } else {
                Value::Rect(r)
            }
        }
        Value::Font(f) => {
            if [f.point_size, f.letter_spacing, f.word_spacing]
                .into_iter()
                .any(negative_zero)
            {
                let mut font = (*f).clone();
                font.point_size += 0.0;
                font.letter_spacing += 0.0;
                font.word_spacing += 0.0;
                Value::Font(alloc::sync::Arc::new(font))
            } else {
                Value::Font(f)
            }
        }
        Value::Vector2d(q) => Value::vector2d(q.x + 0.0, q.y + 0.0),
        Value::Vector3d(q) => Value::vector3d(q.x + 0.0, q.y + 0.0, q.z + 0.0),
        Value::Vector4d(q) => {
            if [q.x, q.y, q.z, q.w]
                .into_iter()
                .any(|x| negative_zero(f64::from(x)))
            {
                Value::vector4d(q.x + 0.0, q.y + 0.0, q.z + 0.0, q.w + 0.0)
            } else {
                Value::Vector4d(q)
            }
        }
        Value::Quaternion(q) => {
            if [q.scalar, q.x, q.y, q.z]
                .into_iter()
                .any(|x| negative_zero(f64::from(x)))
            {
                Value::quaternion(q.scalar + 0.0, q.x + 0.0, q.y + 0.0, q.z + 0.0)
            } else {
                Value::Quaternion(q)
            }
        }
    }
}

/// A value on the other side of a call from one function of a script to
/// another: as [`normal`], but that an array is the caller's own array,
/// holding what it held.
pub(super) fn passed(e: &Engine, v: Value) -> Value {
    match v {
        Value::List(_) => v,
        other => normal(e, other),
    }
}

/// Whether `v` holds a `-0`, itself or as a field. A method called from a
/// script may be a script function of its own (`direct_methods`), which
/// is given the zero with its sign; a register crossing the engine would
/// lose it, so a run with one gives way to JavaScript.
pub(super) fn signed_zero(v: &Value) -> bool {
    match v {
        Value::Real(r) => negative_zero(*r),
        Value::Map(fields) => fields.iter().any(|(_, v)| signed_zero(v)),
        Value::Point(p) => negative_zero(p.x) || negative_zero(p.y),
        Value::Size(s) => negative_zero(s.width) || negative_zero(s.height),
        Value::Rect(r) => [r.x, r.y, r.width, r.height].into_iter().any(negative_zero),
        Value::Font(f) => [f.point_size, f.letter_spacing, f.word_spacing]
            .into_iter()
            .any(negative_zero),
        Value::Vector2d(q) => [q.x, q.y].into_iter().any(|x| negative_zero(f64::from(x))),
        Value::Vector3d(q) => [q.x, q.y, q.z]
            .into_iter()
            .any(|x| negative_zero(f64::from(x))),
        Value::Vector4d(q) => [q.x, q.y, q.z, q.w]
            .into_iter()
            .any(|x| negative_zero(f64::from(x))),
        Value::Quaternion(q) => [q.scalar, q.x, q.y, q.z]
            .into_iter()
            .any(|x| negative_zero(f64::from(x))),
        _ => false,
    }
}

/// What the place a value goes to makes of a number. Compiled code has one
/// kind of number; a script has ints and doubles, and Qt writes the two
/// differently as text (`1000000`, `1e+06`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Sink {
    /// It becomes text here.
    Text,
    /// It is kept as it is, and may become text later.
    Kept,
    /// It becomes something the kind of number does not matter to.
    Other,
}

impl Sink {
    pub(super) fn of(ty: &TypeTag) -> Self {
        match ty {
            TypeTag::String => Sink::Text,
            TypeTag::Var | TypeTag::Data | TypeTag::Copied | TypeTag::Promise => Sink::Kept,
            TypeTag::List(None) => Sink::Kept,
            TypeTag::List(Some(item)) if item.as_str() == "var" => Sink::Kept,
            _ => Sink::Other,
        }
    }

    /// `v` as it leaves compiled code for this place. `None`: it holds a
    /// whole number whose text depends on whether a script has it as an int,
    /// which the script is to say ([`Whole::Ask`]).
    pub(super) fn take(self, v: Value, whole: Whole) -> Option<Value> {
        match (self, v) {
            (Sink::Other, v) => Some(v),
            (Sink::Text, Value::Real(n)) if !two_texts(n) => Some(Value::Real(n)),
            (Sink::Text, v @ (Value::List(_) | Value::Map(_))) => Some(v),
            (_, mut v) => as_script_number(&mut v, whole).then_some(v),
        }
    }
}

/// What a whole number of compiled code is where an int and a double are not
/// written alike.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Whole {
    /// The script says: it runs instead.
    Ask,
    /// There is no script to ask, or it is too late to.
    Int,
    Double,
}

/// Whether a number a run of compiled code has read was a double: what its
/// whole numbers are when no script can be asked. Tier 1 and the code of
/// [`aot`](super::aot) both have one kind of number, and keep this one mark,
/// so that an expression gives one text whichever of them runs it.
#[derive(Clone, Debug, Default)]
pub(super) struct Doubles(Cell<bool>);

impl Doubles {
    /// Looks at `v` as it was read, before [`normal`] makes its int a double.
    pub(super) fn note(&self, v: &Value) {
        if matches!(v, Value::Real(_)) {
            self.0.set(true);
        }
    }

    /// Takes over what a run this one made has read: what that was given and
    /// gives back is this run's numbers.
    pub(super) fn note_all(&self, of: &Doubles) {
        self.0.set(self.0.get() | of.0.get());
    }

    /// `v` as a register holds it ([`normal`]), its number's kind noted.
    pub(super) fn taken_in(&self, e: &Engine, v: Value) -> Value {
        self.note(&v);
        normal(e, v)
    }

    /// Arithmetic with a double gives a double, so one double read makes the
    /// numbers that follow doubles.
    pub(super) fn known(&self) -> Whole {
        match self.0.get() {
            true => Whole::Double,
            false => Whole::Int,
        }
    }
}

/// Makes the whole numbers of `v` the ints a script has them as. False when
/// one could be either, it shows, and the script is to say.
fn as_script_number(v: &mut Value, whole: Whole) -> bool {
    match v {
        Value::Real(n) if crate::types::is_whole_int(*n) => {
            if whole != Whole::Int && two_texts(*n) {
                return whole == Whole::Double;
            }
            *v = Value::Int(*n as i32);
            true
        }
        Value::List(items) if items.iter().any(holds_whole) => alloc::sync::Arc::make_mut(items)
            .iter_mut()
            .all(|v| as_script_number(v, whole)),
        Value::Map(fields) if fields.iter().any(|(_, v)| holds_whole(v)) => {
            alloc::sync::Arc::make_mut(fields)
                .iter_mut()
                .all(|(_, v)| as_script_number(v, whole))
        }
        _ => true,
    }
}

/// Whether `v` holds a number an int could be: what [`Sink::take`] looks at.
pub(super) fn holds_whole(v: &Value) -> bool {
    match v {
        Value::Real(n) => crate::types::is_whole_int(*n),
        Value::List(items) => items.iter().any(holds_whole),
        Value::Map(fields) => fields.iter().any(|(_, v)| holds_whole(v)),
        _ => false,
    }
}

/// Whether `n` is written one way as an int and another as a double. Only
/// one with five zeros at its end can be shorter with an exponent.
fn two_texts(n: f64) -> bool {
    n != 0.0
        && n % 100_000.0 == 0.0
        && crate::types::is_whole_int(n)
        && crate::role_text::double_text(n).contains('e')
}

/// Whether there is a JS value in `v`, itself or in a list.
pub(super) fn has_js(v: &Value) -> bool {
    match v {
        Value::Js(_) => true,
        Value::List(items) => items.iter().any(has_js),
        _ => false,
    }
}

/// Whether the two tiers gave the same value: the same to the bit, but
/// that every NaN is one NaN. Stricter than `===` (`-0` is not `+0`, a
/// number is not the string it prints as) and deep where `===` is by
/// reference, since each tier builds its own arrays and records.
pub(super) fn same(a: &Value, b: &Value) -> bool {
    fn d(a: f64, b: f64) -> bool {
        a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
    }
    fn s(a: f32, b: f32) -> bool {
        a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
    }
    match (a, b) {
        (Value::Undefined, Value::Undefined) | (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Real(x), Value::Real(y)) => d(*x, *y),
        // A script has one kind of number: a list property hands its
        // integers on as it holds them where tier 1 makes numbers of them.
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Int(x), Value::Real(y)) | (Value::Real(y), Value::Int(x)) => d(f64::from(*x), *y),
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Color(x), Value::Color(y)) => x == y,
        (Value::Object(x), Value::Object(y)) => x == y,
        (Value::Point(x), Value::Point(y)) => d(x.x, y.x) && d(x.y, y.y),
        (Value::IntPoint(x), Value::IntPoint(y)) => x == y,
        (Value::IntSize(x), Value::IntSize(y)) => x == y,
        (Value::Size(x), Value::Size(y)) => d(x.width, y.width) && d(x.height, y.height),
        (Value::Rect(x), Value::Rect(y)) => {
            d(x.x, y.x) && d(x.y, y.y) && d(x.width, y.width) && d(x.height, y.height)
        }
        (Value::Font(x), Value::Font(y)) => {
            x.same_families_and_maps(y)
                && d(x.point_size, y.point_size)
                && x.pixel_size == y.pixel_size
                && x.weight == y.weight
                && x.italic == y.italic
                && x.underline == y.underline
                && x.strikeout == y.strikeout
                && d(x.letter_spacing, y.letter_spacing)
                && d(x.word_spacing, y.word_spacing)
                && x.capitalization == y.capitalization
                && x.hinting_preference == y.hinting_preference
                && x.scale_with_system == y.scale_with_system
                && x.style_name == y.style_name
                && x.overline == y.overline
                && x.kerning == y.kerning
                && x.prefer_shaping == y.prefer_shaping
                && x.context_font_merging == y.context_font_merging
                && x.prefer_typo_line_metrics == y.prefer_typo_line_metrics
        }
        (Value::Vector2d(x), Value::Vector2d(y)) => s(x.x, y.x) && s(x.y, y.y),
        (Value::Vector3d(x), Value::Vector3d(y)) => s(x.x, y.x) && s(x.y, y.y) && s(x.z, y.z),
        (Value::Vector4d(x), Value::Vector4d(y)) => {
            s(x.x, y.x) && s(x.y, y.y) && s(x.z, y.z) && s(x.w, y.w)
        }
        (Value::Quaternion(x), Value::Quaternion(y)) => {
            s(x.scalar, y.scalar) && s(x.x, y.x) && s(x.y, y.y) && s(x.z, y.z)
        }
        (Value::List(x), Value::List(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|(x, y)| same(x, y))
        }
        // By their fields, whatever order each tier made them in.
        (Value::Map(x), Value::Map(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.iter().any(|(l, w)| k == l && same(v, w)))
        }
        _ => false,
    }
}

/// [`same`] for a value a script may have made, read without running the
/// script ([`Engine::check_copy`]): an array it made is the list of its
/// entries, an object the record of its fields. None when one side holds
/// what cannot be read that way (an accessor, a proxy, a function that is
/// not the other side's own): the check cannot tell, and says so rather
/// than run the script's code once more after both runs had their effects.
pub(super) fn checked_same(
    e: &Engine,
    a: &Value,
    b: &Value,
    seen: impl Fn(Value) -> Value,
) -> Option<bool> {
    // The script's own value on both sides, as `===` tells.
    if let (Value::Js(x), Value::Js(y)) = (a, b)
        && x == y
    {
        return Some(true);
    }
    if same(&seen(a.clone()), &seen(b.clone())) {
        return Some(true);
    }
    if !crate::js_common::holds_js(a) && !crate::js_common::holds_js(b) {
        return Some(false);
    }
    Some(same(&seen(e.check_copy(a)?), &seen(e.check_copy(b)?)))
}

/// The text of a binding's JS function, for a report.
pub(crate) fn js_text(ir: &CompiledFile, b: &Binding) -> String {
    const MOST: usize = 240;
    let Some(function) = ir.js.functions.get(b.js_fn.index()) else {
        return String::new();
    };
    let head = format!("export function {}(", function.export);
    let Some(start) = ir.js.source.find(&head) else {
        return function.export.as_str().to_owned();
    };
    let rest = &ir.js.source[start + "export ".len()..];
    let end = rest.find("\nexport function ").unwrap_or(rest.len());
    // The line before the next function is that function's label.
    let text = rest[..end].trim_end();
    let text = match text.rfind('\n') {
        Some(line) if text[line + 1..].starts_with("// ") => &text[..line],
        _ => text,
    };
    let mut out = String::new();
    for word in text.split_whitespace() {
        if out.len() + word.len() > MOST {
            out.push_str(" ...");
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

impl Engine {
    /// Turns tier 1 on or off: off, every expression that is not a bare
    /// property path runs as JavaScript. On unless `LJOS_TIER1=0`. For
    /// telling a fault of tier 1 from one of anything else.
    pub fn set_tier1(&self, on: bool) {
        self.inner.tier1.enabled.set(on);
    }

    pub fn tier1(&self) -> bool {
        self.inner.tier1.enabled.get()
    }

    /// Turns the cross-check on or off: on, every evaluation tier 1
    /// completes is run in tier 2 as well, a difference is a warning, and
    /// tier 2's result is used. On in debug builds; `LJOS_TIER1_CHECK`
    /// (`1` or `0`) sets it for every engine of a process.
    pub fn set_tier1_check(&self, on: bool) {
        // Kept off with the JS engine it compares against.
        self.inner.tier1.check.set(on && !self.without_js());
    }

    pub fn tier1_check(&self) -> bool {
        self.inner.tier1.check.get()
    }

    /// What tier 1 has done in this engine so far.
    pub fn tier1_stats(&self) -> Tier1Stats {
        self.inner.tier1.stats.get()
    }

    /// Whether tier 1 has a program for the expression at `index` of
    /// `file` (`Engine::refuse_scripts`).
    pub(crate) fn tier1_covers(&self, file: &LoadedFile, index: usize) -> bool {
        self.inner.tier1.enabled.get() && file.tier1.has(index)
    }

    /// Runs `expr` in tier 1. `None`: it has no program, or the program
    /// stopped; tier 2 is to run it. `Some`: the result, as
    /// `Engine::eval_expr` gives it.
    pub(super) fn tier1_eval(
        &self,
        inst: &Instance,
        expr: ExprId,
        hint: &TypeTag,
        args: &[Value],
        kept: bool,
    ) -> Option<Option<Value>> {
        let st = &self.inner.tier1;
        if !st.enabled.get() {
            return None;
        }
        let file = &inst.file;
        let p = file.tier1.get(&file.ir, expr)?;
        if p.gave_up() {
            return None;
        }
        let check = st.check.get();
        let key = (core::ptr::from_ref(inst) as usize, expr.0);
        if check {
            let mut skip = st.skip.borrow_mut();
            if skip.last() == Some(&key) {
                // The cross-check, asking for tier 2.
                skip.pop();
                return None;
            }
        }
        let b = file.ir.expr(expr);
        let t = b.tier1.as_ref()?;
        let doubles = Doubles::default();
        let lists = ListsRead::default();
        let run = vm::Run {
            e: self,
            inst,
            b,
            t,
            p,
            args,
            called: false,
            doubles: &doubles,
            lists: &lists,
            keeps: kept && matches!(hint, TypeTag::Var),
        };
        // What a binding reads is what it depends on: the check compares
        // what the two tiers read too, and tier 2's reads are the ones kept.
        let spy = if check && b.kind != BindingKind::Handler {
            self.spy_reads()
        } else {
            None
        };
        let done = run
            .run()
            .and_then(|d| self.leaving(d, hint, b.kind, &doubles));
        let tier1_reads = spy.as_ref().map(|s| self.spied_reads(s, done.is_some()));
        let Some(done) = done else {
            if let Some(spy) = spy {
                self.end_spy(spy, tier1_reads.as_ref());
            }
            p.bailed();
            st.count(|s| s.bails += 1);
            return None;
        };
        if !check {
            if let Some((o, prop, v)) = done.write {
                self.note_written(o);
                self.aot_spy_write(o, prop, &v);
                let nested = self.aot_nested();
                // Most handlers write a number to a plain property, which
                // needs none of the looks the long way makes.
                let plain = self.plain_script_write(o, prop, &v);
                let refused = !matches!(plain, Ok(true))
                    && (plain.is_err() || self.write(o, prop, v, WriteKind::Imperative).is_err());
                drop(nested);
                if refused {
                    // Refused (read-only, the wrong type): JavaScript
                    // throws for it, with the message tier 2 logs, and
                    // tells of the write itself.
                    self.aot_unspy_write();
                    p.bailed();
                    st.count(|s| s.bails += 1);
                    return None;
                }
                if self.inner.reload.tracking.get() {
                    self.reload_note_assigned(o, prop);
                }
            }
            p.done();
            st.count(|s| s.runs += 1);
            return Some(Some(done.value));
        }

        // The same again in tier 2, which also makes the write.
        let depth = {
            let mut skip = st.skip.borrow_mut();
            skip.push(key);
            skip.len() - 1
        };
        let outer = st.spy.replace(Some(Vec::new()));
        st.spying.set(true);
        let js = {
            let _check = self.profile_cross_check();
            self.eval_expr_as(inst, expr, hint, args, false, kept)
        };
        // Tier 0 may have answered before the key was taken off.
        st.skip.borrow_mut().truncate(depth);
        let tier2_reads = spy.map(|spy| {
            let reads = self.spied_reads(&spy, false);
            self.end_spy(spy, Some(&reads));
            reads
        });
        let seen = st.spy.replace(outer).unwrap_or_default();
        {
            // A check further out sees these writes too: they were made
            // inside its own tier-2 run.
            let mut spy = st.spy.borrow_mut();
            match spy.as_mut() {
                Some(list) => list.extend(seen.iter().cloned()),
                None => st.spying.set(false),
            }
        }
        // Tier 1 builds a list where the script builds an array, and holds
        // a record where the script holds the object made of it: the
        // script's are read as data ([`checked_same`]). What a script gives
        // a real is a number already, where tier 1 hands on the point it
        // has: both are compared as what they are given to holds them.
        let alike = |a: &Value, b: &Value| checked_same(self, a, b, |v| hint.as_held(v));
        let wrote = |w: &Written| {
            let (o, p, v) = self.settled_write(w.0, w.1, &w.2);
            let mut unsure = false;
            for s in &seen {
                let (so, sp, s) = self.settled_write(s.0, s.1, &s.2);
                if (so, sp) != (o, p) {
                    continue;
                }
                match checked_same(self, &s, &v, |v| v) {
                    Some(true) => return Some(true),
                    Some(false) => {}
                    None => unsure = true,
                }
            }
            (!unsure).then_some(false)
        };
        let both = |a: Option<bool>, b: Option<bool>| match (a, b) {
            (Some(false), _) | (_, Some(false)) => Some(false),
            (Some(true), Some(true)) => Some(true),
            _ => None,
        };
        let agree = match (&js, &done.write) {
            (Some(v), None) => both(alike(&done.value, v), Some(seen.is_empty())),
            (Some(v), Some(w)) => both(alike(&done.value, v), wrote(w)),
            // JavaScript threw at the write: unchecked, the write is
            // refused here too and tier 2 takes over.
            (None, Some(w)) => wrote(w),
            // Tier 2 was cut off by the interrupt that ends the dispatch:
            // unchecked, not a failure of its own.
            (None, None) => Some(self.js_interrupted()),
        };
        // What could not be read without running the script once more is
        // not compared, as a dry run that could not tell.
        let Some(agree) = agree else {
            p.done();
            st.count(|s| {
                s.runs += 1;
                s.inconclusive += 1;
            });
            return Some(js);
        };
        // A tier 2 that threw or was cut off read only part of the way.
        let reads = match (tier1_reads, tier2_reads) {
            (Some(one), Some(two)) if js.is_some() && !self.reads_alike(&one, &two) => {
                Some((one, two))
            }
            _ => None,
        };
        let agree = agree && reads.is_none();
        p.done();
        st.count(|s| {
            s.runs += 1;
            s.checked += 1;
            if !agree {
                s.mismatches += 1;
            }
        });
        if !agree {
            self.tier1_mismatch(inst, b, &done, js.as_ref(), &seen, reads.as_ref());
        }
        Some(js)
    }

    /// What a run came to, as a script would hand it on ([`Sink::take`]).
    fn leaving(
        &self,
        done: vm::Done,
        hint: &TypeTag,
        kind: BindingKind,
        doubles: &Doubles,
    ) -> Option<vm::Done> {
        let whole = match self.without_js() {
            true => doubles.known(),
            false => Whole::Ask,
        };
        let value = match kind {
            // Nothing takes what a handler gives.
            BindingKind::Handler => done.value,
            _ => Sink::of(hint).take(done.value, whole)?,
        };
        let write = match done.write {
            Some((o, p, v)) if holds_whole(&v) => Some((o, p, self.sink_of(o, p).take(v, whole)?)),
            write => write,
        };
        Some(vm::Done { value, write })
    }

    /// What the property `p` of `o` makes of a number.
    pub(super) fn sink_of(&self, o: ObjectId, p: PropIndex) -> Sink {
        let store = self.inner.store.borrow();
        let ty = store.objects.get(o).and_then(|h| h.meta.property(p));
        ty.map_or(Sink::Other, |info| Sink::of(&info.ty))
    }

    fn tier1_mismatch(
        &self,
        inst: &Instance,
        b: &Binding,
        tier1: &vm::Done,
        tier2: Option<&Value>,
        seen: &[Written],
        reads: Option<&(Reads, Reads)>,
    ) {
        let place = |(o, p, v): &Written| {
            let (ty, name) = self.describe(*o, *p);
            format!("{v:?} to {ty}.{name}")
        };
        let mut msg = format!(
            "{}:{}:{}: tier 1 and tier 2 differ on `{}`: tier 1 gave {:?}",
            inst.url(),
            b.span.line,
            b.span.column,
            js_text(&inst.file.ir, b),
            tier1.value
        );
        if let Some(w) = &tier1.write {
            let _ = write!(msg, " and would write {}", place(w));
        }
        match tier2 {
            Some(v) => {
                let _ = write!(msg, "; tier 2 gave {v:?}");
            }
            None => msg.push_str("; tier 2 threw"),
        }
        for w in seen {
            let _ = write!(msg, " and wrote {}", place(w));
        }
        if let Some((one, two)) = reads {
            let _ = write!(
                msg,
                "; tier 1 read {} and tier 2 read {}",
                self.reads_text(one),
                self.reads_text(two)
            );
        }
        log_line(&format!("mismatch {msg}"));
        self.warn(msg);
    }

    /// A function was installed as the method `m` of `o`: when programs
    /// have it inlined, this is what they check the object against.
    pub(super) fn tier1_note_method(&self, o: ObjectId, m: MethodIndex, noted: Option<Noted>) {
        // Nothing to do for a function nobody inlined, also when it takes
        // the place of one that was: the record of that one names a
        // closure the object no longer has.
        let Some(noted) = noted else {
            return;
        };
        let f = {
            let store = self.inner.store.borrow();
            store
                .objects
                .get(o)
                .and_then(|h| h.ext.as_ref())
                .and_then(|ext| ext.methods.iter().find(|(i, _)| *i == m))
                .map(|(_, f)| Rc::downgrade(f))
        };
        let Some(f) = f else {
            return;
        };
        let st = &self.inner.tier1;
        let mut methods = st.methods.borrow_mut();
        methods.insert(
            (o, m),
            MethodRecord {
                f,
                inst: noted.inst,
                file: noted.file,
                expr: noted.expr,
                weak: noted.weak,
            },
        );
        if methods.len() >= st.sweep_at.get() {
            // The closures of destroyed objects.
            methods.retain(|_, r| r.f.strong_count() > 0);
            st.sweep_at.set((methods.len() * 2).max(64));
        }
    }

    /// The instance and the expression of the function `m` of `o`, when
    /// the closure `o` has for it is the one noted when it was installed.
    pub(crate) fn installed_function(
        &self,
        o: ObjectId,
        m: MethodIndex,
    ) -> Option<(Rc<Instance>, ExprId)> {
        let f = {
            let store = self.inner.store.borrow();
            store
                .objects
                .get(o)?
                .ext
                .as_ref()?
                .methods
                .iter()
                .find(|(i, _)| *i == m)
                .map(|(_, f)| f.clone())?
        };
        let methods = self.inner.tier1.methods.borrow();
        let rec = methods.get(&(o, m))?;
        if !core::ptr::addr_eq(Weak::as_ptr(&rec.f), Rc::as_ptr(&f)) {
            return None;
        }
        Some((rec.weak.upgrade()?, rec.expr))
    }

    /// Whether the function `o` has by `name` is still `expr` of `inst`'s
    /// file, installed for the instance its parameters are resolved from:
    /// what code with its body inlined runs on, as [`Op::Guard`] asks. `by`:
    /// the instance whose code calls it.
    pub(crate) fn runs_inlined(
        &self,
        (inst, by): (&Instance, Option<&Instance>),
        o: ObjectId,
        name: &str,
        expr: ExprId,
    ) -> bool {
        let f = {
            let store = self.inner.store.borrow();
            let Some(h) = store.objects.get(o) else {
                return false;
            };
            let level = by.and_then(|i| i.level(o, &h.meta));
            let Some(m) = vm::script_method_of(&h.meta, level, name) else {
                return false;
            };
            let Some(f) = h
                .ext
                .as_ref()
                .and_then(|ext| ext.methods.iter().find(|(i, _)| *i == m))
                .map(|(_, f)| f.clone())
            else {
                return false;
            };
            (m, f)
        };
        let methods = self.inner.tier1.methods.borrow();
        let Some(rec) = methods.get(&(o, f.0)) else {
            return false;
        };
        let file = &inst.file;
        let Some(callee) = inst.find(file.ir.expr(expr).scope.component) else {
            return false;
        };
        core::ptr::addr_eq(Weak::as_ptr(&rec.f), Rc::as_ptr(&f.1))
            && core::ptr::eq(rec.file, Rc::as_ptr(file))
            && rec.expr == expr
            && core::ptr::eq(rec.inst, callee)
    }

    /// The write of `v` to `p` of `o` as it is made: to what an alias
    /// stands for, of the value the property takes. A cross-check compares
    /// writes so, since the tiers tell of them at different points of
    /// making them.
    pub(super) fn settled_write(&self, o: ObjectId, p: PropIndex, v: &Value) -> Written {
        let (o, p) = crate::js_common::forwarded_prop(self, o, p.0);
        let (o, p) = self.redirect(o, PropIndex(p));
        let ty = self
            .meta_of(o)
            .and_then(|m| m.property(p).map(|i| i.ty.clone()));
        let v = ty.map_or_else(|| v.clone(), |t| t.as_held(v.clone()));
        (o, p, v)
    }

    /// A JS function is about to write `v` to a property: the cross-check
    /// compares it with the write tier 1 would have made.
    /// The cross-check of compiled code (aot.rs) spies on the same
    /// writes.
    pub(crate) fn tier1_spying(&self) -> bool {
        self.inner.tier1.spying.get() || self.aot_spying()
    }

    pub(crate) fn tier1_spy(&self, o: ObjectId, p: PropIndex, v: &Value) {
        let st = &self.inner.tier1;
        if st.spying.get()
            && let Some(list) = st.spy.borrow_mut().as_mut()
        {
            list.push((o, p, v.clone()));
        }
        self.aot_spy_write(o, p, v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_family_written_alone_over_a_list_is_the_family_set() {
        let (written, set) = crate::value::tests::a_family_written_over_a_list();
        let (a, b) = (Value::Font(written.into()), Value::Font(set.into()));
        assert!(same(&a, &b));
    }

    #[test]
    fn records_are_the_same_by_their_fields_alone() {
        let record = |fields: Vec<(&str, Value)>| {
            Value::map(fields.into_iter().map(|(k, v)| (Atom::intern(k), v)))
        };
        let kind = || ("kind", Value::string("home"));
        let at = || ("at", Value::Real(2.0));
        assert!(same(
            &record(vec![kind(), at()]),
            &record(vec![at(), kind()])
        ));
        assert!(!same(
            &record(vec![kind()]),
            &record(vec![("kind", Value::string("away"))])
        ));
        assert!(!same(&record(vec![kind()]), &record(vec![kind(), at()])));
        assert!(!same(&record(vec![kind(), at()]), &record(vec![kind()])));
        assert!(!same(
            &record(vec![at()]),
            &record(vec![("at", Value::Real(-0.0))])
        ));
        assert!(!same(&record(vec![kind()]), &Value::Null));
    }

    #[test]
    fn a_register_value_is_what_javascript_gives_back() {
        let e = Engine::new();
        assert!(same(&normal(&e, Value::Int(3)), &Value::Real(3.0)));
        assert!(same(
            &normal(&e, Value::Url(Atom::new("a.png"))),
            &Value::string("a.png")
        ));
        let p = normal(&e, Value::point(-0.0, 1.0));
        let Value::Point(p) = p else {
            panic!("not a point");
        };
        assert!(p.x.is_sign_positive());
        let list = normal(&e, Value::list(vec![Value::Int(1), Value::Null]));
        assert!(same(
            &list,
            &Value::list(vec![Value::Real(1.0), Value::Null])
        ));
    }

    #[test]
    fn the_cross_check_tells_zeros_and_types_apart() {
        assert!(same(&Value::Real(f64::NAN), &Value::Real(-f64::NAN)));
        assert!(!same(&Value::Real(0.0), &Value::Real(-0.0)));
        assert!(!same(&Value::Real(1.0), &Value::string("1")));
        assert!(!same(&Value::Undefined, &Value::Null));
        assert!(same(&Value::point(1.0, 2.0), &Value::point(1.0, 2.0)));
    }

    #[test]
    fn qt_keys_are_the_numbers_the_qt_object_has() {
        assert_eq!(qt_key("AlignLeft"), Some(1.0));
        assert_eq!(qt_key("red"), Some(7.0));
        assert_eq!(qt_key("transparent"), Some(19.0));
        assert_eq!(qt_key("platform"), None);
    }
}
