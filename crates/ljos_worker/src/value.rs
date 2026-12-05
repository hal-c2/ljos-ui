//! What crosses between a worker and its owner: an owned copy of a value.
//!
//! The rules are Qt 6.11's for a WorkerScript message, as qml6 showed them
//! (features/language/worker-script.feature):
//!
//! - what JSON has is kept, `undefined`, `NaN` and `-0` included, and an
//!   object's keys keep the order JavaScript gives them (index keys first);
//! - an own `__proto__` key becomes the copy's prototype, not a key;
//! - a Date stays a Date and a RegExp a RegExp;
//! - a function, a symbol and a host object become `undefined`;
//! - anything else is a plain object of its own string-keyed properties,
//!   the ones that do not enumerate included and getters read: a Map, a Set
//!   or an ArrayBuffer becomes `{}`, a typed array an object of its
//!   indexes, a boxed number `{}`; an array keeps only its elements, a hole
//!   as `undefined`; the prototype and symbol keys are lost.
//!
//! Where Qt crashes (a value that holds itself) or would recurse without
//! end, the copy is refused with a [`CopyError`] instead, and so is a copy
//! larger than a budget: a sparse array costs its script's heap nothing for
//! its holes, but its copy holds every one of them. A value an owner sends
//! nested deeper than [`MAX_DEPTH`] is refused the same way.
//!
//! A string is UTF-8 here, where a script's is UTF-16: a lone surrogate,
//! which UTF-8 cannot hold, is sent as U+FFFD, as `toWellFormed` makes it.

use rquickjs::{Constructor, Ctx, Filter, Function, Object, Type, Value, qjs};

/// How deep a value may nest. A deeper one is refused rather than copied
/// on a stack that may not have room for it.
pub const MAX_DEPTH: usize = 512;

/// An owned copy of a script value, free of any runtime.
#[derive(Clone, Debug, PartialEq)]
pub enum WorkerValue {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    /// Milliseconds since the epoch, `NaN` for an invalid date.
    Date(f64),
    RegExp {
        source: String,
        flags: String,
    },
    Array(Vec<WorkerValue>),
    /// Keys in the order the script's object gave them.
    Object(Vec<(String, WorkerValue)>),
}

/// Why a value could not be copied.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CopyError {
    #[error("a value that holds itself cannot be copied")]
    Cycle,
    /// Nested deeper than [`MAX_DEPTH`], or than the thread's stack has
    /// room left for: a script may send from as deep in its own calls as
    /// its stack limit lets it.
    #[error(
        "a value nested deeper than {MAX_DEPTH} levels or than the stack left cannot be copied"
    )]
    TooDeep,
    /// The copy would take more than its budget of bytes.
    #[error("a value larger than {limit} bytes cannot be copied")]
    TooLarge { limit: usize },
    /// Reading a property threw (a getter): what it threw.
    #[error("{0}")]
    Threw(String),
    /// A getter was interrupted (the script's time limit, or its worker
    /// stopping). The interrupt is left on the context, so the script that
    /// asked for the copy stops there too.
    #[error("interrupted")]
    Interrupted,
    /// A getter ran the script's heap out. Like an interrupt, the error is
    /// left on the context: the heap is the script's, and so is the fault.
    #[error("out of memory")]
    OutOfMemory,
}

