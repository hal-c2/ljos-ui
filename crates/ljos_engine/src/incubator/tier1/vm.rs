//! The register machine of tier 1.
//!
//! One run of one program: a frame of registers, the instructions in
//! order, forward jumps. Every instruction either does exactly what the
//! JavaScript function would do at that point or ends the run with
//! `None`, and the expression runs as JavaScript instead. That is safe
//! because nothing here has an effect JavaScript would not repeat: reads
//! are tracked reads of the same properties in the same order, and the one
//! write a program may make is only noted and handed back.

#[cfg(not(feature = "std"))]
crate::float::float_methods!();
use alloc::rc::{Rc, Weak};
use alloc::string::ToString;

use ljos_ir::{Arg, Binding, BindingKind, ExprId, Op, Reg, Tier1};
use smallvec::SmallVec;

use super::{
    Doubles, Key, Looked, MethodFn, Program, builtins, has_js, normal, ops, passed, signed_zero,
};
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::{MethodIndex, ObjectId, PropIndex};
use crate::incubator::Instance;
use crate::incubator::lists_read::ListsRead;
use crate::meta::{MemberIndex, MetaObject, PropertyFlags};
use crate::value::{Color, Value};

/// What a program came to.
pub(super) struct Done {
    pub(super) value: Value,
    /// The write it ends with, not made yet.
    pub(super) write: Option<(ObjectId, PropIndex, Value)>,
}

pub(super) struct Run<'a> {
    pub(super) e: &'a Engine,
    pub(super) inst: &'a Instance,
    pub(super) b: &'a Binding,
    pub(super) t: &'a Tier1,
    pub(super) p: &'a Program,
    /// The arguments of the call (a signal's, a method's).
    pub(super) args: &'a [Value],
    /// The arguments are registers of the program that made the call, so
    /// an array among them is the caller's own.
    pub(super) called: bool,
    /// Whether a number read was a double, by this run or by one it is part
    /// of: a function it calls works with its numbers and gives it more.
    pub(super) doubles: &'a Doubles,
    /// The lists of properties read, by the programs this one calls and
    /// by those that call it as well.
    pub(super) lists: &'a ListsRead,
    /// What it returns goes to a `var`, or on through a script.
    pub(super) keeps: bool,
}

/// What a member of an object is, found while the store is borrowed and
/// read after.
#[derive(Clone, Copy)]
pub(crate) enum Member {
    Read(PropIndex),
    /// The member of a grouped property (`border.width`), which is a
    /// property of the object under both names.
    Leaf(PropIndex),
    /// The Item parent, which objects have without declaring it.
    Parent,
    /// A grouped property: the object itself stands for it.
    Group,
    /// Nothing the object has: `undefined`.
    Missing,
}

/// Where a program names a member: at which instruction, and off which
/// register. No register for a step further along a path.
#[derive(Clone, Copy)]
struct Site {
    at: usize,
    reg: Option<Reg>,
}

