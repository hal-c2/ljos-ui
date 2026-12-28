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
//! members of its root ([`SCOPE`]). One the document imports itself, with
//! no import of its own, has the document's imports too: the types and
//! what each import is named ([`Script::names`]). A library sees no
//! document.
//!
//! A module that awaits at its top level gives a promise of what it
//! exports. What imports it waits, as an ECMAScript module's importers
//! wait: a module that imports it runs once it is done, and a binding that
//! reads it while it runs is quiet and runs again once it is done
//! ([`Wait`]). One whose top level throws is told once, by the module that
//! threw, and what imports it does not run.

use crate::collections::HashMap;
use alloc::borrow::ToOwned;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_ir::{Arg, ImportSource, NamedType, NamedTypeKind, Script, TypeRef};
use ljos_js::{HostFn, JsRef, JsValue, Scope};
use ljos_reactive::NodeId;
use slotmap::{Key, KeyData};

use super::Instance;
use super::named::Reader;
use crate::WriteKind;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::ContextId;
use crate::js::JsState;
use crate::loader::LoadedFile;
use crate::log::LogLevel;
use crate::value::Value;

/// Each script's object: by the importing context (none for a library)
/// and the script's file. A context's entries go with it
/// ([`Engine::release_scripts`]), so a delegate that imports a script
/// leaves nothing behind.
type MadeAll = HashMap<(Option<ContextId>, String), Held>;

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
    /// Of a module that awaits at its top level: whether it is done. Till
    /// it is, `object` is the promise of what it exports.
    wait: Option<Rc<Wait>>,
}

/// A module's top level that awaits.
struct Wait {
    key: String,
    top: Cell<Top>,
    /// What each binding that reads the module while it runs reads, and
    /// its end writes: made by the first such binding.
    node: Cell<Option<NodeId>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Top {
    Running,
    Done,
    Threw,
}

/// A script's object as its importers are given it.
enum Made {
    Object(JsRef),
    /// The promise of a module whose top level has not finished, or threw.
    Waiting(JsRef, Rc<Wait>),
}

/// What a name a script reads is among what its importer imports.
enum Imported {
    /// A type, a singleton, or another script.
    Value(JsValue),
    /// `import … as Alias`, whose types are asked for as `Alias.Type`.
    Types,
}

/// What the message a binding that reads a module still running is
/// thrown ends with ([`MODULES`]).
const RUNNING: &str = " has not finished its top level";

/// The modules' part of [`SCOPE`], over `__ljos_moduleSettled(id, done,
/// told)`, which the engine gives:
///
/// - `__ljos_moduleWait(promise, id)` tells the engine when the top level
///   whose promise it is settles. What it threw is told only by the module
///   whose own top level threw it: a module that rejects because an import
///   did is not news. That is known by the promise, not by what was thrown,
///   since a thrown string or number has no identity to remember.
/// - `__ljos_moduleAfter(f, url, imports, scope)` runs `f`, a module's
///   top level, once each import that is a promise is done, giving it what
///   each exports; it rejects as the first import that rejects does.
/// - `__ljos_moduleRunning(key)` stands for a module still running: what
///   reads it is thrown a ReferenceError, as a binding not yet initialised.
const MODULES: &str = r#"(() => {
  const g = globalThis;
  const settled = g.__ljos_moduleSettled;
  const passed = new WeakSet();
  g.__ljos_moduleWait = (promise, id) => {
    promise.then(() => settled(id, true), (e) => {
      if (passed.has(promise)) return settled(id, false);
      let text;
      try { text = String(e); } catch (_) { text = typeof e; }
      settled(id, false, text);
    });
  };
  g.__ljos_moduleAfter = (f, url, imports, scope) => {
    const list = Array.from(imports);
    const waits = list.map((it) => (it instanceof Promise ? it : undefined));
    const after = Promise.all(waits).then(
      (done) => f(url, list.map((it, i) => (it instanceof Promise ? done[i] : it)), scope),
      (e) => { passed.add(after); throw e; });
    return after;
  };
  g.__ljos_moduleRunning = (key) => {
    const running = () => { throw new ReferenceError(key + "@RUNNING@"); };
    return new Proxy(Object.create(null), {
      get: running, has: running, set: running, ownKeys: running,
      getOwnPropertyDescriptor: running, defineProperty: running, deleteProperty: running,
    });
  };
})();"#;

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

