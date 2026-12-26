//! What a script holds of a list an object's property keeps
//! ([`JsValue::LiveList`]): an object of a QuickJS class of its own whose
//! `length` and entries are asked of the host whenever they are read.
//!
//! A copy of the list on every read would cost as many entries as the list
//! has, and a loop over `children[i]` reads the list once per step. The
//! class answers through QuickJS's exotic methods, so the array functions,
//! `for … of` and spreading read it as they read any object with a length.
//! It is not an array (`Array.isArray` is false): an entry is replaced only
//! where the host has a way to, nothing is put past the end but by the
//! functions that make a list longer, and its prototype stands between
//! `Array.prototype` and it for those functions, and so that it tells
//! itself apart as a `QML List`.

use std::ffi::c_int;
use std::panic::{AssertUnwindSafe, catch_unwind};

use rquickjs::{Function, Object, Persistent, Value, qjs};

use super::{Scope, raw_entry, raw_out, raw_state};
use crate::JsValue;

/// The list an object of the class reads: its opaque.
struct Target {
    obj: u64,
    prop: u32,
}

/// Registers the class in `rt` and gives its id.
///
/// # Safety
/// `rt` is a live runtime.
pub(super) unsafe fn register(rt: *mut qjs::JSRuntime) -> Option<qjs::JSClassID> {
    let mut id: qjs::JSClassID = 0;
    let def = qjs::JSClassDef {
        class_name: c"QML List".as_ptr(),
        finalizer: Some(finalize),
        gc_mark: None,
        call: None,
        // QuickJS keeps the pointer and never writes through it.
        exotic: (&raw const EXOTIC).cast_mut(),
    };
    // SAFETY: as the caller's; QuickJS copies the definition.
    unsafe {
        qjs::JS_NewClassID(rt, &raw mut id);
        (qjs::JS_NewClass(rt, id, &raw const def) == 0).then_some(id)
    }
}

static EXOTIC: qjs::JSClassExoticMethods = qjs::JSClassExoticMethods {
    get_own_property: Some(own),
    get_own_property_names: Some(names),
    delete_property: None,
    define_own_property: None,
    has_property: None,
    get_property: None,
    set_property: Some(set),
};

