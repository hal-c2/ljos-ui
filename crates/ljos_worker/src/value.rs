//! What crosses between a worker and its owner: an owned copy of a value.
//!
//! The rules are Qt 6.11's for a WorkerScript message, as qml6 showed them
//! (features/language/worker-script.feature):
//!
//! - what JSON has is kept, `undefined` and `NaN` included, and an
//!   object's keys keep the order JavaScript gives them (index keys first);
//! - a Date stays a Date and a RegExp a RegExp;
//! - an Error is a plain object of `stack`, `fileName` (a URL), `lineNumber`
//!   and `message`, then its other own properties;
//! - a function, a symbol and a host object become `undefined`;
//! - anything else is a plain object of its own string-keyed properties,
//!   the ones that do not enumerate included and getters read: a Map, a Set
//!   or an ArrayBuffer becomes `{}`, a typed array an object of its
//!   indexes, a boxed number `{}`; an array keeps only its elements, a hole
//!   as `undefined`; the prototype and symbol keys are lost.
//!
//! Where Qt crashes (a value that holds itself) or would recurse without
//! end, the copy is refused with a [`CopyError`] instead.

use rquickjs::{Ctx, Filter, Function, Object, Type, Value, qjs};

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
    #[error("a value nested deeper than {MAX_DEPTH} levels cannot be copied")]
    TooDeep,
    /// Reading a property threw (a getter): what it threw.
    #[error("{0}")]
    Threw(String),
}

/// Asked first for every object a value holds: `Some` is the object's copy
/// (a host object becomes `undefined`; a host value such as a point, a
/// plain object of its fields), `None` copies it by the rules above. Made
/// for one runtime (`'js`), so that it may hold what that runtime's host
/// reads objects with.
pub type HostHook<'h, 'js> = dyn FnMut(&Object<'js>) -> Option<WorkerValue> + 'h;

// The class ids of boxed primitives, from the enum at the top of the
// vendored quickjs.c (`JS_CLASS_NUMBER` ...). They are not exported; the
// test `boxed_values_are_empty_objects` fails if they move.
const CLASS_NUMBER: u32 = 4;
const CLASS_STRING: u32 = 5;
const CLASS_BOOLEAN: u32 = 6;
const CLASS_SYMBOL: u32 = 7;

impl WorkerValue {
    /// Copies `value` by Qt's rules.
    pub fn from_js(value: &Value<'_>) -> Result<Self, CopyError> {
        Self::from_js_with(value, &mut |_| None)
    }

    /// Copies `value`, asking `host` first for each object.
    pub fn from_js_with<'js>(
        value: &Value<'js>,
        host: &mut HostHook<'_, 'js>,
    ) -> Result<Self, CopyError> {
        // Ancestors only, not every object seen: a value that holds the
        // same object twice, side by side, is copied twice, as Qt does.
        let mut path = Vec::new();
        copy(value, host, &mut path)
    }

    /// A value of this in `ctx`.
    pub fn to_js<'js>(&self, ctx: &Ctx<'js>) -> rquickjs::Result<Value<'js>> {
        Ok(match self {
            Self::Undefined => Value::new_undefined(ctx.clone()),
            Self::Null => Value::new_null(ctx.clone()),
            Self::Bool(b) => Value::new_bool(ctx.clone(), *b),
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
                let make: Function = ctx.globals().get("RegExp")?;
                make.construct::<_, Value>((source.as_str(), flags.as_str()))?
            }
            Self::Array(items) => {
                let array = rquickjs::Array::new(ctx.clone())?;
                for (i, item) in items.iter().enumerate() {
                    array.set(i, item.to_js(ctx)?)?;
                }
                array.into_value()
            }
            Self::Object(fields) => {
                let object = Object::new(ctx.clone())?;
                for (key, field) in fields {
                    object.set(key.as_str(), field.to_js(ctx)?)?;
                }
                object.into_value()
            }
        })
    }
}

