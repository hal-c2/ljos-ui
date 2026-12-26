//! What a script reads of an object's signal: an object of a QuickJS class
//! of its own that emits the signal on the object when it is called.
//!
//! As on Qt, each read is a new function with no properties of its own,
//! whose prototype is `Function.prototype`, and `connect` and `disconnect`
//! are on `Function.prototype`, shared by every read. A read is then one
//! small object: a handler that emits a signal of its object in a loop
//! reads the signal every time. Three named functions a read cost half of
//! such an emit.

use rquickjs::{Exception, Function, Object, Value, qjs};

use super::{HostState, JsHost, Scope, SignalDef, raw_accessor, raw_entry, raw_in, raw_out};
use crate::objects::wrapper_id;
use crate::{JsFault, JsRef, JsValue};

/// The signal an object of the class emits: its opaque.
struct Target {
    obj: u64,
    signal: u32,
}

/// Registers in `rt` the class of a signal read and the one of a handler
/// read ([`handler`]), and gives their ids.
///
/// # Safety
/// `rt` is a live runtime.
pub(super) unsafe fn register(rt: *mut qjs::JSRuntime) -> Option<(qjs::JSClassID, qjs::JSClassID)> {
    let class = |class_name: &'static std::ffi::CStr, call| {
        let mut id: qjs::JSClassID = 0;
        let def = qjs::JSClassDef {
            class_name: class_name.as_ptr(),
            finalizer: Some(finalize),
            gc_mark: None,
            call,
            exotic: std::ptr::null_mut(),
        };
        // SAFETY: as the caller's; QuickJS copies the definition.
        unsafe {
            qjs::JS_NewClassID(rt, &mut id);
            (qjs::JS_NewClass(rt, id, &def) == 0).then_some(id)
        }
    };
    Some((class(c"Function", Some(call))?, class(c"Object", None)?))
}

/// Gives `Function.prototype` of the entered context `connect` and
/// `disconnect`, which act on a signal read and throw on any other `this`.
/// What a handler reads as ([`handler`], of the class `handlers`) has the
/// same two of a prototype of its own.
pub(super) fn install_connect(
    ctx: &rquickjs::Ctx<'_>,
    handlers: qjs::JSClassID,
) -> rquickjs::Result<()> {
    let raw = ctx.as_raw().as_ptr();
    let of_handlers = Object::new(ctx.clone())?;
    // SAFETY: the context is alive and entered; the prototype taken is
    // freed by the Value, and each function is taken by its property.
    unsafe {
        let proto = Value::from_raw(ctx.clone(), qjs::JS_GetFunctionProto(raw));
        for (name, magic) in [(c"connect", 1), (c"disconnect", 0)] {
            let f = qjs::JS_NewCFunctionData(raw, Some(connect), 1, magic, 0, std::ptr::null_mut());
            if qjs::JS_IsException(f) {
                return Err(rquickjs::Error::Exception);
            }
            // A `for in` over a handler lists both, as it does on Qt.
            let listed = qjs::JS_PROP_C_W_E as std::ffi::c_int;
            let shared = qjs::JS_DupValue(raw, f);
            let own = of_handlers.as_raw();
            if qjs::JS_DefinePropertyValueStr(raw, own, name.as_ptr(), shared, listed) < 0 {
                qjs::JS_FreeValue(raw, f);
                return Err(rquickjs::Error::Exception);
            }
            let flags = (qjs::JS_PROP_CONFIGURABLE | qjs::JS_PROP_WRITABLE) as std::ffi::c_int;
            if qjs::JS_DefinePropertyValueStr(raw, proto.as_raw(), name.as_ptr(), f, flags) < 0 {
                return Err(rquickjs::Error::Exception);
            }
        }
        qjs::JS_SetClassProto(raw, handlers, qjs::JS_DupValue(raw, of_handlers.as_raw()));
    }
    Ok(())
}

/// Gives `proto` the getter of `sig`. The signal's id rides in the
/// getter's data, as a property's does (`install_prop`).
pub(super) fn install(proto: &Object<'_>, sig: &SignalDef) -> rquickjs::Result<()> {
    let ctx = proto.ctx().as_raw().as_ptr();
    // A number holds no reference, so its raw value outlives the Value.
    let mut id = Value::new_number(proto.ctx().clone(), f64::from(sig.id)).as_raw();
    // SAFETY: the context is alive and entered; `JS_NewCFunctionData`
    // copies the data, `JS_DefinePropertyGetSet` takes the getter, and the
    // atom is freed after it.
    unsafe {
        let getter = qjs::JS_NewCFunctionData(ctx, Some(get), 0, 0, 1, &mut id);
        if qjs::JS_IsException(getter) {
            return Err(rquickjs::Error::Exception);
        }
        let atom = qjs::JS_NewAtomLen(ctx, sig.name.as_ptr().cast(), sig.name.len() as _);
        if atom == qjs::JS_ATOM_NULL {
            qjs::JS_FreeValue(ctx, getter);
            return Err(rquickjs::Error::Exception);
        }
        // Not enumerable, as a property's accessor is not (`install_prop`).
        let flags = qjs::JS_PROP_CONFIGURABLE as std::ffi::c_int;
        let r = qjs::JS_DefinePropertyGetSet(
            ctx,
            proto.as_raw(),
            atom,
            getter,
            qjs::JS_UNDEFINED,
            flags,
        );
        qjs::JS_FreeAtom(ctx, atom);
        if r < 0 {
            return Err(rquickjs::Error::Exception);
        }
    }
    Ok(())
}