/// The prototype every list shares, made the first time one is, and an
/// object of it that is kept: QuickJS gives a new object the shape an
/// object of its prototype has, and makes one only when none is alive,
/// as none would be when every list is let go before the next is read.
///
/// The functions of `Array.prototype` that put entries in work on it where
/// an assignment does what they need: on a list whose entries are replaced
/// `fill` and `copyWithin` do. The ones here differ from them:
///
/// - `push` looks at all it is given first, as on Qt, and puts none when one
///   is neither an object nor `null`. A list may refuse an item, so each goes
///   to where the list ends by then, and the host is told when the list did
///   not grow by as many.
/// - `splice`, `shift`, `unshift` and `sort` are refused before they start
///   by a list whose entries are not replaced. The first makes the list
///   longer with `null`s and moves the entries one by one, so what a list
///   without `null`s has no room for is lost, as on Qt.
/// - `sort` and `reverse` give the list its new order in one go, and `splice`
///   its new entries where the host has a way to: a list that holds an object
///   once would lose those that are in it twice on the way, and one that does
///   something with its entries (a group and its checked button) would do it
///   again.
///
/// Each is the one of `Array.prototype` for anything but a list.
const PROTO: &str = r#"
(function (kind, put, grow, short, arrange) {
  const base = Array.prototype, call = Reflect.apply;
  const { push, splice, shift, unshift, sort, reverse } = base;
  const p = Object.create(base);
  Object.defineProperty(p, Symbol.toStringTag, { value: "QML List" });
  const own = (name, value) =>
    Object.defineProperty(p, name, { value, writable: true, configurable: true });
  const replaced = (list) => {
    const k = kind(list);
    if (k === false) throw new TypeError(REPLACE);
    return k;
  };
  const items = (given, from) => {
    for (let i = from; i < given.length; i++)
      if (kind(given[i], true) !== true) throw new TypeError("Type error");
  };
  const whole = (n) => { n = +n; return n !== n ? 0 : Math.trunc(n); };

  own("push", function push_(item) {
    if (kind(this) === undefined) return call(push, this, arguments);
    items(arguments, 0);
    const was = this.length, n = arguments.length;
    for (let i = 0; i < n; i++) put(this, arguments[i]);
    const now = this.length;
    if (now !== was + n) short(this);
    return now;
  });
  own("splice", function splice_(start, deleteCount) {
    if (replaced(this) === undefined) return call(splice, this, arguments);
    items(arguments, 2);
    const was = this.length, n = Math.max(arguments.length - 2, 0);
    let at = whole(start);
    at = at < 0 ? Math.max(was + at, 0) : Math.min(at, was);
    const gone = arguments.length === 0 ? 0
      : arguments.length === 1 ? was - at
      : Math.min(Math.max(whole(deleteCount), 0), was - at);
    const all = Array.from(this), given = [at, gone];
    for (let i = 0; i < n; i++) given[i + 2] = arguments[i + 2];
    const taken = call(splice, all, given);
    if (arrange(this, all)) return taken;
    // A list may lose more than one entry to a step: what was behind them is
    // nothing by the time it is moved.
    if (n > gone) {
      grow(this, was + n - gone);
      for (let k = was - gone - 1; k >= at; k--) this[k + n] = this[k + gone] ?? null;
    } else if (n < gone) {
      for (let k = at; k < was - gone; k++) this[k + n] = this[k + gone] ?? null;
    }
    for (let i = 0; i < n; i++) this[at + i] = arguments[i + 2];
    if (n < gone) this.length = Math.max(this.length + n - gone, 0);
    return taken;
  });
  own("shift", function shift_() {
    if (replaced(this) === undefined) return call(shift, this, arguments);
    return this.splice(0, 1)[0];
  });
  own("unshift", function unshift_(item) {
    // One that takes nothing at all says that first.
    if (kind(this) === false) grow(this, this.length + 1);
    if (replaced(this) === undefined) return call(unshift, this, arguments);
    items(arguments, 0);
    const was = this.length, n = arguments.length;
    if (n > 0) {
      // Qt 6.11: a list without room for a null refuses this, and stays as it
      // is, where a splice loses what does not fit.
      this.length = was + n;
      for (let k = was - 1; k >= 0; k--) this[k + n] = this[k];
      for (let i = 0; i < n; i++) this[i] = arguments[i];
    }
    return this.length;
  });
  own("sort", function sort_(by) {
    if (replaced(this) === undefined) return call(sort, this, arguments);
    arrange(this, call(sort, Array.from(this), arguments));
    return this;
  });
  own("reverse", function reverse_() {
    if (kind(this) !== true) return call(reverse, this, []);
    arrange(this, call(reverse, Array.from(this), []));
    return this;
  });
  for (const name of ["push", "splice", "shift", "unshift", "sort", "reverse"])
    Object.defineProperty(p[name], "name", { value: name, configurable: true });
  return [p, Object.create(p)];
})
"#;

const REPLACE: &str = "List doesn't define a Replace function";
const NO_NULLS: &str = "List doesn't append null objects";

impl<'js> Scope<'js> {
    /// A new list object reading the list `prop` of `obj`.
    pub(super) fn live_list(&self, obj: u64, prop: u32) -> rquickjs::Result<Value<'js>> {
        let cached = self
            .state
            .list_proto
            .borrow()
            .as_ref()
            .map(|(p, _)| p.clone());
        let proto = match cached {
            Some(p) => p.restore(&self.ctx)?,
            None => {
                let make: Function<'js> = self
                    .ctx
                    .eval(PROTO.replace("REPLACE", &format!("{REPLACE:?}")))?;
                let made: rquickjs::Array<'js> = make.call((
                    self.list_helper(KIND)?,
                    self.list_helper(PUT)?,
                    self.list_helper(GROW)?,
                    self.list_helper(SHORT)?,
                    self.list_helper(ARRANGE)?,
                ))?;
                let (p, keeper): (Object<'js>, Object<'js>) = (made.get(0)?, made.get(1)?);
                *self.state.list_proto.borrow_mut() = Some((
                    Persistent::save(&self.ctx, p.clone()),
                    Persistent::save(&self.ctx, keeper),
                ));
                p
            }
        };
        let raw = self.ctx.as_raw().as_ptr();
        // SAFETY: the context is entered and the class is its runtime's;
        // the object owns the box from here.
        unsafe {
            let o = qjs::JS_NewObjectProtoClass(raw, proto.as_raw(), self.state.list_class);
            if qjs::JS_IsException(o) {
                return Err(rquickjs::Error::Exception);
            }
            qjs::JS_SetOpaque(o, Box::into_raw(Box::new(Target { obj, prop })).cast());
            Ok(Value::from_raw(self.ctx.clone(), o))
        }
    }

    /// One of the functions the prototype's ask: [`KIND`], [`PUT`],
    /// [`GROW`], [`SHORT`] or [`ARRANGE`].
    fn list_helper(&self, which: c_int) -> rquickjs::Result<Value<'js>> {
        let raw = self.ctx.as_raw().as_ptr();
        // SAFETY: the context is entered, and the Value owns the function.
        unsafe {
            let f =
                qjs::JS_NewCFunctionData(raw, Some(list_help), 2, which, 0, std::ptr::null_mut());
            if qjs::JS_IsException(f) {
                return Err(rquickjs::Error::Exception);
            }
            Ok(Value::from_raw(self.ctx.clone(), f))
        }
    }

    /// The list `v` reads, if it is a list object.
    pub(super) fn live_list_of(&self, v: &Value<'js>) -> Option<JsValue> {
        // SAFETY: the opaque of the class is a live `Target`.
        unsafe {
            let p = qjs::JS_GetOpaque(v.as_raw(), self.state.list_class).cast::<Target>();
            (!p.is_null()).then(|| JsValue::LiveList {
                obj: (*p).obj,
                prop: (*p).prop,
            })
        }
    }
}

