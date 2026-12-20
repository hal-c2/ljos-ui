//! What code compiled from JavaScript whose types the build did not know
//! runs on: values as the engine has them ([`Value`]), with every
//! operator, member and call worked out when it runs, exactly as tier 1
//! works them out, and the code stopping where tier 1 would give up.
//!
//! A call of a function declared in QML is a call through the object, so
//! it runs what the object has now; in a dry run of the cross-check, the
//! function's own compiled code runs in place with its effects held, so
//! the two runs make the same effects. A native method's call is an
//! effect of its own there.

use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_ir::{Arg, BindingKind};
use ljos_ir::{BinaryOp, Builtin, UnaryOp};

use super::{Effect, Frame, Obj, Prop, Sig};
use crate::aot::Stop;
use crate::atom::Atom;
use crate::error::EngineError;
use crate::ids::{MethodIndex, ObjectId};
use crate::incubator::tier1::{
    Member, binary, builtin, builtin_takes, element, equals, field, member_named, normal,
    record_field, resolve_arg, unary, writable_of,
};
use crate::value::Value;

/// How deep functions run inside one another in a dry run before it is
/// given up: one that calls itself goes on until JavaScript says so.
const MAX_DEPTH: u8 = 16;

impl Frame<'_> {
    fn binding(&self) -> &ljos_ir::Binding {
        self.inst.file.ir.expr(self.expr)
    }

    /// The expression's parameter `i`: what the name it reads stands for
    /// where the expression runs, as tier 1 resolves it.
    pub fn param(&self, i: usize) -> Result<Value, Stop> {
        let b = self.binding();
        let p = b.params.get(i).ok_or(Stop::Fallback)?;
        let function = b.kind == BindingKind::Function;
        if matches!(p.arg, Arg::Dynamic(_)) {
            return Err(self.stop());
        }
        resolve_arg(self.e, self.inst, &p.arg, function)
            .map(|v| normal(self.e, v))
            .ok_or_else(|| self.stop())
    }

    /// The argument `i` the function or handler was called with:
    /// `undefined` when there is none.
    pub fn argv(&self, i: usize) -> Value {
        self.args
            .get(i)
            .map_or(Value::Undefined, |v| normal(self.e, v.clone()))
    }

    /// `v.name`.
    pub fn get(&self, v: &Value, name: &str) -> Result<Value, Stop> {
        let out = match v {
            Value::Object(o) => self.member(*o, name)?,
            Value::Map(fields) => record_field(fields, name).ok_or_else(|| self.stop())?,
            other => field(other, name).ok_or_else(|| self.stop())?,
        };
        Ok(normal(self.e, out))
    }

    fn member(&self, o: ObjectId, name: &str) -> Result<Value, Stop> {
        // A read after a write held back may not see what it would.
        if self.held.is_some() && self.effects.get() {
            return Err(Stop::Inconclusive);
        }
        let member = {
            let store = self.e.inner.store.borrow();
            match store.objects.get(o) {
                Some(h) => member_named(&h.meta, name, None),
                // A member of an object destroyed is undefined to a script.
                None => return Ok(Value::Undefined),
            }
        };
        match member.ok_or_else(|| self.stop())? {
            Member::Read(p) | Member::Leaf(p) => match self.e.try_read(o, p) {
                // A `list<T>` declared in QML is the property's own list to
                // a function that hands it on, not a copy.
                Ok(Value::List(_))
                    if self.binding().kind == BindingKind::Function
                        && self.e.script_list(o, p).is_some() =>
                {
                    Err(self.stop())
                }
                Ok(v) => Ok(v),
                Err(EngineError::DeadObject(_)) => Ok(Value::Undefined),
                Err(_) => Err(self.stop()),
            },
            Member::Parent => Ok(self.e.visual_parent(o).map_or(Value::Null, Value::Object)),
            // A group on its own is a JS object made for the occasion.
            Member::Group => Err(self.stop()),
        }
    }

    /// `target.name = v`.
    pub fn put(&self, target: &Value, name: &str, v: Value) -> Result<(), Stop> {
        let Value::Object(o) = target else {
            // A write to a member of a value is the script's to make, and
            // one to `null` throws.
            return Err(self.stop());
        };
        let p = {
            let store = self.e.inner.store.borrow();
            store
                .objects
                .get(*o)
                .and_then(|h| writable_of(&h.meta, name))
        };
        let p = p.ok_or_else(|| self.stop())?;
        self.set(Obj(*o), Prop(p), v)
    }

    /// `v[i]`.
    pub fn index(&self, v: &Value, i: &Value) -> Result<Value, Stop> {
        if let Value::String(name) = i
            && !matches!(v, Value::List(_) | Value::String(_))
        {
            return self.get(v, name);
        }
        element(v, i)
            .map(|v| normal(self.e, v))
            .ok_or_else(|| self.stop())
    }

    /// A function the engine has in Rust, as tier 1 calls it.
    pub fn builtin(&self, f: Builtin, args: &[Value]) -> Result<Value, Stop> {
        builtin(self.e, f, args)
            .map(|v| normal(self.e, v))
            .ok_or_else(|| self.stop())
    }

    pub fn bin(&self, op: BinaryOp, a: &Value, b: &Value) -> Result<Value, Stop> {
        binary(op, a, b).ok_or_else(|| self.stop())
    }

    pub fn unary(&self, op: UnaryOp, v: &Value) -> Result<Value, Stop> {
        unary(op, v).ok_or_else(|| self.stop())
    }

    /// `a === b`, or `a == b` when not `strict`.
    pub fn eq(&self, a: &Value, b: &Value, strict: bool) -> Result<bool, Stop> {
        equals(a, b, strict).ok_or_else(|| self.stop())
    }

    /// A template's parts, each as a string.
    pub fn concat(&self, parts: &[Value]) -> Result<Value, Stop> {
        crate::incubator::tier1::concat(parts).ok_or_else(|| self.stop())
    }

    /// `ToNumber(v)` where the code needs a number of its own (a loop's
    /// count): what has none is the script's.
    pub fn number(&self, v: &Value) -> Result<f64, Stop> {
        crate::incubator::tier1::to_number(v).ok_or_else(|| self.stop())
    }

    /// `Date.now()`. A dry run on a clock that is not pinned reads
    /// another time than the run it is compared with.
    pub fn now(&self) -> Result<Value, Stop> {
        if self.held.is_some() && self.e.wall_clock_ms().is_none() {
            return Err(Stop::Inconclusive);
        }
        Ok(Value::Real(self.e.wall_ms()))
    }

    /// `$is(s, p)` of a `match`, for a pattern that is a value: the two
    /// compared as `Object.is` does. A pattern that is an object or a
    /// function may have a matcher of its own, which is the script's.
    pub fn is(&self, s: &Value, p: &Value) -> Result<bool, Stop> {
        let number = |v: &Value| match v {
            Value::Int(_) | Value::Real(_) | Value::Enum(_) => {
                crate::incubator::tier1::to_number(v)
            }
            _ => None,
        };
        if matches!(s, Value::Js(_)) {
            return Err(self.stop());
        }
        match p {
            Value::Int(_) | Value::Real(_) | Value::Enum(_) => {
                let p = number(p).ok_or_else(|| self.stop())?;
                Ok(match number(s) {
                    // NaN is itself, and the two zeros are not each other.
                    Some(x) => {
                        (x.is_nan() && p.is_nan())
                            || (x == p && x.is_sign_negative() == p.is_sign_negative())
                    }
                    None => false,
                })
            }
            Value::String(_) | Value::Bool(_) | Value::Undefined | Value::Null => {
                self.eq(s, p, true)
            }
            _ => Err(self.stop()),
        }
    }

    /// `key in obj`.
    pub fn has(&self, obj: &Value, key: &Value) -> Result<bool, Stop> {
        let Value::String(name) = key else {
            return Err(self.stop());
        };
        match obj {
            // An object's own fields, and what every object inherits.
            Value::Map(fields) => Ok(fields.iter().any(|(k, _)| k.as_str() == name.as_str())
                || record_field(fields, name).is_none()),
            Value::Object(o) => {
                let store = self.e.inner.store.borrow();
                let meta = &store.objects.get(*o).ok_or_else(|| self.stop())?.meta;
                if member_named(meta, name, None).is_some()
                    || meta.method_index(name).is_some()
                    || meta.signal_index(name).is_some()
                {
                    Ok(true)
                } else {
                    // What else the object's script face has is not known
                    // here.
                    Err(self.stop())
                }
            }
            _ => Err(self.stop()),
        }
    }

    /// The items `for of` and an array's callbacks go through: of an
    /// array; anything else iterates as the script says.
    pub fn items(&self, v: &Value) -> Result<Vec<Value>, Stop> {
        match v {
            Value::List(items) => Ok(items.iter().map(|v| normal(self.e, v.clone())).collect()),
            _ => Err(self.stop()),
        }
    }

    /// `recv.name(args)`. `used`: what the call gives is read.
    pub fn call(
        &self,
        recv: &Value,
        name: &str,
        args: &[Value],
        used: bool,
    ) -> Result<Value, Stop> {
        match recv {
            Value::Object(o) => self.call_on(*o, name, args, used),
            Value::List(items) => list_method(items, name, args).ok_or_else(|| self.stop()),
            other => {
                let f = method_builtin(name)
                    .filter(|f| builtin_takes(*f, other))
                    .ok_or_else(|| self.stop())?;
                let mut all = Vec::with_capacity(args.len() + 1);
                all.push(other.clone());
                all.extend_from_slice(args);
                self.builtin(f, &all)
            }
        }
    }

    fn call_on(&self, o: ObjectId, name: &str, args: &[Value], used: bool) -> Result<Value, Stop> {
        enum Callee {
            Signal(crate::ids::SignalIndex),
            Native(MethodIndex),
            Script(MethodIndex),
        }
        let callee = {
            let store = self.e.inner.store.borrow();
            let Some(h) = store.objects.get(o) else {
                return Err(self.stop());
            };
            let meta = &h.meta;
            if meta.property_index(name).is_some() {
                // A function a property holds is the script's.
                return Err(self.stop());
            }
            if let Some(m) = meta.method_index(name) {
                match meta.method(m) {
                    Some(info) if info.thunk.is_some() => Callee::Native(m),
                    Some(_) => Callee::Script(m),
                    None => return Err(self.stop()),
                }
            } else {
                match meta.signal_index(name) {
                    Some(s) if meta.signal_is_script(s) => Callee::Signal(s),
                    _ => return Err(self.stop()),
                }
            }
        };
        match callee {
            Callee::Signal(s) => self.emit(Obj(o), Sig(s), args).map(|()| Value::Undefined),
            Callee::Native(m) if self.held.is_some() => {
                if used {
                    // What it gives is not known without running it.
                    return Err(Stop::Inconclusive);
                }
                if let Some(held) = &self.held {
                    held.borrow_mut().push(Effect::Call(o, m, args.to_vec()));
                }
                self.effects.set(true);
                Ok(Value::Undefined)
            }
            Callee::Script(m) if self.held.is_some() => self.dry_call(o, m, args),
            Callee::Native(m) => {
                self.e.aot_spy_call(o, m, args);
                let nested = self.e.aot_nested();
                let done = self.invoke(o, m, args);
                drop(nested);
                done
            }
            Callee::Script(m) => self.invoke(o, m, args),
        }
    }

    /// A call that runs, as a script's: an exception in what it runs is
    /// this code's, which stops.
    fn invoke(&self, o: ObjectId, m: MethodIndex, args: &[Value]) -> Result<Value, Stop> {
        let before = self.stop();
        let faults = &self.e.inner.faults;
        let outer = faults.propagate.replace(true);
        faults.thrown.set(false);
        faults.thrown_message.take();
        let done = self.e.invoke(o, m, args);
        faults.propagate.set(outer);
        let thrown = faults.thrown.take();
        match done {
            // Nothing ran.
            Err(EngineError::DeadObject(_) | EngineError::UnknownMethod { .. }) => Err(before),
            Ok(v) if !thrown => {
                self.effects.set(true);
                Ok(normal(self.e, v))
            }
            _ => {
                self.effects.set(true);
                Err(self.stop())
            }
        }
    }

    /// A function declared in QML, in a dry run: its own compiled code
    /// runs here, its effects held with this run's.
    fn dry_call(&self, o: ObjectId, m: MethodIndex, args: &[Value]) -> Result<Value, Stop> {
        let Some((inst, expr)) = self.e.installed_function(o, m) else {
            return Err(Stop::Inconclusive);
        };
        if self.depth >= MAX_DEPTH {
            return Err(Stop::Inconclusive);
        }
        let Some(linked) = self.e.aot_linked(&inst.file) else {
            return Err(Stop::Inconclusive);
        };
        let Some(code) = linked.file.exprs.get(expr.index()).copied().flatten() else {
            return Err(Stop::Inconclusive);
        };
        let held = self
            .held
            .as_ref()
            .map(|h| core::mem::take(&mut *h.borrow_mut()));
        let inner = Frame {
            e: self.e,
            inst: &inst,
            linked,
            args,
            expr,
            depth: self.depth + 1,
            effects: Cell::new(self.effects.get()),
            held: held.map(RefCell::new),
        };
        let done = code(&inner);
        if let (Some(mine), Some(theirs)) = (&self.held, inner.held) {
            *mine.borrow_mut() = theirs.into_inner();
        }
        self.effects.set(inner.effects.get());
        match done {
            Ok(v) => Ok(v),
            // It did nothing more than this run had.
            Err(Stop::Fallback) => Err(self.stop()),
            Err(stop) => Err(stop),
        }
    }
}