/// Asked first for every object a value holds: `Some` is the object's copy
/// (a host object becomes `undefined`; a host value such as a point, a
/// plain object of its fields), `None` copies it by the rules above.
pub type HostHook<'h> = dyn for<'js> FnMut(&Object<'js>) -> Option<WorkerValue> + 'h;

// The class ids of boxed primitives, from the enum at the top of the
// vendored quickjs.c (`JS_CLASS_NUMBER` ...). They are not exported; the
// test `boxed_values_are_empty_objects` fails if they move.
const CLASS_NUMBER: u32 = 4;
const CLASS_STRING: u32 = 5;
const CLASS_BOOLEAN: u32 = 6;
const CLASS_SYMBOL: u32 = 7;

/// A copy's own size in bytes, as charged against its budget: each value,
/// each field and the text of strings and keys.
const VALUE: usize = std::mem::size_of::<WorkerValue>();
const FIELD: usize = std::mem::size_of::<(String, WorkerValue)>();

/// Stack a copy leaves untouched above the thread's end: one more level,
/// and what reading a property may call, in a debug build.
const STACK_MARGIN: usize = 128 * 1024;

impl WorkerValue {
    /// Copies `value` by Qt's rules, within the default heap limit
    /// ([`ljos_js::default_memory_limit`]).
    pub fn from_js(value: &Value<'_>) -> Result<Self, CopyError> {
        Self::from_js_with(value, &mut |_| None)
    }

    /// Copies `value`, asking `host` first for each object, within the
    /// default heap limit.
    pub fn from_js_with(value: &Value<'_>, host: &mut HostHook<'_>) -> Result<Self, CopyError> {
        Self::from_js_within(value, host, ljos_js::default_memory_limit())
    }

    /// Copies `value`, asking `host` first for each object, refusing a copy
    /// of more than `limit` bytes.
    pub fn from_js_within(
        value: &Value<'_>,
        host: &mut HostHook<'_>,
        limit: usize,
    ) -> Result<Self, CopyError> {
        // Ancestors only, not every object seen: a value that holds the
        // same object twice, side by side, is copied twice, as Qt does.
        let mut copier = Copier {
            host,
            path: Vec::new(),
            left: limit,
            limit,
            floor: ljos_js::stack_end_of_this_thread().map(|end| end + STACK_MARGIN),
        };
        copier.copy(value)
    }

    /// A value of this in `ctx`. One nested deeper than [`MAX_DEPTH`] is
    /// a `RangeError` thrown in `ctx`: an owner can build one no script
    /// could send, and it would be made on the worker's stack.
    pub fn to_js<'js>(&self, ctx: &Ctx<'js>) -> rquickjs::Result<Value<'js>> {
        self.to_js_at(ctx, 0)
    }

    fn to_js_at<'js>(&self, ctx: &Ctx<'js>, depth: usize) -> rquickjs::Result<Value<'js>> {
        if matches!(self, Self::Array(_) | Self::Object(_)) && depth >= MAX_DEPTH {
            return Err(rquickjs::Exception::throw_range(
                ctx,
                &format!(
                    "a value nested deeper than {MAX_DEPTH} levels cannot be given to a script"
                ),
            ));
        }
        Ok(match self {
            Self::Undefined => Value::new_undefined(ctx.clone()),
            Self::Null => Value::new_null(ctx.clone()),
            Self::Bool(b) => Value::new_bool(ctx.clone(), *b),
            // `new_number` makes an integer of every whole number, and
            // there is no integer -0.
            Self::Number(n) if *n == 0.0 && n.is_sign_negative() => {
                Value::new_float(ctx.clone(), *n)
            }
            Self::Number(n) => Value::new_number(ctx.clone(), *n),
            Self::String(s) => rquickjs::String::from_str(ctx.clone(), s)?.into_value(),
            Self::Date(ms) => {
                // SAFETY: the context is live while `ctx` is; the new value
                // is owned and handed to `Value`, which frees it.
                let raw = unsafe { qjs::JS_NewDate(ctx.as_raw().as_ptr(), *ms) };
                if unsafe { qjs::JS_IsException(raw) } {
                    return Err(rquickjs::Error::Exception);
                }
                unsafe { Value::from_raw(ctx.clone(), raw) }
            }
            Self::RegExp { source, flags } => {
                let make: Constructor = ctx.globals().get("RegExp")?;
                make.construct::<_, Value>((source.as_str(), flags.as_str()))?
            }
            Self::Array(items) => {
                let array = rquickjs::Array::new(ctx.clone())?;
                for (i, item) in items.iter().enumerate() {
                    array.set(i, item.to_js_at(ctx, depth + 1)?)?;
                }
                array.into_value()
            }
            Self::Object(fields) => {
                let object = Object::new(ctx.clone())?;
                for (key, field) in fields {
                    // Qt 6.11: a `__proto__` key sets the prototype of the
                    // copy a worker is given, as an assignment does.
                    object.set(key.as_str(), field.to_js_at(ctx, depth + 1)?)?;
                }
                object.into_value()
            }
        })
    }
}

/// One copy: the ancestors of what it copies now, and what is left of its
/// budget.
struct Copier<'c, 'h> {
    host: &'c mut HostHook<'h>,
    path: Vec<usize>,
    left: usize,
    limit: usize,
    /// The lowest the stack may reach; `None` where its end is unknown.
    floor: Option<usize>,
}