/// Whether the entries of the list given are replaced; `undefined` for
/// anything but a list. With a second argument, whether a list of objects
/// can be given the first.
const KIND: c_int = 0;
/// Puts the second argument at the end of the list.
const PUT: c_int = 1;
/// Makes the list as long as the second argument says, if it can.
const GROW: c_int = 2;
/// The list did not take everything it was given.
const SHORT: c_int = 3;
/// Makes the entries of the list those of the array that is the second
/// argument; whether the list has a way to.
const ARRANGE: c_int = 4;

unsafe extern "C" fn list_help(
    ctx: *mut qjs::JSContext,
    _this: qjs::JSValue,
    argc: c_int,
    argv: *mut qjs::JSValue,
    which: c_int,
    _data: *mut qjs::JSValue,
) -> qjs::JSValue {
    // SAFETY: QuickJS calls with a live context and two arguments at least,
    // as the function is made for two (those not given are `undefined`);
    // they are borrowed.
    unsafe {
        let (first, second) = (*argv, *argv.add(1));
        raw_entry(ctx, |scope| {
            let own = |v| Value::from_raw(scope.ctx.clone(), qjs::JS_DupValue(ctx, v));
            let bool = |b| qjs::JS_MKVAL(qjs::JS_TAG_BOOL, i32::from(b));
            if which == KIND && argc > 1 {
                let v = scope.script_value(&own(first))?;
                return Ok(bool(matches!(v, JsValue::Object(_) | JsValue::Null)));
            }
            let Some(JsValue::LiveList { obj, prop }) = scope.live_list_of(&own(first)) else {
                return Ok(qjs::JS_UNDEFINED);
            };
            let host = scope.state.host()?;
            let out = match which {
                KIND => return Ok(bool(host.list_replaces(obj, prop))),
                ARRANGE => {
                    let mut wanted = Vec::new();
                    for v in own(second).as_array().into_iter().flat_map(|a| a.iter()) {
                        let v: Value<'_> = v?;
                        wanted.push(scope.object_of(&scope.script_value(&v)?));
                    }
                    let out = host.list_arrange(scope, obj, prop, &wanted);
                    return Ok(bool(scope.back(out.map_err(|e| e.into_js(&scope.ctx)))?));
                }
                PUT => {
                    let item = scope.script_value(&own(second))?;
                    host.list_append(scope, obj, prop, item)
                }
                GROW => {
                    let len = own(second).as_number().unwrap_or(0.0);
                    host.list_grow(scope, obj, prop, len as u32).map(|_| ())
                }
                _ => {
                    host.list_left_some_out(obj, prop);
                    Ok(())
                }
            };
            scope.back(out.map_err(|e| e.into_js(&scope.ctx)))?;
            Ok(qjs::JS_UNDEFINED)
        })
    }
}

unsafe extern "C" fn finalize(_rt: *mut qjs::JSRuntime, val: qjs::JSValue) {
    let mut class = 0;
    // SAFETY: QuickJS finalises only objects of the class, whose opaque is
    // the box `live_list` made.
    unsafe {
        let p = qjs::JS_GetAnyOpaque(val, &raw mut class).cast::<Target>();
        if !p.is_null() {
            drop(Box::from_raw(p));
        }
    }
}