/// A read of the signal: a new object of the class for the wrapper `this`.
unsafe extern "C" fn get(
    ctx: *mut qjs::JSContext,
    this: qjs::JSValue,
    _argc: std::ffi::c_int,
    _argv: *mut qjs::JSValue,
    _magic: std::ffi::c_int,
    data: *mut qjs::JSValue,
) -> qjs::JSValue {
    // SAFETY: QuickJS calls it on a live context with the data it was made
    // with; the new object owns the box from here.
    unsafe {
        let signal = super::prop_id(data);
        raw_accessor(ctx, this, |scope, _, obj| read(scope, obj, signal))
    }
}

/// A new object of the class for `signal` of `obj`, the caller's.
fn read(scope: &Scope<'_>, obj: u64, signal: u32) -> rquickjs::Result<qjs::JSValue> {
    let ctx = scope.ctx.as_raw().as_ptr();
    // SAFETY: the context is entered; the new object owns the box.
    unsafe {
        let proto = qjs::JS_GetFunctionProto(ctx);
        let o = qjs::JS_NewObjectProtoClass(ctx, proto, scope.state.signal_class);
        qjs::JS_FreeValue(ctx, proto);
        if qjs::JS_IsException(o) {
            return Err(rquickjs::Error::Exception);
        }
        qjs::JS_SetOpaque(o, Box::into_raw(Box::new(Target { obj, signal })).cast());
        Ok(o)
    }
}

impl JsHost {
    /// Gives scripts the function `name`: what reading a signal of an
    /// object gives, by the object and the signal's id
    /// ([`HostObjects::emit`](crate::HostObjects::emit)), for one that no
    /// member of the object's is. `undefined` for anything but an object of
    /// the host's.
    pub fn set_signal_reader(&self, name: &str) -> Result<(), JsFault> {
        self.enter("set_signal_reader", self.cfg.load_slice, |scope| {
            scope.install_signal_reader(name)
        })
    }
}

/// The signal `v` emits, if it is a signal read, or the one it is the
/// handler of ([`handler`]).
///
/// # Safety
/// `v` is a live value of `state`'s runtime.
unsafe fn target(state: &HostState, v: qjs::JSValue) -> Option<(u64, u32)> {
    // SAFETY: the opaque of either class is a live `Target`.
    unsafe {
        [state.signal_class, state.handler_class]
            .into_iter()
            .map(|class| qjs::JS_GetOpaque(v, class).cast::<Target>())
            .find(|p| !p.is_null())
            .map(|p| ((*p).obj, (*p).signal))
    }
}

/// The name of the signal `name` is the handler of, as it is written on an
/// object: `onMoved` is `moved`'s and `on_Moved` is `_moved`'s.
pub(super) fn handled(name: &str) -> Option<String> {
    let signal = name.strip_prefix("on")?;
    let at = signal.find(|c: char| c != '_')?;
    let (under, rest) = signal.split_at(at);
    let mut rest = rest.chars();
    let first = rest.next().filter(|c| c.is_uppercase())?;
    Some(format!("{under}{}{}", first.to_lowercase(), rest.as_str()))
}

/// What a script reads of an object by the name of a signal's handler
/// (`item.onMoved`), given the signal it read there: an object that is no
/// function, a new one each read, with the signal's `connect` and
/// `disconnect` on its prototype. `undefined` for anything but a signal.
///
/// # Safety
/// A live context; `signal` is borrowed, and what is given is the caller's.
pub(super) unsafe fn handler(ctx: *mut qjs::JSContext, signal: qjs::JSValue) -> qjs::JSValue {
    // SAFETY: as the caller's; the new object owns the box from here.
    unsafe {
        raw_entry(ctx, |scope| {
            let Some((obj, signal)) = target(&scope.state, signal) else {
                return Ok(qjs::JS_UNDEFINED);
            };
            let o = qjs::JS_NewObjectClass(ctx, scope.state.handler_class);
            if qjs::JS_IsException(o) {
                return Err(rquickjs::Error::Exception);
            }
            qjs::JS_SetOpaque(o, Box::into_raw(Box::new(Target { obj, signal })).cast());
            Ok(o)
        })
    }
}

