//! What crosses: a Rust value as JavaScript sees it.

use wasm_bindgen::JsValue;
use wasm_bindgen::convert::{FromWasmAbi, IntoWasmAbi};
use wasm_bindgen::describe::WasmDescribe;

use super::store::{Atom, ConvertError, ObjectId, face_of, id_of};

/// A value a property, an argument or a return can hold.
///
/// `Wire` is how it goes through wasm-bindgen: a number as a number, one call
/// that allocates nothing, and what has no direct form as a `JsValue`. What
/// an application's type did with the native trait it does with this one: the
/// native `Value` does not exist here, so such an impl is the one source line
/// that needs a `cfg`.
pub trait LjosValue: Clone + 'static {
    type Wire: IntoWasmAbi + FromWasmAbi + WasmDescribe;
    fn from_js(value: &JsValue) -> Result<Self, ConvertError>;
    fn to_js(&self) -> JsValue;
    fn into_wire(self) -> Self::Wire;
    fn from_wire(wire: Self::Wire) -> Result<Self, ConvertError>;
    /// Whether a write of `other` over this is no change.
    fn same(&self, other: &Self) -> bool;
    /// The kernel's kind for it in the tool's metadata, as JSON: the
    /// compiler's word for what a method returns, which an alias does not
    /// hide as its tokens do.
    #[doc(hidden)]
    const KIND_JSON: &'static str = "\"var\"";
}

macro_rules! number {
    ($($t:ty => $kind:literal),*) => {$(
        impl LjosValue for $t {
            type Wire = $t;
            const KIND_JSON: &'static str = $kind;
            fn from_js(value: &JsValue) -> Result<Self, ConvertError> {
                value.as_f64().map(|n| n as $t).ok_or_else(|| ConvertError::new(stringify!($t)))
            }
            fn to_js(&self) -> JsValue {
                JsValue::from_f64(f64::from(*self))
            }
            fn into_wire(self) -> $t {
                self
            }
            fn from_wire(wire: $t) -> Result<Self, ConvertError> {
                Ok(wire)
            }
            #[allow(clippy::float_cmp)]
            fn same(&self, other: &Self) -> bool {
                self == other
            }
        }
    )*};
}
number!(i32 => "\"int\"", u32 => "\"int\"", f32 => "\"real\"", f64 => "\"real\"");

// Up to 2^53, which is what JavaScript can hold of one anyway.
impl LjosValue for i64 {
    const KIND_JSON: &'static str = "\"int\"";
    type Wire = f64;
    fn from_js(value: &JsValue) -> Result<Self, ConvertError> {
        value
            .as_f64()
            .map(|n| n as i64)
            .ok_or_else(|| ConvertError::new("i64"))
    }
    fn to_js(&self) -> JsValue {
        JsValue::from_f64(*self as f64)
    }
    fn into_wire(self) -> f64 {
        self as f64
    }
    fn from_wire(wire: f64) -> Result<Self, ConvertError> {
        Ok(wire as i64)
    }
    fn same(&self, other: &Self) -> bool {
        self == other
    }
}

impl LjosValue for bool {
    const KIND_JSON: &'static str = "\"bool\"";
    type Wire = bool;
    fn from_js(value: &JsValue) -> Result<Self, ConvertError> {
        value.as_bool().ok_or_else(|| ConvertError::new("bool"))
    }
    fn to_js(&self) -> JsValue {
        JsValue::from_bool(*self)
    }
    fn into_wire(self) -> bool {
        self
    }
    fn from_wire(wire: bool) -> Result<Self, ConvertError> {
        Ok(wire)
    }
    fn same(&self, other: &Self) -> bool {
        self == other
    }
}

impl LjosValue for String {
    const KIND_JSON: &'static str = "\"string\"";
    type Wire = String;
    fn from_js(value: &JsValue) -> Result<Self, ConvertError> {
        value.as_string().ok_or_else(|| ConvertError::new("string"))
    }
    fn to_js(&self) -> JsValue {
        JsValue::from_str(self)
    }
    fn into_wire(self) -> String {
        self
    }
    fn from_wire(wire: String) -> Result<Self, ConvertError> {
        Ok(wire)
    }
    fn same(&self, other: &Self) -> bool {
        self == other
    }
}