impl Run<'_> {
    /// Runs the program. `None`: this is one for JavaScript.
    pub(super) fn run(&self) -> Option<Done> {
        let code = &self.t.code;
        let mut frame: SmallVec<[Value; 16]> = SmallVec::new();
        frame.resize(usize::from(self.t.registers), Value::Undefined);
        // The slice once: every instruction indexes it.
        let r = frame.as_mut_slice();
        let consts = self.p.consts.as_slice();
        let mut write = None;
        let mut pc = 0usize;
        loop {
            let at = pc;
            let op = *code.get(at)?;
            pc += 1;
            match op {
                Op::Const { dst, k } => {
                    r[usize::from(dst)] = match &consts[usize::from(k)] {
                        // Most constants are numbers: nothing to count.
                        Value::Real(x) => Value::Real(*x),
                        other => other.clone(),
                    };
                }
                Op::Move { dst, src } => r[usize::from(dst)] = r[usize::from(src)].clone(),
                Op::Pass { reg } => {
                    let v = core::mem::take(&mut r[usize::from(reg)]);
                    if signed_zero(&v) {
                        return None;
                    }
                    r[usize::from(reg)] = passed(self.e, v);
                }
                Op::Param { dst, param } => r[usize::from(dst)] = self.param(param)?,
                Op::Local { dst, index } => {
                    r[usize::from(dst)] =
                        self.args
                            .get(usize::from(index))
                            .map_or(Value::Undefined, |v| {
                                if self.called {
                                    // The caller noted what it read.
                                    passed(self.e, v.clone())
                                } else {
                                    // A handler is told of a list that was
                                    // read to be sent (`ListsRead::sending`).
                                    let from = match self.b.kind {
                                        BindingKind::Handler => {
                                            (self.e.inner.aot.lists_noted()).and_then(|l| l.from(v))
                                        }
                                        _ => None,
                                    };
                                    let v = self.doubles.taken_in(self.e, v.clone());
                                    self.lists.follow(&v, from);
                                    v
                                }
                            });
                }
                Op::This { dst } => {
                    r[usize::from(dst)] = match self.inst.resolve(self.b.scope) {
                        Some(o) if self.e.is_alive(o) => Value::Object(o),
                        Some(_) => Value::Null,
                        None => Value::Undefined,
                    };
                }
                Op::Get {
                    dst,
                    obj,
                    path,
                    len,
                } => {
                    let site = Site { at, reg: Some(obj) };
                    let base = &r[usize::from(obj)];
                    let v = self.get(site, base, usize::from(path), usize::from(len))?;
                    r[usize::from(dst)] = v;
                }
                Op::Index { dst, obj, index } => {
                    let (of, at) = (&r[usize::from(obj)], &r[usize::from(index)]);
                    let v = match of {
                        #[cfg(feature = "js")]
                        Value::Js(h) if h.0.is_array() || h.0.as_list().is_some() => {
                            self.entry(&h.0, at)?
                        }
                        // `row["name"]`: the field, as `row.name` reads it.
                        Value::Map(fields) => match at {
                            Value::String(name) => normal(self.e, record_field(fields, name)?),
                            _ => return None,
                        },
                        _ => element(of, at)?,
                    };
                    r[usize::from(dst)] = v;
                }
                Op::EnumKey { dst, param, key } => {
                    r[usize::from(dst)] = self.enum_key(param, self.name(key))?;
                }
                Op::QtKey { dst, key } => r[usize::from(dst)] = Value::Real(self.p.qt_key(key)?),
                Op::Binary { op, dst, a, b } => {
                    let v = match (&r[usize::from(a)], &r[usize::from(b)]) {
                        // Two numbers, which is what most bindings compute
                        // with: no coercion to go through.
                        (Value::Real(x), Value::Real(y)) => match ops::numbers(op, *x, *y) {
                            Some(v) => v,
                            None => ops::binary(op, &r[usize::from(a)], &r[usize::from(b)])?,
                        },
                        (x, y) => ops::binary(op, x, y)?,
                    };
                    r[usize::from(dst)] = v;
                }
                Op::Unary { op, dst, src } => {
                    let v = ops::unary(op, &r[usize::from(src)])?;
                    r[usize::from(dst)] = v;
                }
                Op::Jump { to } => pc = to as usize,
                Op::JumpIf { cond, to } => {
                    if r[usize::from(cond)].to_boolean() {
                        pc = to as usize;
                    }
                }
                Op::JumpIfNot { cond, to } => {
                    if !r[usize::from(cond)].to_boolean() {
                        pc = to as usize;
                    }
                }
                Op::JumpIfNullish { src, to } => {
                    if r[usize::from(src)].is_nullish() {
                        pc = to as usize;
                    }
                }
                Op::Concat { dst, base, count } => {
                    let from = usize::from(base);
                    let v = ops::concat(&r[from..from + usize::from(count)])?;
                    r[usize::from(dst)] = v;
                }
                Op::Array { dst, base, count } => {
                    let from = usize::from(base);
                    let v = Value::list(r[from..from + usize::from(count)].to_vec());
                    r[usize::from(dst)] = v;
                }
                Op::Call {
                    dst,
                    f,
                    base,
                    count,
                } => {
                    let from = usize::from(base);
                    let v = builtins::call(self.e, f, &r[from..from + usize::from(count)])?;
                    r[usize::from(dst)] = v;
                }
                Op::Check { src, f } => {
                    if !builtins::check(f, &r[usize::from(src)]) {
                        return None;
                    }
                }
                Op::Nullish { src } => {
                    if !r[usize::from(src)].is_nullish() {
                        return None;
                    }
                }
                Op::Guard { obj, name, expr } => {
                    let Value::Object(o) = r[usize::from(obj)] else {
                        return None;
                    };
                    self.guard(Site { at, reg: Some(obj) }, o, name, expr)?;
                }
                Op::Target {
                    dst,
                    grouped,
                    obj,
                    name,
                } => {
                    let Value::Object(o) = r[usize::from(obj)] else {
                        return None;
                    };
                    let (target, group) = self.target(Site { at, reg: Some(obj) }, o, name)?;
                    r[usize::from(dst)] = Value::Object(target);
                    r[usize::from(grouped)] = Value::Bool(group);
                }
                Op::Set {
                    obj,
                    name,
                    val,
                    group,
                } => {
                    if write.is_some() {
                        return None;
                    }
                    let Value::Object(o) = r[usize::from(obj)] else {
                        // A write to a member of `null` throws; one to a
                        // member of a value is the script's to do.
                        return None;
                    };
                    let site = Site { at, reg: Some(obj) };
                    let p = match group {
                        Some((flag, _)) if matches!(r[usize::from(flag)], Value::Bool(true)) => {
                            let store = self.e.inner.store.borrow();
                            let meta = &store.objects.get(o)?.meta;
                            let level = self.level(site, o, meta)?;
                            writable_of(meta, level, self.p.grouped(at)?)
                        }
                        _ => self.writable(site, o, name),
                    }?;
                    let v = r[usize::from(val)].clone();
                    if has_js(&v) {
                        return None;
                    }
                    write = Some((o, p, self.e.held_for(self.lists, o, p, v)));
                }
                Op::Invoke {
                    dst,
                    obj,
                    name,
                    base,
                    count,
                } => {
                    let Value::Object(o) = r[usize::from(obj)] else {
                        return None;
                    };
                    let from = usize::from(base);
                    let site = Site { at, reg: Some(obj) };
                    let v = self.invoke(site, o, name, &r[from..from + usize::from(count)])?;
                    r[usize::from(dst)] = v;
                }
                Op::Return { src } => {
                    let value = core::mem::take(&mut r[usize::from(src)]);
                    // A JS value keeps its identity through the JS call
                    // and back, in a way a register does not vouch for.
                    if has_js(&value) {
                        return None;
                    }
                    let value = if self.keeps {
                        self.lists.kept(self.e, value)
                    } else {
                        value
                    };
                    return Some(Done { value, write });
                }
            }
        }
    }

    fn name(&self, index: u16) -> &str {
        &self.t.names[usize::from(index)]
    }

    #[cfg(feature = "js")]
    /// `array[index]` for the array a script holds. Only an index that is
    /// one: anything else names a property a script may have given it.
    fn entry(&self, array: &ljos_js::JsRef, index: &Value) -> Option<Value> {
        let Value::Real(n) = index else {
            return None;
        };
        if n.fract() != 0.0 || *n < 0.0 || *n > f64::from(u32::MAX) {
            return None;
        }
        // What the script reads is the entry as it is, a `-0` too: it did
        // not go through a property on its way.
        if array.as_list().is_some() {
            return (self.e.held_entry(array, *n as usize)).map(|v| normal(self.e, v));
        }
        match self.e.array_entry(array, *n as usize)? {
            // What a script is given for an object that is gone is not
            // decided here.
            Value::Object(o) if !self.e.is_alive(o) => None,
            // One kind of number here.
            Value::Int(n) => Some(Value::Real(f64::from(n))),
            v => Some(v),
        }
    }

    /// The parameter `n`, as the JS function would be passed it.
    fn param(&self, n: u16) -> Option<Value> {
        let (inst, arg) = self.param_arg(n)?;
        let v = self.arg(inst, arg)?;
        if matches!(v, Value::List(_))
            && let Some((o, p)) = self.e.arg_property(inst, arg)
        {
            self.lists.note(&v, o, p);
        }
        Some(v)
    }

    /// The parameter `n` and the instance it is resolved from: the
    /// binding's own, or past those the ones of inlined functions.
    fn param_arg(&self, n: u16) -> Option<(&Instance, &Arg)> {
        let n = usize::from(n);
        let own = self.b.params.len();
        if n < own {
            return Some((self.inst, &self.b.params[n].arg));
        }
        let a = self.t.args.get(n - own)?;
        Some((self.inst.find(a.component)?, &a.arg))
    }

    /// The parameter `site`'s register was loaded with: a register is used
    /// again, so the last instruction that wrote it says.
    fn loaded(&self, site: Site) -> Option<u16> {
        let reg = site.reg?;
        let before = self.t.code.get(..site.at)?;
        match before.iter().rev().find(|op| written(op) == Some(reg))? {
            Op::Param { param, .. } => Some(*param),
            _ => None,
        }
    }

    /// The type the code at `site` sees `o`, of the type `meta`, as: a file
    /// goes on seeing its own properties where a derived one declares them
    /// again ([`Instance::level`]). `Some(None)`: what everyone sees.
    /// `None`: it cannot be told whose code reads.
    #[allow(clippy::option_option)]
    fn level<'m>(
        &self,
        site: Site,
        o: ObjectId,
        meta: &'m MetaObject,
    ) -> Option<Option<&'m MetaObject>> {
        if meta.shadowed().is_empty() {
            return Some(None);
        }
        if let Some(n) = self.loaded(site) {
            let reader = match self.b.params.get(usize::from(n)) {
                Some(param) => self.inst.reader(param),
                None => self.param_arg(n)?.0,
            };
            return Some(reader.level(o, meta));
        }
        // A step further on, in the binding's own code or in a function
        // inlined there, which may be an outer component's.
        let own = self.inst.level(o, meta);
        let mut inlined = self.t.args.iter().map(|a| self.inst.find(a.component));
        inlined
            .all(|i| same_type(i.and_then(|i| i.level(o, meta)), own))
            .then_some(own)
    }

    /// Mirrors `Engine::arg_js`, for what has a value in a register.
    fn arg(&self, inst: &Instance, arg: &Arg) -> Option<Value> {
        let function = self.b.kind == BindingKind::Function;
        resolve_arg(self.e, inst, arg, function, self.doubles)
    }

    /// `Type.Key`: the last key of that name among the type's enums, as
    /// the object JavaScript is given has it.
    fn enum_key(&self, param: u16, key: &str) -> Option<Value> {
        let (inst, arg) = self.param_arg(param)?;
        let (Arg::Type(ty) | Arg::Singleton(ty)) = arg else {
            return None;
        };
        let meta = self.e.type_meta(&inst.file, ty).ok()?;
        Some(
            meta.enums
                .iter()
                .flat_map(|e| e.keys.iter())
                .rev()
                .find(|(k, _)| k.as_str() == key)
                .map_or(Value::Undefined, |(_, v)| Value::Real(*v as f64)),
        )
    }

    /// What the member named `name` of the object `o` is. `None` for what
    /// only JavaScript answers: a method, a signal, a name something other
    /// than the object's type may give ([`is_missing`]). For a grouped property `pair` is the name of the property
    /// its member is (`border.width`).
    fn member(&self, site: Site, o: ObjectId, name: u16, pair: Option<&str>) -> Option<Member> {
        let store = self.e.inner.store.borrow();
        let meta = &store.objects.get(o)?.meta;
        if !meta.shadowed().is_empty() {
            return member_of(meta, self.level(site, o, meta)?, self.name(name), pair);
        }
        let key = Key::Member(pair.is_some());
        if let Some(Looked::Member(m)) = self.p.looked(name, meta, key) {
            return m;
        }
        let m = member_of(meta, None, self.name(name), pair);
        self.p.keep(name, meta, key, Looked::Member(m));
        m
    }

    /// A property of a live object, read as the JS host reads it.
    fn read(&self, o: ObjectId, p: PropIndex) -> Option<Value> {
        match self.e.try_read(o, p) {
            Ok(Value::List(_)) if self.hands_on(o, p) => None,
            // An alias of a group, which JavaScript has as an object.
            Ok(v) if self.e.read_a_group(&v, o, p) => None,
            Ok(v) => {
                self.doubles.note(&v);
                Some(v)
            }
            // Destroyed by something the read ran.
            Err(EngineError::DeadObject(_)) => Some(Value::Undefined),
            Err(_) => None,
        }
    }

    /// Whether what is read is a list a function may hand on. To a
    /// script a `list<T>` declared in QML is the property's own list
    /// (list_faces.rs), which what the function returns must be then,
    /// where a register holds a copy of the entries.
    fn hands_on(&self, o: ObjectId, p: PropIndex) -> bool {
        self.b.kind == BindingKind::Function && self.e.script_list(o, p).is_some()
    }

    /// `base.a.b.c`.
    fn get(&self, site: Site, base: &Value, path: usize, len: usize) -> Option<Value> {
        let names = self.t.names.get(path..path + len)?;
        let mut cur = base.clone();
        // The property `cur` was read from.
        let mut from = None;
        let mut i = 0;
        while i < names.len() {
            let name = names[i].as_str();
            from = None;
            cur = match &cur {
                Value::Object(o) => {
                    let pair = (i + 1 < names.len())
                        .then(|| self.p.pairs.get(path + i).map(|s| &**s))
                        .flatten();
                    let site = Site {
                        reg: site.reg.filter(|_| i == 0),
                        ..site
                    };
                    match self.member(site, *o, (path + i) as u16, pair)? {
                        Member::Read(p) => {
                            from = Some((*o, p));
                            self.read(*o, p)?
                        }
                        Member::Leaf(p) => {
                            // Two names of the path.
                            i += 1;
                            from = Some((*o, p));
                            self.read(*o, p)?
                        }
                        Member::Parent => {
                            self.e.visual_parent(*o).map_or(Value::Null, Value::Object)
                        }
                        // A group on its own is a JS object the engine
                        // makes for the occasion.
                        Member::Group => return None,
                        Member::Missing => Value::Undefined,
                    }
                }
                // The array a script holds: how long it is now.
                #[cfg(feature = "js")]
                Value::Js(h) if h.0.is_array() && name == "length" => {
                    Value::Real(self.e.array_len(&h.0)? as f64)
                }
                #[cfg(feature = "js")]
                Value::Js(h) if name == "length" => Value::Real(self.e.held_len(&h.0)? as f64),
                // The numbers of a record in a register have lost their kind.
                Value::Map(fields) => record_field(fields, name)?,
                other => {
                    let v = field(other, name)?;
                    self.doubles.note(&v);
                    v
                }
            };
            i += 1;
        }
        let v = normal(self.e, cur);
        if let Some((o, p)) = from {
            self.lists.note(&v, o, p);
        }
        Some(v)
    }

    /// The object a write to `o.name.member` goes to, and whether `name`
    /// is a group of `o` (then the object is `o` itself).
    fn target(&self, site: Site, o: ObjectId, name: u16) -> Option<(ObjectId, bool)> {
        match self.member(site, o, name, None)? {
            Member::Group => Some((o, true)),
            Member::Read(p) | Member::Leaf(p) => match self.e.try_read(o, p) {
                // A value type is written back whole, which JavaScript
                // does through a stand-in object; `null` throws.
                Ok(Value::Object(target)) => Some((target, false)),
                _ => None,
            },
            Member::Parent => Some((self.e.visual_parent(o)?, false)),
            // A member of `undefined` cannot be written: that throws.
            Member::Missing => None,
        }
    }

    /// The property a write to `o.name` goes to.
    fn writable(&self, site: Site, o: ObjectId, name: u16) -> Option<PropIndex> {
        let store = self.e.inner.store.borrow();
        let meta = &store.objects.get(o)?.meta;
        if !meta.shadowed().is_empty() {
            return writable_of(meta, self.level(site, o, meta)?, self.name(name));
        }
        if let Some(Looked::Write(p)) = self.p.looked(name, meta, Key::Write) {
            return p;
        }
        let p = writable_of(meta, None, self.name(name));
        self.p.keep(name, meta, Key::Write, Looked::Write(p));
        p
    }

    /// The function of a script `o` has by the name `name`, as it is
    /// installed.
    fn script_method(
        &self,
        site: Site,
        o: ObjectId,
        name: u16,
    ) -> Option<(MethodIndex, Rc<MethodFn>)> {
        let store = self.e.inner.store.borrow();
        let h = store.objects.get(o)?;
        let m = match self.p.looked(name, &h.meta, Key::Method) {
            _ if !h.meta.shadowed().is_empty() => {
                script_method_of(&h.meta, self.level(site, o, &h.meta)?, self.name(name))
            }
            Some(Looked::Method(m)) => m,
            _ => {
                let m = script_method_of(&h.meta, None, self.name(name));
                self.p.keep(name, &h.meta, Key::Method, Looked::Method(m));
                m
            }
        }?;
        let f = h
            .ext
            .as_ref()?
            .methods
            .iter()
            .find(|(i, _)| *i == m)
            .map(|(_, f)| f.clone())?;
        Some((m, f))
    }

    /// `o.name(args)` where that is a function with a program of its own
    /// that writes nothing: the program's result. It reads what the JS
    /// function would read, in its order, so stopping in it is stopping
    /// here.
    fn invoke(&self, site: Site, o: ObjectId, name: u16, args: &[Value]) -> Option<Value> {
        /// A function that calls itself goes on until JavaScript says so.
        const MAX_DEPTH: u8 = 8;
        if args.iter().any(has_js) {
            return None;
        }
        let (m, f) = self.script_method(site, o, name)?;
        let (inst, expr) = {
            let methods = self.e.inner.tier1.methods.borrow();
            let rec = methods.get(&(o, m))?;
            if !core::ptr::addr_eq(Weak::as_ptr(&rec.f), Rc::as_ptr(&f)) {
                return None;
            }
            (rec.weak.upgrade()?, rec.expr)
        };
        let file = &inst.file;
        let p = file.tier1.get(&file.ir, expr)?;
        if !p.pure || p.gave_up() {
            return None;
        }
        let b = file.ir.expr(expr);
        let t = b.tier1.as_ref()?;
        let depth = &self.e.inner.tier1.invoking;
        if depth.get() >= MAX_DEPTH {
            return None;
        }
        depth.set(depth.get() + 1);
        let done = Run {
            e: self.e,
            inst: &inst,
            b,
            t,
            p,
            args,
            called: true,
            doubles: self.doubles,
            lists: self.lists,
            keeps: false,
        }
        .run();
        depth.set(depth.get() - 1);
        let done = done?;
        // A program that writes is not run: `pure` says it has no write.
        done.write.is_none().then_some(done.value)
    }

    /// Whether the function `o` has by `name` is `expr` of this file, the
    /// one whose body the program has in place of the call.
    fn guard(&self, site: Site, o: ObjectId, name: u16, expr: ExprId) -> Option<()> {
        let (m, f) = self.script_method(site, o, name)?;
        let methods = self.e.inner.tier1.methods.borrow();
        let rec = methods.get(&(o, m))?;
        let file = &self.inst.file;
        // The instance the function's own parameters are resolved from
        // when it is called, which is where the inlined ones are too.
        let callee = self.inst.find(file.ir.expr(expr).scope.component)?;
        let same = core::ptr::addr_eq(Weak::as_ptr(&rec.f), Rc::as_ptr(&f))
            && core::ptr::eq(rec.file, Rc::as_ptr(file))
            && rec.expr == expr
            && core::ptr::eq(rec.inst, callee);
        same.then_some(())
    }
}