fn copy<'js>(
    value: &Value<'js>,
    host: &mut HostHook<'_, 'js>,
    path: &mut Vec<usize>,
) -> Result<WorkerValue, CopyError> {
    Ok(match value.type_of() {
        Type::Uninitialized | Type::Undefined => WorkerValue::Undefined,
        Type::Null => WorkerValue::Null,
        Type::Bool => WorkerValue::Bool(value.as_bool().unwrap_or(false)),
        Type::Int => WorkerValue::Number(f64::from(value.as_int().unwrap_or(0))),
        Type::Float => WorkerValue::Number(value.as_float().unwrap_or(f64::NAN)),
        Type::String => WorkerValue::String(value.get::<String>().unwrap_or_default()),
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
            if let Some(copied) = host(object) {
                return Ok(copied);
            }
            let raw = value.as_raw();
            // SAFETY: `raw` is borrowed from `value`, which is live.
            let at = unsafe { qjs::JS_VALUE_GET_PTR(raw) } as usize;
            if path.contains(&at) {
                return Err(CopyError::Cycle);
            }
            if path.len() >= MAX_DEPTH {
                return Err(CopyError::TooDeep);
            }
            path.push(at);
            let copied = copy_object(object, raw, host, path);
            path.pop();
            copied?
        }
    })
}

fn copy_object<'js>(
    object: &Object<'js>,
    raw: qjs::JSValue,
    host: &mut HostHook<'_, 'js>,
    path: &mut Vec<usize>,
) -> Result<WorkerValue, CopyError> {
    let ctx = object.ctx();
    // SAFETY: `raw` is `object`'s, which is live; these only read its class.
    let (is_date, is_regexp, is_array, is_error, class) = unsafe {
        (
            qjs::JS_IsDate(raw),
            qjs::JS_IsRegExp(raw),
            qjs::JS_IsArray(raw),
            qjs::JS_IsError(raw),
            qjs::JS_GetClassID(raw),
        )
    };
    if is_error {
        return copy_error(object, host, path);
    }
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
        // An array's length is at most 2^32 - 1.
        let len = len as u32;
        let mut items = Vec::with_capacity(len.min(4096) as usize);
        for i in 0..len {
            let item: Value<'js> = object.get(i).map_err(|e| threw(ctx, e))?;
            items.push(copy(&item, host, path)?);
        }
        return Ok(WorkerValue::Array(items));
    }
    let mut fields = Vec::new();
    // Own string keys, the ones that do not enumerate among them, in the
    // order the engine gives them.
    for key in object.own_keys::<String>(Filter::new().string()) {
        let key = key.map_err(|e| threw(ctx, e))?;
        let field: Value<'js> = object.get(key.as_str()).map_err(|e| threw(ctx, e))?;
        let field = copy(&field, host, path)?;
        fields.push((key, field));
    }
    Ok(WorkerValue::Object(fields))
}

/// The fields an Error is copied as, in Qt's order, before its other own
/// properties.
const ERROR_FIELDS: [&str; 4] = ["stack", "fileName", "lineNumber", "message"];