impl LjosValue for Atom {
    const KIND_JSON: &'static str = "\"string\"";
    type Wire = String;
    fn from_js(value: &JsValue) -> Result<Self, ConvertError> {
        String::from_js(value).map(|s| Atom::from(s.as_str()))
    }
    fn to_js(&self) -> JsValue {
        JsValue::from_str(self)
    }
    fn into_wire(self) -> String {
        self.to_string()
    }
    fn from_wire(wire: String) -> Result<Self, ConvertError> {
        Ok(Atom::from(wire.as_str()))
    }
    fn same(&self, other: &Self) -> bool {
        self == other
    }
}

impl LjosValue for () {
    const KIND_JSON: &'static str = "null";
    type Wire = JsValue;
    fn from_js(_: &JsValue) -> Result<Self, ConvertError> {
        Ok(())
    }
    fn to_js(&self) -> JsValue {
        JsValue::UNDEFINED
    }
    fn into_wire(self) -> JsValue {
        JsValue::UNDEFINED
    }
    fn from_wire(_: JsValue) -> Result<Self, ConvertError> {
        Ok(())
    }
    fn same(&self, _: &Self) -> bool {
        true
    }
}

impl LjosValue for ObjectId {
    type Wire = JsValue;
    fn from_js(value: &JsValue) -> Result<Self, ConvertError> {
        id_of(value).ok_or_else(|| ConvertError::new("object"))
    }
    fn to_js(&self) -> JsValue {
        face_of(*self).unwrap_or(JsValue::NULL)
    }
    fn into_wire(self) -> JsValue {
        self.to_js()
    }
    fn from_wire(wire: JsValue) -> Result<Self, ConvertError> {
        Self::from_js(&wire)
    }
    fn same(&self, other: &Self) -> bool {
        self == other
    }
}

impl<T: LjosValue> LjosValue for Option<T> {
    type Wire = JsValue;
    fn from_js(value: &JsValue) -> Result<Self, ConvertError> {
        if value.is_null() || value.is_undefined() {
            Ok(None)
        } else {
            T::from_js(value).map(Some)
        }
    }
    fn to_js(&self) -> JsValue {
        self.as_ref().map_or(JsValue::NULL, T::to_js)
    }
    fn into_wire(self) -> JsValue {
        self.to_js()
    }
    fn from_wire(wire: JsValue) -> Result<Self, ConvertError> {
        Self::from_js(&wire)
    }
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Some(a), Some(b)) => a.same(b),
            (None, None) => true,
            _ => false,
        }
    }
}

impl<T: LjosValue> LjosValue for Vec<T> {
    type Wire = JsValue;
    fn from_js(value: &JsValue) -> Result<Self, ConvertError> {
        if !js_sys::Array::is_array(value) {
            return Err(ConvertError::new("array"));
        }
        js_sys::Array::from(value)
            .iter()
            .map(|v| T::from_js(&v))
            .collect()
    }
    fn to_js(&self) -> JsValue {
        self.iter().map(T::to_js).collect::<js_sys::Array>().into()
    }
    fn into_wire(self) -> JsValue {
        self.to_js()
    }
    fn from_wire(wire: JsValue) -> Result<Self, ConvertError> {
        Self::from_js(&wire)
    }
    fn same(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().zip(other).all(|(a, b)| a.same(b))
    }
}

/// Any value, as it is in JavaScript.
#[derive(Clone, Debug, Default)]
pub struct Value(pub JsValue);

impl LjosValue for Value {
    type Wire = JsValue;
    fn from_js(value: &JsValue) -> Result<Self, ConvertError> {
        Ok(Self(value.clone()))
    }
    fn to_js(&self) -> JsValue {
        self.0.clone()
    }
    fn into_wire(self) -> JsValue {
        self.0
    }
    fn from_wire(wire: JsValue) -> Result<Self, ConvertError> {
        Ok(Self(wire))
    }
    fn same(&self, other: &Self) -> bool {
        js_sys::Object::is(&self.0, &other.0)
    }
}

/// What the native `Value`'s readers give, read off the JavaScript value. A
/// list or a map is copied out, as there is no Rust slice to lend.
impl Value {
    pub fn is_nullish(&self) -> bool {
        self.0.is_null() || self.0.is_undefined()
    }

    pub fn as_number(&self) -> Option<f64> {
        self.0.as_f64()
    }

