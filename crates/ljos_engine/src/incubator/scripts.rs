//! JavaScript files a QML file imports by path (`import "calc.js" as Calc`).
//!
//! The compiler hands over each script as an expression that makes its
//! object. A script without `.pragma library` is evaluated once per
//! instance of the importing component, as Qt does, so what it keeps is
//! that instance's own; a library is evaluated once for the engine.
//!
//! Across a reload a script keeps what it holds: an instance kept by the
//! reload takes the old instance's object, and a script whose text
//! changed is made again with each top-level variable carried over unless
//! the value the file starts it with changed. The objects that set a
//! script up in `Component.onCompleted` are kept and do not run it again.
//!
//! A script that is not a library runs in its importer's context, as in Qt:
//! a name it does not declare is looked up as the importing document's own
//! bindings look up a name they cannot place, its ids first, then the
//! members of its root ([`SCOPE`]). A library sees no document.

use crate::collections::HashMap;
use alloc::borrow::ToOwned;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::cell::RefCell;

use ljos_ir::Script;
use ljos_js::{HostFn, JsRef, JsValue, Scope};
use slotmap::{Key, KeyData};

use super::Instance;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::ContextId;
use crate::js::JsState;
use crate::log::LogLevel;
use crate::value::Value;

/// Each script's object: by the importing context (none for a library)
/// and the script's file. A context's entries go with it
/// ([`Engine::release_scripts`]), so a delegate that imports a script
/// leaves nothing behind.
type Made = HashMap<(Option<ContextId>, String), Held>;

/// The value each top-level variable of a script started with, as JSON,
/// by name; functions are left out, as they are always the new file's.
type Starts = HashMap<String, String>;

#[derive(Clone)]
struct Held {
    /// The text the object was made from.
    text: String,
    object: JsRef,
    /// What the script reads its importer's names through, for a script
    /// that is not a library: moved to the context an instance a reload
    /// keeps goes on in.
    scope: Option<JsRef>,
    /// Taken only while reloads are tracked, for a reload to tell a
    /// variable whose declaration was edited from one the script set.
    starts: Option<Rc<Starts>>,
}

/// The top-level variables of a script object and what they hold, as
/// `name\tJSON` lines. What JSON cannot say is told by its type, so two
/// values JSON cannot tell apart count as the same start.
const STARTS: &str = r#"(o) => Object.keys(o).flatMap((k) => {
    const v = o[k];
    if (typeof v === "function") return [];
    let j;
    try { j = JSON.stringify(v); } catch (e) { j = undefined; }
    return [k + "\t" + (j === undefined ? "?" + typeof v : j)];
}).join("\n")"#;

/// `__ljos_scriptScope(context)`: what a script that is not a library is
/// given for the names of the context it runs in (script.rs of the
/// compiler reads every name it does not declare and no global has through
/// it). `__ljos_scriptName` finds a name: `[false, value]` for an id or a
/// name the context was given, `[true, object]` for the object that has a
/// member of the name. A function of the document's is called on that
/// object, as Qt calls it. What nothing has is a ReferenceError to read,
/// as a global the script does not have is; to write, the error Qt gives.
/// Setting `__ljos_ctx` moves it to another context.
const SCOPE: &str = r#"(() => {
  const g = globalThis;
  const find = g.__ljos_scriptName;
  g.__ljos_scriptScope = function (ctx) {
    const scope = new Proxy(Object.create(null), {
      get(_, name) {
        if (typeof name !== "string") return undefined;
        const found = find(ctx, name);
        if (found === undefined) {
          if (name in g) return g[name];
          throw new ReferenceError(name + " is not defined");
        }
        if (!found[0]) return found[1];
        const holder = found[1];
        const v = holder[name];
        return typeof v === "function"
          ? new Proxy(v, { apply: (f, self, args) => Reflect.apply(f, self === scope ? holder : self, args) })
          : v;
      },
      set(_, name, v) {
        if (name === "__ljos_ctx") { ctx = v; return true; }
        const found = typeof name === "string" ? find(ctx, name) : undefined;
        if (found !== undefined && found[0]) { found[1][name] = v; return true; }
        throw new Error("Invalid write to global property \"" + String(name) + "\"");
      },
      has(_, name) {
        return typeof name === "string" && (find(ctx, name) !== undefined || name in g);
      },
    });
    return scope;
  };
})();"#;