/// The list `obj` reads; QuickJS calls the exotic methods only for objects
/// of the class.
unsafe fn target(obj: qjs::JSValue) -> Option<(u64, u32)> {
    let mut class = 0;
    // SAFETY: as above.
    unsafe {
        let p = qjs::JS_GetAnyOpaque(obj, &raw mut class).cast::<Target>();
        (!p.is_null()).then(|| ((*p).obj, (*p).prop))
    }
}

/// An atom QuickJS keeps as the integer itself, as it keeps every array
/// index below 2³¹ (a test holds it to that); any other atom is a name.
fn index_of(atom: qjs::JSAtom) -> Option<u32> {
    const TAG_INT: u32 = 1 << 31;
    (atom & TAG_INT != 0).then_some(atom & !TAG_INT)
}

/// The length of the list, asked of the host without entering a scope:
/// a loop reads it once a step. `None` when there is no host to ask, or
/// it panicked.
unsafe fn raw_len(ctx: *mut qjs::JSContext, obj: u64, prop: u32) -> Option<u32> {
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: as the caller's.
        let state = unsafe { raw_state(ctx) }?;
        let host = state.host.borrow();
        Some(host.as_ref()?.list_len(obj, prop))
    }))
    .ok()
    .flatten()
}

/// Whether `atom` is `length`.
unsafe fn is_length(ctx: *mut qjs::JSContext, atom: qjs::JSAtom) -> bool {
    // SAFETY: as the caller's.
    unsafe { raw_state(ctx) }.is_some_and(|st| st.length_atom == atom)
}

unsafe extern "C" fn own(
    ctx: *mut qjs::JSContext,
    desc: *mut qjs::JSPropertyDescriptor,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
) -> c_int {
    // SAFETY: QuickJS calls with a live context and an object of the class.
    unsafe {
        let Some((o, p)) = target(obj) else {
            return 0;
        };
        let length = is_length(ctx, atom);
        let index = index_of(atom);
        if !length && index.is_none() {
            return 0;
        }
        if length && let Some(n) = raw_len(ctx, o, p) {
            if !desc.is_null() {
                (*desc).flags = qjs::JS_PROP_WRITABLE as c_int;
                (*desc).value = qjs::JS_MKVAL(qjs::JS_TAG_INT, n as i32);
                (*desc).getter = qjs::JS_UNDEFINED;
                (*desc).setter = qjs::JS_UNDEFINED;
            }
            return 1;
        }
        let mut found = true;
        let v = raw_entry(ctx, |scope| {
            let host = scope.state.host()?;
            if length {
                return Ok(qjs::JS_MKVAL(qjs::JS_TAG_INT, host.list_len(o, p) as i32));
            }
            match index.and_then(|i| host.list_entry(o, p, i)) {
                Some(v) => raw_out(scope, &v),
                None => {
                    found = false;
                    Ok(qjs::JS_UNDEFINED)
                }
            }
        });
        if qjs::JS_IsException(v) {
            return -1;
        }
        if !found {
            return 0;
        }
        if desc.is_null() {
            qjs::JS_FreeValue(ctx, v);
        } else {
            (*desc).flags = if length {
                qjs::JS_PROP_WRITABLE as c_int
            } else {
                (qjs::JS_PROP_ENUMERABLE | qjs::JS_PROP_WRITABLE) as c_int
            };
            (*desc).value = v;
            (*desc).getter = qjs::JS_UNDEFINED;
            (*desc).setter = qjs::JS_UNDEFINED;
        }
        1
    }
}

unsafe extern "C" fn names(
    ctx: *mut qjs::JSContext,
    tab: *mut *mut qjs::JSPropertyEnum,
    len: *mut u32,
    obj: qjs::JSValue,
) -> c_int {
    // SAFETY: QuickJS calls with a live context, an object of the class
    // and places for the table, which it frees with `js_free`.
    unsafe {
        let Some((o, p)) = target(obj) else {
            *tab = std::ptr::null_mut();
            *len = 0;
            return 0;
        };
        // Without a host there is nothing in the list.
        let n = raw_len(ctx, o, p).unwrap_or(0);
        let count = n as usize + 1;
        let t = qjs::js_malloc(
            ctx,
            (count * size_of::<qjs::JSPropertyEnum>()) as qjs::size_t,
        )
        .cast::<qjs::JSPropertyEnum>();
        if t.is_null() {
            return -1;
        }
        for i in 0..n {
            t.add(i as usize).write(qjs::JSPropertyEnum {
                is_enumerable: true,
                atom: qjs::JS_NewAtomUInt32(ctx, i),
            });
        }
        t.add(n as usize).write(qjs::JSPropertyEnum {
            is_enumerable: false,
            atom: qjs::JS_NewAtom(ctx, c"length".as_ptr()),
        });
        *tab = t;
        *len = count as u32;
        0
    }
}