    pub fn as_str(&self) -> Option<String> {
        self.0.as_string()
    }

    pub fn as_bool(&self) -> Option<bool> {
        self.0.as_bool()
    }

    /// An object of the runtime's, a native type's face or another.
    pub fn as_object(&self) -> Option<ObjectId> {
        is_qobject(&self.0).then(|| id_of(&self.0)).flatten()
    }

    pub fn as_list(&self) -> Option<Vec<Value>> {
        js_sys::Array::is_array(&self.0)
            .then(|| js_sys::Array::from(&self.0).iter().map(Value).collect())
    }

    /// A plain object's own members, in their order.
    pub fn as_map(&self) -> Option<Vec<(Atom, Value)>> {
        if !self.0.is_object() || js_sys::Array::is_array(&self.0) || is_qobject(&self.0) {
            return None;
        }
        let object = js_sys::Object::from(self.0.clone());
        Some(
            js_sys::Object::keys(&object)
                .iter()
                .filter_map(|k| {
                    let v = js_sys::Reflect::get(&object, &k).ok()?;
                    Some((Atom::from(k.as_string()?.as_str()), Value(v)))
                })
                .collect(),
        )
    }

    /// A member of a plain object, or of an array by its number.
    pub fn get(&self, key: &str) -> Option<Value> {
        if !self.0.is_object() {
            return None;
        }
        let v = js_sys::Reflect::get(&self.0, &JsValue::from_str(key)).ok()?;
        (!v.is_undefined()).then_some(Value(v))
    }

    pub fn type_of(&self) -> &'static str {
        match self.0.js_typeof().as_string().as_deref() {
            Some("undefined") => "undefined",
            Some("boolean") => "boolean",
            Some("number") => "number",
            Some("string") => "string",
            Some("function") => "function",
            Some("symbol") => "symbol",
            Some("bigint") => "bigint",
            _ => "object",
        }
    }

    pub fn to_boolean(&self) -> bool {
        self.0.is_truthy()
    }

    pub fn to_number(&self) -> f64 {
        // JavaScript's `Number(v)`, called so that what it throws for (a
        // symbol) is NaN, as the desktop's `to_number` never fails: `+v`
        // would throw through the wasm with the store borrowed.
        self.0.as_f64().unwrap_or_else(|| {
            js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("Number"))
                .ok()
                .map(js_sys::Function::from)
                .and_then(|f| f.call1(&JsValue::NULL, &self.0).ok())
                .and_then(|n| n.as_f64())
                .unwrap_or(f64::NAN)
        })
    }

    pub fn to_js_string(&self) -> Atom {
        // JavaScript's `String(v)`, which never throws for a symbol either.
        let string = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("String"))
            .ok()
            .map(js_sys::Function::from)
            .and_then(|f| f.call1(&JsValue::NULL, &self.0).ok())
            .and_then(|s| s.as_string())
            .unwrap_or_default();
        Atom::from(string.as_str())
    }
}

impl From<JsValue> for Value {
    fn from(value: JsValue) -> Self {
        Self(value)
    }
}

/// Whether a value is an object of the runtime's (`$type`) or a native type's
/// face, which a structured value does not hold.
pub(super) fn is_qobject(value: &JsValue) -> bool {
    value.is_object()
        && ["$type", "$ljosId"]
            .iter()
            .any(|key| js_sys::Reflect::has(value, &JsValue::from_str(key)).unwrap_or(false))
}

/// How deep a structured value may nest: a value that holds itself stops
/// here instead of running out of stack.
const DEEPEST: usize = 256;

/// Structured data, as natively (`TypeTag::Data`): walked off the
/// JavaScript value, never through JSON text. A whole number up to 2^53 is
/// an integer; NaN and the infinities, which JSON has no form for, are null;
/// a member that is undefined or a function is left out, as `JSON.stringify`
/// leaves it; an object of the runtime's is refused.
impl LjosValue for serde_json::Value {
    type Wire = JsValue;
    fn from_js(value: &JsValue) -> Result<Self, ConvertError> {
        data_from_js(value, 0)
    }
    fn to_js(&self) -> JsValue {
        data_to_js(self)
    }
    fn into_wire(self) -> JsValue {
        data_to_js(&self)
    }
    fn from_wire(wire: JsValue) -> Result<Self, ConvertError> {
        data_from_js(&wire, 0)
    }
    fn same(&self, other: &Self) -> bool {
        self == other
    }
}