/// The builtin a method of a string or a number is.
fn method_builtin(name: &str) -> Option<Builtin> {
    Some(match name {
        "toFixed" => Builtin::ToFixed,
        "toString" => Builtin::ToString,
        "toUpperCase" => Builtin::ToUpperCase,
        "toLowerCase" => Builtin::ToLowerCase,
        "trim" => Builtin::Trim,
        "arg" => Builtin::Arg,
        _ => return None,
    })
}

/// The methods of an array that make a new value and change nothing.
fn list_method(items: &Arc<Vec<Value>>, name: &str, args: &[Value]) -> Option<Value> {
    let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Undefined);
    // An index argument as `ToIntegerOrInfinity` makes it, from the end
    // when negative, clamped to the array.
    let at = |v: Option<&Value>, usual: usize| -> Option<usize> {
        let len = items.len() as f64;
        let n = match v {
            None | Some(Value::Undefined) => return Some(usual),
            Some(Value::Real(n)) => *n,
            Some(_) => return None,
        };
        let n = if n.is_nan() { 0.0 } else { libm::trunc(n) };
        let n = if n < 0.0 {
            (len + n).max(0.0)
        } else {
            n.min(len)
        };
        Some(n as usize)
    };
    match name {
        "indexOf" | "includes" => {
            let want = arg(0);
            let from = at(args.get(1), 0)?;
            let found = items
                .iter()
                .skip(from)
                .position(|v| {
                    if name == "includes" {
                        same_value_zero(v, &want)
                    } else {
                        equals(v, &want, true) == Some(true)
                    }
                })
                .map(|i| i + from);
            Some(if name == "includes" {
                Value::Bool(found.is_some())
            } else {
                Value::Real(found.map_or(-1.0, |i| i as f64))
            })
        }
        "slice" => {
            let start = at(args.first(), 0)?;
            let end = at(args.get(1), items.len())?;
            Some(Value::list(
                items.get(start..end.max(start)).unwrap_or(&[]).to_vec(),
            ))
        }
        "concat" => {
            let mut out = items.as_ref().clone();
            for a in args {
                match a {
                    Value::List(more) => out.extend(more.iter().cloned()),
                    Value::Js(_) => return None,
                    other => out.push(other.clone()),
                }
            }
            Some(Value::list(out))
        }
        "join" => {
            let sep = match args.first() {
                None | Some(Value::Undefined) => Atom::intern(","),
                Some(Value::String(s)) => s.clone(),
                Some(_) => return None,
            };
            let mut parts = Vec::with_capacity(items.len() * 2);
            for (i, v) in items.iter().enumerate() {
                if i > 0 {
                    parts.push(Value::String(sep.clone()));
                }
                // `null` and `undefined` join as nothing.
                if !v.is_nullish() {
                    parts.push(v.clone());
                }
            }
            crate::incubator::tier1::concat(&parts)
        }
        _ => None,
    }
}