impl Copier<'_, '_> {
    /// Takes `bytes` from the budget, before they are allocated.
    fn charge(&mut self, bytes: usize) -> Result<(), CopyError> {
        self.left = self
            .left
            .checked_sub(bytes)
            .ok_or(CopyError::TooLarge { limit: self.limit })?;
        Ok(())
    }

    fn copy<'js>(&mut self, value: &Value<'js>) -> Result<WorkerValue, CopyError> {
        self.charge(VALUE)?;
        Ok(match value.type_of() {
            Type::Uninitialized | Type::Undefined => WorkerValue::Undefined,
            Type::Null => WorkerValue::Null,
            Type::Bool => WorkerValue::Bool(value.as_bool().unwrap_or(false)),
            Type::Int => WorkerValue::Number(f64::from(value.as_int().unwrap_or(0))),
            Type::Float => WorkerValue::Number(value.as_float().unwrap_or(f64::NAN)),
            Type::String => {
                let text = match value.get::<String>() {
                    Ok(text) => text,
                    Err(_) => well_formed(value).map_err(|e| threw(value.ctx(), e))?,
                };
                self.charge(text.len())?;
                WorkerValue::String(text)
            }
            // Qt's script engine has no BigInt; a worker's copy keeps to what
            // Qt's can carry.
            Type::Symbol
            | Type::BigInt
            | Type::Function
            | Type::Constructor
            | Type::Module
            | Type::Unknown => WorkerValue::Undefined,
            Type::Array | Type::Object | Type::Exception | Type::Promise | Type::Proxy => {
                let Some(object) = value.as_object() else {
                    return Ok(WorkerValue::Undefined);
                };
                if let Some(copied) = (self.host)(object) {
                    // Its value was charged above: the rest of it now.
                    self.charge(cost(&copied) - VALUE)?;
                    return Ok(copied);
                }
                let raw = value.as_raw();
                // SAFETY: `raw` is borrowed from `value`, which is live.
                let at = unsafe { qjs::JS_VALUE_GET_PTR(raw) } as usize;
                if self.path.contains(&at) {
                    return Err(CopyError::Cycle);
                }
                if self.path.len() >= MAX_DEPTH || self.floor.is_some_and(|floor| here() < floor) {
                    return Err(CopyError::TooDeep);
                }
                self.path.push(at);
                let copied = self.copy_object(object, raw);
                self.path.pop();
                copied?
            }
        })
    }

    fn copy_object<'js>(
        &mut self,
        object: &Object<'js>,
        raw: qjs::JSValue,
    ) -> Result<WorkerValue, CopyError> {
        let ctx = object.ctx();
        // SAFETY: `raw` is `object`'s, which is live; these only read its class.
        let (is_date, is_regexp, is_array, class) = unsafe {
            (
                qjs::JS_IsDate(raw),
                qjs::JS_IsRegExp(raw),
                qjs::JS_IsArray(raw),
                qjs::JS_GetClassID(raw),
            )
        };
        if is_date {
            // Read through Date.prototype, not the object, which may have a
            // `getTime` of its own.
            let time = date_time(ctx, object).map_err(|e| threw(ctx, e))?;
            return Ok(WorkerValue::Date(time));
        }
        if is_regexp {
            let source = object
                .get::<_, String>("source")
                .map_err(|e| threw(ctx, e))?;
            let flags = object
                .get::<_, String>("flags")
                .map_err(|e| threw(ctx, e))?;
            self.charge(source.len().saturating_add(flags.len()))?;
            return Ok(WorkerValue::RegExp { source, flags });
        }
        if matches!(
            class,
            CLASS_NUMBER | CLASS_STRING | CLASS_BOOLEAN | CLASS_SYMBOL
        ) {
            return Ok(WorkerValue::Object(Vec::new()));
        }
        if is_array {
            let len = object.get::<_, f64>("length").map_err(|e| threw(ctx, e))?;
            // An array's length is at most 2^32 - 1. Charged whole before
            // the first item: the loop below cannot be interrupted, and a
            // sparse array's holes are each copied.
            let len = len as u32;
            self.charge((len as usize).saturating_mul(VALUE))?;
            let mut items = Vec::with_capacity(len as usize);
            for i in 0..len {
                let item: Value<'js> = object.get(i).map_err(|e| threw(ctx, e))?;
                // Charged already, with the array.
                self.left += VALUE;
                items.push(self.copy(&item)?);
            }
            return Ok(WorkerValue::Array(items));
        }
        let mut fields = Vec::new();
        // Own string keys, the ones that do not enumerate among them, in the
        // order the engine gives them.
        for key in object.own_keys::<String>(Filter::new().string()) {
            let key = key.map_err(|e| threw(ctx, e))?;
            self.charge(FIELD - VALUE + key.len())?;
            let field: Value<'js> = object.get(key.as_str()).map_err(|e| threw(ctx, e))?;
            let field = self.copy(&field)?;
            fields.push((key, field));
        }
        Ok(WorkerValue::Object(fields))
    }
}