/// Gives `to` what `from` holds in the variables named, one per line.
const CARRY: &str = r#"(from, to, names) => {
    for (const k of names.split("\n")) if (k) to[k] = from[k];
}"#;

#[derive(Default)]
pub(crate) struct ScriptObjects {
    made: RefCell<Made>,
}

impl Engine {
    /// `__ljos_scriptScope` and what it looks names up with.
    pub(crate) fn install_script_scope(&self, js: &JsState) -> Result<(), EngineError> {
        let w = Rc::downgrade(&self.inner);
        let find: HostFn = Rc::new(move |_scope, args| {
            let (Some(inner), [JsValue::String(ctx), JsValue::String(name)]) = (w.upgrade(), args)
            else {
                return Ok(JsValue::Undefined);
            };
            let Ok(ctx) = ctx.parse::<u64>() else {
                return Ok(JsValue::Undefined);
            };
            let engine = Engine::from_inner(inner);
            Ok(
                match engine.script_holder(KeyData::from_ffi(ctx).into(), name) {
                    Some(Ok(o)) => {
                        JsValue::Array(vec![JsValue::Bool(true), engine.to_js(&Value::Object(o))])
                    }
                    Some(Err(v)) => JsValue::Array(vec![JsValue::Bool(false), engine.to_js(&v)]),
                    None => JsValue::Undefined,
                },
            )
        });
        js.host
            .set_global_function("__ljos_scriptName", find)
            .map_err(EngineError::js)?;
        js.host
            .eval_script("script-scope", SCOPE)
            .map_err(EngineError::js)?;
        Ok(())
    }

    /// How many script objects the engine holds. For tests that watch
    /// for a leak.
    pub fn script_objects_held(&self) -> usize {
        self.extension::<ScriptObjects>().made.borrow().len()
    }

    /// Drops what the scripts of `ctx` made, so QuickJS can collect it.
    pub(crate) fn release_scripts(&self, ctx: ContextId) {
        let all = self.extension::<ScriptObjects>();
        let gone: Vec<_> = {
            let mut made = all.made.borrow_mut();
            let keys: Vec<_> = made
                .keys()
                .filter(|(o, _)| *o == Some(ctx))
                .cloned()
                .collect();
            keys.into_iter().filter_map(|k| made.remove(&k)).collect()
        };
        // Dropped unborrowed: a handle may run a finalizer.
        drop(gone);
    }

    /// The object `import "path" as Name` is in `inst`'s file.
    pub(crate) fn script_object(&self, s: &Scope<'_>, inst: &Instance, path: &str) -> JsValue {
        let Some(script) = inst.file.ir.scripts.iter().find(|sc| sc.path == path) else {
            self.log(
                LogLevel::Warning,
                "qml",
                format!("{}: the script \"{path}\" is not available", inst.file.url),
            );
            return JsValue::Undefined;
        };
        // The delegates and templates of a component share its scripts.
        let mut root = inst;
        while let Some(outer) = root.outer.as_deref() {
            root = outer;
        }
        let owner = (!script.library).then_some(root.context);
        // Beside the file that imports it, as its own `path` says. Only a
        // script made now needs it: this runs at every call that reads it.
        let url = || crate::loader::join_url(&inst.file.url, &script.path);
        match self.made_script(s, &inst.file.ir.scripts, script, &url, owner) {
            Some(held) => JsValue::Handle(held),
            None => JsValue::Undefined,
        }
    }

    /// The object of `script` for `owner`, made now unless it was made
    /// from the same text before.
    fn made_script(
        &self,
        s: &Scope<'_>,
        all: &[Script],
        script: &Script,
        url: &dyn Fn() -> String,
        owner: Option<ContextId>,
    ) -> Option<JsRef> {
        let objects = self.extension::<ScriptObjects>();
        let key = (owner, script.key.clone());
        let old = match objects.made.borrow().get(&key) {
            Some(h) if h.text == script.source => return Some(h.object.clone()),
            Some(h) => Some(h.clone()),
            None => None,
        };
        let (object, scope) = self.load_script(s, all, script, &url(), owner)?;
        let starts = self
            .reload_tracking()
            .then(|| Rc::new(script_starts(s, &object)));
        let held = Held {
            text: script.source.clone(),
            object: object.clone(),
            scope,
            starts,
        };
        if let Some(old) = &old {
            carry(s, old, &held);
        }
        objects.made.borrow_mut().insert(key, held);
        Some(object)
    }