/// An Error as Qt copies one: `stack`, `fileName`, `lineNumber` and
/// `message`, then the other own properties it was given (a `code`). Where
/// the runtime has no `fileName` or `lineNumber` (a worker's), they are
/// read from the first frame of the stack.
fn copy_error<'js>(
    object: &Object<'js>,
    host: &mut HostHook<'_, 'js>,
    path: &mut Vec<usize>,
) -> Result<WorkerValue, CopyError> {
    let ctx = object.ctx();
    let read = |key: &str| -> Result<Value<'js>, CopyError> {
        object.get::<_, Value<'js>>(key).map_err(|e| threw(ctx, e))
    };
    let stack = read("stack")?;
    let stack_text = stack
        .as_string()
        .and_then(|s| s.to_string().ok())
        .unwrap_or_default();
    let frame = first_frame(&stack_text);
    let mut fields = Vec::new();
    for key in ERROR_FIELDS {
        let value = read(key)?;
        let copied = match (key, value.is_undefined(), frame) {
            ("fileName", true, Some((file, _))) => WorkerValue::String(file_url(file)),
            ("lineNumber", true, Some((_, line))) => WorkerValue::Number(f64::from(line)),
            _ => copy(&value, host, path)?,
        };
        fields.push((key.to_owned(), copied));
    }
    for key in object.own_keys::<String>(Filter::new().string()) {
        let key = key.map_err(|e| threw(ctx, e))?;
        if ERROR_FIELDS.contains(&key.as_str()) {
            continue;
        }
        let field: Value<'js> = object.get(key.as_str()).map_err(|e| threw(ctx, e))?;
        let field = copy(&field, host, path)?;
        fields.push((key, field));
    }
    Ok(WorkerValue::Object(fields))
}

/// The file and line of the first frame of a QuickJS stack:
/// `    at f (/dir/file.js:2:7)` or `    at /dir/file.js:2:7`.
fn first_frame(stack: &str) -> Option<(&str, u32)> {
    let line = stack
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("at "))?;
    let place = &line["at ".len()..];
    let place = match (place.rfind('('), place.strip_suffix(')')) {
        (Some(open), Some(inner)) => &inner[open + 1..],
        _ => place,
    };
    // `file:line:column`, or `file:line`; a file's name may hold colons
    // (`qrc:/a.js`), so it is read from the right.
    let mut parts = place.rsplitn(3, ':');
    let last = parts.next()?;
    let before = parts.next()?;
    match parts.next() {
        Some(file) if before.parse::<u32>().is_ok() && last.parse::<u32>().is_ok() => {
            Some((file, before.parse().ok()?))
        }
        _ => {
            let line = last.parse().ok()?;
            let file = place.strip_suffix(last)?.strip_suffix(':')?;
            Some((file, line))
        }
    }
}

/// A script's name as Qt gives an Error's `fileName`: a URL, a path made a
/// `file:` one.
fn file_url(file: &str) -> String {
    if file.starts_with('/') {
        format!("file://{file}")
    } else {
        file.to_owned()
    }
}

fn date_time<'js>(ctx: &Ctx<'js>, date: &Object<'js>) -> rquickjs::Result<f64> {
    let get_time: Function = ctx
        .globals()
        .get::<_, Object>("Date")?
        .get::<_, Object>("prototype")?
        .get("getTime")?;
    get_time.call((rquickjs::function::This(date.clone()),))
}

/// What a failed read threw, as text, the exception taken off the context.
fn threw(ctx: &Ctx<'_>, error: rquickjs::Error) -> CopyError {
    if !matches!(error, rquickjs::Error::Exception) {
        return CopyError::Threw(error.to_string());
    }
    let thrown = ctx.catch();
    let text = match ljos_js::describe_thrown(&thrown, "") {
        ljos_js::JsFault::JsException { message, .. } => message,
        other => other.to_string(),
    };
    CopyError::Threw(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stacks_first_frame_names_the_file_and_line() {
        assert_eq!(
            first_frame(
                "Error: boom\n    at f (/w/throws.js:2:39)\n    at <eval> (/w/throws.js:5:1)\n"
            ),
            Some(("/w/throws.js", 2))
        );
        assert_eq!(
            first_frame("    at /w/top.js:7:3\n"),
            Some(("/w/top.js", 7))
        );
        assert_eq!(first_frame("    at qrc:/a.js:4\n"), Some(("qrc:/a.js", 4)));
        assert_eq!(first_frame("    at native\n"), None);
        assert_eq!(first_frame(""), None);
    }

    #[test]
    fn a_path_is_a_file_url_and_a_url_stays_one() {
        assert_eq!(file_url("/w/throws.js"), "file:///w/throws.js");
        assert_eq!(file_url("qrc:/a.js"), "qrc:/a.js");
    }
}