/// What `value` costs a copy's budget, as [`Copier`] charges it.
fn cost(value: &WorkerValue) -> usize {
    let mut total = 0usize;
    let mut todo = vec![value];
    while let Some(value) = todo.pop() {
        total = total.saturating_add(VALUE);
        match value {
            WorkerValue::String(text) => total = total.saturating_add(text.len()),
            WorkerValue::RegExp { source, flags } => {
                total = total.saturating_add(source.len() + flags.len());
            }
            WorkerValue::Array(items) => todo.extend(items),
            WorkerValue::Object(fields) => {
                for (key, field) in fields {
                    total = total.saturating_add(FIELD - VALUE + key.len());
                    todo.push(field);
                }
            }
            WorkerValue::Undefined
            | WorkerValue::Null
            | WorkerValue::Bool(_)
            | WorkerValue::Number(_)
            | WorkerValue::Date(_) => {}
        }
    }
    total
}

/// A string with a lone surrogate, which UTF-8 cannot hold, with U+FFFD in
/// its place.
fn well_formed(value: &Value<'_>) -> rquickjs::Result<String> {
    let to_well_formed: Function = value
        .ctx()
        .globals()
        .get::<_, Object>("String")?
        .get::<_, Object>("prototype")?
        .get("toWellFormed")?;
    to_well_formed.call((rquickjs::function::This(value.clone()),))
}

/// The address of the caller's frame. Stacks grow down on every target
/// Ljós builds for.
#[inline(always)]
fn here() -> usize {
    let here = std::hint::black_box(0u8);
    (&raw const here) as usize
}

fn date_time<'js>(ctx: &Ctx<'js>, date: &Object<'js>) -> rquickjs::Result<f64> {
    let get_time: Function = ctx
        .globals()
        .get::<_, Object>("Date")?
        .get::<_, Object>("prototype")?
        .get("getTime")?;
    get_time.call((rquickjs::function::This(date.clone()),))
}

/// What a failed read threw, as text, the exception taken off the context;
/// an interrupt, or the heap running out, is put back, for the script to
/// stop at.
fn threw(ctx: &Ctx<'_>, error: rquickjs::Error) -> CopyError {
    if !matches!(error, rquickjs::Error::Exception) {
        return CopyError::Threw(error.to_string());
    }
    let thrown = ctx.catch();
    // SAFETY: `thrown` is live; this reads a flag of its object.
    if unsafe { qjs::JS_IsUncatchableError(thrown.as_raw()) } {
        // The flag is the error object's own: thrown again, it is still
        // past every `catch`.
        ctx.throw(thrown);
        return CopyError::Interrupted;
    }
    match ljos_js::describe_thrown(&thrown, "") {
        ljos_js::JsFault::JsOutOfMemory { .. } => {
            ctx.throw(thrown);
            CopyError::OutOfMemory
        }
        ljos_js::JsFault::JsException { message, .. } => CopyError::Threw(message),
        other => CopyError::Threw(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use rquickjs::{Context, Runtime};

    use super::*;

    fn with_value(script: &str, check: impl for<'js> FnOnce(Value<'js>)) {
        let rt = Runtime::new().expect("a runtime");
        let ctx = Context::full(&rt).expect("a context");
        ctx.with(|ctx| check(ctx.eval(script).expect("the value")));
    }

    #[test]
    fn a_regexps_text_is_charged() {
        with_value("/x/g", |value| {
            let copied = WorkerValue::from_js_within(&value, &mut |_| None, VALUE);
            assert_eq!(copied, Err(CopyError::TooLarge { limit: VALUE }));
        });
    }

    #[test]
    fn what_the_host_gives_for_an_object_is_charged() {
        with_value("({})", |value| {
            let limit = VALUE + 3;
            let copied = WorkerValue::from_js_within(
                &value,
                &mut |_| Some(WorkerValue::String("abcdef".to_owned())),
                limit,
            );
            assert_eq!(copied, Err(CopyError::TooLarge { limit }));
        });
    }
}