/// `SameValueZero`: `===`, but NaN is itself.
fn same_value_zero(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Real(x), Value::Real(y)) if x.is_nan() && y.is_nan() => true,
        _ => equals(a, b, true) == Some(true),
    }
}

/// Values the code makes.
pub mod make {
    use super::*;

    /// `[a, b, …]`.
    pub fn list<const N: usize>(items: [Value; N]) -> Value {
        Value::list(Vec::from(items))
    }

    /// `{ a: …, b: … }`.
    pub fn record<const N: usize>(fields: [(&'static str, Value); N]) -> Value {
        Value::map(fields.into_iter().map(|(k, v)| (Atom::intern(k), v)))
    }

    /// `items.push(v)` on an array the code made and holds alone.
    pub fn push(items: &mut Value, v: Value) -> Value {
        if let Value::List(list) = items {
            let list = Arc::make_mut(list);
            list.push(v);
            Value::Real(list.len() as f64)
        } else {
            Value::Undefined
        }
    }

    /// A text of the code.
    pub fn text(s: &'static str) -> Value {
        Value::String(Atom::intern(s))
    }

    /// Whether a value is true to `if`, `&&`, `||` and `!`.
    pub fn truthy(v: &Value) -> bool {
        v.to_boolean()
    }

    /// Whether a value is `null` or `undefined`, to `??` and `?.`.
    pub fn nullish(v: &Value) -> bool {
        v.is_nullish()
    }
}