/// Whether two answers of [`Instance::level`] about one object are one.
fn same_type(a: Option<&MetaObject>, b: Option<&MetaObject>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => core::ptr::eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// The register `op` writes a new value to.
fn written(op: &Op) -> Option<Reg> {
    match *op {
        Op::Const { dst, .. }
        | Op::Move { dst, .. }
        | Op::Param { dst, .. }
        | Op::Local { dst, .. }
        | Op::This { dst }
        | Op::Get { dst, .. }
        | Op::Index { dst, .. }
        | Op::EnumKey { dst, .. }
        | Op::QtKey { dst, .. }
        | Op::Binary { dst, .. }
        | Op::Unary { dst, .. }
        | Op::Concat { dst, .. }
        | Op::Array { dst, .. }
        | Op::Call { dst, .. }
        | Op::Target { dst, .. }
        | Op::Invoke { dst, .. } => Some(dst),
        Op::Pass { .. }
        | Op::Jump { .. }
        | Op::JumpIf { .. }
        | Op::JumpIfNot { .. }
        | Op::JumpIfNullish { .. }
        | Op::Check { .. }
        | Op::Nullish { .. }
        | Op::Guard { .. }
        | Op::Set { .. }
        | Op::Return { .. } => None,
    }
}

/// The value a binding's parameter `arg` has, as its JS function would be
/// passed it: mirrors `Engine::arg_js`, for what has a value without
/// JavaScript. `function`: the binding is a function, which may hand on a
/// `list<T>` property's own list, so one is not read as a copy here.
/// `doubles`: where the kind of a number is noted.
pub(in crate::incubator) fn resolve_arg(
    e: &Engine,
    inst: &Instance,
    arg: &Arg,
    function: bool,
    doubles: &Doubles,
) -> Option<Value> {
    let taken_in = |v| doubles.taken_in(e, v);
    match arg {
        Arg::Property { object, name } => {
            let v = e.arg_value(inst, arg);
            // The object is there: what it has by the name is a function.
            if v.is_none() && inst.resolve(*object).is_some() {
                return None;
            }
            if function
                && matches!(v, Some(Value::List(_)))
                && let Some(o) = inst.resolve(*object)
                && let Ok(p) = e.property_from(Some(inst.named_in(object.component)), o, name)
                && e.script_list(o, p).is_some()
            {
                return None;
            }
            Some(v.map_or(Value::Undefined, taken_in))
        }
        Arg::Object(_) | Arg::Attached { .. } => {
            Some(e.arg_value(inst, arg).map_or(Value::Undefined, taken_in))
        }
        Arg::Context {
            component,
            name,
            fallback,
        } => match e.context_arg(inst, *component, name) {
            Some(v) => Some(taken_in(v)),
            // Without a fallback JavaScript looks at its globals.
            None => resolve_arg(e, inst, fallback.as_deref()?, function, doubles),
        },
        Arg::Dynamic(name) => e.context_name(inst.context, name).map(taken_in),
        Arg::MadeIn {
            writes: Some(_), ..
        } => None,
        Arg::MadeIn { name, fallback, .. } => {
            match e.context_id(inst.context, &inst.file.url, name) {
                Some(v) => Some(taken_in(v)),
                None => resolve_arg(e, inst, fallback.as_deref()?, function, doubles),
            }
        }
        // Made here if this is the first read.
        Arg::Singleton(ty) => e
            .singleton_object(ty, Some(inst.context))
            .map(Value::Object),
        Arg::Type(_)
        | Arg::Namespace { .. }
        | Arg::Types { .. }
        | Arg::Holder { .. }
        | Arg::Core(_) => None,
    }
}

/// What [`Run::member`] finds of `name` on objects of the type `meta`
/// describes, for code that sees them as `level`
/// ([`MetaObject::member_seen`]).
pub(crate) fn member_of(
    meta: &MetaObject,
    level: Option<&MetaObject>,
    name: &str,
    pair: Option<&str>,
) -> Option<Member> {
    if name == "toString" || name == "destroy" {
        return None;
    }
    let p = match meta.member_seen(level, name) {
        Some(found) => found.property()?,
        None if name == "parent" => return Some(Member::Parent),
        None => return is_missing(meta, name).then_some(Member::Missing),
    };
    if !meta.property(p)?.flags.contains(PropertyFlags::GROUP) {
        return Some(Member::Read(p));
    }
    let Some(pair) = pair else {
        return Some(Member::Group);
    };
    let leaf = meta.property_index(pair)?;
    if meta.property(leaf)?.flags.contains(PropertyFlags::GROUP) {
        return None;
    }
    Some(Member::Leaf(leaf))
}

/// Whether a script reads `undefined` for `name`, which the type `meta`
/// has no member by. What an object has besides its type's members
/// (ljos_js's `host/answer.rs`) is told by the name: what every object
/// inherits, a handler of a signal (`onClicked`), and a name that starts
/// with a capital, which may be an enum's key or a type that attaches
/// something. A name of the engine's own starts with `_`, every object has
/// `destroy`, and `load` is what `Component` has beside its keys.
fn is_missing(meta: &MetaObject, name: &str) -> bool {
    !meta.plain_object
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && !name.starts_with("on")
        && !matches!(name, "destroy" | "load" | "toJSON")
        && !INHERITED.contains(&name)
}

/// The property a write to the member `name` of objects of the type
/// `meta` describes goes to, made by code that sees them as `level`.
pub(crate) fn writable_of(
    meta: &MetaObject,
    level: Option<&MetaObject>,
    name: &str,
) -> Option<PropIndex> {
    let p = meta.member_seen(level, name)?.property()?;
    (!meta.property(p)?.flags.contains(PropertyFlags::GROUP)).then_some(p)
}

/// The method of a script that objects of the type `meta` describes have
/// by `name` for code that sees them as `level`: not one a property or a
/// signal hides, nor a native method.
pub(super) fn script_method_of(
    meta: &MetaObject,
    level: Option<&MetaObject>,
    name: &str,
) -> Option<MethodIndex> {
    let Some(MemberIndex::Method(m)) = meta.member_seen(level, name) else {
        return None;
    };
    meta.method(m)?.thunk.is_none().then_some(m)
}

/// `obj[index]` for an array or a string and a number.
pub(crate) fn element(obj: &Value, index: &Value) -> Option<Value> {
    let Value::Real(n) = index else {
        // A string index names a member, and may name a method.
        return None;
    };
    let at = |len: usize| {
        // An index is an integer; anything else names a property neither
        // an array nor a string has.
        (n.fract() == 0.0 && *n >= 0.0 && *n < len as f64).then_some(*n as usize)
    };
    match obj {
        Value::List(items) => Some(at(items.len()).map_or(Value::Undefined, |i| items[i].clone())),
        Value::String(s) => {
            if s.is_ascii() {
                return Some(at(s.len()).map_or(Value::Undefined, |i| Value::string(&s[i..=i])));
            }
            let Some(i) = at(ops::utf16_len(s)) else {
                return Some(Value::Undefined);
            };
            let unit = s.encode_utf16().nth(i)?;
            // Half of a pair is not a string Rust has.
            let c = char::from_u32(u32::from(unit))?;
            Some(Value::string(c.to_string()))
        }
        _ => None,
    }
}

/// A member of a value that is not an object, an int where a script has one:
/// [`normal`] makes it a register's, once its kind is noted ([`Doubles`]).
pub(crate) fn field(v: &Value, name: &str) -> Option<Value> {
    let d = |x: f64| Some(Value::Real(x + 0.0));
    let s = |x: f32| Some(Value::Real(f64::from(x + 0.0)));
    let i = |x: i32| Some(Value::Int(x));
    let count = |n: usize| i32::try_from(n).map_or(Value::Real(n as f64), Value::Int);
    match v {
        Value::String(text) | Value::Url(text) => {
            (name == "length").then(|| count(ops::utf16_len(text)))
        }
        Value::List(items) => (name == "length").then(|| count(items.len())),
        Value::Point(p) => match name {
            "x" => d(p.x),
            "y" => d(p.y),
            _ => None,
        },
        Value::IntPoint(p) => match name {
            "x" => i(p.x),
            "y" => i(p.y),
            _ => None,
        },
        Value::Size(z) => match name {
            "width" => d(z.width),
            "height" => d(z.height),
            _ => None,
        },
        Value::Rect(q) => {
            let (x, y, width, height) = (q.x + 0.0, q.y + 0.0, q.width + 0.0, q.height + 0.0);
            match name {
                "x" | "left" => d(x),
                "y" | "top" => d(y),
                "width" => d(width),
                "height" => d(height),
                "right" => Some(Value::Real(x + width)),
                "bottom" => Some(Value::Real(y + height)),
                _ => None,
            }
        }
        Value::Vector2d(q) => match name {
            "x" => s(q.x),
            "y" => s(q.y),
            _ => None,
        },
        Value::Vector3d(q) => match name {
            "x" => s(q.x),
            "y" => s(q.y),
            "z" => s(q.z),
            _ => None,
        },
        Value::Vector4d(q) => match name {
            "x" => s(q.x),
            "y" => s(q.y),
            "z" => s(q.z),
            "w" => s(q.w),
            _ => None,
        },
        Value::Quaternion(q) => match name {
            "scalar" => s(q.scalar),
            "x" => s(q.x),
            "y" => s(q.y),
            "z" => s(q.z),
            _ => None,
        },
        Value::Font(f) => match name {
            "family" => Some(Value::String(f.family.clone())),
            // An alias of `font.families` reads it here, with no JS to ask.
            "families" => Some(Value::List(alloc::sync::Arc::new(
                f.families().map(|a| Value::String(a.clone())).collect(),
            ))),
            "bold" => Some(Value::Bool(f.bold())),
            "weight" => i(f.weight),
            "italic" => Some(Value::Bool(f.italic)),
            "underline" => Some(Value::Bool(f.underline)),
            "strikeout" => Some(Value::Bool(f.strikeout)),
            "pointSize" => d(f.read_point_size()),
            "pixelSize" | "size" => i(f.read_pixel_size()),
            "letterSpacing" => d(f.letter_spacing),
            "wordSpacing" => d(f.word_spacing),
            "capitalization" => i(f.capitalization),
            "hintingPreference" => i(f.hinting_preference),
            "scaleWithSystem" => Some(Value::Bool(f.scale_with_system)),
            "styleName" => Some(Value::String(f.style_name.clone())),
            "overline" => Some(Value::Bool(f.overline)),
            "kerning" => Some(Value::Bool(f.kerning)),
            "preferShaping" => Some(Value::Bool(f.prefer_shaping)),
            "contextFontMerging" => Some(Value::Bool(f.context_font_merging)),
            "preferTypoLineMetrics" => Some(Value::Bool(f.prefer_typo_line_metrics)),
            // One never given is an empty map, which JS answers.
            "features" => Some(f.features().clone()).filter(|m| !matches!(m, Value::Undefined)),
            "variableAxes" => {
                Some(f.variable_axes().clone()).filter(|m| !matches!(m, Value::Undefined))
            }
            _ => None,
        },
        Value::Color(c) => color_field(*c, name),
        Value::Map(fields) => record_field(fields, name),
        // Anything else JS answers.
        Value::Custom(c) => match c.member(name)? {
            v @ (Value::Int(_) | Value::Real(_) | Value::Bool(_) | Value::String(_)) => Some(v),
            _ => None,
        },
        // `null.x` throws; a number's or a boolean's members are methods.
        _ => None,
    }
}

/// What every object has from `Object.prototype`.
const INHERITED: &[&str] = &[
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
    "__proto__",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// The field `name` of a record, as the plain object JavaScript makes of
/// it reads it: an object literal written in a file, or a row a model
/// hands out. A name the record lacks is `undefined`, unless every object
/// has it from `Object.prototype`: that is a method, which JS answers.
pub(crate) fn record_field(fields: &[(crate::atom::Atom, Value)], name: &str) -> Option<Value> {
    // The last of two fields of one name is the one an object keeps.
    if let Some((_, v)) = fields.iter().rev().find(|(k, _)| k.as_str() == name) {
        return Some(v.clone());
    }
    (!INHERITED.contains(&name)).then_some(Value::Undefined)
}

/// A channel of a colour is a single-precision fraction, as the JS colour
/// object has it.
fn color_field(c: Color, name: &str) -> Option<Value> {
    let part = |ch: u16| Some(Value::Real(f64::from((f64::from(ch) / 65535.0) as f32)));
    let of = |parts: [f64; 3], at: usize| Some(Value::Real(parts[at]));
    match name {
        "r" => part(c.r),
        "g" => part(c.g),
        "b" => part(c.b),
        "a" => part(c.a),
        "hsvHue" => of(c.hsv(), 0),
        "hsvSaturation" => of(c.hsv(), 1),
        "hsvValue" => of(c.hsv(), 2),
        "hslHue" => of(c.hsl(), 0),
        "hslSaturation" => of(c.hsl(), 1),
        "hslLightness" => of(c.hsl(), 2),
        "valid" => Some(Value::Bool(c.is_valid())),
        _ => None,
    }
}
