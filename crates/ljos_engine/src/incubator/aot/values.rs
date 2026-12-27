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

use alloc::borrow::Cow;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_ir::{Arg, BindingKind, CompIdx};
use ljos_ir::{BinaryOp, Builtin, UnaryOp};
#[cfg(feature = "js")]
use ljos_js::JsRef;

use super::{By, Effect, Frame, Look, Obj, Prop, Sig};
use crate::aot::Stop;
use crate::atom::Atom;
use crate::error::EngineError;
use crate::ids::{MethodIndex, ObjectId, PropIndex};
use crate::incubator::tier1::{
    Member, binary, builtin, builtin_takes, element, equals, field, member_named, record_field,
    resolve_arg, signed_zero, unary, writable_of,
};
#[cfg(feature = "js")]
use crate::js_common::u64_to_obj;
use crate::meta::MemberIndex;
#[cfg(feature = "js")]
use crate::types::TypeTag;
use crate::value::Value;

/// How deep functions run inside one another in a dry run before it is
/// given up: one that calls itself goes on until JavaScript says so.
const MAX_DEPTH: u8 = 16;

/// What code reads, writes and calls members through where it is not the
/// expression's own ([`Frame::own`], [`Frame::script`]): which property a
/// name means depends on whose code has it.
#[derive(Clone, Copy, Debug)]
pub struct Own<'a, 'f> {
    f: &'a Frame<'f>,
    by: By,
}

impl Own<'_, '_> {
    /// [`Frame::get`].
    pub fn get(self, v: &Value, name: &str) -> Result<Value, Stop> {
        self.f.get_as(self.by, v, name, false)
    }

    /// [`Frame::peek`].
    pub fn peek(self, v: &Value, name: &str) -> Result<Value, Stop> {
        self.f.get_as(self.by, v, name, true)
    }

    /// [`Frame::hand`].
    pub fn hand(self, v: &Value, name: &str) -> Result<Value, Stop> {
        let got = self.peek(v, name)?;
        if let (Value::Object(o), Value::List(_)) = (v, &got)
            && self.f.binding().kind == BindingKind::Function
            && self.declared_list(*o, name)
        {
            self.f.handed.borrow_mut().push(got.clone());
        }
        self.f.note_read(v, name, self.by, &got);
        Ok(got)
    }

    /// [`Frame::look`].
    pub fn look(self, v: &Value, name: &str) -> Result<(Value, Look), Stop> {
        let got = self.peek(v, name)?;
        let look = match (v, &got) {
            (Value::Object(o), Value::List(_)) if self.declared_list(*o, name) => {
                Look(Some(self.f.writes.get()))
            }
            _ => Look(None),
        };
        Ok((got, look))
    }

    /// [`Frame::put`].
    pub fn put(self, target: &Value, name: &str, v: Value) -> Result<(), Stop> {
        let f = self.f;
        let Value::Object(id) = *target else {
            // A write to a member of a value is the script's to make, and
            // one to `null` throws.
            return Err(f.stop());
        };
        let o = Obj { id, by: self.by };
        let p = {
            let store = f.e.inner.store.borrow();
            (store.objects.get(id)).and_then(|h| writable_of(&h.meta, f.level(o, &h.meta), name))
        };
        let p = p.ok_or_else(|| f.stop())?;
        f.set(o, Prop(p), v)
    }

    /// [`Frame::call`].
    pub fn call(self, recv: &Value, name: &str, args: &[Value], used: bool) -> Result<Value, Stop> {
        match recv {
            Value::Object(id) => {
                let o = Obj {
                    id: *id,
                    by: self.by,
                };
                self.f.call_on(o, name, args, used)
            }
            _ => self.f.call(recv, name, args, used),
        }
    }

    /// [`Frame::index`].
    pub fn index(self, v: &Value, i: &Value) -> Result<Value, Stop> {
        if let Value::String(name) = i
            && !matches!(v, Value::List(_) | Value::String(_))
        {
            return self.get(v, name);
        }
        self.f.entry(v, i)
    }