unsafe extern "C" fn set(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
    value: qjs::JSValue,
    _receiver: qjs::JSValue,
    flags: c_int,
) -> c_int {
    // SAFETY: QuickJS calls with a live context and an object of the class;
    // `value` is borrowed.
    unsafe {
        let Some((o, p)) = target(obj) else {
            return 0;
        };
        let length = is_length(ctx, atom);
        let index = index_of(atom);
        if !length && index.is_none() {
            // Kept by this list object alone, as on any object.
            return qjs::JS_DefinePropertyValue(
                ctx,
                obj,
                atom,
                qjs::JS_DupValue(ctx, value),
                qjs::JS_PROP_C_W_E as c_int,
            );
        }
        // As the functions of `Array.prototype` ask, and no assignment does:
        // they count what they put, so what is not in the list is an error.
        let must = flags & qjs::JS_PROP_THROW as c_int != 0;
        let mut done = 1;
        let r = raw_entry(ctx, |scope| {
            let host = scope.state.host()?;
            let now = host.list_len(o, p);
            if length {
                let mut n = 0.0;
                if qjs::JS_ToFloat64(ctx, &raw mut n, value) < 0 {
                    return Err(rquickjs::Error::Exception);
                }
                // Qt 6.11: its own words, for what is no whole number as well.
                if n != n.trunc() || !(0.0..=f64::from(u32::MAX)).contains(&n) {
                    return Err(rquickjs::Exception::throw_range(
                        &scope.ctx,
                        "Invalid list length.",
                    ));
                }
                if n < f64::from(now) {
                    let out = host.list_truncate(scope, o, p, n as u32);
                    scope.back(out.map_err(|e| e.into_js(&scope.ctx)))?;
                } else if n > f64::from(now) {
                    let out = host.list_grow(scope, o, p, n as u32);
                    if !scope.back(out.map_err(|e| e.into_js(&scope.ctx)))? {
                        return Err(rquickjs::Exception::throw_type(&scope.ctx, NO_NULLS));
                    }
                }
                return Ok(qjs::JS_UNDEFINED);
            }
            let i = index.unwrap_or(u32::MAX);
            // Qt 6.11: a write past the end of a native list adds nothing and
            // says nothing, whoever makes it. 6.12 makes the list as long, and
            // crashes where the list has no room for a `null`.
            if i >= now {
                done = 0;
                return Ok(qjs::JS_UNDEFINED);
            }
            let v = Value::from_raw(scope.ctx.clone(), qjs::JS_DupValue(ctx, value));
            if v.is_undefined() && host.list_replaces(o, p) {
                return Err(rquickjs::Exception::throw_type(
                    &scope.ctx,
                    "Value is undefined and could not be converted to an object",
                ));
            }
            let item = scope.script_value(&v)?;
            let fits = matches!(item, JsValue::Null) || scope.object_of(&item).is_some();
            let put = fits && {
                let out = host.list_replace(scope, o, p, i, item);
                scope.back(out.map_err(|e| e.into_js(&scope.ctx)))?
            };
            if !put {
                // `list[0] = x` leaves such an entry as it is, and what asks
                // for the change to stick hears that it did not.
                done = 0;
                if must {
                    let only = format!("Cannot assign to read-only property \"{i}\"");
                    let why = if fits { REPLACE } else { &only };
                    return Err(rquickjs::Exception::throw_type(&scope.ctx, why));
                }
            }
            Ok(qjs::JS_UNDEFINED)
        });
        if qjs::JS_IsException(r) {
            return -1;
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quickjs_keeps_an_index_as_the_integer_itself() {
        let rt = rquickjs::Runtime::new().unwrap();
        let ctx = rquickjs::Context::full(&rt).unwrap();
        ctx.with(|c| {
            let raw = c.as_raw().as_ptr();
            for i in [0, 1, 7, 1000, (1 << 31) - 1] {
                // SAFETY: the context is entered.
                let atom = unsafe { qjs::JS_NewAtomUInt32(raw, i) };
                assert_eq!(index_of(atom), Some(i));
            }
            // SAFETY: as above.
            let name = unsafe { qjs::JS_NewAtom(raw, c"length".as_ptr()) };
            assert_eq!(index_of(name), None);
            // SAFETY: as above; the atom is the one made.
            unsafe { qjs::JS_FreeAtom(raw, name) };
        });
    }
}
