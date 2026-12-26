//! The engine without its JS host: what `js.rs` is when the `js` feature is
//! off. Nothing here starts QuickJS, as nothing links it.
//!
//! A binding or handler the compiler could not lower to tier 0, tier 1 or
//! AOT code is refused when its file loads ([`NEEDS_JS`]), so no script is
//! left to run. What stays is the API a crate built on the engine calls
//! whether or not scripts run: it answers as it does for a value that is
//! not a script's, since no [`Value::Js`] can be made ([`NoScriptValue`]).

use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::time::Duration;

use crate::engine::Engine;
use crate::error::{EngineError, JsError};
use crate::ids::ObjectId;
use crate::meta::MetaRef;
use crate::value::{Font, Value};

pub(crate) use crate::js_common::{QT_ENUM_KEYS, forwarded_prop, holds_js, qt_class, qt_enum_key};

pub(crate) use crate::js_common::NEEDS_JS;

/// The script value a [`JsHandle`](crate::JsHandle) would hold: there is
/// none without the JS host, so a `Value::Js` cannot be made, and a match
/// arm for one is never taken. `Value` stays 16 bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum NoScriptValue {}

impl Engine {
    /// No script file is ever imported (`Engine::refuse_scripts`).
    pub fn script_objects_held(&self) -> usize {
        0
    }

    pub(crate) fn release_scripts(&self, _ctx: crate::ids::ContextId) {}

    pub(crate) fn scripts_go_on(&self, _old: crate::ids::ContextId, _new: crate::ids::ContextId) {}

    /// Makes `font`'s family, sizes, weight, italics and style name those
    /// of every font made from now on, on this engine's thread, over the
    /// process's ([`Font::set_application_font`]); with `None` the
    /// process's again. What exists keeps its font. Held until the engine
    /// goes.
    pub fn set_default_font(&self, font: Option<&Font>) {
        self.inner.default_font.set(font);
    }

    /// The class an object of `meta` prints as.
    pub(crate) fn printed_class(&self, meta: &MetaRef) -> String {
        qt_class(meta)
    }

    /// The address `obj` prints.
    pub(crate) fn printed_address(&self, obj: crate::ObjectId) -> u64 {
        use slotmap::Key;
        obj.data().as_ffi()
    }

    /// Refused: there is no dispatch into JS to time.
    pub fn set_js_dispatch_budget(
        &self,
        _soft: Duration,
        _hard: Duration,
    ) -> Result<(), EngineError> {
        Err(EngineError::Js(format!(
            "set_js_dispatch_budget {NEEDS_JS}"
        )))
    }

    /// `None`: the JS host never starts.
    pub fn js_dispatch_slice(&self) -> Option<Duration> {
        None
    }

    /// Runs native work a script would have asked for. What it reads is
    /// not tracked, as with scripts: a binding that makes an object does
    /// not depend on what the object's own bindings read.
    pub(crate) fn native_for_script<R>(&self, f: impl FnOnce() -> R) -> R {
        self.untrack(f)
    }

    /// Runs native work: with no script running, all time is native.
    pub(crate) fn not_script_time<R>(&self, f: impl FnOnce() -> R) -> R {
        f()
    }

    /// Never: this build has no JS host.
    pub fn js_started(&self) -> bool {
        false
    }

    /// `v`: this build has no script to read it.
    pub fn copied_on_read(&self, v: Value) -> Value {
        v
    }

    /// Always: this build has no JS host.
    pub fn without_js(&self) -> bool {
        true
    }

    /// Nothing to do: this build has no JS host to keep from starting.
    ///
    /// # Errors
    ///
    /// Never; the signature is the one a build with the JS engine has.
    pub fn set_without_js(&self) -> Result<(), EngineError> {
        Ok(())
    }

    /// Drops `f`: the JS host it waits for never starts, so it would never
    /// be called.
    pub fn on_js_started(&self, f: impl Fn(&Engine) + 'static) {
        drop(f);
    }

    pub(crate) fn has_pending_js_jobs(&self) -> bool {
        false
    }

    pub(crate) fn pump_js_jobs(&self) {}

    pub(crate) fn js_interrupted(&self) -> bool {
        false
    }