/// A call of a signal read emits it, with the call's arguments.
unsafe extern "C" fn call(
    ctx: *mut qjs::JSContext,
    func: qjs::JSValue,
    _this: qjs::JSValue,
    argc: std::ffi::c_int,
    argv: *mut qjs::JSValue,
    _flags: std::ffi::c_int,
) -> qjs::JSValue {
    // SAFETY: QuickJS calls it on a live context with `argc` arguments,
    // borrowed, so each is duplicated for the Value that frees it.
    unsafe {
        raw_entry(ctx, |scope| {
            let Some((obj, signal)) = target(&scope.state, func) else {
                return Err(Exception::throw_type(&scope.ctx, "not a signal"));
            };
            let host = scope.state.host()?;
            let args = (0..argc.max(0) as usize)
                .map(|i| {
                    // A number or a bool, what most signals carry, is read
                    // off its tag.
                    let raw = *argv.add(i);
                    if let Some(v) = raw_in(raw) {
                        return Ok(v);
                    }
                    let a = Value::from_raw(scope.ctx.clone(), qjs::JS_DupValue(ctx, raw));
                    scope.script_value(&a)
                })
                .collect::<rquickjs::Result<Vec<_>>>()?;
            let out = host
                .emit(scope, obj, signal, &args)
                .map_err(|e| e.into_js(&scope.ctx));
            scope.back(out)?;
            raw_out(scope, &JsValue::Undefined)
        })
    }
}

/// `connect` (magic 1) and `disconnect` (magic 0) of `Function.prototype`.
unsafe extern "C" fn connect(
    ctx: *mut qjs::JSContext,
    this: qjs::JSValue,
    argc: std::ffi::c_int,
    argv: *mut qjs::JSValue,
    magic: std::ffi::c_int,
    _data: *mut qjs::JSValue,
) -> qjs::JSValue {
    // SAFETY: as `call`'s.
    unsafe {
        raw_entry(ctx, |scope| {
            let Some((obj, signal)) = target(&scope.state, this) else {
                let verb = if magic == 1 { "connect" } else { "disconnect" };
                return Err(Exception::throw_type(
                    &scope.ctx,
                    &format!("Function.prototype.{verb}: this object is not a signal"),
                ));
            };
            let host = scope.state.host()?;
            let args = (0..argc.max(0) as usize)
                .map(|i| {
                    let a = Value::from_raw(scope.ctx.clone(), qjs::JS_DupValue(ctx, *argv.add(i)));
                    scope.from_value(&a)
                })
                .collect::<rquickjs::Result<Vec<_>>>()?;
            let r = if magic == 1 {
                host.connect(scope, obj, signal, &args)
            } else {
                host.disconnect(scope, obj, signal, &args)
            };
            scope.back(r.map_err(|e| e.into_js(&scope.ctx)))?;
            raw_out(scope, &JsValue::Undefined)
        })
    }
}

impl<'js> Scope<'js> {
    fn install_signal_reader(&self, name: &str) -> rquickjs::Result<()> {
        let state = std::rc::Rc::downgrade(&self.state);
        let f = Function::new(
            self.ctx.clone(),
            move |ctx: rquickjs::Ctx<'js>, of: Value<'js>, signal: f64| {
                let Some(state) = state.upgrade() else {
                    return Err(Exception::throw_message(&ctx, "JS host was dropped"));
                };
                let scope = Scope { ctx, state };
                // Asked of its class: turned into a value of the host's, an
                // array is read whole, and one in itself is refused.
                // SAFETY: the class is this runtime's, and `of` is live.
                let obj = unsafe { wrapper_id(scope.state.wrapper_class, of.as_raw()) };
                let Some(obj) = obj else {
                    return Ok(Value::new_undefined(scope.ctx.clone()));
                };
                let read = read(&scope, obj, signal as u32)?;
                // SAFETY: the value is new, and this one frees it.
                Ok(unsafe { Value::from_raw(scope.ctx.clone(), read) })
            },
        )?;
        self.ctx.globals().set(name, f)
    }

    /// Whether two reads denote one signal, although each is a new function.
    pub fn same_signal(&self, a: &JsRef, b: &JsRef) -> bool {
        let (Ok(a), Ok(b)) = (self.restore(a), self.restore(b)) else {
            return false;
        };
        // SAFETY: both values are live in this context's runtime.
        unsafe {
            match (
                target(&self.state, a.as_raw()),
                target(&self.state, b.as_raw()),
            ) {
                (Some(a), Some(b)) => a == b,
                _ => false,
            }
        }
    }
}

unsafe extern "C" fn finalize(_rt: *mut qjs::JSRuntime, val: qjs::JSValue) {
    let mut class = 0;
    // SAFETY: QuickJS finalises only objects of the two classes, whose
    // opaque is the box `get` or `handler` made.
    unsafe {
        let p = qjs::JS_GetAnyOpaque(val, &mut class).cast::<Target>();
        if !p.is_null() {
            drop(Box::from_raw(p));
        }
    }
}