    /// The scripts of `old`, an instance a reload replaces with `new`, go
    /// on in `new`: as they are, or into what `new` has made of them.
    pub(crate) fn scripts_go_on(&self, old: ContextId, new: ContextId) {
        let objects = self.extension::<ScriptObjects>();
        let mut into: Vec<(Held, Held)> = Vec::new();
        let mut moved: Vec<JsRef> = Vec::new();
        {
            let mut made = objects.made.borrow_mut();
            let theirs: Vec<(String, Held)> = made
                .iter()
                .filter(|((o, _), _)| *o == Some(old))
                .map(|((_, k), h)| (k.clone(), h.clone()))
                .collect();
            for (k, h) in theirs {
                match made.get(&(Some(new), k.clone())) {
                    Some(ours) => into.push((h, ours.clone())),
                    None => {
                        moved.extend(h.scope.clone());
                        made.insert((Some(new), k), h);
                    }
                }
            }
        }
        if into.is_empty() && moved.is_empty() {
            return;
        }
        let Ok(js) = self.js() else { return };
        let ctx = context_key(new);
        let mut stranded = 0;
        let _ = js
            .host
            .enter("reload scripts", js.host.config().slice, |s| {
                for (old, new) in &into {
                    carry(s, old, new);
                }
                for scope in &moved {
                    let set = s
                        .restore(scope)
                        .ok()
                        .and_then(|v| v.into_object())
                        .is_some_and(|o| o.set("__ljos_ctx", ctx.as_str()).is_ok());
                    stranded += usize::from(!set);
                }
                Ok(())
            });
        // A scope left on the old context reads none of the new one's
        // names: each would be a ReferenceError with no word of why.
        if stranded > 0 {
            self.log(
                LogLevel::Warning,
                "qml",
                format!("{stranded} script(s) kept by the reload still read the replaced instance's names"),
            );
        }
    }

    /// Makes `script` as a load: with the time limit a module of a file's
    /// own has, and that time given back to the run that first read it.
    /// Whichever binding reads a script first runs its top level, and a
    /// table worked out there (a road laid out once) is no more that
    /// binding's work than the file's own module is; held to the binding's
    /// limit it was cut off, and tried again by every binding after. A
    /// program that gives one run longer than a load (a slow machine's
    /// `LJOS_JS_SLICE_MS`) gives the script that long too.
    fn load_script(
        &self,
        s: &Scope<'_>,
        all: &[Script],
        script: &Script,
        url: &str,
        owner: Option<ContextId>,
    ) -> Option<(JsRef, Option<JsRef>)> {
        let Ok(js) = self.js() else {
            return self.evaluate_script(s, all, script, url, owner, &mut Vec::new());
        };
        let label = format!("script {}", script.key);
        let load = js.host.config().load_slice;
        let run = js.slice();
        let slice = load_slice(run, load);
        let made = js.host.native(|| {
            js.host.enter(&label, slice, |s| {
                Ok(self.evaluate_script(s, all, script, url, owner, &mut Vec::new()))
            })
        });
        // What the script threw is told by `evaluate_script`; a fault of
        // the run around it (a panic in native code it called) is told here.
        made.unwrap_or_else(|fault| {
            self.log(LogLevel::Warning, "qml", format!("{}: {fault}", script.key));
            None
        })
    }