/// `__ljos_scriptScope(context, key)`: what a script that is not a library is
/// given for the names of the context it runs in (script.rs of the
/// compiler reads every name it does not declare and no global has through
/// it). `__ljos_scriptName` finds a name: `[false, value]` for an id or a
/// name the context was given, `[true, object]` for the object that has a
/// member of the name. A function of the document's is called on that
/// object, as Qt calls it. What nothing has is a ReferenceError to read,
/// as a global the script does not have is; to write, the error Qt gives.
/// Setting `__ljos_ctx` moves it to another context.
///
/// `key` is the script's own when the document imports it itself, and
/// empty otherwise. `__ljos_scriptType(context, key, name)` then finds what
/// the document's file imports: `[0, value]` for a type, a singleton or
/// another script, `[1]` for what an import of types is named, whose
/// types are asked for as `Alias.Type`. A name that starts with no
/// lower-case letter is looked for there before the document's members, as
/// the document's own bindings look for it.
const SCOPE: &str = r#"(() => {
  const g = globalThis;
  const find = g.__ljos_scriptName;
  const typeOf = g.__ljos_scriptType;
  g.__ljos_scriptScope = function (ctx, key) {
    const spaces = new Map();
    // What `import … as alias` names: its types are its members, and it
    // has no other. A write to it is ignored.
    const space = (alias) => {
      let made = spaces.get(alias);
      if (made !== undefined) return made;
      const own = Object.create(null, {
        [Symbol.hasInstance]: { value: () => false },
        toString: { value: () => "Unknown Type" },
      });
      const member = (name) => typeOf(ctx, key, alias + "." + name)?.[1];
      made = new Proxy(own, {
        get: (_, name) => (typeof name !== "string" || name in own ? own[name] : member(name)),
        has: (_, name) => name in own || (typeof name === "string" && member(name) !== undefined),
        set: () => true,
      });
      spaces.set(alias, made);
      return made;
    };
    const imported = (name) => {
      const found = key ? typeOf(ctx, key, name) : undefined;
      if (found === undefined) return undefined;
      return found[0] ? space(name) : found[1];
    };
    const capital = (name) => {
      const c = name.charCodeAt(0);
      return c < 97 || c > 122;
    };
    const late = (name) => {
      const v = imported(name);
      return v === undefined ? undefined : [false, v];
    };
    // What asks for the object that has a name, to write a member of what
    // it holds there (value_faces.rs), finds this on the scope.
    const holderOf = (name) => {
      const found = find(ctx, name);
      return found !== undefined && found[0] ? found[1] : undefined;
    };
    const target = Object.create(null);
    Object.defineProperty(target, "__ljosHolder", { value: holderOf });
    const scope = new Proxy(target, {
      get(_, name) {
        if (typeof name !== "string") return undefined;
        if (name === "__ljosHolder") return holderOf;
        const early = capital(name);
        const type = early ? imported(name) : undefined;
        if (type !== undefined) return type;
        const found = find(ctx, name) ?? (early ? undefined : late(name));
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
        return typeof name === "string"
          && (find(ctx, name) !== undefined || imported(name) !== undefined || name in g);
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
    made: RefCell<MadeAll>,
    /// The modules whose top level runs, by the number
    /// `__ljos_moduleSettled` is given.
    waits: RefCell<HashMap<u32, Rc<Wait>>>,
    next: Cell<u32>,
    /// What is being made: a script that reads its own import name while it
    /// runs is given nothing, not another of itself.
    making: RefCell<Vec<(Option<ContextId>, String)>>,
    /// A binding read a module still running: what it is thrown for that
    /// is not told, as it runs again once the module is done.
    quiet: Cell<bool>,
}

impl Engine {
    /// `__ljos_scriptScope` and what it looks names up with.
    pub(crate) fn install_script_scope(&self, js: &JsState) -> Result<(), EngineError> {
        let w = Rc::downgrade(&self.inner);
        let find: HostFn = Rc::new(move |scope, args| {
            let (Some(inner), [JsValue::String(ctx), JsValue::String(name)]) = (w.upgrade(), args)
            else {
                return Ok(JsValue::Undefined);
            };
            let Ok(ctx) = ctx.parse::<u64>() else {
                return Ok(JsValue::Undefined);
            };
            let engine = Engine::from_inner(inner);
            let ctx = KeyData::from_ffi(ctx).into();
            Ok(match engine.script_holder(ctx, name) {
                Some(Ok(o)) => {
                    JsValue::Array(vec![JsValue::Bool(true), engine.holder_js(scope, ctx, o)])
                }
                Some(Err(v)) => JsValue::Array(vec![JsValue::Bool(false), engine.to_js(&v)]),
                None => JsValue::Undefined,
            })
        });
        js.host
            .set_global_function("__ljos_scriptName", find)
            .map_err(EngineError::js)?;
        let w = Rc::downgrade(&self.inner);
        let types: HostFn = Rc::new(move |s, args| {
            let (
                Some(inner),
                [
                    JsValue::String(ctx),
                    JsValue::String(key),
                    JsValue::String(name),
                ],
            ) = (w.upgrade(), args)
            else {
                return Ok(JsValue::Undefined);
            };
            let Ok(ctx) = ctx.parse::<u64>() else {
                return Ok(JsValue::Undefined);
            };
            let ctx = KeyData::from_ffi(ctx).into();
            let found = Engine::from_inner(inner).script_import(s, ctx, key, name);
            Ok(match found {
                Some(Imported::Value(value)) => JsValue::Array(vec![JsValue::Number(0.0), value]),
                Some(Imported::Types) => JsValue::Array(vec![JsValue::Number(1.0)]),
                None => JsValue::Undefined,
            })
        });
        js.host
            .set_global_function("__ljos_scriptType", types)
            .map_err(EngineError::js)?;
        js.host
            .eval_script("script-scope", SCOPE)
            .map_err(EngineError::js)?;
        let w = Rc::downgrade(&self.inner);
        let settled: HostFn = Rc::new(move |_scope, args| {
            let (Some(inner), Some(JsValue::Number(id)), Some(JsValue::Bool(done))) =
                (w.upgrade(), args.first(), args.get(1))
            else {
                return Ok(JsValue::Undefined);
            };
            let told = match args.get(2) {
                Some(JsValue::String(text)) => Some(text.as_str()),
                _ => None,
            };
            Engine::from_inner(inner).module_settled(*id as u32, *done, told);
            Ok(JsValue::Undefined)
        });
        js.host
            .set_global_function("__ljos_moduleSettled", settled)
            .map_err(EngineError::js)?;
        js.host
            .eval_script("script-modules", &MODULES.replace("@RUNNING@", RUNNING))
            .map_err(EngineError::js)?;
        Ok(())
    }

    /// The top level of the module `__ljos_moduleWait` was given `id` for
    /// is done, or threw what `told` says (none when another module told
    /// it): what read it while it ran runs again.
    fn module_settled(&self, id: u32, done: bool, told: Option<&str>) {
        let objects = self.extension::<ScriptObjects>();
        let Some(wait) = objects.waits.borrow_mut().remove(&id) else {
            return;
        };
        wait.top.set(if done { Top::Done } else { Top::Threw });
        if let Some(told) = told {
            self.log(LogLevel::Warning, "qml", format!("{}: {told}", wait.key));
        }
        if let Some(n) = wait.node.get() {
            let _ = self
                .inner
                .graph
                .write(n, Value::Bool(true), WriteKind::Initial);
        }
    }

    /// Whether `message`, a binding's exception, is what reading a module
    /// still running threw: a binding that read one runs again once it is
    /// done, so it is not told.
    pub(crate) fn read_running_module(&self, message: &str) -> bool {
        let objects = self.extension::<ScriptObjects>();
        objects.quiet.take() && message.ends_with(RUNNING)
    }

    /// A run of script begins outside any other: what a binding read
    /// before it is no news to it.
    pub(crate) fn forget_running_module(&self) {
        self.extension::<ScriptObjects>().quiet.set(false);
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
        // The delegates and templates of a component share its scripts.
        let mut root = inst;
        while let Some(outer) = root.outer.as_deref() {
            root = outer;
        }
        self.script_in(s, &inst.file, root.context, path)
    }

    /// The object `import "path" as Name` is in `file`, for the instance of
    /// it whose context is `ctx`.
    pub(super) fn script_in(
        &self,
        s: &Scope<'_>,
        file: &LoadedFile,
        ctx: ContextId,
        path: &str,
    ) -> JsValue {
        let Some(script) = file.ir.scripts.iter().find(|sc| sc.path == path) else {
            self.log(
                LogLevel::Warning,
                "qml",
                format!("{}: the script \"{path}\" is not available", file.url),
            );
            return JsValue::Undefined;
        };
        let owner = (!script.library).then_some(ctx);
        // Beside the file that imports it, as its own `path` says. Only a
        // script made now needs it: this runs at every call that reads it.
        let url = || crate::loader::join_url(&file.url, &script.path);
        match self.made_script(s, &file.ir.scripts, script, &url, owner) {
            Some(Made::Object(held)) => JsValue::Handle(held),
            Some(Made::Waiting(_, wait)) if wait.top.get() == Top::Running => {
                self.read_while_running(s, &wait)
            }
            // Its top level threw, which was told then.
            Some(Made::Waiting(..)) | None => JsValue::Undefined,
        }
    }

    /// What `name` is to the script `key` of the file whose instance has
    /// the context `ctx`, by that file's imports ([`Script::names`]).
    fn script_import(
        &self,
        s: &Scope<'_>,
        ctx: ContextId,
        key: &str,
        name: &str,
    ) -> Option<Imported> {
        let file = self.file_of_context(ctx)?;
        let script = file.ir.scripts.iter().find(|script| script.key == key)?;
        let named = |name: &str| script.names.iter().find(|import| import.name == name);
        let of_type = |ty: &TypeRef| {
            let meta = self.type_for_script(self.type_meta(&file, ty))?;
            Some(self.type_face(s, &meta, Some(&file.url), file.is_ljos_ui()))
        };
        let Some(import) = named(name) else {
            // One of all that is behind an import the script keeps, or
            // reads by a name it works out.
            let (alias, ty) = name.split_once('.')?;
            let (types, scripts) = match &named(alias)?.arg {
                Arg::Types { types, scripts, .. } => (&types[..], &scripts[..]),
                Arg::Namespace { .. } => (&[][..], &[][..]),
                _ => return None,
            };
            if let Ok(at) = scripts.binary_search_by(|t| t.name.as_str().cmp(ty)) {
                let script = self.script_in(s, &file, ctx, &scripts[at].path);
                return Some(Imported::Value(script));
            }
            let Ok(at) = types.binary_search_by(|t| t.name.as_str().cmp(ty)) else {
                let url = crate::loader::join_url(&file.url, &script.path);
                return self
                    .import_member_js(s, &file, &url, Some(alias), ty)
                    .or_else(|| {
                        // Nothing attaches to a script.
                        let reader = Reader {
                            object: None,
                            context: Some(ctx),
                            root: Some(ctx),
                        };
                        self.unlisted_js(s, &file, name, reader)
                    })
                    .map(Imported::Value);
            };
            let NamedType { ty, kind, .. } = &types[at];
            return Some(Imported::Value(match kind {
                NamedTypeKind::Singleton => self.singleton_value_js(ty, ctx),
                // Nothing attaches to a script.
                NamedTypeKind::Type | NamedTypeKind::Attached => of_type(ty)?,
            }));
        };
        Some(Imported::Value(match &import.arg {
            Arg::Type(ty) => of_type(ty)?,
            Arg::Singleton(ty) => self.singleton_value_js(ty, ctx),
            Arg::Namespace {
                source: ImportSource::Path(path),
                ..
            } if ljos_ir::is_script_path(path) => self.script_in(s, &file, ctx, path),
            Arg::Namespace { .. } | Arg::Types { .. } => return Some(Imported::Types),
            _ => return None,
        }))
    }

    /// What stands for a module whose top level still runs. A binding that
    /// reads it runs again once it is done, and is quiet till then; any
    /// other reader (a handler) is told it is not done.
    fn read_while_running(&self, s: &Scope<'_>, wait: &Wait) -> JsValue {
        let graph = &self.inner.graph;
        if graph.is_tracking() {
            let node = wait.node.get().or_else(|| {
                let n = graph.property(graph.root(), Value::Bool(false)).ok()?;
                wait.node.set(Some(n));
                Some(n)
            });
            if let Some(n) = node {
                let _ = graph.try_get(n);
            }
            self.extension::<ScriptObjects>().quiet.set(true);
        }
        let running = s
            .ctx()
            .globals()
            .get::<_, ljos_js::rquickjs::Function>("__ljos_moduleRunning")
            .and_then(|f| f.call::<_, ljos_js::rquickjs::Value>((wait.key.as_str(),)));
        match running {
            Ok(standing) => JsValue::Handle(s.keep(standing)),
            Err(_) => JsValue::Undefined,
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
    ) -> Option<Made> {
        let objects = self.extension::<ScriptObjects>();
        let key = (owner, script.key.as_str().to_owned());
        // Read out of the table before anything runs: reading what a module
        // exported runs script, and the table is written below.
        let found = objects.made.borrow().get(&key).map(|h| {
            if h.text == script.source {
                Ok((h.object.clone(), h.wait.clone()))
            } else {
                Err(h.clone())
            }
        });
        let old = match found {
            Some(Ok((object, None))) => return Some(Made::Object(object)),
            Some(Ok((object, Some(wait)))) if wait.top.get() != Top::Done => {
                return Some(Made::Waiting(object, wait));
            }
            // Done since it was last read: what it exports from now on.
            Some(Ok((object, Some(_)))) => {
                let exports = exported(s, &object)?;
                if let Some(h) = objects.made.borrow_mut().get_mut(&key) {
                    h.object = exports.clone();
                    h.wait = None;
                }
                return Some(Made::Object(exports));
            }
            Some(Err(h)) => Some(h),
            None => None,
        };
        if objects.making.borrow().contains(&key) {
            return None;
        }
        objects.making.borrow_mut().push(key.clone());
        let loaded = self.load_script(s, all, script, &url(), owner);
        objects.making.borrow_mut().pop();
        let (object, scope) = loaded?;
        let wait = self.module_wait(s, &object, &script.key);
        // A module still running has no variables to carry yet.
        let starts =
            (self.reload_tracking() && wait.is_none()).then(|| Rc::new(script_starts(s, &object)));
        let held = Held {
            text: script.source.as_str().to_owned(),
            object: object.clone(),
            scope,
            starts,
            wait: wait.clone(),
        };
        if let Some(old) = &old {
            carry(s, old, &held);
        }
        objects.made.borrow_mut().insert(key, held);
        Some(match wait {
            Some(wait) => Made::Waiting(object, wait),
            None => Made::Object(object),
        })
    }

    /// Of `object`, what a script's top level gave: when it is the promise
    /// of a module that awaits, what tells the engine when it is done.
    fn module_wait(&self, s: &Scope<'_>, object: &JsRef, key: &str) -> Option<Rc<Wait>> {
        let value = s.restore(object).ok()?;
        let promise = value.as_promise()?;
        let objects = self.extension::<ScriptObjects>();
        let id = objects.next.get();
        objects.next.set(id.wrapping_add(1));
        let wait = Rc::new(Wait {
            key: key.to_owned(),
            top: Cell::new(Top::Running),
            node: Cell::new(None),
        });
        let watched = s
            .ctx()
            .globals()
            .get::<_, ljos_js::rquickjs::Function>("__ljos_moduleWait")
            .and_then(|f| f.call::<_, ()>((promise.clone(), id)));
        if let Err(error) = watched {
            self.log(LogLevel::Warning, "qml", format!("{key}: {error}"));
            wait.top.set(Top::Threw);
            return Some(wait);
        }
        objects.waits.borrow_mut().insert(id, wait.clone());
        Some(wait)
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
        // An import that awaits and is not done: this one runs after it.
        // Told by what the import is, not by how it was made: a script that
        // is not a library is a promise too when something it imports, however
        // far down, awaits, and its importer must wait for it all the same.
        let mut waits = false;
        // Qt 6.11: a script another script imports does not see the types
        // of the document, though it sees the document's ids and members.
        let key = if chain.is_empty() {
            script.key.as_str()
        } else {
            ""
        };
        chain.push(script.key.as_str().to_owned());
        for (index, import) in script.imports.iter().enumerate() {
            let at = crate::loader::join_url(url, &import.path);
            let made = match all.iter().find(|sc| sc.key == import.key) {
                _ if chain.contains(&import.key) => None,
                Some(inner) if inner.library => {
                    match self.made_script(s, all, inner, &|| at.clone(), None) {
                        Some(Made::Object(object) | Made::Waiting(object, _)) => Some(object),
                        None => None,
                    }
                }
                Some(inner) => {
                    self.evaluate_script(s, all, inner, &at, owner, chain)
                        .map(|(object, _)| {
                            // Its own copy, held by no table: what its top level
                            // throws once it runs is told by it, as a library's is.
                            let _ = self.module_wait(s, &object, &inner.key);
                            object
                        })
                }
                None => None,
            };
            match made.map(|held| s.restore(&held)) {
                Some(Ok(object)) => {
                    waits |= object.is_promise();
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
                .and_then(|f| f.call((context_key(ctx), key)))
                .unwrap_or_else(|_| undefined()),
            None => undefined(),
        };
        let kept = (!scope.is_undefined()).then(|| s.keep(scope.clone()));
        let mut options = ljos_js::rquickjs::context::EvalOptions::default();
        options.filename = Some(url.to_owned());
        let made: Result<ljos_js::rquickjs::Value, _> = s
            .ctx()
            .eval_with_options::<ljos_js::rquickjs::Function, _>(script.source.as_bytes(), options)
            .and_then(|f| {
                if waits {
                    s.ctx()
                        .globals()
                        .get::<_, ljos_js::rquickjs::Function>("__ljos_moduleAfter")?
                        .call((f, url, imports, scope))
                } else {
                    f.call((url, imports, scope))
                }
            });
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

/// What the module whose promise `object` is exports, once it is done.
fn exported(s: &Scope<'_>, object: &JsRef) -> Option<JsRef> {
    let value = s.restore(object).ok()?;
    let exports = value
        .as_promise()?
        .result::<ljos_js::rquickjs::Value>()?
        .ok()?;
    Some(s.keep(exports))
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