    fn declared_list(self, id: ObjectId, name: &str) -> bool {
        let f = self.f;
        (f.member_property(Obj { id, by: self.by }, name))
            .is_some_and(|p| f.e.script_list(id, p).is_some())
    }
}

impl<'f> Frame<'f> {
    /// What a name written without an object is read through where it was
    /// found on the root of `component`, one outside the code's own.
    pub fn own(&self, component: u32) -> Own<'_, 'f> {
        Own {
            f: self,
            by: By::Outer(CompIdx(component)),
        }
    }

    /// What a script's function reads through, whichever expression calls
    /// it.
    pub fn script(&self) -> Own<'_, 'f> {
        Own {
            f: self,
            by: By::Script,
        }
    }

    fn plain(&self) -> Own<'_, 'f> {
        Own {
            f: self,
            by: By::Code,
        }
    }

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
        if self.held.is_some()
            && self.effects.get()
            && let Some(v) = self.held_param(&p.arg, function)?
        {
            return Ok(v);
        }
        let v = resolve_arg(self.e, self.inst, &p.arg, function, &self.doubles)
            .ok_or_else(|| self.stop())?;
        if matches!(v, Value::List(_))
            && let Some((o, p)) = self.e.arg_property(self.inst, &p.arg)
        {
            self.lists.note(&v, o, p);
        }
        Ok(v)
    }

    /// What a script function or a signal of a script's is given for
    /// `args`: a list of objects read from a property is that property's.
    pub(super) fn held_args<'v>(&self, args: &'v [Value]) -> Cow<'v, [Value]> {
        if self.lists.is_empty()
            || !args
                .iter()
                .any(|a| matches!(a, Value::List(_) | Value::Map(_)))
        {
            return Cow::Borrowed(args);
        }
        Cow::Owned(
            args.iter()
                .map(|a| self.lists.held(self.e, a.clone()))
                .collect(),
        )
    }

    /// The entries the property's list `v`, held in a `var`, has now.
    /// `None` for anything else.
    #[cfg(feature = "js")]
    fn entries_held(&self, v: &Value) -> Result<Option<Value>, Stop> {
        let Value::Js(h) = v else {
            return Ok(None);
        };
        let Some((o, p)) = h.0.as_list() else {
            return Ok(None);
        };
        self.may_look(&h.0)?;
        let items = self.e.live_list(o, p).unwrap_or_default();
        Ok(Some(self.taken_in(Value::List(items))))
    }

    #[cfg(not(feature = "js"))]
    #[allow(clippy::unused_self)]
    fn entries_held(&self, _v: &Value) -> Result<Option<Value>, Stop> {
        Ok(None)
    }

    /// Whether the property's list `r`, held in a `var`, can be read now:
    /// an effect held back may change it.
    #[cfg(feature = "js")]
    fn may_look(&self, r: &JsRef) -> Result<(), Stop> {
        let Some((o, p)) = r.as_list() else {
            return Ok(());
        };
        match self.held_read(u64_to_obj(o), PropIndex(p), false)? {
            Some(_) => Err(Stop::Unknown),
            None => Ok(()),
        }
    }

    /// A parameter read in a run whose writes are held: a property's is
    /// the last write held back to it, as the run would read it once
    /// made. One that names a property some other way (a context's, an
    /// outer component's) is not known here, so the code is the script's.
    fn held_param(&self, arg: &Arg, function: bool) -> Result<Option<Value>, Stop> {
        match arg {
            Arg::Property { object, name } => {
                let o = self.inst.resolve(*object).ok_or(Stop::Unknown)?;
                let of = self.inst.named_in(object.component);
                let p = (self.e.member_from(of, o, name))
                    .and_then(MemberIndex::property)
                    .ok_or(Stop::Unknown)?;
                match self.held_read(o, p, false)? {
                    // The property's own list, handed on, is a write's.
                    Some(Value::List(_)) if function && self.e.script_list(o, p).is_some() => {
                        Err(Stop::Unknown)
                    }
                    Some(v) => Ok(Some(self.taken_in(v))),
                    None => Ok(None),
                }
            }
            Arg::Object(_) | Arg::Singleton(_) => Ok(None),
            _ => Err(Stop::Unknown),
        }
    }

    /// The argument `i` the function or handler was called with:
    /// `undefined` when there is none.
    pub fn argv(&self, i: usize) -> Value {
        self.args
            .get(i)
            .map_or(Value::Undefined, |v| self.received(v.clone()))
    }

    /// [`Frame::taken_in`] for what another run gave this one, which may be
    /// a list that one read from a property.
    fn received(&self, v: Value) -> Value {
        let from = self.lists.from(&v);
        let v = self.taken_in(v);
        self.lists.follow(&v, from);
        v
    }

    /// Notes `got`, read as `v.name`, when it is a property's list.
    fn note_read(&self, v: &Value, name: &str, by: By, got: &Value) {
        if let (Value::Object(id), Value::List(_)) = (v, got)
            && let Some(p) = self.member_property(Obj { id: *id, by }, name)
        {
            self.lists.note(got, *id, p);
        }
    }

    /// `v.name`.
    pub fn get(&self, v: &Value, name: &str) -> Result<Value, Stop> {
        self.plain().get(v, name)
    }

    /// `v.name` where the code only looks into what it reads: a list a QML
    /// property declares is read as a copy, which nothing there can tell
    /// from the property's own list.
    pub fn peek(&self, v: &Value, name: &str) -> Result<Value, Stop> {
        self.plain().peek(v, name)
    }

    /// `v.name` handed to a script module's function: read as [`peek`]
    /// reads it, and a list a QML property declares is noted, so that
    /// [`handed_back`] can tell whether the copy could have been told from
    /// the property's own list.
    ///
    /// [`peek`]: Frame::peek
    /// [`handed_back`]: Frame::handed_back
    pub fn hand(&self, v: &Value, name: &str) -> Result<Value, Stop> {
        self.plain().hand(v, name)
    }

    /// `v.name` where the code looks into what it reads while it goes on
    /// running (`for (… of v.name)`, `v.name[key]`, `v.name.map(…)`):
    /// read as [`peek`] reads it, with what [`still`] needs to tell
    /// whether the copy of a list a QML property declares could since have
    /// been told from the property's own.
    ///
    /// [`peek`]: Frame::peek
    /// [`still`]: Frame::still
    pub fn look(&self, v: &Value, name: &str) -> Result<(Value, Look), Stop> {
        self.plain().look(v, name)
    }

    /// Where code that [`look`]ed into a declared list goes on: the
    /// script's own list is that property's, which a write made since,
    /// or a handler or function run since, may have changed. The code is
    /// then the script's.
    ///
    /// [`look`]: Frame::look
    pub fn still(&self, look: Look) -> Result<(), Stop> {
        match look.0 {
            Some(writes) if writes != self.writes.get() => Err(self.stop()),
            _ => Ok(()),
        }
    }

    /// The property `o.name` reads.
    fn member_property(&self, o: Obj, name: &str) -> Option<PropIndex> {
        let store = self.e.inner.store.borrow();
        let meta = &store.objects.get(o.id)?.meta;
        match member_named(meta, self.level(o, meta), name, None)? {
            Member::Read(p) | Member::Leaf(p) => Some(p),
            Member::Parent | Member::Group | Member::Missing => None,
        }
    }

    /// Where a call that may hand declared lists on starts: what has been
    /// made, and what has been handed, so far.
    pub fn mark(&self) -> (u32, usize) {
        (self.writes.get(), self.handed.borrow().len())
    }

    /// What a script module's function gave, called since `mark`. A list
    /// handed to it went in as a copy; the script would have handed the
    /// property's own list, which a write made while it ran changes and
    /// which, given back, is that list and no copy. Either way the call is
    /// the script's.
    pub fn handed_back(&self, (writes, at): (u32, usize), back: Value) -> Result<Value, Stop> {
        let handed: Vec<Value> = self.handed.borrow_mut().drain(at..).collect();
        if handed.is_empty() {
            return Ok(back);
        }
        if self.writes.get() != writes || handed.iter().any(|h| shares(&back, h)) {
            return Err(self.stop());
        }
        Ok(back)
    }

    fn get_as(&self, by: By, v: &Value, name: &str, peek: bool) -> Result<Value, Stop> {
        match v {
            Value::Object(id) => {
                let o = Obj { id: *id, by };
                let got = self.taken_in(self.member(o, name, peek)?);
                if !peek {
                    self.note_read(v, name, by, &got);
                }
                Ok(got)
            }
            // A field of a record is what the code put there, or what was
            // made normal as the record was read from a property.
            Value::Map(fields) => record_field(fields, name).ok_or_else(|| self.stop()),
            #[cfg(feature = "js")]
            Value::Js(h) if name == "length" && h.0.as_list().is_some() => {
                self.may_look(&h.0)?;
                let len = self.e.held_len(&h.0).ok_or_else(|| self.stop())?;
                Ok(Value::Real(len as f64))
            }
            other => field(other, name)
                .map(|v| self.taken_in(v))
                .ok_or_else(|| self.stop()),
        }
    }

    fn member(&self, obj: Obj, name: &str, peek: bool) -> Result<Value, Stop> {
        let o = obj.id;
        // What the cross-check reads after a write it held back may not be
        // what a script would.
        if self.checking && self.held.is_some() && self.effects.get() {
            return Err(Stop::Inconclusive);
        }
        let member = {
            let store = self.e.inner.store.borrow();
            match store.objects.get(o) {
                Some(h) => member_named(&h.meta, self.level(obj, &h.meta), name, None),
                // A member of an object destroyed is undefined to a script.
                None => return Ok(Value::Undefined),
            }
        };
        match member.ok_or_else(|| self.stop())? {
            Member::Read(p) | Member::Leaf(p) => match self.held_read(o, p, false)? {
                Some(v) => Ok(v),
                None => self.read_member(o, p, peek),
            },
            Member::Parent if self.asks_script() => Err(Stop::Unknown),
            Member::Parent => Ok(self.e.visual_parent(o).map_or(Value::Null, Value::Object)),
            // A group on its own is a JS object made for the occasion.
            Member::Group => Err(self.stop()),
            Member::Missing => Ok(Value::Undefined),
        }
    }

    fn read_member(&self, o: ObjectId, p: PropIndex, peek: bool) -> Result<Value, Stop> {
        match self.e.try_read(o, p) {
            // A `list<T>` declared in QML is the property's own list to a
            // function that hands it on, not a copy.
            Ok(Value::List(_))
                if !peek
                    && self.binding().kind == BindingKind::Function
                    && self.e.script_list(o, p).is_some() =>
            {
                Err(self.stop())
            }
            // An alias of a group, which JavaScript has as an object.
            Ok(v) if self.e.read_a_group(&v, o, p) => Err(self.stop()),
            Ok(v) => Ok(v),
            Err(EngineError::DeadObject(_)) => Ok(Value::Undefined),
            Err(_) => Err(self.stop()),
        }
    }

    /// `v.Name` where `name` is a type of `module`, as `__ljos_att` reads
    /// it: what the type attaches to the object `v`, made at its first use,
    /// and else a member by the name.
    pub fn attached(&self, v: &Value, module: &str, name: &str) -> Result<Value, Stop> {
        // An effect held back may be what gives the object its attached one.
        if self.held.is_some() && self.effects.get() {
            return Err(Stop::Unknown);
        }
        let found = match v {
            Value::Object(o) => self.e.attached_by_name(*o, module, name),
            _ => None,
        };
        match found {
            Some(a) => Ok(Value::Object(a)),
            None => self.get(v, name),
        }
    }

    /// `target.name = v`.
    pub fn put(&self, target: &Value, name: &str, v: Value) -> Result<(), Stop> {
        self.plain().put(target, name, v)
    }

    /// `v[i]`.
    pub fn index(&self, v: &Value, i: &Value) -> Result<Value, Stop> {
        self.plain().index(v, i)
    }

    /// What `v` has at `i`, which is not the name of a member.
    fn entry(&self, v: &Value, i: &Value) -> Result<Value, Stop> {
        #[cfg(feature = "js")]
        if let (Value::Js(h), Value::Real(n)) = (v, i)
            && h.0.as_list().is_some()
            && n.fract() == 0.0
            && (0.0..=f64::from(u32::MAX)).contains(n)
        {
            self.may_look(&h.0)?;
            return (self.e.held_entry(&h.0, *n as usize))
                .map(|v| self.taken_in(v))
                .ok_or_else(|| self.stop());
        }
        // An element is what the code put there, -0 with its sign: a list
        // read from a property was made normal as it was read.
        element(v, i).ok_or_else(|| self.stop())
    }

    /// A function the engine has in Rust, as tier 1 calls it.
    pub fn builtin(&self, f: Builtin, args: &[Value]) -> Result<Value, Stop> {
        // Text is in the language it is asked for in, which an effect held
        // back may change.
        if matches!(
            f,
            Builtin::QsTr
                | Builtin::QsTranslate
                | Builtin::QsTrId
                | Builtin::Message
                | Builtin::Arg
        ) && self.may_have_stirred()
        {
            return Err(Stop::Unknown);
        }
        // What a builtin makes is a value of the code's, as tier 1 has it:
        // `Math.round(-0.4)` is -0.
        builtin(self.e, f, args).ok_or_else(|| self.stop())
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

    /// The read of a script's constant that is an array or a record. One
    /// made again here is the same to compiled code, which can neither
    /// change nor compare one; where JavaScript runs, the script's own one
    /// may have been changed there, so the read is the script's. Without
    /// it, linked and kept off or not linked at all, the constant is the
    /// program's own: nothing below compiled code could read it instead.
    pub fn shared(&self) -> Result<(), Stop> {
        if self.e.without_js() {
            Ok(())
        } else {
            Err(self.stop())
        }
    }

    /// `Date.now()`. A dry run on a clock that is not pinned reads
    /// another time than the run it is compared with.
    pub fn now(&self) -> Result<Value, Stop> {
        if self.checking && self.held.is_some() && self.e.wall_clock_ms().is_none() {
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
                match member_named(meta, None, name, None) {
                    Some(Member::Missing) => Ok(false),
                    Some(_) => Ok(true),
                    None if meta.method_index(name).is_some()
                        || meta.signal_index(name).is_some() =>
                    {
                        Ok(true)
                    }
                    // What else the object's script face has is not known
                    // here.
                    None => Err(self.stop()),
                }
            }
            _ => Err(self.stop()),
        }
    }

    /// The items `for of` and an array's callbacks go through: of an
    /// array; anything else iterates as the script says.
    pub fn items(&self, v: &Value) -> Result<Vec<Value>, Stop> {
        match v {
            // As an element is read: what the code put there.
            Value::List(items) => Ok(items.as_ref().clone()),
            _ => match self.entries_held(v)? {
                Some(Value::List(items)) => Ok(items.as_ref().clone()),
                _ => Err(self.stop()),
            },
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
            Value::Object(id) => {
                let o = Obj {
                    id: *id,
                    by: By::Code,
                };
                self.call_on(o, name, args, used)
            }
            Value::List(items) => list_method(items, name, args).ok_or_else(|| self.stop()),
            Value::String(s) if TEXT_METHODS.contains(&name) => {
                text_method(s.as_str(), name, args).ok_or_else(|| self.stop())
            }
            other => {
                if let Some(entries) = self.entries_held(other)? {
                    return self.call(&entries, name, args, used);
                }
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

    fn call_on(&self, obj: Obj, name: &str, args: &[Value], used: bool) -> Result<Value, Stop> {
        let o = obj.id;
        enum Callee {
            Signal(crate::ids::SignalIndex),
            Native {
                m: MethodIndex,
                reads_only: bool,
                /// Whether it takes an argument as it is passed.
                #[cfg(feature = "js")]
                as_passed: bool,
            },
            Script(MethodIndex),
        }
        let callee = {
            let store = self.e.inner.store.borrow();
            let Some(h) = store.objects.get(o) else {
                return Err(self.stop());
            };
            let meta = &h.meta;
            match meta.member_seen(self.level(obj, meta), name) {
                Some(MemberIndex::Method(m)) => match meta.method(m) {
                    Some(info) if info.thunk.is_some() => Callee::Native {
                        m,
                        reads_only: info.only_reads(args),
                        #[cfg(feature = "js")]
                        as_passed: info
                            .params
                            .iter()
                            .any(|(_, t)| matches!(t, TypeTag::AsPassed)),
                    },
                    Some(_) => Callee::Script(m),
                    None => return Err(self.stop()),
                },
                Some(MemberIndex::Signal(s)) if meta.signal_is_script(s) => Callee::Signal(s),
                // A function a property holds is the script's.
                _ => return Err(self.stop()),
            }
        };
        // A signal's are looked at as it is emitted.
        let handed;
        let args = match callee {
            Callee::Signal(_) => args,
            _ => {
                handed = self.handed_on(args)?;
                &handed[..]
            }
        };
        #[cfg(feature = "js")]
        let passed;
        #[cfg(feature = "js")]
        let args = match callee {
            Callee::Native {
                m, as_passed: true, ..
            } if !self.e.without_js() => {
                passed = self.passed_to(o, m, args);
                &passed[..]
            }
            _ => args,
        };
        match callee {
            Callee::Signal(s) => self.emit(obj, Sig(s), args).map(|()| Value::Undefined),
            Callee::Native {
                m,
                reads_only: true,
                ..
            } => {
                // It would look at what an effect held back has not made.
                if self.held.is_some() && self.effects.get() {
                    return Err(Stop::Unknown);
                }
                self.invoke(o, m, args, true)
            }
            Callee::Native { m, .. } if self.held.is_some() => {
                if used {
                    // What it gives is not known without running it.
                    return Err(Stop::Unknown);
                }
                if let Some(held) = &self.held {
                    let call = Effect::Call(o, m, args.to_vec());
                    held.borrow_mut().effects.push(call);
                }
                self.made();
                Ok(Value::Undefined)
            }
            Callee::Script(_) if args.iter().any(holds_signed_zero) => Err(self.stop()),
            Callee::Script(m) if self.held.is_some() => self.dry_call(o, m, &self.held_args(args)),
            Callee::Native { m, .. } => {
                self.e.aot_spy_call(o, m, args);
                let nested = self.e.aot_nested();
                let done = self.invoke(o, m, args, false);
                drop(nested);
                done
            }
            Callee::Script(m) => self.invoke(o, m, &self.held_args(args), false),
        }
    }

    /// The arguments of a call of the native `m` of `o`, those it takes as
    /// they are passed as [`as_passed`](crate::incubator::lists_read::ListsRead::as_passed) has them.
    #[cfg(feature = "js")]
    fn passed_to(&self, o: ObjectId, m: MethodIndex, args: &[Value]) -> Vec<Value> {
        let meta = self.e.meta_of(o);
        let params = (meta.as_ref())
            .and_then(|meta| meta.method(m))
            .map_or(&[][..], |info| &info.params[..]);
        args.iter()
            .enumerate()
            .map(|(i, a)| match params.get(i) {
                Some((_, TypeTag::AsPassed)) => self.lists.as_passed(self.e, a),
                _ => a.clone(),
            })
            .collect()
    }

    /// A call that runs, as a script's: an exception in what it runs is
    /// this code's, which stops. `reads_only`: a native method that is
    /// known to make nothing.
    fn invoke(
        &self,
        o: ObjectId,
        m: MethodIndex,
        args: &[Value],
        reads_only: bool,
    ) -> Result<Value, Stop> {
        // Whether there is anything to run is asked first: an error of
        // the same kind out of the call itself comes after a native
        // method ran, which may have done something.
        let there = {
            let store = self.e.inner.store.borrow();
            store
                .objects
                .get(o)
                .is_some_and(|h| h.meta.method(m).is_some())
        };
        if !there {
            return Err(self.stop());
        }
        let faults = &self.e.inner.faults;
        let outer = faults.propagate.replace(true);
        faults.thrown.set(false);
        faults.thrown_message.take();
        let done = self.e.invoke(o, m, args);
        faults.propagate.set(outer);
        let thrown = faults.thrown.take();
        if !reads_only {
            self.made();
        }
        match done {
            Ok(v) if !thrown => Ok(self.received(v)),
            _ => Err(Stop::Thrown),
        }
    }

    /// A function declared in QML, in a dry run: its own compiled code
    /// runs here, its effects held with this run's.
    fn dry_call(&self, o: ObjectId, m: MethodIndex, args: &[Value]) -> Result<Value, Stop> {
        let Some((inst, expr)) = self.e.installed_function(o, m) else {
            return Err(Stop::Unknown);
        };
        if self.depth >= MAX_DEPTH {
            return Err(Stop::Unknown);
        }
        let Some(linked) = self.e.aot_linked(&inst.file) else {
            return Err(Stop::Unknown);
        };
        let Some(code) = linked.file.exprs.get(expr.index()).copied().flatten() else {
            return Err(Stop::Unknown);
        };
        let held = self
            .held
            .as_ref()
            .map(|h| core::mem::take(&mut *h.borrow_mut()));
        let scope = self.lists.scope();
        let inner = Frame {
            e: self.e,
            inst: &inst,
            linked,
            args,
            expr,
            depth: self.depth + 1,
            effects: Cell::new(self.effects.get()),
            writes: Cell::new(self.writes.get()),
            handed: RefCell::default(),
            lists: self.lists,
            held: held.map(RefCell::new),
            checking: self.checking,
            // What it is given and gives back is this run's numbers.
            doubles: self.doubles.clone(),
            // One clock for the whole run: a function's loops spend its time.
            turns: Cell::new(self.turns.get()),
            since: Cell::new(self.since.get()),
        };
        let done = code(&inner);
        self.turns.set(inner.turns.get());
        self.since.set(inner.since.get());
        self.doubles.note_all(&inner.doubles);
        if let (Some(mine), Some(theirs)) = (&self.held, inner.held) {
            *mine.borrow_mut() = theirs.into_inner();
        }
        self.effects.set(inner.effects.get());
        self.writes.set(inner.writes.get());
        match done {
            Ok(v) => {
                let v = self.lists.held(self.e, v);
                scope.give_back(&v);
                Ok(v)
            }
            // It did nothing more than this run had.
            Err(Stop::Fallback) => Err(self.stop()),
            Err(stop) => Err(stop),
        }
    }
}

/// Whether `v` holds, anywhere inside it, a list or a record `handed`
/// holds or is: what the code made of a copy is not that copy.
fn shares(v: &Value, handed: &Value) -> bool {
    let inside = |v: &Value| match v {
        Value::List(items) => items.iter().any(|i| shares(i, handed)),
        Value::Map(fields) => fields.iter().any(|(_, f)| shares(f, handed)),
        _ => false,
    };
    same(v, handed) || inside(v)
}

/// Whether `v` is `handed` or one of the lists and records inside it.
fn same(v: &Value, handed: &Value) -> bool {
    let this = match (v, handed) {
        (Value::List(a), Value::List(b)) => Arc::ptr_eq(a, b),
        (Value::Map(a), Value::Map(b)) => Arc::ptr_eq(a, b),
        _ => false,
    };
    this || match handed {
        Value::List(items) => items.iter().any(|h| same(v, h)),
        Value::Map(fields) => fields.iter().any(|(_, h)| same(v, h)),
        _ => false,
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

/// The methods a string has of those an array runs in [`list_method`].
const TEXT_METHODS: &[&str] = &["slice", "indexOf", "includes", "concat", "split"];

/// [`TEXT_METHODS`] on a string, counted in the UTF-16 code units the
/// standard counts in. `None` where the answer is not known here (an
/// argument that is not a string or a number, half of a surrogate pair,
/// which no Rust string holds): the script gives it.
fn text_method(s: &str, name: &str, args: &[Value]) -> Option<Value> {
    let units: Vec<u16> = s.encode_utf16().collect();
    let len = units.len() as f64;
    // `ToIntegerOrInfinity` of an argument; `None` inside: not given.
    let int = |v: Option<&Value>| -> Option<Option<f64>> {
        match v {
            None | Some(Value::Undefined) => Some(None),
            Some(Value::Real(n)) if n.is_nan() => Some(Some(0.0)),
            Some(Value::Real(n)) => Some(Some(libm::trunc(*n))),
            Some(_) => None,
        }
    };
    match name {
        "slice" => {
            // From the end when negative, clamped to the text.
            let at = |n: Option<f64>, usual: usize| match n {
                None => usual,
                Some(n) if n < 0.0 => (len + n).max(0.0) as usize,
                Some(n) => n.min(len) as usize,
            };
            let start = at(int(args.first())?, 0);
            let end = at(int(args.get(1))?, units.len());
            let part = units.get(start..end.max(start)).unwrap_or(&[]);
            let part = alloc::string::String::from_utf16(part).ok()?;
            Some(Value::String(Atom::intern(&part)))
        }
        "indexOf" | "includes" => {
            let Some(Value::String(want)) = args.first() else {
                return None;
            };
            let want: Vec<u16> = want.as_str().encode_utf16().collect();
            // Unlike an array's, a string's start is clamped, never taken
            // from the end.
            let from = int(args.get(1))?.map_or(0, |n| n.clamp(0.0, len) as usize);
            let found = if want.is_empty() {
                Some(from)
            } else {
                units[from..]
                    .windows(want.len())
                    .position(|w| w == want.as_slice())
                    .map(|i| i + from)
            };
            Some(if name == "includes" {
                Value::Bool(found.is_some())
            } else {
                Value::Real(found.map_or(-1.0, |i| i as f64))
            })
        }
        "concat" => {
            let mut out = alloc::string::String::from(s);
            for a in args {
                // Another value's text is the script's to make.
                let Value::String(more) = a else {
                    return None;
                };
                out.push_str(more.as_str());
            }
            Some(Value::String(Atom::intern(&out)))
        }
        "split" => {
            // `ToUint32` of a limit that is one; another is the script's.
            let most = match int(args.get(1))? {
                None => u32::MAX,
                Some(n) if (0.0..=f64::from(u32::MAX)).contains(&n) => n as u32,
                Some(_) => return None,
            };
            let part = |units: &[u16]| {
                let part = alloc::string::String::from_utf16(units).ok()?;
                Some(Value::String(Atom::intern(&part)))
            };
            let parts: Option<Vec<Value>> = match args.first() {
                None | Some(Value::Undefined) => Some(Vec::from([part(&units)?])),
                Some(Value::String(by)) => {
                    let by: Vec<u16> = by.as_str().encode_utf16().collect();
                    if by.is_empty() {
                        units.chunks(1).map(part).collect()
                    } else {
                        let mut out = Vec::new();
                        let (mut from, mut at) = (0, 0);
                        while at + by.len() <= units.len() {
                            if units[at..].starts_with(&by) {
                                out.push(part(&units[from..at]));
                                at += by.len();
                                from = at;
                            } else {
                                at += 1;
                            }
                        }
                        out.push(part(&units[from..]));
                        out.into_iter().collect()
                    }
                }
                Some(_) => return None,
            };
            let mut parts = parts?;
            parts.truncate(most as usize);
            Some(Value::list(parts))
        }
        _ => None,
    }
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
            // An item the two cannot be compared with here (a script's
            // object) leaves the answer to the script, never `false`.
            let mut found = None;
            for (i, v) in items.iter().enumerate().skip(from) {
                let same = if name == "includes" {
                    same_value_zero(v, &want)?
                } else {
                    equals(v, &want, true)?
                };
                if same {
                    found = Some(i);
                    break;
                }
            }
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

/// `SameValueZero`: `===`, but NaN is itself. `None` where `===` does not
/// know.
fn same_value_zero(a: &Value, b: &Value) -> Option<bool> {
    match (a, b) {
        (Value::Real(x), Value::Real(y)) if x.is_nan() && y.is_nan() => Some(true),
        _ => equals(a, b, true),
    }
}

/// Whether a value handed to a function declared in QML holds a `-0`,
/// itself, as a field or in a list: the call goes through the engine,
/// whose arguments lose the sign, so it is the script's to make.
fn holds_signed_zero(v: &Value) -> bool {
    match v {
        Value::List(items) => items.iter().any(holds_signed_zero),
        other => signed_zero(other),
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