    /// Makes `script` and what it imports: a library is the one the engine
    /// has, any other script a copy of the importing script's own (as qml6
    /// does). `chain` is what is being made, which the compiler keeps from
    /// going round; a project changed under it gets a warning instead.
    /// `owner` is the context a script that is not a library runs in; the
    /// object is given back with the scope it reads that context through.
    fn evaluate_script(
        &self,
        s: &Scope<'_>,
        all: &[Script],
        script: &Script,
        url: &str,
        owner: Option<ContextId>,
        chain: &mut Vec<String>,
    ) -> Option<(JsRef, Option<JsRef>)> {
        let imports = ljos_js::rquickjs::Array::new(s.ctx().clone()).ok()?;
        chain.push(script.key.clone());
        for (index, import) in script.imports.iter().enumerate() {
            let at = crate::loader::join_url(url, &import.path);
            let made = match all.iter().find(|sc| sc.key == import.key) {
                _ if chain.contains(&import.key) => None,
                Some(inner) if inner.library => {
                    self.made_script(s, all, inner, &|| at.clone(), None)
                }
                Some(inner) => self
                    .evaluate_script(s, all, inner, &at, owner, chain)
                    .map(|(object, _)| object),
                None => None,
            };
            match made.map(|held| s.restore(&held)) {
                Some(Ok(object)) => {
                    let _ = imports.set(index, object);
                }
                _ => self.log(
                    LogLevel::Warning,
                    "qml",
                    format!(
                        "{}: the script \"{}\" is not available",
                        script.key, import.path
                    ),
                ),
            }
        }
        chain.pop();
        // The source is a function of the script's own address and of
        // what it imports. Run under that address, what it throws is told
        // at the file's own line.
        if let Ok(js) = self.js() {
            js.lines.borrow_mut().add_script(url, &script.source);
        }
        let undefined = || ljos_js::rquickjs::Value::new_undefined(s.ctx().clone());
        let scope = match owner.filter(|_| !script.library) {
            Some(ctx) => s
                .ctx()
                .globals()
                .get::<_, ljos_js::rquickjs::Function>("__ljos_scriptScope")
                .and_then(|f| f.call((context_key(ctx),)))
                .unwrap_or_else(|_| undefined()),
            None => undefined(),
        };
        let kept = (!scope.is_undefined()).then(|| s.keep(scope.clone()));
        let mut options = ljos_js::rquickjs::context::EvalOptions::default();
        options.filename = Some(url.to_owned());
        let made: Result<ljos_js::rquickjs::Value, _> = s
            .ctx()
            .eval_with_options::<ljos_js::rquickjs::Function, _>(script.source.as_bytes(), options)
            .and_then(|f| f.call((url, imports, scope)));
        match made {
            Ok(object) => Some((s.keep(object), kept)),
            Err(error) => {
                // What the script threw, as a person would want to read it.
                let detail = match s.ctx().catch().into_exception() {
                    Some(exception) => exception.to_string(),
                    None => error.to_string(),
                };
                self.log(
                    LogLevel::Warning,
                    "qml",
                    format!("{}: {detail}", script.key),
                );
                None
            }
        }
    }
}

/// A context as `__ljos_scriptScope` is given it: a number too wide for a
/// JavaScript one, so its digits.
fn context_key(ctx: ContextId) -> String {
    ctx.data().as_ffi().to_string()
}

fn script_starts(s: &Scope<'_>, object: &JsRef) -> Starts {
    let lines: Option<String> = (|| {
        let f: ljos_js::rquickjs::Function = s.ctx().eval(STARTS).ok()?;
        f.call((s.restore(object).ok()?,)).ok()
    })();
    lines
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

/// The time a script's load gets: the longer of a run's and a load's, each
/// bound on its own. A program that raises only the run's hard limit (a slow
/// machine's `LJOS_JS_SLICE_MS`) keeps a run's few-millisecond soft bound, and
/// a load held to that would warn on every script it makes.
fn load_slice(run: ljos_js::Slice, load: ljos_js::Slice) -> ljos_js::Slice {
    ljos_js::Slice {
        soft: run.soft.max(load.soft),
        hard: run.hard.max(load.hard),
    }
}

/// Gives `new` the variables of `old` whose start is the same in both.
/// Without the starts of both, nothing is known to be the same.
fn carry(s: &Scope<'_>, old: &Held, new: &Held) {
    let (Some(was), Some(is)) = (&old.starts, &new.starts) else {
        return;
    };
    let names: Vec<&str> = was
        .iter()
        .filter(|(k, v)| is.get(*k) == Some(*v))
        .map(|(k, _)| k.as_str())
        .collect();
    if names.is_empty() {
        return;
    }
    let _ = (|| {
        let f: ljos_js::rquickjs::Function = s.ctx().eval(CARRY).ok()?;
        f.call::<_, ()>((
            s.restore(&old.object).ok()?,
            s.restore(&new.object).ok()?,
            names.join("\n"),
        ))
        .ok()
    })();
}

#[cfg(test)]
mod tests {
    use core::time::Duration;

    use super::load_slice;

    fn slice(soft: u64, hard: u64) -> ljos_js::Slice {
        ljos_js::Slice {
            soft: Duration::from_millis(soft),
            hard: Duration::from_millis(hard),
        }
    }

    #[test]
    fn a_longer_run_keeps_the_loads_soft_bound() {
        assert_eq!(load_slice(slice(4, 5000), slice(50, 2000)), slice(50, 5000));
    }

    #[test]
    fn a_default_run_takes_the_load_whole() {
        assert_eq!(load_slice(slice(4, 100), slice(50, 2000)), slice(50, 2000));
    }
}