fn data_from_js(value: &JsValue, depth: usize) -> Result<serde_json::Value, ConvertError> {
    use serde_json::Value as J;
    if depth > DEEPEST {
        return Err(ConvertError::new("data nested less deeply"));
    }
    if value.is_null() || value.is_undefined() {
        return Ok(J::Null);
    }
    if let Some(b) = value.as_bool() {
        return Ok(J::Bool(b));
    }
    if let Some(n) = value.as_f64() {
        return Ok(number(n));
    }
    if let Some(s) = value.as_string() {
        return Ok(J::String(s));
    }
    if js_sys::Array::is_array(value) {
        return js_sys::Array::from(value)
            .iter()
            .map(|v| data_from_js(&v, depth + 1))
            .collect::<Result<_, _>>()
            .map(J::Array);
    }
    if !value.is_object() || value.is_function() || is_qobject(value) {
        return Err(ConvertError::new("data"));
    }
    let object = js_sys::Object::from(value.clone());
    let mut map = serde_json::Map::new();
    for key in js_sys::Object::keys(&object).iter() {
        let Some(name) = key.as_string() else {
            continue;
        };
        let member = js_sys::Reflect::get(&object, &key).map_err(|_| ConvertError::new("data"))?;
        if member.is_undefined() || member.is_function() {
            continue;
        }
        map.insert(name, data_from_js(&member, depth + 1)?);
    }
    Ok(J::Object(map))
}

fn number(n: f64) -> serde_json::Value {
    const EXACT: f64 = 9_007_199_254_740_992.0;
    if n.fract() == 0.0 && n.abs() <= EXACT {
        serde_json::Value::from(n as i64)
    } else {
        serde_json::Number::from_f64(n).map_or(serde_json::Value::Null, serde_json::Value::Number)
    }
}

fn data_to_js(value: &serde_json::Value) -> JsValue {
    use serde_json::Value as J;
    match value {
        J::Null => JsValue::NULL,
        J::Bool(b) => JsValue::from_bool(*b),
        J::Number(n) => JsValue::from_f64(n.as_f64().unwrap_or(f64::NAN)),
        J::String(s) => JsValue::from_str(s),
        J::Array(items) => items
            .iter()
            .map(data_to_js)
            .collect::<js_sys::Array>()
            .into(),
        J::Object(map) => {
            let object = js_sys::Object::new();
            for (k, v) in map {
                let _ = js_sys::Reflect::set(&object, &JsValue::from_str(k), &data_to_js(v));
            }
            object.into()
        }
    }
}

/// A map by name: a plain object's members, each of `T`.
macro_rules! map {
    ($($map:ident),*) => {$(
        impl<T: LjosValue> LjosValue for std::collections::$map<String, T> {
            type Wire = JsValue;
            fn from_js(value: &JsValue) -> Result<Self, ConvertError> {
                if value.is_null() || value.is_undefined() {
                    return Ok(Self::new());
                }
                if !value.is_object() || js_sys::Array::is_array(value) || is_qobject(value) {
                    return Err(ConvertError::new("map"));
                }
                let object = js_sys::Object::from(value.clone());
                js_sys::Object::keys(&object)
                    .iter()
                    .filter_map(|k| {
                        let v = js_sys::Reflect::get(&object, &k).ok()?;
                        Some((k.as_string()?, v))
                    })
                    .map(|(k, v)| T::from_js(&v).map(|v| (k, v)))
                    .collect()
            }
            fn to_js(&self) -> JsValue {
                let object = js_sys::Object::new();
                for (k, v) in self {
                    let _ = js_sys::Reflect::set(&object, &JsValue::from_str(k), &v.to_js());
                }
                object.into()
            }
            fn into_wire(self) -> JsValue {
                self.to_js()
            }
            fn from_wire(wire: JsValue) -> Result<Self, ConvertError> {
                Self::from_js(&wire)
            }
            fn same(&self, other: &Self) -> bool {
                self.len() == other.len()
                    && self.iter().all(|(k, v)| other.get(k).is_some_and(|o| v.same(o)))
            }
        }
    )*};
}
map!(BTreeMap);