    /// Refused with [`NEEDS_JS`]: there is no JS engine to evaluate it.
    pub fn eval_js(&self, source: &str) -> Result<Value, EngineError> {
        let start: String = source.chars().take(40).collect();
        Err(EngineError::Js(format!("eval_js(\"{start}\") {NEEDS_JS}")))
    }

    /// `v` itself: what only a copy would keep from changing is a
    /// script's, and there are none.
    pub(crate) fn copy_of(&self, v: &Value) -> Value {
        v.clone()
    }

    /// `v` itself, as [`Engine::copy_of`].
    pub fn deep_copy(&self, v: &Value) -> Value {
        v.clone()
    }

    /// `v` itself: there is no script's value to read.
    pub(crate) fn check_copy(&self, v: &Value) -> Option<Value> {
        Some(v.clone())
    }

    /// No script ever wrote.
    pub fn plain_script_writes(&self) -> u64 {
        0
    }

    /// No script ever read.
    pub fn quick_script_reads(&self) -> u64 {
        0
    }

    /// Where the JS running now was written: never, with no JS host.
    pub fn js_origin(&self) -> Option<crate::SourcePlace> {
        None
    }

    /// No script asks for an object.
    pub(crate) fn caller(&self) -> Option<crate::Caller> {
        None
    }

    /// The entries of a record: there is no JS object to have any.
    pub fn js_object_entries(&self, v: &Value) -> Vec<(String, Value)> {
        v.record_entries()
    }

    /// As [`Engine::js_object_entries`].
    pub fn js_initial_values(&self, v: &Value) -> Vec<(String, Value)> {
        v.record_entries()
    }

    /// One member of a record: there is no JS object to have any.
    pub fn js_member(&self, v: &Value, key: &str) -> Option<Value> {
        v.record_member(key)
    }

    /// The field `key` of a record; `undefined` for any other value.
    pub(crate) fn js_own_member(&self, v: &Value, key: &str) -> Value {
        v.record_member(key).unwrap_or_default()
    }

    /// `None`: only a JS value is a Date.
    pub(crate) fn js_date(&self, _v: &Value) -> Option<f64> {
        None
    }

    /// `None`: only a JS value is a Date, a `URL` or a RegExp.
    pub(crate) fn js_qt_class(&self, _v: &Value) -> Option<&'static str> {
        None
    }

    /// `false`: only a JS value is an array of the script's.
    pub(crate) fn is_js_array(&self, _v: &Value) -> bool {
        false
    }

    /// `None`: only a JS value prints through the JS host.
    pub fn js_text(&self, _v: &Value) -> Option<String> {
        None
    }

    /// `false`: only a JS function is callable.
    pub fn is_callable(&self, _v: &Value) -> bool {
        false
    }

    /// `None`: only a JS value is made a number by the JS host.
    pub fn js_number(&self, _v: &Value) -> Option<f64> {
        None
    }

    /// What a binding is warned when its value is refused.
    pub(crate) fn refusal(&self, _v: &Value, e: &EngineError) -> String {
        e.to_string()
    }

    /// `None`: only a JS ArrayBuffer has bytes.
    pub fn js_bytes(&self, _v: &Value) -> Option<Vec<u8>> {
        None
    }

    /// `None`: an ArrayBuffer is a JS object.
    pub fn js_array_buffer(&self, _bytes: Vec<u8>) -> Option<Value> {
        None
    }

    /// `None`: only a JS function can be called.
    pub fn call_js(&self, _f: &Value, _args: &[Value]) -> Option<Value> {
        None
    }

    /// [`JsError::NotCallable`]: only a JS function can be called.
    pub fn try_call_js(&self, _f: &Value, _args: &[Value]) -> Result<Value, JsError> {
        Err(JsError::NotCallable)
    }

    /// [`JsError::NotCallable`], as [`Engine::try_call_js`].
    pub fn try_call_value(
        &self,
        _this: ObjectId,
        _func: &Value,
        _args: &[Value],
    ) -> Result<Value, JsError> {
        Err(JsError::NotCallable)
    }

    /// `None`, as [`Engine::call_js`].
    pub fn call_value(&self, _this: ObjectId, _func: &Value, _args: &[Value]) -> Option<Value> {
        None
    }
}
