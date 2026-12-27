//! The JS bridge (ARCHITECTURE.md §9.2): the engine's [`HostObjects`],
//! value conversion, and the globals every QML file sees (`console`, `Qt`,
//! `qsTr`, `String.prototype.arg`).
//!
//! The host is made on first use, so an engine that never runs JS (a test,
//! a tier-0-only UI) never starts QuickJS. Every JS run goes through
//! [`Engine::run_js`], which turns a failure into a Qt-style warning instead
//! of an error the caller has to route: a binding that throws keeps its
//! value, a handler that throws is skipped, as in Qt.

use crate::collections::{HashMap, HashSet};
use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::format;
use alloc::rc::{Rc, Weak};
use alloc::string::String;
use alloc::string::ToString;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_ir::CompiledFile;
use ljos_js::rquickjs;
use ljos_js::{
    FnId, HostError, HostFn, HostObjects, HostTypeId, JsConfig, JsFault, JsHost, JsRef, JsValue,
    MethodDef, PropDef, Scope, Seen, SignalDef, Slice, TypeDef,
};

use crate::atom::Atom;
use crate::engine::{Engine, Free, Inner};
use crate::error::EngineError;
use crate::ids::{ConnectionId, MethodIndex, ObjectId, PropIndex, SignalIndex};
use crate::js_common::PARENT_ID;
pub(crate) use crate::js_common::{
    NEEDS_JS, QT_ENUM_KEYS, forwarded_prop, group_class, holds_js, obj_to_u64, qt_attached_class,
    qt_class, qt_enum_key, u64_to_obj,
};
use crate::list::ListKept;
use crate::log::LogLevel;
use crate::meta::{Declared, MemberIndex, MetaRef, PropertyAccess, PropertyFlags};
use crate::object::ObjectFlags;
use crate::types::TypeTag;
use crate::value::{Color, Font, JsHandle, Value};
use crate::value_faces;

/// `fileName` and `lineNumber` of an error, as Qt's engine gives them: the
/// file and line it was made at, read from its stack when asked. Not an
/// error's own, so `Object.keys` leaves them out; what a script assigns
/// is its own.
const ERROR_PLACE: &str = r#"(() => {
  const place = globalThis.__ljos_errorPlace;
  const at = (name, index) => Object.defineProperty(Error.prototype, name, {
    get() {
      const p = this instanceof Error ? place(String(this.stack)) : null;
      return p ? p[index] : undefined;
    },
    set(value) {
      Object.defineProperty(this, name, { value, writable: true, enumerable: true, configurable: true });
    },
    configurable: true,
  });
  at("fileName", 0);
  at("lineNumber", 1);
})();"#;

/// Method id of `destroy()`.
const DESTROY_ID: u32 = u32::MAX;

/// Why `destroy()` throws, in Qt's words. The prelude's `__ljos_groupKind`
/// says it too.
const INDESTRUCTIBLE: &str = "Invalid attempt to destroy() an indestructible object";

/// A JS function connected to a signal from JS (`sig.connect(f)`), kept so
/// `sig.disconnect(f)` can find it.
struct JsConn {
    sender: ObjectId,
    signal: SignalIndex,
    func: JsRef,
    id: ConnectionId,
}

/// QML line of each generated function, per module, for error messages.
#[derive(Default)]
pub(crate) struct LineTable {
    modules: HashMap<String, ModuleLines>,
}

/// A module loaded for a file ([`JsState::loaded_module`]).
struct LoadedModule {
    source: String,
    name: String,
    fns: Vec<Option<FnId>>,
}

/// One module's place in its QML file.
struct ModuleLines {
    url: String,
    /// (First JS line of a function, its QML line and column).
    lines: Vec<(u32, u32, u32)>,
    /// (Export, QML name) of each method compiled as the exported
    /// function itself, whose frames QuickJS names by the export.
    methods: Vec<(String, String)>,
    /// The file its source is in. A file loaded again after a reload lets
    /// the earlier one go: its lines stay, its source does not.
    file: Option<Source>,
}

enum Source {
    Qml(Arc<CompiledFile>),
    /// A text made into an object (`Qt.createQmlObject`), which may be given
    /// the address of a file: neither takes the other's place. It is
    /// the object's, and goes with it.
    Text(alloc::sync::Weak<CompiledFile>),
    /// A script file's text as it runs, which keeps the file's lines.
    Script(Rc<str>),
}

/// The file a function is written in ([`LineTable::written_in`]).
pub(crate) enum WrittenIn {
    Qml(Arc<CompiledFile>),
    /// A text made into an object, whatever address it was given.
    Text(Arc<CompiledFile>),
    /// A script file, by its address, and its text as it runs.
    Script(String, Rc<str>),
}

impl LineTable {
    /// The file `module` was loaded for: as it is now, where a reload let
    /// the module's own go.
    pub(crate) fn written_in(&self, module: &str) -> Option<WrittenIn> {
        let found = self.modules.get(module)?;
        let file = found.file.as_ref().or_else(|| {
            self.modules
                .values()
                .filter(|m| m.url == found.url)
                .filter_map(|m| m.file.as_ref())
                .find(|file| !matches!(file, Source::Text(_)))
        })?;
        Some(match file {
            Source::Qml(file) => WrittenIn::Qml(file.clone()),
            Source::Text(file) => WrittenIn::Text(file.upgrade()?),
            Source::Script(text) => WrittenIn::Script(found.url.clone(), text.clone()),
        })
    }

    /// Reads the `// File.qml:L:C` comment the compiler writes above every
    /// function. `is_text` of a text made into an object.
    pub(crate) fn add(&mut self, module: &str, url: &str, file: &Arc<CompiledFile>, is_text: bool) {
        let source = &file.js.source;
        let mut lines = Vec::new();
        let mut methods = Vec::new();
        let all: Vec<&str> = source.lines().collect();
        for (i, l) in all.iter().enumerate() {
            let Some(rest) = l.strip_prefix("// ") else {
                continue;
            };
            let Some(pos) = rest.split_whitespace().next() else {
                continue;
            };
            let mut parts = pos.rsplitn(3, ':');
            let (Some(column), Some(line), Some(_file)) =
                (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            if let (Ok(line), Ok(column)) = (line.parse::<u32>(), column.parse::<u32>()) {
                // An expression is wrapped as `return (…);` on the line after
                // `export function …`; a block body keeps its own lines, its
                // `{` sharing the export line. Lines are 1-based.
                let wrapped = all
                    .get(i + 2)
                    .is_some_and(|b| b.trim_start().starts_with("return ("))
                    && all.get(i + 3).is_some_and(|c| c.trim() == "}");
                // A method (`// File.qml:L:C Type.name()`) is always
                // wrapped as `return (function name(…) {`, on however
                // many lines: its first line is the `return` line.
                let method = rest.ends_with("()")
                    && all
                        .get(i + 2)
                        .is_some_and(|b| b.trim_start().starts_with("return (function "));
                if !method && let Some(name) = rest.strip_suffix("()") {
                    let export = all
                        .get(i + 1)
                        .and_then(|l| l.strip_prefix("export function "))
                        .and_then(|l| l.split_once('('))
                        .map(|(export, _)| export);
                    let name = name.rsplit(['.', ' ']).next().unwrap_or(name);
                    if let Some(export) = export {
                        methods.push((export.to_owned(), name.to_owned()));
                    }
                }
                let first = if wrapped || method { i + 3 } else { i + 2 };
                // QuickJS may place a throw in a wrapped expression on
                // the `export function` line itself (`null.foo()`): that
                // line is the expression's too.
                if first != i + 2 {
                    lines.push(((i + 2) as u32, line, column));
                }
                lines.push((first as u32, line, column));
            }
        }
        let written = if is_text {
            Source::Text(Arc::downgrade(file))
        } else {
            for m in self.modules.values_mut() {
                if m.url == url && !matches!(m.file, Some(Source::Text(_))) {
                    m.file = None;
                }
            }
            Source::Qml(file.clone())
        };
        self.modules.insert(
            module.to_owned(),
            ModuleLines {
                url: url.to_owned(),
                lines,
                methods,
                file: Some(written),
            },
        );
    }

    /// A script file, run under its own address: its lines are the file's.
    pub(crate) fn add_script(&mut self, url: &str, source: &str) {
        if self
            .modules
            .get(url)
            .and_then(|m| m.file.as_ref())
            .is_some_and(|f| matches!(f, Source::Script(s) if **s == *source))
        {
            return;
        }
        self.modules.insert(
            url.to_owned(),
            ModuleLines {
                url: url.to_owned(),
                lines: vec![(1, 1, 1)],
                methods: Vec::new(),
                file: Some(Source::Script(source.into())),
            },
        );
    }

    /// The address of the file `module` was loaded for: none for a script
    /// of the engine's own.
    pub(crate) fn url(&self, module: &str) -> Option<&str> {
        self.modules.get(module).map(|m| m.url.as_str())
    }

    /// The QML name of the method `module` exports as `export`.
    pub(crate) fn method_name(&self, module: &str, export: &str) -> Option<&str> {
        let m = self.modules.get(module)?;
        m.methods
            .iter()
            .find(|(e, _)| e == export)
            .map(|(_, name)| name.as_str())
    }

    pub(crate) fn map(&self, module: &str, js_line: u32) -> Option<(String, u32)> {
        let ModuleLines { url, lines, .. } = self.modules.get(module)?;
        let i = lines.partition_point(|(js, ..)| *js <= js_line);
        let (js, qml, _) = lines.get(i.checked_sub(1)?)?;
        Some((url.clone(), qml + js_line.saturating_sub(*js)))
    }

    /// A reload in place moved places of `url` (old line and column to
    /// new): the functions loaded for the file before `now`, which the
    /// closures made then still run, are told where they are written now.
    pub(crate) fn moved(
        &mut self,
        url: &str,
        now: &Arc<CompiledFile>,
        moves: &crate::collections::FxHashMap<(u32, u32), (u32, u32)>,
    ) {
        for m in self.modules.values_mut() {
            let of_another = match &m.file {
                Some(Source::Qml(file)) => Arc::ptr_eq(file, now),
                Some(Source::Text(_)) => true,
                Some(Source::Script(..)) | None => false,
            };
            if m.url != url || of_another {
                continue;
            }
            for (_, line, column) in &mut m.lines {
                if let Some(&(l, c)) = moves.get(&(*line, *column)) {
                    (*line, *column) = (l, c);
                }
            }
        }
    }

    /// Line `js_line` (1-based) of a module's source.
    pub(crate) fn line(&self, module: &str, js_line: u32) -> Option<String> {
        let i = usize::try_from(js_line.checked_sub(1)?).ok()?;
        let line = |source: &str| source.lines().nth(i).map(str::to_owned);
        match self.modules.get(module)?.file.as_ref()? {
            Source::Qml(file) => line(&file.js.source),
            Source::Text(file) => line(&file.upgrade()?.js.source),
            Source::Script(text) => line(text),
        }
    }
}

/// A type a script has met.
struct KnownType {
    meta: MetaRef,
    /// Its prototype.
    id: HostTypeId,
    /// Whether the prototype is named yet: a base registered for the types
    /// made from it is named when an object of its own is first given to a
    /// script.
    named: bool,
    /// What makes each group of its that a script has read
    /// (`__ljos_groupKind`): each object has a group of its own, and all of
    /// it but the object is the type's.
    groups: Vec<(PropIndex, JsRef)>,
}

/// The engine's JS state: the host, the prototypes made for each type, and
/// connections made from JS.
pub(crate) struct JsState {
    pub(crate) host: JsHost,
    /// The types scripts have met, by the address of the description,
    /// which the entry keeps alive.
    types: RefCell<crate::collections::FxHashMap<usize, KnownType>>,
    /// The type an object is wrapped as for code that sees it as one of
    /// the types it is made from ([`JsState::seen_type`]), by the two
    /// descriptions; it goes with the first's prototype.
    views: RefCell<crate::collections::FxHashMap<(usize, usize), HostTypeId>>,
    /// The number each type QML declares prints with, by description.
    numbers: RefCell<crate::collections::FxHashMap<usize, usize>>,
    /// How many numbers were given: one let go of is not given again.
    numbered: Cell<usize>,
    conns: RefCell<Vec<JsConn>>,
    pub(crate) lines: Rc<RefCell<LineTable>>,
    /// The modules loaded for each file, by their source: (source, module
    /// name, exported functions).
    modules: RefCell<HashMap<String, Vec<LoadedModule>>>,
    /// The budget of one dispatch when the host asked for another than the
    /// configured one ([`Engine::set_js_dispatch_budget`]).
    budget: Cell<Option<Slice>>,
    /// The component instance whose script is running, for what a script
    /// makes in the place it runs in (incubator/dynamic.rs).
    pub(crate) calling: RefCell<Option<crate::incubator::dynamic::Calling>>,
    /// The faces of `list<T>` properties scripts hold (list_faces.rs).
    pub(crate) lists: crate::list_faces::ListFaces,
    /// What scripts hold by the names of types (incubator/named.rs).
    pub(crate) named: crate::incubator::named::NamedValues,
    /// The functions devtools scripts run in, made with the names they use
    /// once a tool runs one (devtools.rs), so an application no tool looks
    /// at does not pay for them.
    pub(crate) devtools: core::cell::OnceCell<crate::devtools::Runners>,
    /// The kind each value type a module brings crosses as, in the order
    /// they were defined (value_custom.rs).
    pub(crate) customs: RefCell<
        Vec<(
            &'static dyn crate::value_custom::CustomType,
            ljos_js::ValueKind,
        )>,
    >,
    /// How many script writes went straight to their node.
    plain_writes: Cell<u64>,
    /// How many script reads that are not a plain value's went the quick way.
    quick_reads: Cell<u64>,
}

impl JsState {
    /// The budget of one dispatch into JS.
    pub(crate) fn slice(&self) -> Slice {
        self.budget.get().unwrap_or(self.host.config().slice)
    }

    /// Whether a script may hold `obj`.
    pub(crate) fn seen(&self, obj: ObjectId) -> bool {
        self.host.has_wrapper(obj_to_u64(obj))
    }

    /// Forgets destroyed objects: their wrappers and JS connections.
    pub(crate) fn forget(&self, objects: &[ObjectId]) {
        for o in objects {
            self.host.drop_wrapper(obj_to_u64(*o));
        }
        self.conns
            .borrow_mut()
            .retain(|c| !objects.contains(&c.sender));
        self.lists.forget(objects);
        self.named.forget(objects);
    }

    /// The class an object of `meta` prints as, named as Qt's engine names
    /// it: the C++ class of a type the toolkit gives, `File_QMLTYPE_n` for
    /// a file's type, the name of an inline component, and
    /// `Base_QML_n` for an object that declares members of its own.
    fn printed(&self, meta: &MetaRef) -> String {
        match (meta.declared, &meta.base) {
            (Some(Declared::Inline), _) => meta.name.to_string(),
            (Some(Declared::File), _) => format!("{}_QMLTYPE_{}", meta.name, self.number(meta)),
            (Some(Declared::Object), Some(base)) => {
                format!("{}_QML_{}", self.printed(base), self.number(meta))
            }
            _ => crate::group_objects::printed_as_group(meta).unwrap_or_else(|| qt_class(meta)),
        }
    }

    /// A number of the type's own, for the names Qt's engine numbers.
    fn number(&self, meta: &MetaRef) -> usize {
        let key = core::ptr::from_ref::<crate::meta::MetaObject>(meta) as usize;
        let mut numbers = self.numbers.borrow_mut();
        let next = self.numbered.get();
        *numbers.entry(key).or_insert_with(|| {
            self.numbered.set(next + 1);
            next
        })
    }

    /// The module loaded for the file `key` when its script was `source`.
    pub(crate) fn loaded_module(
        &self,
        key: &str,
        source: &str,
    ) -> Option<(String, Vec<Option<FnId>>)> {
        let modules = self.modules.borrow();
        let found = modules.get(key)?.iter().find(|m| m.source == source)?;
        Some((found.name.clone(), found.fns.clone()))
    }

    /// Remembers the module loaded for `key` with `source`.
    pub(crate) fn keep_module(&self, key: &str, source: &str, name: &str, fns: &[Option<FnId>]) {
        self.modules
            .borrow_mut()
            .entry(key.to_owned())
            .or_default()
            .push(LoadedModule {
                source: source.to_owned(),
                name: name.to_owned(),
                fns: fns.to_vec(),
            });
    }

    /// Lets go of the prototypes of the type descriptions only this cache
    /// still holds: those of the files a hot reload replaced. An object
    /// holds its description, so no object is left to be given one of
    /// them, and its address may be another description's next.
    pub(crate) fn release_unused_types(&self) {
        loop {
            let mut gone = Vec::new();
            // A description holds its base: the base goes in a later round.
            self.types.borrow_mut().retain(|key, known| {
                let held = match &known.meta {
                    MetaRef::Static(_) => true,
                    MetaRef::Shared(m) => Arc::strong_count(m) > 1,
                };
                if !held {
                    gone.push((*key, known.id));
                }
                held
            });
            if gone.is_empty() {
                return;
            }
            let mut numbers = self.numbers.borrow_mut();
            for (key, id) in gone {
                self.views.borrow_mut().retain(|(of, _), view| {
                    if *of == key {
                        self.host.unregister_type(*view);
                    }
                    *of != key
                });
                self.host.unregister_type(id);
                numbers.remove(&key);
            }
        }
    }

    fn type_id(&self, meta: &MetaRef) -> Result<HostTypeId, JsFault> {
        self.prototype(meta, true)
    }

    /// The type an object of the type `meta` is wrapped as for code of
    /// `level`, a type it is made from: `meta`'s, but for the names that
    /// are another property there.
    fn seen_type(
        &self,
        meta: &MetaRef,
        level: &crate::meta::MetaObject,
    ) -> Result<HostTypeId, JsFault> {
        let key = (
            core::ptr::from_ref::<crate::meta::MetaObject>(meta) as usize,
            core::ptr::from_ref(level) as usize,
        );
        if let Some(id) = self.views.borrow().get(&key) {
            return Ok(*id);
        }
        let props = (meta.shadowed().iter())
            .filter_map(|name| {
                let p = meta.property_kept(Some(level), name)?;
                Some(PropDef {
                    name: name.to_string(),
                    id: p.0,
                    writable: writable(meta.property(p)?),
                    part: is_part(meta, name),
                })
            })
            .collect();
        let id = self.host.register_type(&TypeDef {
            name: self.printed(meta),
            props,
            plain: meta.plain_object,
            base: Some(self.type_id(meta)?),
            engine_owned: engine_owned(meta),
            ..TypeDef::default()
        })?;
        self.views.borrow_mut().insert(key, id);
        Ok(id)
    }

    /// The prototype of `meta`'s objects. It is given its base's accessors,
    /// so a type's first object builds only what its type adds; `named`, the
    /// name it prints with too. Only a type of its own is numbered
    /// ([`JsState::printed`]), in the order scripts first meet its objects.
    fn prototype(&self, meta: &MetaRef, named: bool) -> Result<HostTypeId, JsFault> {
        let key = core::ptr::from_ref::<crate::meta::MetaObject>(meta) as usize;
        let known = self.types.borrow().get(&key).map(|k| (k.id, k.named));
        if let Some((id, was_named)) = known {
            if named && !was_named {
                if !meta.plain_object {
                    self.host.name_type(id, &self.printed(meta))?;
                }
                if let Some(e) = self.types.borrow_mut().get_mut(&key) {
                    e.named = true;
                }
            }
            return Ok(id);
        }
        let base = match meta.base.as_ref().filter(|b| extends(meta, b)) {
            Some(b) => Some(self.prototype(b, false)?),
            None => None,
        };
        let mut def = match base {
            Some(_) => own_type_def(meta),
            None => type_def(meta),
        };
        def.base = base;
        if named {
            def.name = self.printed(meta);
        } else {
            def.name.clear();
        }
        let id = self.host.register_type(&def)?;
        self.types.borrow_mut().insert(
            key,
            KnownType {
                meta: meta.clone(),
                id,
                named,
                groups: Vec::new(),
            },
        );
        Ok(id)
    }

    /// What makes the group at `prop` of `meta`'s objects, made with `make`
    /// the first time.
    fn group_kind(
        &self,
        meta: &MetaRef,
        prop: PropIndex,
        make: impl FnOnce() -> rquickjs::Result<JsValue>,
    ) -> rquickjs::Result<JsValue> {
        let key = core::ptr::from_ref::<crate::meta::MetaObject>(meta) as usize;
        let known = self.types.borrow().get(&key).and_then(|k| {
            let (_, kind) = k.groups.iter().find(|(p, _)| *p == prop)?;
            Some(JsValue::Handle(kind.clone()))
        });
        if let Some(kind) = known {
            return Ok(kind);
        }
        let kind = make()?;
        if let JsValue::Handle(r) = &kind
            && let Some(k) = self.types.borrow_mut().get_mut(&key)
        {
            k.groups.push((prop, r.clone()));
        }
        Ok(kind)
    }
}

impl Engine {
    /// The type of `obj`'s `prop`, or of what it is an alias of, when that
    /// takes no function: only a var does.
    fn takes_no_function(&self, obj: ObjectId, prop: PropIndex) -> Option<TypeTag> {
        let (obj, prop) = self.redirect(obj, prop);
        let ty = self.meta_of(obj)?.property(prop)?.ty.clone();
        (!matches!(ty, TypeTag::Var | TypeTag::Data | TypeTag::Copied)).then_some(ty)
    }

    /// `obj` for a script that sees it as an object of `level`, a type
    /// `meta`, its own, is made from; as everyone does without one.
    pub(crate) fn js_seen(
        &self,
        s: &Scope<'_>,
        obj: ObjectId,
        meta: &MetaRef,
        level: Option<&crate::meta::MetaObject>,
    ) -> JsValue {
        let Some(level) = level else {
            return self.to_js(&Value::Object(obj));
        };
        let ty = self.js().ok().and_then(|js| js.seen_type(meta, level).ok());
        let Some(ty) = ty else {
            return JsValue::Undefined;
        };
        s.wrap_as(obj_to_u64(obj), ty).unwrap_or_else(|_| {
            // No room for it. The object as everyone has it would give the
            // script another property by the name, so it gets none.
            drop(s.ctx().catch());
            JsValue::Undefined
        })
    }

    /// The class an object of `meta` prints as ([`JsState::printed`]).
    pub(crate) fn printed_class(&self, meta: &MetaRef) -> String {
        match self.inner.js.borrow().as_ref() {
            Some(js) => js.printed(meta),
            None => qt_class(meta),
        }
    }
}

/// Whether `meta` is the type `name` or inherits it.
fn is(meta: &MetaRef, name: &str) -> bool {
    let mut cur = Some(meta);
    while let Some(m) = cur {
        if m.name == name {
            return true;
        }
        cur = m.base.as_ref();
    }
    false
}

/// Whether `meta`'s tables are `base`'s with its own after them, so its
/// prototype can be given `base`'s accessors.
fn extends(meta: &crate::meta::MetaObject, base: &crate::meta::MetaObject) -> bool {
    let props = meta.property_offset as usize;
    let signals = meta.signal_offset as usize;
    let methods = meta.method_offset as usize;
    meta.plain_object == base.plain_object
        && props == base.properties.len()
        && signals == base.signals.len()
        && methods == base.methods.len()
        && meta.properties.len() >= props
        && meta.signals.len() >= signals
        && meta.methods.len() >= methods
        && meta.properties[..props]
            .iter()
            .zip(&base.properties)
            .all(|(a, b)| same_accessor(a, b))
        && meta.signals[..signals]
            .iter()
            .zip(&base.signals)
            .all(|(a, b)| Arc::ptr_eq(a, b))
        && meta.methods[..methods]
            .iter()
            .zip(&base.methods)
            .all(|(a, b)| a.name == b.name)
}

/// Whether an inherited entry gives a script the base's accessor: the
/// base's own entry, or one a type narrowed (`readonly_inherited`,
/// `object_inherited`). The engine holds a write to what the entry says,
/// not the accessor, so a text, whose implicit size is read-only, keeps
/// the item's accessors rather than making every one of them again on the
/// script heap.
fn same_accessor(a: &Arc<crate::PropertyInfo>, b: &Arc<crate::PropertyInfo>) -> bool {
    Arc::ptr_eq(a, b) || (a.name == b.name && writable(a) == writable(b))
}

/// Whether a script may assign to the property: a group only when it is
/// given whole (`whole_group.rs`).
fn writable(p: &crate::PropertyInfo) -> bool {
    !p.flags.contains(PropertyFlags::GROUP) || p.reset.is_some()
}

/// Whether `name` is a member of one of `meta`'s groups, which lists it as
/// its own. A key with a dot in it, which a `PropertyMap` may hold, is none.
fn is_part(meta: &MetaRef, name: &str) -> bool {
    let group = name.split_once('.').map(|(group, _)| group);
    group
        .and_then(|group| meta.property_index(group))
        .and_then(|p| meta.property(p))
        .is_some_and(|p| p.flags.contains(PropertyFlags::GROUP))
}

/// The JS shape of a type: an entry for each name, for what a script finds
/// by it ([`MetaObject::member`](crate::meta::MetaObject::member)). Every
/// property is an accessor, dotted grouped leaves included
/// (`obj["border.width"]`), so the group proxy can reach them.
fn type_def(meta: &MetaRef) -> TypeDef {
    let mut def = entries(meta, 0, 0, 0);
    if meta.member("parent").is_none() && is(meta, "Item") {
        def.props.push(parent_def());
    }
    if !def.methods.iter().any(|m| m.name == "destroy") {
        def.methods.push(MethodDef {
            name: "destroy".into(),
            id: DESTROY_ID,
            copied: 0,
            hidden: true,
        });
    }
    def
}

/// `parent` of an item: the object it is shown in.
fn parent_def() -> PropDef {
    PropDef {
        name: "parent".into(),
        id: PARENT_ID,
        writable: false,
        part: false,
    }
}

/// The entries of `meta` from these on in its three tables, each under its
/// name where it is what a script finds by it. A name keeps the place of
/// the first entry that has it.
fn entries(meta: &MetaRef, props: u32, methods: u32, signals: u32) -> TypeDef {
    let mut def = TypeDef {
        name: meta.name.to_string(),
        props: Vec::new(),
        methods: Vec::new(),
        signals: Vec::new(),
        plain: meta.plain_object,
        base: None,
        engine_owned: engine_owned(meta),
        shadowed: meta.shadowed().iter().map(ToString::to_string).collect(),
    };
    let mut seen: HashSet<&str> = HashSet::new();
    let names = (meta.properties.iter().skip(props as usize).map(|p| &p.name))
        .chain(meta.methods.iter().skip(methods as usize).map(|m| &m.name))
        .chain(meta.signals.iter().skip(signals as usize).map(|s| &s.name));
    for name in names {
        if !seen.insert(name.as_str()) {
            continue;
        }
        // One found in a base has its entry from the base's prototype.
        match meta.member(name) {
            // A role or a key named `destroy` leaves the object its own.
            Some(MemberIndex::Property(p)) if p.0 >= props && name != "destroy" => {
                if let Some(info) = meta.property(p) {
                    def.props.push(PropDef {
                        name: name.to_string(),
                        id: p.0,
                        writable: writable(info),
                        part: is_part(meta, name),
                    });
                }
            }
            Some(MemberIndex::Method(m)) if m.0 >= methods => {
                if let Some(info) = meta.method(m) {
                    def.methods.push(MethodDef {
                        name: name.to_string(),
                        id: m.0,
                        copied: copied_params(&info.params),
                        hidden: false,
                    });
                }
            }
            Some(MemberIndex::Signal(s)) if s.0 >= signals => def.signals.push(SignalDef {
                name: name.to_string(),
                id: s.0,
            }),
            _ => {}
        }
    }
    def
}

/// Whether registering `meta` is outside a dispatch's share of the heap
/// (`TypeDef::engine_owned`). A `Static` description is one of those built
/// into the program or registered with it, and its prototype is never let
/// go, so each is made once. A script can cause `Shared` ones without end
/// (a type declared in QML, a model row's for its members, a
/// `PropertyMap`'s for its keys), and they are made again once let go.
fn engine_owned(meta: &MetaRef) -> bool {
    matches!(meta, MetaRef::Static(_))
}

/// The parameters, by position, a method takes by copy
/// ([`TypeTag::Copied`]): the JS host reads what a script gives in them as
/// the call crosses, and keeps nothing of the script's.
fn copied_params(params: &[(Atom, TypeTag)]) -> u32 {
    params
        .iter()
        .take(32)
        .enumerate()
        .filter(|(_, (_, t))| matches!(t, TypeTag::Copied))
        .fold(0, |mask, (i, _)| mask | 1 << i)
}

/// What [`type_def`] gives `meta` that its base's prototype, whose entries
/// this one is given (`extends`), does not have already: its own entries that
/// win, as there. An inherited entry that wins is the base's winner too.
fn own_type_def(meta: &MetaRef) -> TypeDef {
    let mut def = entries(
        meta,
        meta.property_offset,
        meta.method_offset,
        meta.signal_offset,
    );
    let base_is_item = meta.base.as_ref().is_some_and(|b| is(b, "Item"));
    if !base_is_item && is(meta, "Item") && meta.member("parent").is_none() {
        def.props.push(parent_def());
    }
    def
}

/// The engine side of the host-object seam. Holds the engine weakly: the
/// engine owns the host that owns this.
struct EngineHost {
    inner: Weak<Inner>,
}

impl EngineHost {
    fn engine(&self) -> Result<Engine, HostError> {
        self.inner
            .upgrade()
            .map(Engine::from_inner)
            .ok_or_else(|| HostError::msg("the engine is gone"))
    }
}

fn host_err(e: EngineError) -> HostError {
    match e {
        EngineError::FixedList(_) | EngineError::IncompatibleArguments => {
            HostError::type_error(e.to_string())
        }
        EngineError::ListLength => HostError::Range(e.to_string()),
        e => HostError::msg(e.to_string()),
    }
}

/// What a script that assigns the read-only property `name` catches, as
/// Qt's engine throws it.
fn read_only(name: &str) -> HostError {
    HostError::type_error(format!("Cannot assign to read-only property \"{name}\""))
}

impl HostObjects for EngineHost {
    /// A `var` property holds the script's own array (script_arrays.rs).
    fn arrays_by_reference(&self) -> bool {
        true
    }

    fn class_of(&self, obj: u64) -> Option<String> {
        self.engine().ok()?.attached_class(u64_to_obj(obj))
    }

    fn type_of(&self, obj: u64) -> Result<Option<HostTypeId>, HostError> {
        let Ok(engine) = self.engine() else {
            return Ok(None);
        };
        let Some(meta) = engine.meta_of(u64_to_obj(obj)) else {
            return Ok(None);
        };
        let Some(js) = engine.inner.js.borrow().clone() else {
            return Ok(None);
        };
        match js.type_id(&meta) {
            Ok(id) => Ok(Some(id)),
            // Making the type was this run's share, and it was refused: the
            // run ran out, and is not told the object is gone.
            Err(JsFault::JsOutOfMemory { .. }) => Err(HostError::OutOfMemory),
            Err(_) => Ok(None),
        }
    }

    fn named_type(&self, obj: u64) -> Option<u32> {
        self.engine().ok()?.named_type(u64_to_obj(obj))
    }

    fn type_statics<'js>(&self, scope: &Scope<'js>, ty: u32) -> Option<JsRef> {
        self.engine().ok()?.type_statics(scope, ty)
    }

    /// A group (`rect.border`), and `Qt` (group_objects.rs).
    fn object_stood_for<'js>(&self, scope: &Scope<'js>, r: &JsRef) -> Option<u64> {
        let engine = self.engine().ok()?;
        engine.object_stood_for(scope, r).map(obj_to_u64)
    }

    fn stands_for<'js>(&self, scope: &Scope<'js>, obj: u64) -> Option<JsRef> {
        self.engine().ok()?.group_face(scope, u64_to_obj(obj))
    }

    fn attached_named<'js>(
        &self,
        scope: &Scope<'js>,
        obj: u64,
        name: &str,
        script: &str,
    ) -> Option<JsValue> {
        let engine = self.engine().ok()?;
        engine.named_in_scope(scope, u64_to_obj(obj), name, script)
    }

    /// The file the script is written in says whose property it is
    /// (incubator/own_names.rs). The instance that runs says whether the
    /// object is its own root; where another file's function is called
    /// from it, or none runs, the type made from that file is.
    fn seen(&self, obj: u64, name: &str, module: &str) -> Seen {
        let Ok(engine) = self.engine() else {
            return Seen::AsEveryone;
        };
        let Some(js) = engine.inner.js.borrow().clone() else {
            return Seen::AsEveryone;
        };
        let lines = js.lines.borrow();
        let Some(url) = lines.url(module) else {
            return Seen::Elsewhere;
        };
        let id = u64_to_obj(obj);
        let property = |id: usize, info: Option<&crate::PropertyInfo>| Seen::Property {
            id: id as u32,
            writable: info.is_some_and(writable),
        };
        let Some(meta) = engine.meta_of(id) else {
            // One a reload replaced: named by its old type, which the read
            // then finds the new one's by (`forwarded_prop`).
            let Some((new, names)) = engine.reload_forwarded(id) else {
                return Seen::AsEveryone;
            };
            let Some(old) = names.props.iter().position(|p| p.kept_in(url, name)) else {
                return Seen::AsEveryone;
            };
            let meta = engine.meta_of(new);
            let now = (meta.as_ref()).and_then(|m| m.property(m.prop_named(&names.props[old])?));
            return property(old, now);
        };
        let level = match js.calling.borrow().as_ref().and_then(|c| c.is_of(url, id)) {
            Some(own) => own.and_then(|inline| meta.level(url, inline)),
            None => meta.only_level(url),
        };
        match meta.property_kept(level, name) {
            Some(p) => property(p.0 as usize, meta.property(p)),
            None => Seen::AsEveryone,
        }
    }

    fn get<'js>(&self, scope: &Scope<'js>, obj: u64, prop: u32) -> Result<JsValue, HostError> {
        let engine = self.engine()?;
        // A live object is no reload's to forward.
        if let Some(v) = engine.quick_script_read(u64_to_obj(obj), PropIndex(prop), true) {
            if let Some(js) = &*engine.inner.js.borrow() {
                js.quick_reads.set(js.quick_reads.get() + 1);
            }
            return Ok(engine.to_js(&v));
        }
        let (id, prop) = forwarded_prop(&engine, u64_to_obj(obj), prop);
        if prop == PARENT_ID {
            return Ok(match engine.visual_parent(id) {
                Some(p) => engine.to_js(&Value::Object(p)),
                None => JsValue::Null,
            });
        }
        let p = PropIndex(prop);
        // Most properties are neither an alias, a group nor a `list<T>`
        // declared in QML: one look at the property says so.
        let (plain, held_list) = {
            let store = engine.inner.store.borrow();
            store
                .objects
                .get(id)
                .and_then(|h| Some((h, h.meta.property(p)?)))
                .map_or((false, false), |(h, info)| {
                    let plain = !info.is_alias()
                        && !info.flags.contains(PropertyFlags::GROUP)
                        && !matches!(
                            (&info.ty, &info.access),
                            (TypeTag::List(Some(_)), PropertyAccess::Dynamic { .. })
                        );
                    (
                        plain,
                        plain && info.list_field().is_some() && !h.makes_on_read(p),
                    )
                })
        };
        if !plain && let Some((owner, name)) = engine.group_at(id, p) {
            return group_proxy(scope, &engine, owner, &name).map_err(HostError::from);
        }
        // A native list read where no binding follows it is read entry by
        // entry by what is given (list_faces.rs): reading it whole here
        // would only make the list to let it go.
        if held_list
            && engine.inner.tracking.get() == 0
            && let Some(list) = engine.native_list(id, p)
        {
            return Ok(list);
        }
        let read = engine.try_read(id, p);
        // A `list<T>` declared in QML is read as the property's own list
        // (list_faces.rs). The read above is what a binding follows.
        if !plain
            && read.is_ok()
            && let Some((owner, list)) = engine.script_list(id, p)
            && let Some(js) = engine.inner.js.borrow().clone()
        {
            return engine
                .list_face(scope, &js, owner, list)
                .map_err(HostError::from);
        }
        if let Ok(Value::List(_)) = &read
            && let Some(list) = engine.native_list(id, p)
        {
            return Ok(list);
        }
        match read {
            Ok(v) => Ok(engine.to_js(&v)),
            Err(EngineError::DeadObject(_)) => Ok(JsValue::Undefined),
            Err(e) => Err(host_err(e)),
        }
    }

    fn get_plain(
        &self,
        obj: u64,
        prop: u32,
        text: &mut dyn FnMut(&str),
    ) -> Option<ljos_js::PlainValue> {
        let engine = self.engine().ok()?;
        match engine.plain_script_read(u64_to_obj(obj), PropIndex(prop))? {
            Value::Int(i) => Some(ljos_js::PlainValue::Number(f64::from(i))),
            Value::Real(r) => Some(ljos_js::PlainValue::Double(r)),
            Value::Bool(b) => Some(ljos_js::PlainValue::Bool(b)),
            Value::String(s) => {
                text(&s);
                Some(ljos_js::PlainValue::Text)
            }
            _ => None,
        }
    }

    fn set_plain(
        &self,
        obj: u64,
        prop: u32,
        value: ljos_js::PlainValue,
    ) -> Option<Result<(), HostError>> {
        let engine = self.engine().ok()?;
        let v = match value {
            ljos_js::PlainValue::Number(n) => crate::types::number_value(n),
            ljos_js::PlainValue::Double(n) => Value::Real(n),
            ljos_js::PlainValue::Bool(b) => Value::Bool(b),
            ljos_js::PlainValue::Text => return None,
        };
        let (id, p) = (u64_to_obj(obj), PropIndex(prop));
        engine.note_written(id);
        if engine.tier1_spying() {
            return None;
        }
        match engine.plain_script_write(id, p, &v) {
            Ok(true) => {
                engine.noted_plain_write(id, p);
                Some(Ok(()))
            }
            Ok(false) => None,
            Err(e) => Some(Err(host_err(e))),
        }
    }

    fn set<'js>(
        &self,
        scope: &Scope<'js>,
        obj: u64,
        prop: u32,
        value: JsValue,
    ) -> Result<(), HostError> {
        let engine = self.engine()?;
        // Nearly every write a script makes is of a number, a bool or a
        // text to a plain property, which goes straight to its node.
        let plain = match &value {
            JsValue::Number(n) => Some(crate::types::number_value(*n)),
            JsValue::Double(n) => Some(Value::Real(*n)),
            JsValue::Bool(b) => Some(Value::Bool(*b)),
            JsValue::String(s) => Some(Value::String(s.as_str().into())),
            _ => None,
        };
        // A live object is no reload's to forward.
        let (id, p) = (u64_to_obj(obj), PropIndex(prop));
        engine.note_written(id);
        if let Some(v) = plain
            && !engine.tier1_spying()
            && engine.plain_script_write(id, p, &v).map_err(host_err)?
        {
            engine.noted_plain_write(id, p);
            return Ok(());
        }
        let (id, prop) = forwarded_prop(&engine, id, prop);
        let p = PropIndex(prop);
        let (ty, alias) = {
            let store = engine.inner.store.borrow();
            let h = store
                .objects
                .get(id)
                .ok_or_else(|| HostError::msg("object no longer exists"))?;
            h.meta
                .property(p)
                .map_or((TypeTag::Var, false), |i| (i.ty.clone(), i.is_alias()))
        };
        // An alias to a list nothing can be given to refuses what the list
        // refuses, in its words.
        let ty = if alias && engine.list_kept(id, p) == Some(ListKept::Fixed) {
            TypeTag::List(None)
        } else {
            ty
        };
        // `x.palette = y.palette`: a copy of the group the proxy stands for.
        if let JsValue::Handle(r) = &value
            && let Ok(JsValue::Object(src)) = scope.get_field(r, "__ljosGroupOf")
            && let Ok(JsValue::String(prefix)) = scope.get_field(r, "__ljosGroupPrefix")
            && engine.is_whole_group(id, p)
        {
            return engine
                .assign_group(None, id, p, u64_to_obj(src), &prefix, false)
                .map_err(host_err);
        }
        if let JsValue::Handle(r) = &value
            && let Ok(JsValue::Handle(f)) = scope.get_field(r, "__ljosBinding")
            && scope.is_function(&f)
        {
            // `x = Qt.binding(f)`: a new binding with `this` the object.
            let (target, target_prop) = engine.redirect(id, p);
            let this = JsValue::Object(obj_to_u64(target));
            let hint = ty.clone();
            // Through an alias of a member it is the member's.
            let (on, at) = match alias && engine.alias_member(id, p).is_some() {
                true => (id, p),
                false => (target, target_prop),
            };
            return engine
                .bind_fallible_checked(on, at, move |e| {
                    e.run_js("Qt.binding", |s| {
                        let out = s.call_ref(&f, &this, &[])?;
                        Ok(e.js_to_value_kept(s, out, &hint))
                    })
                })
                .map_err(|e| match e {
                    EngineError::ReadOnly(name) => read_only(&name),
                    e => host_err(e),
                });
        }
        // An alias of a member is refused in the name of the whole value's
        // type (Qt 6.12.1).
        if let JsValue::Handle(r) = &value
            && scope.wrapped(r).is_none()
            && scope.is_function(r)
            && let Some(of) = engine.takes_no_function(id, p)
        {
            return Err(HostError::msg(format!(
                "Cannot assign JavaScript function to {}",
                engine.qt_type(&of)
            )));
        }
        // What Qt's engine calls the value when it is refused, where that
        // is not what the conversion calls it.
        let called = match &value {
            JsValue::Number(n) if crate::types::is_whole_int(*n) => Some("int"),
            JsValue::Double(_) => Some("double"),
            JsValue::Null => Some("std::nullptr_t"),
            JsValue::Object(_) => Some("QObject*"),
            JsValue::Handle(r) if scope.wrapped(r).is_some() => Some("QObject*"),
            JsValue::LiveList { .. } => Some("QQmlListReference"),
            _ => None,
        };
        // Looked at only when the write is refused.
        let held = match &value {
            JsValue::Handle(r) => Some(r.clone()),
            _ => None,
        };
        let v = engine.js_to_value_kept(scope, value, &ty);
        // An alias takes what the property it leads to takes.
        let v = match &v {
            Value::Js(_) if alias && engine.alias_member(id, p).is_none() => {
                let (of, at) = engine.redirect(id, p);
                match engine.meta_of(of).as_ref().and_then(|m| m.property(at)) {
                    Some(info) => engine.typed(v, &info.ty),
                    None => v,
                }
            }
            _ => v,
        };
        if engine.tier1_spying() {
            // Tier 1 would write a list where the script wrote its array.
            engine.tier1_spy(id, p, &engine.plain(&v));
        }
        let _nested = engine.aot_nested();
        // A read-only list's entries are fixed, but a script may give it
        // another list (Qt 6.11.2).
        let list = (alias || matches!(ty, TypeTag::List(_))).then(|| v.clone());
        let written = match (engine.write(id, p, v, crate::WriteKind::Imperative), list) {
            (Err(EngineError::ReadOnly(_)), Some(v)) if engine.is_list_property(id, p) => {
                engine.write_internal(id, p, v, crate::WriteKind::Imperative)
            }
            (done, _) => done,
        };
        let written = written.map_err(|e| match alias {
            true => engine.told_of_alias(id, p, e),
            false => e,
        });
        written.map_err(|e| match e {
            // What a script catches, as Qt's engine throws it.
            EngineError::ReadOnly(name) => read_only(&name),
            // A binding's warning says "null" where a script is told
            // std::nullptr_t (Qt 6.11.2).
            EngineError::Convert(c) => HostError::msg(format!(
                "Cannot assign {} to {}",
                match (called, &held) {
                    (Some(called), _) => called.to_owned(),
                    (None, Some(r)) => match scope.qt_class(r) {
                        Some(class) => class.to_owned(),
                        // A group is an object like any other, or a value.
                        None => match Engine::group_class_of(scope, r) {
                            Some(g) if g.is_object => "QObject*".to_owned(),
                            Some(g) => g.name,
                            None => c.from,
                        },
                    },
                    (None, None) => c.from,
                },
                // An enum is named as its type declares it.
                match ty {
                    TypeTag::Enum(_) | TypeTag::Flags(_) => c.to,
                    // Its type says what a native list holds, which the
                    // property's own does not.
                    TypeTag::List(None) if engine.list_kept(id, p) == Some(ListKept::Fixed) => c.to,
                    // An alias of a member has the type of the whole value.
                    _ if alias && engine.alias_member(id, p).is_some() => c.to,
                    _ => engine.qt_type(&ty),
                }
            )),
            e => host_err(e),
        })?;
        if engine.inner.reload.tracking.get() {
            engine.reload_note_assigned(id, p);
        }
        Ok(())
    }

    fn held_list<'js>(&self, scope: &Scope<'js>, obj: u64, prop: u32) -> JsValue {
        // One of an object that is gone reads empty.
        let gone = JsValue::LiveList { obj, prop };
        let (id, p) = (u64_to_obj(obj), PropIndex(prop));
        let Ok(engine) = self.engine() else {
            return gone;
        };
        let js = engine.inner.js.borrow().clone();
        match (js, engine.script_list(id, p)) {
            (Some(js), Some((id, p))) => engine.list_face(scope, &js, id, p).unwrap_or(gone),
            _ => gone,
        }
    }

    fn list_len(&self, obj: u64, prop: u32) -> u32 {
        self.engine()
            .ok()
            .and_then(|e| e.live_list_with(obj, prop, <[Value]>::len))
            .map_or(0, |n| u32::try_from(n).unwrap_or(u32::MAX))
    }

    fn list_entry(&self, obj: u64, prop: u32, index: u32) -> Option<JsValue> {
        self.engine().ok()?.live_list_entry(obj, prop, index)
    }

    fn list_append<'js>(
        &self,
        scope: &Scope<'js>,
        obj: u64,
        prop: u32,
        item: JsValue,
    ) -> Result<(), HostError> {
        let engine = self.engine()?;
        let (id, p) = (u64_to_obj(obj), PropIndex(prop));
        engine.note_written(id);
        // Only an object can be in a list of objects, and `null` in some.
        match scope.object_of(&item) {
            Some(item) => engine.list_give(id, p, u64_to_obj(item)),
            None => engine.list_append_null(id, p),
        }
        .map_err(host_err)?;
        if engine.inner.reload.tracking.get() {
            engine.reload_note_assigned(id, p);
        }
        Ok(())
    }

    fn list_left_some_out(&self, obj: u64, prop: u32) {
        let Ok(engine) = self.engine() else { return };
        let (id, prop) = engine.redirect(u64_to_obj(obj), PropIndex(prop));
        let Some(meta) = engine.meta_of(id) else {
            return;
        };
        // Qt 6.11: a list that holds a `null` for what it cannot hold has
        // left nothing out.
        if meta
            .property(prop)
            .is_some_and(|p| !p.flags.contains(PropertyFlags::NULLS))
        {
            engine.warn(format!(
                "{}QML {}: List didn't append all objects",
                engine.declared_at(id).unwrap_or_default(),
                engine.warning_type_name(id, &meta.name)
            ));
        }
    }

    fn list_truncate<'js>(
        &self,
        _scope: &Scope<'js>,
        obj: u64,
        prop: u32,
        len: u32,
    ) -> Result<(), HostError> {
        let engine = self.engine()?;
        let (id, p) = (u64_to_obj(obj), PropIndex(prop));
        engine.note_written(id);
        engine
            .list_truncate(id, p, len as usize)
            .map_err(host_err)?;
        if engine.inner.reload.tracking.get() {
            engine.reload_note_assigned(id, p);
        }
        Ok(())
    }

    fn list_grow<'js>(
        &self,
        _scope: &Scope<'js>,
        obj: u64,
        prop: u32,
        len: u32,
    ) -> Result<bool, HostError> {
        let engine = self.engine()?;
        let (id, p) = (u64_to_obj(obj), PropIndex(prop));
        engine.note_written(id);
        let grown = engine.list_grow(id, p, len as usize).map_err(host_err)?;
        if grown && engine.inner.reload.tracking.get() {
            engine.reload_note_assigned(id, p);
        }
        Ok(grown)
    }

    fn list_replaces(&self, obj: u64, prop: u32) -> bool {
        self.engine()
            .is_ok_and(|e| e.list_replaces(u64_to_obj(obj), PropIndex(prop)))
    }

    fn list_replace<'js>(
        &self,
        scope: &Scope<'js>,
        obj: u64,
        prop: u32,
        index: u32,
        item: JsValue,
    ) -> Result<bool, HostError> {
        let item = scope.object_of(&item).map(u64_to_obj);
        let engine = self.engine()?;
        let (id, p) = (u64_to_obj(obj), PropIndex(prop));
        engine.note_written(id);
        let replaced = engine
            .list_replace(id, p, index as usize, item)
            .map_err(host_err)?;
        if replaced && engine.inner.reload.tracking.get() {
            engine.reload_note_assigned(id, p);
        }
        Ok(replaced)
    }

    fn list_arrange<'js>(
        &self,
        _scope: &Scope<'js>,
        obj: u64,
        prop: u32,
        wanted: &[Option<u64>],
    ) -> Result<bool, HostError> {
        let engine = self.engine()?;
        let (id, p) = (u64_to_obj(obj), PropIndex(prop));
        let wanted: Vec<_> = wanted.iter().map(|o| o.map(u64_to_obj)).collect();
        engine.note_written(id);
        let arranged = engine.list_arrange(id, p, &wanted).map_err(host_err)?;
        if arranged && engine.inner.reload.tracking.get() {
            engine.reload_note_assigned(id, p);
        }
        Ok(arranged)
    }

    fn call<'js>(
        &self,
        scope: &Scope<'js>,
        obj: u64,
        method: u32,
        args: Vec<JsValue>,
    ) -> Result<JsValue, HostError> {
        let engine = self.engine()?;
        // A native method may change what it is called on.
        engine.note_written(u64_to_obj(obj));
        let (id, method) = forwarded_method(&engine, u64_to_obj(obj), method);
        if method == DESTROY_ID {
            // Another object's to destroy: the file that uses a root, the
            // control or the view that made it.
            let may = ObjectFlags::SCRIPT_MAY_DESTROY | ObjectFlags::JS_OWNED;
            if engine.flags(id).is_some_and(|f| !f.intersects(may)) {
                return Err(HostError::msg(INDESTRUCTIBLE));
            }
            engine.destroy_later(id, args.first().and_then(JsValue::as_number));
            return Ok(JsValue::Undefined);
        }
        // A function declared in QML gets the caller's array; a native
        // method gets a list of it (`Engine::invoke`), and a copy of a
        // plain object where it takes data.
        let meta = engine.meta_of(id);
        let info = meta.as_ref().and_then(|m| m.method(MethodIndex(method)));
        let native = info.is_some_and(|m| m.thunk.is_some());
        let params = info.map_or(&[][..], |m| &m.params[..]);
        let vals: Vec<Value> = args
            .into_iter()
            .enumerate()
            .map(|(i, a)| match params.get(i) {
                Some((_, ty @ TypeTag::Data)) => engine.js_to_value(scope, a, ty),
                Some((_, TypeTag::Copied)) => engine.copied_to_value(scope, a),
                _ => engine.js_to_value_kept(scope, a, &TypeTag::Var),
            })
            .collect();
        // An exception in a QML function called from JS is the caller's to
        // catch: it is left pending instead of being logged where it left
        // the function (see `Engine::eval_expr`).
        let faults = &engine.inner.faults;
        faults.thrown.set(false);
        faults.thrown_message.take();
        faults.propagate.set(true);
        // To the cross-check of compiled code a native method's call is
        // one effect, whatever it does inside; a function's are its own,
        // and one that only reads has none.
        let nested = if native && engine.aot_spying() && !info.is_some_and(|m| m.only_reads(&vals))
        {
            engine.aot_spy_call(id, MethodIndex(method), &vals);
            engine.aot_nested()
        } else {
            None
        };
        let out = engine.invoke(id, MethodIndex(method), &vals);
        drop(nested);
        faults.propagate.set(false);
        if faults.thrown.take() {
            return Err(match faults.thrown_message.take() {
                Some(msg) => HostError::msg(msg),
                None => HostError::Js(rquickjs::Error::Exception),
            });
        }
        Ok(engine.to_js(&out.map_err(host_err)?))
    }

    fn threw_out(&self, obj: u64) {
        if let Ok(engine) = self.engine() {
            engine.note_thrown_through(Some(u64_to_obj(obj)));
        }
    }

    fn method_face<'js>(
        &self,
        scope: &Scope<'js>,
        obj: u64,
        method: u32,
    ) -> ljos_js::MethodFace<'js> {
        match self.engine() {
            Ok(engine) => engine.method_face(scope, u64_to_obj(obj), MethodIndex(method)),
            Err(_) => ljos_js::MethodFace::Call { keep: true },
        }
    }

    fn emit<'js>(
        &self,
        scope: &Scope<'js>,
        obj: u64,
        signal: u32,
        args: &[JsValue],
    ) -> Result<(), HostError> {
        let engine = self.engine()?;
        let id = u64_to_obj(obj);
        // Its handlers may change what holds it.
        engine.note_written(id);
        // A signal declared in QML carries the script's array to its
        // handlers; a native one tells native code, which reads lists.
        let meta = engine.meta_of(id);
        let script = meta
            .as_ref()
            .is_some_and(|m| m.signal_is_script(SignalIndex(signal)));
        let params: &[(Atom, TypeTag)] = match &meta {
            Some(m) if script => m.signal(SignalIndex(signal)).map_or(&[], |s| &s.params[..]),
            _ => &[],
        };
        if args.len() < params.len() {
            return Err(HostError::msg("Insufficient arguments"));
        }
        let vals: Vec<Value> = args
            .iter()
            .enumerate()
            .map(|(i, a)| {
                if let Some(v) = params
                    .get(i)
                    .and_then(|(_, ty)| engine.signal_argument(scope, i, a, ty))
                {
                    v
                } else if script {
                    // A list property of values sent with a signal is the
                    // entries it had (list_faces.rs).
                    match a {
                        JsValue::Handle(r) if engine.is_face(r) => {
                            engine.js_to_value_held(scope, a.clone(), &TypeTag::Var)
                        }
                        _ => engine.js_to_value_kept(scope, a.clone(), &TypeTag::Var),
                    }
                } else {
                    engine.js_to_value(scope, a.clone(), &TypeTag::Var)
                }
            })
            .collect();
        engine.aot_spy_emit(id, SignalIndex(signal), &vals);
        let _nested = engine.aot_nested();
        engine
            .emit(id, SignalIndex(signal), &vals)
            .map_err(host_err)
    }

    fn connect<'js>(
        &self,
        scope: &Scope<'js>,
        obj: u64,
        signal: u32,
        args: &[JsValue],
    ) -> Result<(), HostError> {
        let engine = self.engine()?;
        let (this, func) = connect_args(scope, args)?;
        let sender = u64_to_obj(obj);
        // A handler connected by code a boundary discards outlasts it.
        engine.note_written(sender);
        let sig = SignalIndex(signal);
        let receiver = scope.object_of(&this).map(u64_to_obj);
        let f = func.clone();
        let handler = move |e: &Engine, args: &[Value]| {
            let args: Vec<JsValue> = args.iter().map(|a| e.to_js(a)).collect();
            // A fault in it is one of the object it was connected for.
            let _origin = e.origin(receiver.or(Some(sender)));
            e.run_js("signal handler", |s| s.call_ref(&f, &this, &args));
        };
        let later = crate::signal::Order::Later;
        let id = engine
            .connect_ordered(sender, sig, receiver, Rc::new(handler), later)
            .map_err(host_err)?;
        let js = engine.js().map_err(host_err)?;
        js.conns.borrow_mut().push(JsConn {
            sender,
            signal: sig,
            func,
            id,
        });
        Ok(())
    }

    fn disconnect<'js>(
        &self,
        scope: &Scope<'js>,
        obj: u64,
        signal: u32,
        args: &[JsValue],
    ) -> Result<(), HostError> {
        let engine = self.engine()?;
        let (_, func) = connect_args(scope, args)?;
        let sender = u64_to_obj(obj);
        engine.note_written(sender);
        let js = engine.js().map_err(host_err)?;
        let found = {
            let conns = js.conns.borrow();
            conns
                .iter()
                .position(|c| {
                    c.sender == sender
                        && c.signal == SignalIndex(signal)
                        && (scope.same_value(&c.func, &func) || scope.same_signal(&c.func, &func))
                })
                .map(|i| (i, conns[i].id))
        };
        if let Some((i, id)) = found {
            js.conns.borrow_mut().remove(i);
            engine.disconnect(id);
        }
        Ok(())
    }

    fn released(&self, obj: u64) {
        self.released_many(&[obj]);
    }

    fn released_many(&self, objs: &[u64]) {
        if let Ok(engine) = self.engine() {
            engine.scripts_let_go(objs);
            engine.reload_let_go(objs);
        }
    }

    // The jobs run with the `Qt.callLater` queue (`run_pending_calls`),
    // which a host asleep runs only once woken.
    fn jobs_queued(&self) {
        if let Ok(engine) = self.engine() {
            engine.wake_host();
        }
    }
}

fn forwarded_method(engine: &Engine, id: ObjectId, method: u32) -> (ObjectId, u32) {
    let Some((new, names)) = engine.reload_forwarded(id) else {
        return (id, method);
    };
    if method >= PARENT_ID {
        return (new, method);
    }
    let name = names.methods.get(method as usize);
    match name.and_then(|n| engine.method_index(new, n.as_str()).ok()) {
        Some(m) => (new, m.0),
        None => (id, method),
    }
}

/// `connect(f)` or `connect(target, f)`.
fn connect_args(scope: &Scope<'_>, args: &[JsValue]) -> Result<(JsValue, JsRef), HostError> {
    let (this, f) = match args {
        [JsValue::Handle(f)] => (JsValue::Undefined, f),
        [this, JsValue::Handle(f), ..] => (this.clone(), f),
        _ => return Err(HostError::msg("connect: expected a function")),
    };
    if !scope.is_function(f) {
        return Err(HostError::msg("connect: expected a function"));
    }
    Ok((this, f.clone()))
}

/// `rect.border` from JS: an object whose accessors reach the flattened
/// `border.*` properties, so `rect.border.width = 2` writes through. It is
/// the same object at each read, kept by the wrapper of the one it is of.
pub(crate) fn group_proxy<'js>(
    scope: &Scope<'js>,
    engine: &Engine,
    obj: ObjectId,
    name: &str,
) -> rquickjs::Result<JsValue> {
    // First, as a script may meet the object's type by it.
    let wrapper = scope.wrapper(obj_to_u64(obj))?;
    let kept: rquickjs::Function = scope.globals().get("__ljos_groupKept")?;
    let v: rquickjs::Value = kept.call((wrapper.clone(), name))?;
    if !v.is_undefined() {
        return scope.from_value(&v);
    }
    let js = engine.inner.js.borrow().clone();
    let (Some(js), Some(meta)) = (js, engine.meta_of(obj)) else {
        return Ok(JsValue::Undefined);
    };
    let Some(at) = meta.property_index(name) else {
        return Ok(JsValue::Undefined);
    };
    let kind = js.group_kind(&meta, at, || group_kind(scope, &meta, at, name))?;
    let address = crate::group_objects::group_address(obj, at);
    let kind = scope.to_value(&kind)?.get::<rquickjs::Function>()?;
    let v: rquickjs::Value = kind.call((wrapper, format!("{address:#x}")))?;
    scope.from_value(&v)
}

/// What makes the group `name`, at `at`, of an object of `meta`: a function
/// of the object and the address the group prints.
fn group_kind(
    scope: &Scope<'_>,
    meta: &MetaRef,
    at: PropIndex,
    name: &str,
) -> rquickjs::Result<JsValue> {
    let prefix = format!("{name}.");
    let leaves = meta
        .properties
        .iter()
        .filter_map(|p| p.name.strip_prefix(prefix.as_str()))
        // The group's own, in the prelude: a type a file can name has one
        // too (`Pinch`), and no object is there to keep it.
        .filter(|leaf| *leaf != "objectName")
        .map(|leaf| JsValue::String(leaf.to_owned()))
        .collect();
    // Each signal's name, and the number that reads it.
    let signals = meta
        .group_signals(name)
        .flat_map(|(name, i)| {
            [
                JsValue::String(name.into_owned()),
                JsValue::Number(f64::from(i.0)),
            ]
        })
        .collect();
    let class = group_class(match meta.property(at).map(|p| &p.ty) {
        Some(TypeTag::Group(ty)) => ty.as_str(),
        _ => name,
    });
    // A group's own type says whether Qt has a value there (`button.icon`).
    let value = meta.is_value_group(name);
    let make: rquickjs::Function = scope.globals().get("__ljos_groupKind")?;
    let leaves = scope.to_value(&JsValue::Array(leaves))?;
    let signals = scope.to_value(&JsValue::Array(signals))?;
    let v: rquickjs::Value = make.call((prefix, leaves, signals, class, value))?;
    scope.from_value(&v)
}

impl Engine {
    /// The class `obj` prints as when it is what a type attached to its
    /// owner. Its description does not say which type did: `ListView` and
    /// `GridView` attach the same one.
    fn attached_class(&self, obj: ObjectId) -> Option<String> {
        let key = {
            let store = self.inner.store.borrow();
            let owner = store.objects.get(store.objects.get(obj)?.owner?)?;
            owner.attached.iter().find(|(_, a)| *a == obj)?.0
        };
        let types = self.inner.registry.borrow().registered();
        types.iter().filter_map(|t| t.meta.as_ref()).find_map(|t| {
            let attacher = t.chain().find(|m| m.attached_id() == key)?;
            // Only a type of Qt's own has a class there; an application's
            // attached type prints its name.
            let module = attacher.module.as_ref()?;
            module
                .starts_with("Qt")
                .then(|| qt_attached_class(attacher))
        })
    }

    /// The property that `placeOf` of value_faces.rs tells of, a script's
    /// `object` and the number or the name of one, now that a reload may
    /// have replaced the object.
    fn script_place(
        &self,
        scope: &Scope<'_>,
        object: &JsValue,
        property: &JsValue,
    ) -> Option<(ObjectId, PropIndex)> {
        let obj = u64_to_obj(scope.object_of(object)?);
        match property {
            JsValue::Number(prop) => {
                let (obj, prop) = forwarded_prop(self, obj, *prop as u32);
                Some((obj, PropIndex(prop)))
            }
            JsValue::String(name) => {
                let obj = self.reload_forwarded(obj).map_or(obj, |(new, _)| new);
                Some((obj, self.find_property(obj, name)?))
            }
            _ => None,
        }
    }

    /// A script's write of one `member` of the value the property holds, or
    /// its `Qt.binding` of it. False when that is no different from
    /// writing the whole value, which is left to the script: no member of
    /// it has a binding of its own, or it cannot be written. `nested` says
    /// the script got to the value through one it is in (`button.icon`).
    fn give_script_member(
        &self,
        scope: &Scope<'_>,
        (obj, prop): (ObjectId, PropIndex),
        member: &str,
        value: &JsValue,
        nested: bool,
    ) -> Result<bool, EngineError> {
        // An alias of a member is a value of its own.
        if self.alias_member(obj, prop).is_some() {
            return Ok(false);
        }
        let (to, tp) = self.redirect(obj, prop);
        let at = (to, tp, Atom::new(member));
        let given = if let JsValue::Handle(r) = value
            && let Ok(JsValue::Handle(f)) = scope.get_field(r, "__ljosBinding")
            && scope.is_function(&f)
        {
            self.note_written(obj);
            let this = JsValue::Object(obj_to_u64(to));
            let f = move |e: &Engine| {
                e.run_js("Qt.binding", |s| {
                    let out = s.call_ref(&f, &this, &[])?;
                    Ok(e.js_to_value_kept(s, out, &TypeTag::Var))
                })
            };
            self.bind_member(at, Box::new(f), false, Free::Never)
        } else {
            let members = self.members_bound(to, tp).is_some();
            if !members && !nested {
                return Ok(false);
            }
            self.note_written(obj);
            let v = self.js_to_value_kept(scope, value.clone(), &TypeTag::Var);
            let _nested = self.aot_nested();
            if members {
                self.write_member(at, &v, crate::WriteKind::Imperative, false)
            } else {
                match self.write_nested_member((to, tp, member), &v) {
                    // A reload runs the binding again, which decides.
                    Ok(given) => return Ok(given),
                    Err(e) => Err(e),
                }
            }
        };
        match given {
            Ok(()) => {}
            Err(EngineError::ReadOnly(_) | EngineError::UnknownProperty { .. }) => {
                return Ok(false);
            }
            Err(e) => return Err(e),
        }
        if self.inner.reload.tracking.get() {
            self.reload_note_assigned(obj, prop);
        }
        Ok(true)
    }
}

/// How deep [`Engine::deep_copy`] goes: past it an object is left to the
/// script, which is where a cycle ends.
const DATA_DEPTH: usize = 64;

impl Engine {
    /// Makes `font`'s family, sizes, weight, italics and style name those
    /// of every font made from now on, on this engine's thread, over the
    /// process's ([`Font::set_application_font`]); with `None` the
    /// process's again. A `Qt.font({...})` and a new object start from it;
    /// what exists keeps its font. Held until the engine goes.
    pub fn set_default_font(&self, font: Option<&Font>) {
        self.inner.default_font.set(font);
        let js = self.inner.js.borrow().clone();
        if let Some(js) = js
            && let Err(e) = value_faces::font_base_changed(&js.host)
        {
            self.warn(format!("the font Qt.font starts from: {e}"));
        }
    }

    /// The JS host, started on first use.
    pub(crate) fn js(&self) -> Result<Rc<JsState>, EngineError> {
        if let Some(js) = self.inner.js.borrow().clone() {
            return Ok(js);
        }
        if self.inner.without_js.get() {
            return Err(EngineError::Js(format!("the JS host {NEEDS_JS}")));
        }
        let mut config = JsConfig::default();
        if let Some(Some(hard)) = crate::turns::from_env(crate::turns::JS_SLICE_VARIABLE) {
            config.slice.hard = hard;
        }
        let host = JsHost::new(config).map_err(EngineError::js)?;
        host.set_host_objects(Rc::new(EngineHost {
            inner: Rc::downgrade(&self.inner),
        }));
        let lines = Rc::new(RefCell::new(LineTable::default()));
        let table = lines.clone();
        host.set_source_mapper(Some(Box::new(move |module, line| {
            table.borrow().map(module, line)
        })));
        let table = lines.clone();
        host.set_source_text(Some(Box::new(move |module, line| {
            table.borrow().line(module, line)
        })));
        let state = Rc::new(JsState {
            host,
            types: RefCell::default(),
            views: RefCell::default(),
            numbers: RefCell::default(),
            numbered: Cell::new(0),
            modules: RefCell::new(HashMap::new()),
            conns: RefCell::new(Vec::new()),
            lines,
            budget: Cell::new(None),
            calling: RefCell::new(None),
            lists: crate::list_faces::ListFaces::default(),
            named: crate::incubator::named::NamedValues::default(),
            devtools: core::cell::OnceCell::new(),
            customs: RefCell::new(Vec::new()),
            plain_writes: Cell::new(0),
            quick_reads: Cell::new(0),
        });
        *self.inner.js.borrow_mut() = Some(state.clone());
        self.install_globals(&state)?;
        self.run_js_started();
        Ok(state)
    }

    /// The time one dispatch into JS may take from now on: over `soft` it
    /// is logged, over `hard` the script is interrupted. A frame-driven
    /// host keeps the default; a test runner whose test functions wait for
    /// timers and animations inside one dispatch asks for more.
    pub fn set_js_dispatch_budget(
        &self,
        soft: core::time::Duration,
        hard: core::time::Duration,
    ) -> Result<(), EngineError> {
        self.js()?.budget.set(Some(Slice { soft, hard }));
        Ok(())
    }

    /// The time one dispatch into JS may take before the script is
    /// interrupted: what a [`Fault::JsInterrupted`](ljos_runtime::Fault)
    /// reports as its slice. `None` before the JS host has started.
    pub fn js_dispatch_slice(&self) -> Option<core::time::Duration> {
        let js = self.inner.js.borrow().clone();
        js.map(|js| js.slice().hard)
    }

    /// Runs native work a script asked for (compiling a component, making
    /// objects): its time is not the script's, and does not use up the
    /// slice of the dispatch it is in (`ljos_js::JsHost::native`). Nor
    /// is what it reads: a binding that makes an object does not depend on
    /// what the object's own bindings and handlers read while it is made.
    pub(crate) fn native_for_script<R>(&self, f: impl FnOnce() -> R) -> R {
        let js = self.inner.js.borrow().clone();
        match js {
            Some(js) => js.host.native(|| self.untrack(f)),
            None => self.untrack(f),
        }
    }

    /// Runs native work that may happen under a script by way of something
    /// it wrote (a Loader making its item): its time is not the script's,
    /// and what it reads is left as it is.
    pub(crate) fn not_script_time<R>(&self, f: impl FnOnce() -> R) -> R {
        let js = self.inner.js.borrow().clone();
        match js {
            Some(js) => js.host.native(f),
            None => f(),
        }
    }

    /// Sets the clock the limits on a dispatch into JS read, in place of
    /// the system's: a test that has native work take a set time, or a
    /// script take a set time a poll. `None` is the wall clock again.
    pub fn set_js_clock(&self, clock: Option<ljos_js::JsClock>) -> Result<(), EngineError> {
        self.js()?.host.set_clock(clock);
        Ok(())
    }

    /// Whether the JS host has been started.
    pub fn js_started(&self) -> bool {
        self.inner.js.borrow().is_some()
    }

    /// The record `v` ([`Value::map`]), of which each script read gets an
    /// object of its own for as long as it is held, where another record is
    /// one object to every read. Any other value as it is.
    pub fn copied_on_read(&self, v: Value) -> Value {
        if let Value::Map(fields) = &v {
            self.extension::<crate::records::Records>()
                .copy_each_read(fields);
        }
        v
    }

    /// Whether this engine runs as a build without the `js` feature
    /// ([`Engine::set_without_js`]).
    pub fn without_js(&self) -> bool {
        self.inner.without_js.get()
    }

    /// From now on this engine runs as a build without the `js` feature
    /// does: a file the compiler left anything in that only the JS engine
    /// runs is refused when it loads, and the JS host never starts. What an
    /// app compiled whole would ship, tried with the JS engine still
    /// linked. The cross-checks of tier 1 and of compiled code, which run
    /// the JS engine beside them, go off with it.
    ///
    /// # Errors
    ///
    /// When the JS host has already started: what it ran cannot be
    /// undone.
    pub fn set_without_js(&self) -> Result<(), EngineError> {
        if self.js_started() {
            return Err(EngineError::Js(
                "set_without_js: the JS host has already started".into(),
            ));
        }
        self.inner.without_js.set(true);
        self.set_tier1_check(false);
        self.set_aot_check(false);
        Ok(())
    }

    /// Runs JS; a failure is logged as Qt logs it and gives `None`.
    pub(crate) fn run_js<R>(
        &self,
        label: &str,
        f: impl for<'js> FnOnce(&Scope<'js>) -> rquickjs::Result<R>,
    ) -> Option<R> {
        self.run_js_naming(label, String::new, f)
    }

    /// [`Engine::run_js`], with `what` naming the code for the warning a
    /// dispatch over its soft budget gives (`ljos_js::Host::enter_naming`).
    pub(crate) fn run_js_naming<R>(
        &self,
        label: &str,
        what: impl FnOnce() -> String,
        f: impl for<'js> FnOnce(&Scope<'js>) -> rquickjs::Result<R>,
    ) -> Option<R> {
        let js = match self.js() {
            Ok(js) => js,
            Err(e) => {
                self.warn(e.to_string());
                return None;
            }
        };
        let (r, stopped) = self.enter_js(&js, label, what, f);
        match r {
            Ok(v) => Some(v),
            // Nested in a dispatch that is now over: the dispatch is the
            // fault, and is reported when it unwinds.
            Err(JsFault::JsInterrupted { .. }) if js.host.interrupted() => None,
            Err(fault) => {
                self.report_js_fault(&fault, stopped);
                None
            }
        }
    }

    /// Script is about to run: outside a run it begins the outermost one,
    /// which nothing was thrown through yet. For every way into the host
    /// that can report a fault or run an application's code.
    pub(crate) fn forget_if_outermost(&self, js: &JsState) {
        if !js.host.in_run() {
            self.forget_thrown_through();
            self.forget_running_module();
        }
    }

    /// One run of JS, outermost or nested, noting which run an interrupt
    /// stopped for the dispatch's fault ([`FaultReport::stopped_outside`]).
    /// An outermost run gives back the one noted in it; a nested run gives
    /// `None`, as its dispatch reports the interrupt.
    ///
    /// [`FaultReport::stopped_outside`]: crate::FaultReport::stopped_outside
    fn enter_js<R>(
        &self,
        js: &JsState,
        label: &str,
        what: impl FnOnce() -> String,
        f: impl for<'js> FnOnce(&Scope<'js>) -> rquickjs::Result<R>,
    ) -> (Result<R, JsFault>, Option<crate::fault::Stopped>) {
        self.forget_if_outermost(js);
        let began_in = (!js.host.in_run()).then(|| self.swap_js_stopped(None));
        let r = js.host.enter_naming(label, what, js.slice(), f);
        if matches!(r, Err(JsFault::JsInterrupted { .. })) && js.host.interrupted() {
            self.note_js_stopped();
        }
        // The binding or effect this run belongs to may not have read all
        // it depends on; it must still wake when the rest changes, or it
        // stays stale after the heap has room or time again.
        if let Err(fault) = &r
            && fault.is_resource()
        {
            self.inner.graph.cut_short();
            // A run nested in a dispatch an interrupt ends is not reported
            // on its own: a binding on its first run would keep the type's
            // default, with nothing read that wakes it.
            self.run_binding_again(&fault.clone().into());
        }
        let stopped = began_in.and_then(|b| self.swap_js_stopped(b).flatten());
        (r, stopped)
    }

    /// Whether promise jobs (a `then` callback, the rest of an `async`
    /// function) wait to run, outside a run.
    pub(crate) fn has_pending_js_jobs(&self) -> bool {
        self.inner
            .js
            .borrow()
            .as_ref()
            .is_some_and(|js| js.host.has_pending_jobs())
    }

    /// Runs the promise jobs that wait, and those they queue, for about a
    /// dispatch's slice, each job held to a slice of its own: one that
    /// never ends is cut off as a dispatch that never ends is, reported as
    /// one is (a warning and a fault), and rejects the promise it was to
    /// settle. What is left runs on the next pass.
    pub(crate) fn pump_js_jobs(&self) {
        let js = self.inner.js.borrow().clone();
        let Some(js) = js else { return };
        if !js.host.has_pending_jobs() {
            return;
        }
        self.forget_thrown_through();
        let began_in = self.swap_js_stopped(None);
        // The host's clock, not this one, times the jobs: a test's clock
        // (`JsHost::set_clock`) times the pump too.
        let pumped = js.host.pump_jobs_for(js.slice());
        let mut stopped = self.swap_js_stopped(began_in).flatten();
        for fault in &pumped.faults {
            // An exception before it in the same pump does not take it.
            let run = matches!(fault, JsFault::JsInterrupted { .. })
                .then(|| stopped.take())
                .flatten();
            self.report_js_fault(fault, run);
        }
    }

    /// Whether the dispatch running now was interrupted inside a nested run.
    pub(crate) fn js_interrupted(&self) -> bool {
        self.js().is_ok_and(|js| js.host.interrupted())
    }

    /// Runs JS and gives its failure back, for a caller that reports it
    /// itself; nothing is logged.
    pub(crate) fn try_run_js<R>(
        &self,
        label: &str,
        f: impl for<'js> FnOnce(&Scope<'js>) -> rquickjs::Result<R>,
    ) -> Result<R, crate::JsError> {
        let js = self
            .js()
            .map_err(|e| crate::JsError::Failed(e.to_string()))?;
        self.enter_js(&js, label, String::new, f)
            .0
            .map_err(|fault| match fault {
                // Not reported: what collects for it must still know.
                JsFault::JsOutOfMemory { .. } => {
                    self.note_heap_ran_out();
                    crate::JsError::Failed(fault.to_string())
                }
                JsFault::JsException {
                    message,
                    stack,
                    file,
                    line,
                    thrown,
                } => crate::JsError::Thrown {
                    stack: self.js_trace(&stack).1,
                    value: thrown
                        .and_then(|v| {
                            self.run_js("thrown", |s| {
                                Ok(self.js_to_value_kept(s, v, &crate::TypeTag::Var))
                            })
                        })
                        .unwrap_or_default(),
                    message,
                    file,
                    line,
                },
                other => crate::JsError::Failed(other.to_string()),
            })
    }

    /// Evaluates a classic script in the global scope, for hosts and tests.
    /// Returns its completion value.
    pub fn eval_js(&self, source: &str) -> Result<Value, EngineError> {
        let js = self.js()?;
        let slice = js.slice();
        self.forget_if_outermost(&js);
        js.host
            .enter("eval", slice, |s| {
                let v: rquickjs::Value = s.ctx().eval(source)?;
                let v = s.from_value(&v)?;
                Ok(self.js_to_value(s, v, &TypeTag::Var))
            })
            .map_err(|fault| {
                // Not reported either: what collects for it must know.
                if matches!(fault, JsFault::JsOutOfMemory { .. }) {
                    self.note_heap_ran_out();
                }
                EngineError::js(fault)
            })
    }

    /// An engine value as JS sees it. URLs are strings; a colour or another
    /// value type is the one object there is for that value, so it compares
    /// by value (see value_faces.rs); a destroyed object is `null`.
    pub(crate) fn to_js(&self, v: &Value) -> JsValue {
        match v {
            Value::Undefined => JsValue::Undefined,
            Value::Null => JsValue::Null,
            Value::Bool(b) => JsValue::Bool(*b),
            Value::Int(i) => JsValue::Number(f64::from(*i)),
            Value::Real(r) => JsValue::double(*r),
            Value::String(s) | Value::Url(s) => JsValue::String(s.to_string()),
            Value::Color(c) => color_to_js(*c),
            Value::Point(_)
            | Value::IntPoint(_)
            | Value::Size(_)
            | Value::IntSize(_)
            | Value::Rect(_)
            | Value::Font(_)
            | Value::Vector2d(_)
            | Value::Vector3d(_)
            | Value::Vector4d(_)
            | Value::Quaternion(_) => value_faces::to_js(v).unwrap_or_default(),
            Value::Custom(c) => self.custom_to_js(c),
            Value::Object(id) if self.is_alive(*id) => JsValue::Object(obj_to_u64(*id)),
            Value::Object(_) => JsValue::Null,
            Value::List(items) => JsValue::Array(items.iter().map(|i| self.to_js(i)).collect()),
            Value::Map(fields) => {
                let make = || {
                    fields
                        .iter()
                        .map(|(k, v)| (k.to_string(), self.to_js(v)))
                        .collect()
                };
                match self
                    .extension::<crate::records::Records>()
                    .map(fields, make)
                {
                    Some(kept) => kept,
                    None => JsValue::Map(
                        fields
                            .iter()
                            .map(|(k, v)| (k.to_string(), self.to_js(v)))
                            .collect(),
                    ),
                }
            }
            Value::Enum(e) => JsValue::Number(f64::from(e.value)),
            Value::Js(h) => JsValue::Handle(h.0.clone()),
        }
    }

    /// What a script's argument `i` is to a signal's parameter of type
    /// `ty`, as qml6 makes it; None where the parameter takes it as it is.
    /// What a value type can't be made of is its empty value, and warned
    /// unless it is an object.
    fn signal_argument(
        &self,
        scope: &Scope<'_>,
        i: usize,
        a: &JsValue,
        ty: &TypeTag,
    ) -> Option<Value> {
        Some(match ty {
            TypeTag::Real => Value::Real(scope.number(a)),
            TypeTag::Int => Value::Int(crate::number::to_int32(scope.number(a))),
            TypeTag::String => Value::String(match a {
                JsValue::Undefined | JsValue::Null => Atom::EMPTY,
                _ => Atom::from(scope.display(a)),
            }),
            TypeTag::Bool => Value::Bool(match a {
                JsValue::Undefined | JsValue::Null => false,
                JsValue::Bool(b) => *b,
                JsValue::Number(n) | JsValue::Double(n) => !(*n == 0.0 || n.is_nan()),
                JsValue::String(s) => !s.is_empty(),
                _ => true,
            }),
            TypeTag::Color
            | TypeTag::Point
            | TypeTag::Size
            | TypeTag::Rect
            | TypeTag::Font
            | TypeTag::Vector2d
            | TypeTag::Vector3d
            | TypeTag::Vector4d
            | TypeTag::Quaternion
            | TypeTag::Date
            | TypeTag::Url => {
                let taken = match a {
                    JsValue::Undefined => None,
                    // A colour is black of anything else, without a word.
                    _ if matches!(ty, TypeTag::Color) => Some(
                        ty.coerce(&self.js_to_value(scope, a.clone(), ty))
                            .unwrap_or(Value::Color(Color::INVALID)),
                    ),
                    JsValue::Null => None,
                    JsValue::String(_) | JsValue::Handle(_) if matches!(ty, TypeTag::Url) => {
                        ty.coerce(&self.js_to_value(scope, a.clone(), ty)).ok()
                    }
                    _ if matches!(ty, TypeTag::Url) => None,
                    // An object with nothing to read (a Date, a function)
                    // is the empty value without a word.
                    JsValue::Handle(_) => Some(
                        ty.coerce(&self.js_to_value(scope, a.clone(), ty))
                            .unwrap_or_else(|_| ty.default_value()),
                    ),
                    _ => ty.coerce(&self.js_to_value(scope, a.clone(), ty)).ok(),
                };
                taken.unwrap_or_else(|| {
                    self.incompatible_argument(scope, i, a, &ty.qt_name());
                    ty.default_value()
                })
            }
            TypeTag::Object(of) => {
                let given = self.js_to_value(scope, a.clone(), ty);
                if matches!(given, Value::Undefined | Value::Null) {
                    return Some(Value::Null);
                }
                // A parameter a file declares as a `list<Item>` says `Item`
                // here, so a list goes as it is.
                if matches!(given, Value::List(_)) {
                    return None;
                }
                let taken = {
                    let store = self.inner.store.borrow();
                    crate::engine::coerce_for(&store, None, ty, &given).is_ok()
                };
                // A name nothing goes by names no objects.
                let known = |name: &Atom| self.lookup_type_any(name).is_some();
                if taken {
                    // An object by the name of a type stays that.
                    return matches!(a, JsValue::Handle(r) if scope.wrapped(r).is_none())
                        .then_some(given);
                } else if of.as_ref().is_some_and(|name| !known(name)) {
                    return None;
                }
                self.incompatible_argument(scope, i, a, &self.qt_type(ty));
                Value::Null
            }
            _ => return None,
        })
    }

    /// Qt's warning of a script's argument `i` to a signal, of which no
    /// `ty` can be made.
    fn incompatible_argument(&self, scope: &Scope<'_>, i: usize, a: &JsValue, ty: &str) {
        self.warn(format!(
            "\"Could not convert argument {i} from {} to {ty}\"",
            scope.display(a),
        ));
        self.warn("Passing incompatible arguments to signals is not supported.".into());
    }

    /// [`Engine::js_to_value`], but that a `URL` is its address whatever the
    /// type: where Qt tells one from every other object, which it reads.
    pub(crate) fn js_to_value_or_url(&self, scope: &Scope<'_>, v: JsValue, ty: &TypeTag) -> Value {
        if let JsValue::Handle(r) = &v
            && scope.qt_class(r) == Some("QUrl")
        {
            return self.js_to_value(scope, v, &TypeTag::Url);
        }
        self.js_to_value(scope, v, ty)
    }

    /// A JS value as an engine value. `ty` is the type it is going to, so a
    /// plain `{x, y}` can become a `point`.
    pub(crate) fn js_to_value(&self, scope: &Scope<'_>, v: JsValue, ty: &TypeTag) -> Value {
        if matches!(ty, TypeTag::Data) {
            return self.js_to_data(scope, v, 0);
        }
        // A real takes what JavaScript makes a number of an object, as
        // qml6's does; a function is refused where it is written.
        if matches!(ty, TypeTag::Real) {
            match &v {
                JsValue::Object(_) | JsValue::Typed(..) => return Value::Real(f64::NAN),
                JsValue::Handle(r)
                    if !scope.is_function(r) && !self.is_face(r) && scope.wrapped(r).is_none() =>
                {
                    return Value::Real(scope.number(&v));
                }
                _ => {}
            }
        }
        match v {
            JsValue::Undefined => Value::Undefined,
            JsValue::Null => Value::Null,
            JsValue::Bool(b) => Value::Bool(b),
            JsValue::Number(n) => crate::types::number_value(n),
            JsValue::Double(n) => Value::Real(n),
            JsValue::String(s) => Value::String(s.into()),
            JsValue::Array(items) => {
                let inner = match ty {
                    TypeTag::List(_) => TypeTag::Object(None),
                    _ => TypeTag::Var,
                };
                Value::list(
                    items
                        .into_iter()
                        .map(|i| self.js_to_value(scope, i, &inner))
                        .collect(),
                )
            }
            JsValue::Object(id) => Value::Object(u64_to_obj(id)),
            v @ (JsValue::Color(_) | JsValue::InvalidColor(_)) => Value::Color(color_from_js(&v)),
            // Whatever it is going to: a `var` keeps the value, and a
            // property of another type refuses it by its name.
            JsValue::Typed(kind, fields) => self.typed_from_js(kind, fields),
            // What the property holds now: a list given to another list is
            // the entries it had then, as on Qt.
            JsValue::LiveList { obj, prop } => self
                .live_list(obj, prop)
                .map_or_else(|| Value::list(Vec::new()), Value::List),
            // The script's own array, going where a list is kept.
            JsValue::Handle(r) if r.is_array() => {
                let items = scope.array_items(&r).unwrap_or_default();
                self.js_to_value(scope, JsValue::Array(items), ty)
            }
            JsValue::Handle(r) => {
                // The face of a list property: the list it stands for.
                if let Some(list) = self.face_list(&r) {
                    return list;
                }
                // An object by the name of a type (incubator/named.rs). A
                // `var` keeps the name with it, whose keys a script may
                // still read; anything else takes the object.
                if !matches!(ty, TypeTag::Var)
                    && let Some(o) = scope.wrapped(&r)
                {
                    return Value::Object(u64_to_obj(o));
                }
                // A value type refuses a function, a Date, a `URL` and a
                // RegExp by their names rather than reading them as an
                // object without the fields.
                let value_type = matches!(
                    ty,
                    TypeTag::Point
                        | TypeTag::Size
                        | TypeTag::Rect
                        | TypeTag::Vector2d
                        | TypeTag::Vector3d
                        | TypeTag::Vector4d
                        | TypeTag::Quaternion
                        | TypeTag::Font
                        | TypeTag::Color
                        | TypeTag::Custom(_)
                );
                if value_type {
                    match scope.qt_class(&r) {
                        // A colour makes no word of these two.
                        Some("QDateTime" | "QUrl") if matches!(ty, TypeTag::Color) => {
                            return Value::Color(Color::INVALID);
                        }
                        Some(_) => return Value::Js(JsHandle(r)),
                        None if scope.is_function(&r) => return Value::Js(JsHandle(r)),
                        None => {}
                    }
                }
                let made = ty.of_fields(|k| {
                    (scope.get_field(&r, k)).map_or(Value::Undefined, |v| {
                        // A module's type is given what its member's type
                        // makes of it, so that a real is what JavaScript
                        // makes a number of.
                        match crate::value_custom::member_type(ty, k) {
                            Some(member) => self.js_to_value_or_url(scope, v, &member),
                            None => self.js_to_value(scope, v, &TypeTag::Var),
                        }
                    })
                });
                if let Some(made) = made {
                    return made;
                }
                match ty {
                    // A Date is its text and a `URL` its address; any other
                    // object a string refuses.
                    TypeTag::String => match scope.date_text(&r).or_else(|| scope.url_text(&r)) {
                        Some(t) => Value::String(t.into()),
                        None => Value::Js(JsHandle(r)),
                    },
                    // `Connections { target: Qt }`, or `rect.border`: the
                    // object each is.
                    ty if crate::group_objects::takes_objects(ty) => {
                        match self.object_stood_for(scope, &r) {
                            Some(o) => Value::Object(o),
                            None => Value::Js(JsHandle(r)),
                        }
                    }
                    // A script's `URL` object: the address it holds.
                    TypeTag::Url => match scope.url_text(&r) {
                        Some(t) => Value::Url(t.into()),
                        None => Value::Js(JsHandle(r)),
                    },
                    _ => Value::Js(JsHandle(r)),
                }
            }
            JsValue::Map(fields) => {
                // Only made on the Rust side; keep it as a JS object.
                match scope
                    .to_value(&JsValue::Map(fields))
                    .and_then(|v| scope.from_value(&v))
                {
                    Ok(JsValue::Handle(r)) => Value::Js(JsHandle(r)),
                    _ => Value::Undefined,
                }
            }
        }
    }

    /// A JS value as data ([`TypeTag::Data`]): a plain object is copied
    /// into a [`Value::Map`] and an array into a [`Value::List`], all the
    /// way down. A function, and what lies deeper than [`DATA_DEPTH`] (a
    /// cycle), stays the script's own.
    fn js_to_data(&self, scope: &Scope<'_>, v: JsValue, depth: usize) -> Value {
        let deeper = |v| self.js_to_data(scope, v, depth + 1);
        match v {
            JsValue::Handle(r) if depth < DATA_DEPTH && !scope.is_function(&r) => {
                if let Some(list) = self.face_list(&r) {
                    return list;
                }
                if let Some(o) = scope.wrapped(&r) {
                    return Value::Object(u64_to_obj(o));
                }
                if r.is_array() {
                    let items = scope.array_items(&r).unwrap_or_default();
                    Value::list(items.into_iter().map(deeper).collect())
                } else {
                    let fields = scope.entries(&r).unwrap_or_default();
                    Value::map(fields.into_iter().map(|(k, v)| (k, deeper(v))))
                }
            }
            JsValue::Array(items) => Value::list(items.into_iter().map(deeper).collect()),
            JsValue::Map(fields) => Value::map(fields.into_iter().map(|(k, v)| (k, deeper(v)))),
            v => self.js_to_value(scope, v, &TypeTag::Var),
        }
    }

    /// What [`Scope::copy_of`] read of a script's value, for a method that
    /// takes it by copy ([`TypeTag::Copied`]).
    pub(crate) fn copied_to_value(&self, scope: &Scope<'_>, v: JsValue) -> Value {
        match v {
            JsValue::Number(n) => crate::types::number_value(n),
            JsValue::Double(n) => Value::Real(n),
            JsValue::Bool(b) => Value::Bool(b),
            JsValue::String(s) => Value::String(s.into()),
            JsValue::Map(fields) => Value::map(
                fields
                    .into_iter()
                    .map(|(k, v)| (k, self.copied_to_value(scope, v))),
            ),
            JsValue::Array(items) => Value::list(
                items
                    .into_iter()
                    .map(|i| self.copied_to_value(scope, i))
                    .collect(),
            ),
            v => self.js_to_value(scope, v, &TypeTag::Var),
        }
    }

    /// `v` as a method that takes it by copy ([`TypeTag::Copied`]) is
    /// given it, when it comes from somewhere other than a script's call.
    pub(crate) fn copy_of(&self, v: &Value) -> Value {
        if !holds_js(v) {
            return v.clone();
        }
        let js = self.to_js(v);
        self.run_js("copy", |s| {
            let read = s.copy_of(&s.to_value(&js)?)?;
            Ok(self.copied_to_value(s, read))
        })
        .unwrap_or_else(|| v.clone())
    }

    /// A copy of `v` as data: a script's plain objects become
    /// [`Value::Map`]s and its arrays [`Value::List`]s, all the way down,
    /// as an argument or property of a data type ([`TypeTag::Data`]:
    /// `Vec<T>`, `HashMap<String, T>`, `serde_json::Value`) receives them.
    /// For a `var` a Rust method was handed, which holds the script's own
    /// object.
    pub fn deep_copy(&self, v: &Value) -> Value {
        if !holds_js(v) {
            return v.clone();
        }
        match v {
            Value::Js(_) => {}
            Value::List(items) => {
                return Value::list(items.iter().map(|i| self.deep_copy(i)).collect());
            }
            Value::Map(fields) => {
                return Value::map(fields.iter().map(|(k, v)| (k.clone(), self.deep_copy(v))));
            }
            _ => return v.clone(),
        }
        let js = self.to_js(v);
        self.run_js("deep copy", |s| Ok(self.js_to_data(s, js, 0)))
            .unwrap_or_else(|| v.clone())
    }

    /// [`Engine::deep_copy`] for a check that compares what two runs of
    /// one expression gave, once both have had their effects: taken
    /// without running any script ([`Scope::snapshot`]) and without
    /// reporting anything, so the comparing can neither change state nor
    /// end the run with a fault of its own. None when `v` holds what
    /// cannot be read that way (an accessor, a proxy, a cycle, a value too
    /// big to compare): the check cannot tell, rather than tells wrong.
    pub(crate) fn check_copy(&self, v: &Value) -> Option<Value> {
        if !holds_js(v) {
            return Some(v.clone());
        }
        match v {
            Value::Js(h) => {
                if let Some(list) = self.face_list(&h.0) {
                    return Some(list);
                }
            }
            Value::List(items) => {
                return items
                    .iter()
                    .map(|i| self.check_copy(i))
                    .collect::<Option<Vec<_>>>()
                    .map(Value::list);
            }
            Value::Map(fields) => {
                return fields
                    .iter()
                    .map(|(k, v)| Some((k.clone(), self.check_copy(v)?)))
                    .collect::<Option<Vec<_>>>()
                    .map(Value::map);
            }
            _ => return Some(v.clone()),
        }
        let js = self.to_js(v);
        let host = self.js().ok()?;
        let (read, _) = self.enter_js(&host, "check copy", String::new, |s| {
            Ok(s.snapshot(&js).map(|read| self.copied_to_value(s, read)))
        });
        read.ok().flatten()
    }

    /// [`Engine::js_to_value`] for a value going where a script's array is
    /// kept as that array: a `var` property, an argument or the result of
    /// a function declared in QML (script_arrays.rs). A `var` of a native
    /// type is given a list of it when it is stored
    /// ([`Engine::for_slot`]).
    pub(crate) fn js_to_value_kept(&self, scope: &Scope<'_>, v: JsValue, ty: &TypeTag) -> Value {
        match v {
            JsValue::Handle(r)
                if matches!(ty, TypeTag::Var) && (r.is_array() || self.is_face(&r)) =>
            {
                Value::Js(JsHandle(r))
            }
            v => self.js_to_value_held(scope, v, ty),
        }
    }

    /// [`Engine::js_to_value`] for a value going to a `var`, where a list
    /// of objects a property holds stays that list (list_faces.rs).
    pub(crate) fn js_to_value_held(&self, scope: &Scope<'_>, v: JsValue, ty: &TypeTag) -> Value {
        let held = match &v {
            _ if !matches!(ty, TypeTag::Var) => None,
            JsValue::LiveList { obj, prop } => {
                self.held_list_value(u64_to_obj(*obj), PropIndex(*prop))
            }
            JsValue::Handle(r) => self.held_face(r),
            _ => None,
        };
        held.unwrap_or_else(|| self.js_to_value(scope, v, ty))
    }

    /// How many writes scripts made went straight to the property's node,
    /// with no look for an alias, a setter, a model row or a Behavior.
    #[doc(hidden)]
    pub fn plain_script_writes(&self) -> u64 {
        self.inner
            .js
            .borrow()
            .as_ref()
            .map_or(0, |js| js.plain_writes.get())
    }

    /// How many reads scripts made of an object or a field kept on the
    /// object went the quick way, with no look for an alias, a group or a
    /// list.
    #[doc(hidden)]
    pub fn quick_script_reads(&self) -> u64 {
        self.inner
            .js
            .borrow()
            .as_ref()
            .map_or(0, |js| js.quick_reads.get())
    }

    /// Tells the prelude's `Date` whether the wall clock is pinned.
    pub(crate) fn tell_scripts_wall_clock(&self, js: &JsState) {
        let pinned = self.inner.timers.borrow().wall.is_some();
        let src = if pinned {
            "__ljos_wallClock.pinned = true"
        } else {
            "__ljos_wallClock.pinned = false"
        };
        if let Err(e) = js.host.eval_script("wall clock", src) {
            self.log(LogLevel::Warning, "js", format!("wall clock: {e}"));
        }
    }

    fn install_globals(&self, js: &JsState) -> Result<(), EngineError> {
        let weak = Rc::downgrade(&self.inner);
        let w = weak.clone();
        let log: HostFn = Rc::new(move |scope, args| {
            let Some(inner) = w.upgrade() else {
                return Ok(JsValue::Undefined);
            };
            let engine = Engine::from_inner(inner);
            let level = match args.first().and_then(JsValue::as_number) {
                Some(n) if n >= 3.0 => LogLevel::Critical,
                Some(n) if n >= 2.0 => LogLevel::Warning,
                Some(n) if n >= 1.0 => LogLevel::Info,
                _ => LogLevel::Debug,
            };
            let text = args.get(1).map(|a| scope.display(a)).unwrap_or_default();
            engine.log(level, "qml", text);
            Ok(JsValue::Undefined)
        });
        let w = weak.clone();
        let call_later: HostFn = Rc::new(move |scope, args| {
            let Some(inner) = w.upgrade() else {
                return Ok(JsValue::Undefined);
            };
            let engine = Engine::from_inner(inner);
            let Some(JsValue::Handle(f)) = args.first() else {
                return Err(HostError::msg("Qt.callLater: expected a function"));
            };
            if !scope.is_function(f) {
                return Err(HostError::msg("Qt.callLater: expected a function"));
            }
            let rest = match args.get(1) {
                Some(JsValue::Array(a)) => a.clone(),
                _ => Vec::new(),
            };
            engine.call_later(scope, f.clone(), rest);
            Ok(JsValue::Undefined)
        });
        let w = weak.clone();
        let quit: HostFn = Rc::new(move |_scope, args| {
            if let Some(inner) = w.upgrade() {
                let code = args.first().and_then(JsValue::as_number);
                Engine::from_inner(inner).request_exit(code.unwrap_or(0.0) as i32);
            }
            Ok(JsValue::Undefined)
        });
        let text_of = |args: &[JsValue], f: fn(&str) -> String| -> Result<JsValue, HostError> {
            Ok(JsValue::String(match args.first() {
                Some(JsValue::String(s)) => f(s),
                _ => String::new(),
            }))
        };
        let url_of: HostFn = Rc::new(move |_scope, args| {
            text_of(args, |s| {
                crate::url_text::url_text(s)
                    .map(|t| t.into_owned())
                    .unwrap_or_default()
            })
        });
        let md5: HostFn =
            Rc::new(move |_scope, args| text_of(args, |s| crate::md5::hex(s.as_bytes())));
        // The prelude has already brought the channels to sixteen bits.
        let color: HostFn = Rc::new(|_scope, args| {
            let ch = |i: usize| match args.get(i) {
                Some(JsValue::Number(n) | JsValue::Double(n)) => n.clamp(0.0, 65535.0) as u16,
                _ => 0,
            };
            let channels = [ch(0), ch(1), ch(2), ch(3)];
            Ok(match args.get(4) {
                Some(JsValue::Bool(false)) => JsValue::InvalidColor(channels),
                _ => JsValue::Color(channels),
            })
        });
        // A colour by its name or `#rrggbb`; `null` for what is not one.
        let color_of: HostFn = Rc::new(|_scope, args| {
            Ok(match args.first() {
                Some(JsValue::String(s)) => Color::parse(s).map_or(JsValue::Null, color_to_js),
                _ => JsValue::Null,
            })
        });
        let w = weak;
        // What a type attached to an object, made on first use; `undefined`
        // for what is not an object of the engine's or a type that attaches.
        let attached: HostFn = Rc::new(move |scope, args| {
            let (Some(inner), [o, JsValue::String(module), JsValue::String(name)]) =
                (w.upgrade(), args)
            else {
                return Ok(JsValue::Undefined);
            };
            // A group is none of a type that attaches.
            let o = match o {
                JsValue::Object(o) => Some(*o),
                JsValue::Handle(r) => scope.wrapped(r),
                _ => None,
            };
            let Some(o) = o else {
                return Ok(JsValue::Undefined);
            };
            let engine = Engine::from_inner(inner);
            Ok(engine
                .attached_by_name(u64_to_obj(o), module, name)
                .map_or(JsValue::Undefined, |a| engine.to_js(&Value::Object(a))))
        });
        let w = Rc::downgrade(&self.inner);
        // The object the name of a singleton is, made on the first call:
        // the script is given a number that stands for the type.
        let single: HostFn = Rc::new(move |_scope, args| {
            Ok(match (w.upgrade(), args.first()) {
                (Some(inner), Some(JsValue::Number(n))) => {
                    Engine::from_inner(inner).singleton_js(*n as usize)
                }
                (_, Some(other)) => other.clone(),
                _ => JsValue::Undefined,
            })
        });
        // The pinned wall clock, or `undefined` for the system's.
        let w = Rc::downgrade(&self.inner);
        let wall_now: HostFn = Rc::new(move |_scope, _args| {
            Ok(w.upgrade()
                .and_then(|inner| Engine::from_inner(inner).wall_clock_ms())
                .map_or(JsValue::Undefined, JsValue::Number))
        });
        // A type of a module a script imports under a name
        // (`.import QtQuick as QQ`): a singleton's object
        // (`Sql.LocalStorage`), else its enums, or nothing.
        let w = Rc::downgrade(&self.inner);
        let type_of: HostFn = Rc::new(move |scope, args| {
            let (Some(inner), [JsValue::String(module), JsValue::String(name)]) =
                (w.upgrade(), args)
            else {
                return Ok(JsValue::Undefined);
            };
            let engine = Engine::from_inner(inner);
            if let Some(o) = engine.singleton_by_name(module, name) {
                return Ok(engine.to_js(&Value::Object(o)));
            }
            // A script that names a module of Ljós's own has chosen its
            // API, and with it the homes of what was Qt's (`UI.Locale.named`);
            // `.import QtQuick as QQ` has Qt's faces.
            let ljos = module.starts_with("Ljos.");
            // `QtQuick` sees `QtQml`.
            match engine
                .lookup_type(module, name)
                .or_else(|| engine.lookup_type("QtQml", name))
            {
                Some(m) => Ok(engine.type_face(scope, &m, None, ljos)),
                // A type the module had until its file failed to load is
                // an error with why, not a name the module never had.
                None => match engine.type_not_loaded(module, name) {
                    Some(e) => Err(HostError::msg(e.to_string())),
                    None => Ok(JsValue::Undefined),
                },
            }
        });
        // `value instanceof Type`, asked by what stands for the type
        // (incubator/types.rs).
        let w = Rc::downgrade(&self.inner);
        let instance_of: HostFn = Rc::new(move |scope, args| {
            let (Some(inner), [value, JsValue::Number(index)]) = (w.upgrade(), args) else {
                return Ok(JsValue::Bool(false));
            };
            Ok(JsValue::Bool(scope.object_of(value).is_some_and(|o| {
                Engine::from_inner(inner).instance_of(u64_to_obj(o), *index as usize)
            })))
        });
        // The types behind the name of an import (incubator/named.rs).
        let w = Rc::downgrade(&self.inner);
        let type_in: HostFn = Rc::new(move |scope, args| {
            let (
                Some(inner),
                [
                    JsValue::Number(table),
                    JsValue::Number(reader),
                    JsValue::String(name),
                ],
            ) = (w.upgrade(), args)
            else {
                return Ok(JsValue::Undefined);
            };
            Ok(Engine::from_inner(inner).named_type_js(scope, *table as u32, *reader as u32, name))
        });
        let w = Rc::downgrade(&self.inner);
        let has_type_in: HostFn = Rc::new(move |scope, args| {
            let (Some(inner), [JsValue::Number(table), JsValue::String(name)]) =
                (w.upgrade(), args)
            else {
                return Ok(JsValue::Bool(false));
            };
            Ok(JsValue::Bool(Engine::from_inner(inner).has_type_in(
                scope,
                *table as u32,
                name,
            )))
        });
        // `object.name.member = value` (value_faces.rs), where the object
        // has the members of `name` bound one by one.
        let w = Rc::downgrade(&self.inner);
        let give_member: HostFn = Rc::new(move |scope, args| {
            let (
                Some(inner),
                [
                    object,
                    property,
                    JsValue::String(member),
                    value,
                    JsValue::Bool(nested),
                ],
            ) = (w.upgrade(), args)
            else {
                return Ok(JsValue::Bool(false));
            };
            let engine = Engine::from_inner(inner);
            let Some(at) = engine.script_place(scope, object, property) else {
                return Ok(JsValue::Bool(false));
            };
            engine
                .give_script_member(scope, at, member, value, *nested)
                .map(JsValue::Bool)
                .map_err(host_err)
        });
        // The file and line of the first frame of a stack that is a place
        // in a file, as `[url, line]`: where an error was made.
        let table = js.lines.clone();
        let error_place: HostFn = Rc::new(move |_scope, args| {
            let Some(JsValue::String(stack)) = args.first() else {
                return Ok(JsValue::Null);
            };
            let lines = table.borrow();
            let place = stack.lines().find_map(|frame| {
                let (module, line) = crate::introspect::frame_place(frame.trim())?;
                lines.map(module, line)
            });
            Ok(match place {
                Some((url, line)) => {
                    JsValue::Array(vec![JsValue::String(url), JsValue::Number(f64::from(line))])
                }
                None => JsValue::Null,
            })
        });
        js.host
            .set_global_function("__ljos_errorPlace", error_place)
            .map_err(EngineError::js)?;
        js.host
            .eval_script("error-place", ERROR_PLACE)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_type", type_of)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_instanceOf", instance_of)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_giveMember", give_member)
            .map_err(EngineError::js)?;
        js.host
            .eval_script("types", crate::incubator::types::TYPE_FACES)
            .map_err(EngineError::js)?;
        js.host
            .eval_script("modules", MODULES)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_typeIn", type_in)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_hasTypeIn", has_type_in)
            .map_err(EngineError::js)?;
        js.host
            .eval_script("named-types", crate::incubator::named::NAMED_TYPES)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_wallNow", wall_now)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_attached", attached)
            .map_err(EngineError::js)?;
        js.host
            .set_object_test("__ljos_isObject")
            .map_err(EngineError::js)?;
        js.host
            .set_property_test("__ljos_propertyOf")
            .map_err(EngineError::js)?;
        js.host
            .set_signal_reader("__ljos_signalOf")
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_single", single)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_color", color)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_colorOf", color_of)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_log", log)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_callLater", call_later)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_quit", quit)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_urlText", url_of)
            .map_err(EngineError::js)?;
        js.host
            .set_global_function("__ljos_md5", md5)
            .map_err(EngineError::js)?;
        let w = Rc::downgrade(&self.inner);
        // Whether the property a value was read from refuses a function, and
        // each member of the value with it (value_faces.rs).
        let refuses_function: HostFn = Rc::new(move |scope, args| {
            let (Some(inner), [object, property]) = (w.upgrade(), args) else {
                return Ok(JsValue::Bool(false));
            };
            let engine = Engine::from_inner(inner);
            let refuses = engine
                .script_place(scope, object, property)
                .and_then(|(o, p)| engine.takes_no_function(o, p));
            Ok(JsValue::Bool(refuses.is_some()))
        });
        js.host
            .set_global_function("__ljos_refusesFunction", refuses_function)
            .map_err(EngineError::js)?;
        // The value types first: the prelude puts their makers on `Qt`.
        value_faces::define(&js.host).map_err(EngineError::js)?;
        self.install_custom_values(js)?;
        // `Qt` with its enums' keys, which the scripts below add the rest to.
        // The enums by name and the older tables have some keys in common,
        // with the same numbers.
        let enums = crate::qt_enums::QT_ENUMS
            .iter()
            .flat_map(|e| e.keys)
            .chain(QT_ENUM_KEYS)
            .chain(crate::qt_keys::QT_KEY_ENUMS);
        js.host
            .set_namespace("Qt", enums.copied(), "__ljos_unlisted", "__ljos_overQt")
            .map_err(EngineError::js)?;
        js.host
            .eval_script("prelude", PRELUDE)
            .map_err(EngineError::js)?;
        self.tell_scripts_wall_clock(js);
        js.host
            .eval_script("colors", value_faces::COLORS)
            .map_err(EngineError::js)?;
        js.host
            .eval_script("value-casts", crate::value_casts::TYPES)
            .map_err(EngineError::js)?;
        // `qsTr` and its family, `String.prototype.arg`, `Qt.uiLanguage`,
        // `Qt.locale()`: see i18n.rs.
        self.install_i18n_globals(js)?;
        // `Qt.objectName` and its signals: see qt_global.rs.
        self.install_qt_object(&js.host)?;
        // `Clock.now` and `Instant`: see clock_global.rs.
        self.install_clock_globals(js)?;
        // `Qt.createComponent`, `Qt.createQmlObject`, `Qt.resolvedUrl`:
        // see incubator/dynamic.rs.
        self.install_dynamic_globals(js)?;
        // What a script that is not a library reads its importer's names
        // through: see incubator/scripts.rs.
        self.install_script_scope(js)?;
        // What stands for a `list<T>` property: see list_faces.rs.
        self.install_list_globals(js)?;
        // The `URL` and `URLSearchParams` globals: see url_global.rs.
        crate::url_global::install(js)?;
        Ok(())
    }
}

/// `__ljos_module(module)`: the types of a module a script imports under a
/// name, its value types too.
const MODULES: &str = r#"
globalThis.__ljos_module = (module) => {
  const type = (name) => (typeof name === "string"
    ? __ljos_valueTypeIn(module, name) ?? __ljos_type(module, name) : undefined);
  return new Proxy(Object.freeze({}), {
    get: (none, name) => type(name) ?? none[name],
    has: (none, name) => type(name) !== undefined || name in none,
  });
};
"#;

/// Starts compiling the scripts [`Engine::install_globals`] runs, once per
/// process: every script host then reads them instead of parsing them,
/// which was most of what starting one cost.
pub(crate) fn compile_globals_ahead() {
    ljos_js::compile_ahead(|| {
        [
            ("error-place", ERROR_PLACE),
            ("types", crate::incubator::types::TYPE_FACES),
            ("modules", MODULES),
            ("named-types", crate::incubator::named::NAMED_TYPES),
            ("value-types", value_faces::FACES),
            ("prelude", PRELUDE),
            ("colors", value_faces::COLORS),
            ("value-casts", crate::value_casts::TYPES),
            ("i18n", crate::i18n::PRELUDE),
            ("qt-object", crate::qt_global::PRELUDE),
            ("dynamic", crate::incubator::dynamic::PRELUDE),
            ("lists", crate::list_faces::LISTS),
            ("url", crate::url_global::PRELUDE),
        ]
        .into_iter()
        .map(|(name, source)| (name.to_owned(), source.to_owned()))
        .collect()
    });
}

/// The globals every QML file sees, written in JS because they are mostly
/// string work and the host calls are few.
const PRELUDE: &str = r##"
(function () {
  "use strict";
  const g = globalThis;
  const hostLog = g.__ljos_log;
  // An array prints in brackets, as Qt's console prints one; one that
  // holds itself says so where it does.
  const show = (a, seen) => {
    if (typeof a === "string") return a;
    if (Array.isArray(a)) {
      seen = seen || [];
      if (seen.includes(a)) return "[Circular]";
      seen.push(a);
      const inner = a.map((v) => show(v, seen)).join(",");
      seen.pop();
      return "[" + inner + "]";
    }
    try { return String(a); } catch (e) { return "[object]"; }
  };
  const text = (args) => Array.prototype.map.call(args, (a) => show(a)).join(" ");
  const console = {
    log() { hostLog(0, text(arguments)); },
    debug() { hostLog(0, text(arguments)); },
    info() { hostLog(1, text(arguments)); },
    warn() { hostLog(2, text(arguments)); },
    error() { hostLog(3, text(arguments)); },
    assert(cond) {
      if (!cond) hostLog(3, "Assertion failed: " + text(Array.prototype.slice.call(arguments, 1)));
    },
    trace() { hostLog(0, text(arguments)); },
  };
  Object.defineProperty(g, "console", { value: console, writable: true, configurable: true });
  Object.defineProperty(g, "print", { value: console.log, writable: true, configurable: true });
  // Qt's `gc()` asks for a collection; the engine collects when it must,
  // and a script only needs the name to exist.
  Object.defineProperty(g, "gc", { value() {}, writable: true, configurable: true });

  // `new Date()`, `Date()` and `Date.now()` read the host's wall clock
  // when it is pinned; everything else about Date is the engine's own.
  // A plain function in front of the engine's Date shares its prototype,
  // so `instanceof Date` and the methods hold. A Proxy did that too, but
  // a trap per `new Date` and per `Date.now` read cost a clock's tick
  // more than the rest of it.
  // Whether the clock is pinned: the engine sets it. Unpinned, the global
  // `Date` is the engine's own, so a Date of the machine's time goes
  // through no function in front of it; pinning puts the one below in
  // its place, unless a script has put its own there.
  const hostNow = g.__ljos_wallNow;
  const RealDate = g.Date;
  let pinned = false;
  const wall = {
    get pinned() { return pinned; },
    set pinned(on) {
      pinned = !!on;
      const [from, to] = pinned ? [RealDate, Date] : [Date, RealDate];
      if (g.Date === from) g.Date = to;
      Object.defineProperty(RealDate.prototype, "constructor", {
        value: to, writable: true, configurable: true,
      });
    },
  };
  Object.defineProperty(g, "__ljos_wallClock", { value: wall });
  // A script may keep the wrapper after the clock is unpinned again.
  const wallNow = () => (pinned ? hostNow() : undefined);
  const Date = function Date(year, month) {
    if (new.target === undefined) {
      const ms = wallNow();
      return ms === undefined ? RealDate() : new RealDate(ms).toString();
    }
    if (new.target !== Date) {
      const ms = arguments.length === 0 ? wallNow() : undefined;
      return Reflect.construct(RealDate, ms === undefined ? arguments : [ms], new.target);
    }
    switch (arguments.length) {
      case 0: {
        if (!pinned) return new RealDate();
        const ms = hostNow();
        return ms === undefined ? new RealDate() : new RealDate(ms);
      }
      case 1: return new RealDate(year);
      case 2: return new RealDate(year, month);
      default: return Reflect.construct(RealDate, arguments, Date);
    }
  };
  // Qt's Date reads only the forms below, and writes a date as
  // "Mon Feb 5 03:04:05 2024 GMT+0100": the day unpadded, the year last.
  const method = (o, name, f) =>
    Object.defineProperty(o, name, { value: f, writable: true, configurable: true });
  const qtParse = (() => {
    const MON = { jan: 0, feb: 1, mar: 2, apr: 3, may: 4, jun: 5, jul: 6, aug: 7, sep: 8, oct: 9, nov: 10, dec: 11 };
    const MONTH = "(Jan(?:uary)?|Feb(?:ruary)?|Mar(?:ch)?|Apr(?:il)?|May|June?|July?|Aug(?:ust)?|Sep(?:tember)?|Oct(?:ober)?|Nov(?:ember)?|Dec(?:ember)?)";
    const SHORT = "(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)";
    const re = (src, flags) => new RegExp("^" + src + "$", flags);
    // ISO 8601 as ECMAScript reads it, with what Qt adds: `t`, a space
    // before a time after a whole date, a comma before the fraction, an
    // hour alone, and a zone of `+H`, `+HH`, `+HHmm` or `+HH:m(m)`. A
    // date alone is UTC and a time without a zone local; a day or month
    // too large for the month rolls over.
    const ISO = /^(\d{4}|[+-]\d{6})(?:-(\d\d)(?:-(\d\d))?)?(?:(?:[Tt]|(?<=-\d\d-\d\d) )(\d\d)(?::(\d\d)(?::(\d\d)(?:[.,](\d+))?)?)?([Zz]|[+-]\d\d?(?::?\d\d?)?)?)?$/;
    // 2024/01/02 and 2024.01.02, with an optional time: a real date only.
    const YMD = /^(\d{4})([/.])(\d\d)\2(\d\d)(?:[T ](\d\d)(?::(\d\d)(?::(\d\d)(?:\.(\d+))?)?)?(Z|[+-]\d\d:?\d\d)?)?$/;
    const MDY = /^(\d\d?)\/(\d\d?)\/(-?\d{4})$/;
    const TIME = "(?: (\\d\\d):(\\d\\d)(?::(\\d\\d))?)?";
    const MDAY = re(MONTH + " (\\d\\d?),? (-?\\d{4})" + TIME, "i");
    const DMON = re("(\\d\\d?) " + MONTH + ",? (-?\\d{4})" + TIME, "i");
    // What Date's own toString wrote before Qt 6: weekday, month, day, year, time.
    const JS = re("[A-Za-z]+ " + SHORT + " (\\d\\d?) (-?\\d{4}) (\\d\\d):(\\d\\d)(?::(\\d\\d)(?:\\.(\\d+))?)?(?: (?:GMT|UTC)?([+-]\\d\\d:?\\d\\d)?)?");
    // Qt's text date: weekday, month, day, time, year.
    const TEXT = re("\\s*[A-Za-z]+\\s+" + SHORT + "\\s+(\\d\\d?)\\s+(\\d\\d):(\\d\\d)(?::(\\d\\d)(?:\\.(\\d+))?)?\\s+(-?\\d+)(?:\\s+(?:GMT|UTC)?([+-]\\d\\d?(?::?\\d\\d)?)?)?\\s*");
    // RFC 2822; without the weekday, with a zone of digits or none.
    const RFC = re("(?:[A-Za-z]{3}, )?(\\d\\d?) " + SHORT + " (\\d{4}) (\\d\\d?):(\\d\\d):(\\d\\d)(?: (GMT|UTC|Z|EST|MST|HST|[+-]\\d\\d:?\\d\\d))?", "i");
    const ms = (f) => (f ? Number((f + "00").slice(0, 3)) : 0);
    const num = (v) => (v === undefined ? 0 : Number(v));
    // Minutes east of UTC; undefined for local time.
    const zone = (z) => {
      if (z === undefined) return undefined;
      if (/^(?:GMT|UTC|Z)$/i.test(z)) return 0;
      // Zones Qt knows by these names that keep one offset all year.
      const fixed = { EST: -300, MST: -420, HST: -600 }[z];
      if (fixed !== undefined) return fixed;
      if (!/^[+-]/.test(z)) return NaN;
      const m = /^([+-])(\d\d?)(?::?(\d\d?))?$/.exec(z);
      const h = Number(m[2]);
      return h > 23 ? NaN : (m[1] === "-" ? -1 : 1) * (h * 60 + num(m[3]));
    };
    // The time of `y-m-d h:mi:s.f` in `east` (local when undefined).
    // `exact` is NaN for a field out of its range, a day the month does
    // not have among them, and with `day24` 24:00 is the next midnight.
    const at = (y, m, d, h, mi, s, f, east, exact, day24) => {
      if (Number.isNaN(east)) return NaN;
      if (exact) {
        if (m < 0 || m > 11 || h > 24 || (h === 24 && (!day24 || mi || s || f)) || mi > 59 || s > 59) return NaN;
        const day = new RealDate(0);
        day.setUTCFullYear(y, m, d);
        if (day.getUTCDate() !== d) return NaN;
      }
      let t;
      if (east === undefined) {
        const date = new RealDate(2000, 0, 1);
        date.setFullYear(y, m, d);
        date.setHours(h, mi, s, f);
        t = getTime.call(date);
      } else {
        const date = new RealDate(0);
        date.setUTCFullYear(y, m, d);
        date.setUTCHours(h, mi, s, f);
        t = getTime.call(date) - east * 60000;
      }
      return Math.abs(t) > 8.64e15 ? NaN : t;
    };
    const month = (name) => MON[name.slice(0, 3).toLowerCase()];
    // Written out, a year before 1 is -1, as Qt writes it.
    const written = (y) => (y < 0 ? y + 1 : y);
    return function parse(text) {
      const t = String(text);
      let m = ISO.exec(t);
      if (m) {
        if (m[1] === "-000000") return NaN;
        const [mo, d, h, mi, s] = [m[2] ?? "01", m[3] ?? "01", m[4], m[5], m[6]].map(num);
        if (mo > 12 || d > 31 || h > 24 || mi > 59 || s > 60) return NaN;
        if (s === 60 && m[7] && Number(m[7]) > 0) return NaN;
        // An hour alone after a space is read by Qt as the day.
        if (m[4] !== undefined && m[5] === undefined && m[8] === undefined && !/[Tt]/.test(t))
          return at(Number(m[1]), mo - 1, h, 0, 0, 0, 0, 0, false);
        const local = m[4] !== undefined && m[8] === undefined;
        return at(Number(m[1]), mo - 1, d, h, mi, s, ms(m[7]), local ? undefined : zone(m[8] ?? "Z"), false);
      }
      if ((m = YMD.exec(t)))
        return at(Number(m[1]), m[3] - 1, num(m[4]), num(m[5]), num(m[6]), num(m[7]), ms(m[8]), zone(m[9]), true, true);
      if ((m = MDY.exec(t))) return at(written(Number(m[3])), m[1] - 1, Number(m[2]), 0, 0, 0, 0, 0, true);
      if ((m = RFC.exec(t)) && (/^[A-Za-z]/.test(t) || !m[7] || /^[+-]/.test(m[7])) && !/[a-z]/.test(m[7] ?? ""))
        return at(Number(m[3]), month(m[2]), Number(m[1]), num(m[4]), num(m[5]), num(m[6]), 0, zone(m[7] ?? "Z"), true);
      if ((m = MDAY.exec(t)) || (m = DMON.exec(t))) {
        const [mo, d] = /^\d/.test(m[1]) ? [m[2], m[1]] : [m[1], m[2]];
        const local = m[4] !== undefined;
        return at(written(Number(m[3])), month(mo), Number(d), num(m[4]), num(m[5]), num(m[6]), 0, local ? undefined : 0, true);
      }
      if ((m = JS.exec(t)))
        return at(written(Number(m[3])), month(m[1]), Number(m[2]), num(m[4]), num(m[5]), num(m[6]), ms(m[7]), / (?:GMT|UTC)/.test(t) && !m[8] ? 0 : zone(m[8]), true);
      if ((m = TEXT.exec(t)))
        return at(written(Number(m[7])), month(m[1]), Number(m[2]), num(m[3]), num(m[4]), num(m[5]), ms(m[6]), /\s(?:GMT|UTC)\s*$/.test(t) ? 0 : zone(m[8]), true);
      return NaN;
    };
  })();
  method(RealDate, "parse", qtParse);
  const dp = RealDate.prototype;
  const getTime = dp.getTime;
  const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
  const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  const p2 = (n) => (n < 10 ? "0" : "") + n;
  // Qt has no year 0: the year before 1 is -1.
  const yearText = (y) => (y > 0 ? String(y).padStart(4, "0") : "-" + String(1 - y).padStart(3, "0"));
  const fields = (d, utc) => {
    const ms = getTime.call(d);
    if (Number.isNaN(ms)) return null;
    return utc
      ? [d.getUTCDay(), d.getUTCMonth(), d.getUTCDate(), d.getUTCHours(), d.getUTCMinutes(),
        d.getUTCSeconds(), d.getUTCFullYear()]
      : [d.getDay(), d.getMonth(), d.getDate(), d.getHours(), d.getMinutes(), d.getSeconds(),
        d.getFullYear()];
  };
  const day = (f) => DAYS[f[0]] + " " + MONTHS[f[1]] + " " + f[2];
  const time = (f) => p2(f[3]) + ":" + p2(f[4]) + ":" + p2(f[5]);
  const toUTCString = function toUTCString() {
    const f = fields(this, true);
    return f ? day(f) + " " + time(f) + " " + yearText(f[6]) + " GMT" : "Invalid Date";
  };
  method(dp, "toUTCString", toUTCString);
  method(dp, "toGMTString", toUTCString);
  method(dp, "toString", function toString() {
    const f = fields(this, false);
    if (!f) return "Invalid Date";
    const east = -this.getTimezoneOffset();
    const a = Math.abs(east);
    const zone = east === 0 ? "" : (east < 0 ? "-" : "+") + p2(Math.floor(a / 60)) + p2(a % 60);
    return day(f) + " " + time(f) + " " + yearText(f[6]) + " GMT" + zone;
  });
  method(dp, "toDateString", function toDateString() {
    const f = fields(this, false);
    return f ? day(f) + " " + yearText(f[6]) : "";
  });
  method(dp, "toTimeString", function toTimeString() {
    const f = fields(this, false);
    return f ? time(f) : "";
  });
  for (const key of Reflect.ownKeys(RealDate)) {
    if (key !== "prototype" && key !== "name" && key !== "length")
      Object.defineProperty(Date, key, Object.getOwnPropertyDescriptor(RealDate, key));
  }
  Object.defineProperty(Date, "length", { value: 7, configurable: true });
  Object.defineProperty(Date, "prototype", { value: RealDate.prototype });
  const realNow = RealDate.now;
  Object.defineProperty(Date, "now", {
    value: function now() {
      const ms = wallNow();
      return ms === undefined ? realNow() : Math.floor(ms);
    },
    writable: true, configurable: true,
  });

  // A grouped property (`rect.border`): accessors over the flat
  // `border.width` names. A script compares it and has it for a key, so
  // an object has one for each group, made when a script first reads it.
  // The object's wrapper keeps them: a WeakMap from the wrapper would not
  // let go of one whose group leads back to it, and this ring the
  // collector sees. In a private field, which no listing of the object's
  // own keys has; the base class gives the wrapper itself to be given it.
  class Groups extends (function (obj) { return obj; }) {
    #kept = new Map();
    static kept(obj, name) { return #kept in obj ? obj.#kept.get(name) : undefined; }
    static keep(obj, name, group) {
      if (!(#kept in obj)) {
        // A sealed object takes no field: its group is made at each read.
        if (!Object.isExtensible(obj)) return;
        new Groups(obj);
      }
      obj.#kept.set(name, group);
    }
  }
  const groupStays = function destroy() {
    throw new Error("Invalid attempt to destroy() an indestructible object");
  };
  // The script objects that stand for an object, for Qt.isQtObject(): the
  // groups that are one of their owner's, and `Qt` itself.
  const objects = new WeakSet();
  Object.defineProperty(g, "__ljos_objects", { value: objects });
  // Asked of the set, as an object of a script's own may have any member.
  g.__ljos_isGroup = (v) => objects.has(v);
  // The groups that are values to Qt, as a button's `icon` is.
  const values = new WeakSet();
  g.__ljos_isValueGroup = (v) => values.has(v);
  g.__ljos_groupKept = Groups.kept;
  // What reads a member of a group's, and what reads a signal, are the
  // same functions for every type's group that has one so named. The object
  // is the one the group read is of.
  const readers = new Map();
  const member = (prefix, leaf) => {
    const path = prefix + leaf;
    let found = readers.get(path);
    if (found === undefined) {
      found = {
        get() { return this.__ljosGroupOf[path]; },
        set(v) { this.__ljosGroupOf[path] = v; },
        enumerable: !leaf.includes("."),
      };
      readers.set(path, found);
    }
    return found;
  };
  const signalOf = g.__ljos_signalOf;
  const signalReaders = new Map();
  const signal = (name, id) => {
    let found = signalReaders.get(id);
    if (found === undefined || found.of !== name) {
      found = {
        of: name,
        get() { return signalOf(this.__ljosGroupOf, id); },
        set() { throw new TypeError("Cannot assign to read-only property \"" + name + "\""); },
        enumerable: true,
      };
      signalReaders.set(id, found);
    }
    return found;
  };
  const hidden = (o, key, value) => Object.defineProperty(o, key, { value });
  // What makes a group of one type's objects, given the object and the
  // address the group prints. `value`: it is no object but a value.
  g.__ljos_groupKind = function (prefix, leaves, signals, name, value) {
    // What is no member of the group's is on objects under it, so that
    // listing the group gives its members and nothing else.
    const kind = {}, own = {};
    // What assigning the group elsewhere copies.
    hidden(kind, "__ljosGroupPrefix", prefix);
    hidden(kind, "toString", function toString() {
      if (value) {
        return name + "(" + Object.keys(this).map((k) => String(this[k])).join(", ") + ")";
      }
      const called = this.objectName;
      return name + "(" + this.__ljosGroupAddress + (called ? ", \"" + called + "\"" : "") + ")";
    });
    if (!value) {
      // Its owner's, so no script's to destroy. A value has no such method.
      hidden(kind, "destroy", groupStays);
      own.objectName = { value: "", writable: true, enumerable: true, configurable: true };
    }
    for (const leaf of leaves) {
      // A group's own group ("disabled.window") lists its members itself.
      if (leaf.includes(".")) Object.defineProperty(kind, leaf, member(prefix, leaf));
      else own[leaf] = member(prefix, leaf);
    }
    for (let i = 0; i < signals.length; i += 2) {
      own[signals[i]] = signal(signals[i], signals[i + 1]);
    }
    const group = prefix.slice(0, -1);
    return function (obj, address) {
      const under = Object.create(kind);
      hidden(under, "__ljosGroupOf", obj);
      if (!value) hidden(under, "__ljosGroupAddress", address);
      const o = Object.create(under, own);
      (value ? values : objects).add(o);
      Groups.keep(obj, group, o);
      return o;
    };
  };

  // `other.Layout`, compiled: what the type attached to an object. For
  // anything else it is the member the script wrote.
  const hostAttached = g.__ljos_attached;
  g.__ljos_att = function (o, module, name) {
    const a = hostAttached(o, module, name);
    return a === undefined ? o[name] : a;
  };
  // `a?.b.Window`, compiled: `a`, and the rest of the chain after the
  // `?.` as `rest`, which is not called when `a` is nothing: the chain is
  // `undefined` then, as `?.` makes it.
  g.__ljos_opt = function (v, rest) {
    return v === undefined || v === null ? undefined : rest(v);
  };
  // `a.f?.().Window`, compiled: as `__ljos_opt`, of the function `get`
  // reads off `t`, called on `t`.
  g.__ljos_optc = function (t, get, rest) {
    const f = get(t);
    return f === undefined || f === null ? undefined : rest((...a) => Reflect.apply(f, t, a));
  };
  // `__ljos_optc` where reading the function waits.
  g.__ljos_optca = async function (t, get, rest) {
    const f = await get(t);
    return f === undefined || f === null ? undefined : rest((...a) => Reflect.apply(f, t, a));
  };

  // A name nothing in sight declares, compiled: what the engine found for
  // it when the function was called. Where it found nothing it gave this
  // object, and reading the name throws; asking for its type does not.
  const nowhere = Object.freeze({});
  g.__ljos_nowhere = nowhere;
  g.__ljos_named = function (v, name) {
    if (v === nowhere) throw new ReferenceError(name + " is not defined");
    return v;
  };
  g.__ljos_known = function (v) { return v === nowhere ? undefined : v; };
  // What a script that assigns to such a name is given to assign through.
  g.__ljos_unheld = function (name) {
    return Object.defineProperty({}, name, {
      get() { throw new ReferenceError(name + " is not defined"); },
      set() { throw new Error("Invalid write to global property \"" + name + "\""); },
    });
  };

  // What a Bound inline component that assigns to a name an id where it is
  // made also has is given: reading gives the id, assigning reaches its own
  // property, as Qt does in one function.
  g.__ljos_made_in = function (target, name, id) {
    return Object.defineProperty({}, name, {
      get() { return id; },
      set(v) { target[name] = v; },
    });
  };

  // Colours come from the host: there is one object per colour, so that two
  // equal colours are also `===`.
  const hostColor = g.__ljos_color;
  const f32 = Math.fround;
  const num = (v) => { v = Number(v); return v !== v ? 0 : v; };
  const unit = (v) => Math.max(0, Math.min(1, num(v)));
  const alpha = (a) => (a === undefined ? 1 : num(a));
  // Qt takes these numbers in single precision and keeps sixteen bits of
  // each, and a hue in hundredths of a degree where a full turn is zero.
  // Rounding the same way first gives the channels it gives.
  const to16 = (v) => Math.round(f32(f32(unit(v)) * 65535));
  const turn = (h) => (Math.round(f32(f32(unit(h)) * 36000)) % 36000) / 36000;
  // A hue of -1, which a grey reads, is no hue: the colour is a grey
  // whatever its saturation. Any other hue below 0 is 0.
  const saturation = (h, s) => (num(h) === -1 ? 0 : to16(s) / 65535);
  const ch = (v) => Math.round(unit(v) * 65535);
  const overloads = (name, n) => {
    if (n > 4) throw new Error("Too many arguments");
    if (n < 3) {
      throw new Error("Unable to determine callable overload.  Candidates are:\n    "
        + name + "(double,double,double)\n    " + name + "(double,double,double,double)");
    }
  };
  function rgba(r, gr, b, a) {
    overloads("rgba", arguments.length);
    return hostColor(to16(r), to16(gr), to16(b), to16(alpha(a)));
  }
  const hue = (p, q, t) => {
    if (t < 0) t += 1;
    if (t > 1) t -= 1;
    if (t < 1 / 6) return p + (q - p) * 6 * t;
    if (t < 1 / 2) return q;
    if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6;
    return p;
  };
  // Qt.hsla in Qt never gives a channel of one sixteen-bit step: where the
  // arithmetic says one, it gives none. Without this a fully saturated
  // colour at half lightness would not be a pure one.
  const hslCh = (v) => { const n = ch(v); return n === 1 ? 0 : n; };
  function hsla(h, s, l, a) {
    overloads("hsla", arguments.length);
    s = saturation(h, s); h = turn(h); l = to16(l) / 65535; a = to16(alpha(a));
    if (s === 0) return hostColor(ch(l), ch(l), ch(l), a);
    const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
    const p = 2 * l - q;
    return hostColor(hslCh(hue(p, q, h + 1 / 3)), hslCh(hue(p, q, h)), hslCh(hue(p, q, h - 1 / 3)), a);
  }
  function hsva(h, s, v, a) {
    overloads("hsva", arguments.length);
    s = saturation(h, s); h = turn(h) * 6; v = to16(v) / 65535; a = to16(alpha(a));
    const i = Math.floor(h);
    const f = h - i;
    const p = ch(v * (1 - s));
    const q = ch(v * (1 - s * f));
    const t = ch(v * (1 - s * (1 - f)));
    v = ch(v);
    switch (i) {
      case 0: return hostColor(v, t, p, a);
      case 1: return hostColor(q, v, p, a);
      case 2: return hostColor(p, v, t, a);
      case 3: return hostColor(p, q, v, a);
      case 4: return hostColor(t, p, v, a);
      default: return hostColor(v, p, q, a);
    }
  }
  // Qt.btoa and Qt.atob take a string, whose UTF-8 they code, or bytes,
  // which they give back as an ArrayBuffer.
  // Qt 6.11: these are three C++ overloads (QString, QByteArray,
  // QVariantList), so a number, a boolean or an object is no bytes, a
  // list is bytes only when each item is one, and a lone surrogate is left
  // out of the UTF-8. Decoding a string skips what is not of the alphabet,
  // `=` included, and drops the bits short of a byte at the end; decoding
  // bytes (a list or an ArrayBuffer) throws unless every byte is of the
  // alphabet and the `=` padding is right (checked on Qt 6.12).
  const b64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  const b64Value = new Map(Array.from(b64, (c, i) => [c, i]));
  const incompatible = () =>
    new TypeError("Passing incompatible arguments to C++ functions from JavaScript is not allowed.");
  const takes = (count, given) => {
    if (given > count) throw new Error("Too many arguments");
    if (given < count) throw new Error("Insufficient arguments");
  };
  const coding = (name, n) => {
    if (n > 1) throw new Error("Too many arguments");
    if (n < 1) {
      throw new Error("Unable to determine callable overload.  Candidates are:\n    "
        + name + "(QVariantList)\n    " + name + "(QByteArray)\n    " + name + "(QString)");
    }
  };
  const utf8 = (s) => {
    const out = [];
    for (let i = 0; i < s.length; i++) {
      let c = s.charCodeAt(i);
      if (c >= 0xd800 && c <= 0xdfff) {
        const low = s.charCodeAt(i + 1);
        if (c > 0xdbff || !(low >= 0xdc00 && low <= 0xdfff)) continue;
        c = 0x10000 + ((c - 0xd800) << 10) + (low - 0xdc00);
        i++;
      }
      if (c < 0x80) out.push(c);
      else if (c < 0x800) out.push(0xc0 | (c >> 6), 0x80 | (c & 63));
      else if (c < 0x10000) out.push(0xe0 | (c >> 12), 0x80 | ((c >> 6) & 63), 0x80 | (c & 63));
      else out.push(0xf0 | (c >> 18), 0x80 | ((c >> 12) & 63), 0x80 | ((c >> 6) & 63), 0x80 | (c & 63));
    }
    return out;
  };
  // What the bytes say as UTF-8, with U+FFFD for each byte that does not
  // start a well-formed sequence.
  const fromUtf8 = (bytes) => {
    let s = "";
    for (let i = 0; i < bytes.length;) {
      const b = bytes[i];
      const n = b < 0x80 ? 0 : b >= 0xc2 && b < 0xe0 ? 1 : b >= 0xe0 && b < 0xf0 ? 2 : b >= 0xf0 && b < 0xf5 ? 3 : -1;
      let c = n === 0 ? b : n === 1 ? b & 31 : n === 2 ? b & 15 : b & 7;
      let ok = n >= 0 && i + n < bytes.length;
      for (let k = 1; ok && k <= n; k++) {
        const t = bytes[i + k];
        if ((t & 0xc0) !== 0x80) ok = false;
        else c = (c << 6) | (t & 63);
      }
      if (ok && ((n === 2 && (c < 0x800 || (c >= 0xd800 && c <= 0xdfff))) || (n === 3 && (c < 0x10000 || c > 0x10ffff)))) ok = false;
      if (!ok) { s += "�"; i++; continue; }
      s += String.fromCodePoint(c);
      i += n + 1;
    }
    return s;
  };
  // The bytes a value that is not a string stands for: an ArrayBuffer's,
  // or an array's items, each a number below 256 (cut to a whole one, NaN
  // being 0) or a string of one character below U+0100. Qt 6.12 gives a
  // typed array, or anything else, no bytes.
  const bytesOf = (v) => {
    if (v === undefined || v === null) {
      throw incompatible();
    }
    if (v instanceof ArrayBuffer) return Array.from(new Uint8Array(v));
    if (!Array.isArray(v)) return [];
    return v.map((b) => {
      if (typeof b === "number" && !(b < 0 || b >= 256)) return Math.trunc(b) || 0;
      if (typeof b === "string" && b.length === 1 && b.charCodeAt(0) < 256) return b.charCodeAt(0);
      throw new Error("Invalid character");
    });
  };
  const toBase64 = (bytes) => {
    let s = "";
    for (let i = 0; i < bytes.length; i += 3) {
      const n = (bytes[i] << 16) | ((bytes[i + 1] ?? 0) << 8) | (bytes[i + 2] ?? 0);
      s += b64[n >> 18] + b64[(n >> 12) & 63]
        + (i + 1 < bytes.length ? b64[(n >> 6) & 63] : "=") + (i + 2 < bytes.length ? b64[n & 63] : "=");
    }
    return s;
  };
  const fromBase64 = (text) => {
    const out = [];
    let acc = 0, bits = 0;
    for (const c of text) {
      const v = b64Value.get(c);
      if (v === undefined) continue;
      acc = ((acc << 6) | v) & 0xffffff;
      bits += 6;
      if (bits >= 8) { bits -= 8; out.push((acc >> bits) & 255); }
    }
    return out;
  };
  // Bytes given as bytes decode strictly: only the alphabet, then at most
  // the padding that completes the last group of four.
  const fromBase64Strict = (bytes) => {
    let data = bytes.length;
    while (data > 0 && bytes[data - 1] === 0x3d) data--;
    const padding = bytes.length - data;
    for (let i = 0; i < data; i++) {
      if (!b64Value.has(String.fromCharCode(bytes[i]))) throw new Error("Invalid character");
    }
    if (padding > 0 && (padding > 2 || bytes.length % 4 !== 0)) throw new Error("Invalid character");
    return fromBase64(bytes.slice(0, data).map((b) => String.fromCharCode(b)).join(""));
  };
  const charCodes = (s) => Array.from(s, (c) => c.charCodeAt(0));
  const buffer = (bytes) => new Uint8Array(bytes).buffer;
  function btoa(data) {
    coding("btoa", arguments.length);
    return typeof data === "string" ? toBase64(utf8(data)) : buffer(charCodes(toBase64(bytesOf(data))));
  }
  function atob(data) {
    coding("atob", arguments.length);
    if (typeof data === "string") return fromUtf8(fromBase64(data));
    return buffer(fromBase64Strict(bytesOf(data)));
  }
  // The address as written, not resolved. A url is its text to a script,
  // so this gives the text a `url` property would hold.
  // Qt 6.11: what is no string and no url is refused, a String object too.
  const urlText = g.__ljos_urlText;
  function url(address) {
    takes(1, arguments.length);
    if (typeof address === "string") return urlText(address);
    if (address instanceof g.URL) return urlText(address.href);
    throw incompatible();
  }
  // Of the text's UTF-8, which has no place for a lone surrogate.
  const hostMd5 = g.__ljos_md5;
  function md5(data) {
    takes(1, arguments.length);
    return hostMd5(String(data).replace(/\p{Surrogate}/gu, ""));
  }
  const entities = { "<": "&lt;", ">": "&gt;", "&": "&amp;", '"': "&quot;" };
  function escapeHtml(text) {
    takes(1, arguments.length);
    return String(text).replace(/[<>&"]/g, (c) => entities[c]);
  }
  function exit(code) {
    takes(1, arguments.length);
    g.__ljos_quit(code | 0);
  }
  // An enum is an object of its keys to a script, `Text.HAlignment` and one
  // a file declares alike. It lists none of them, as on Qt, so they are
  // asked for by name.
  const enumEntries = (type) => {
    const keys = typeof type === "object" && type !== null ? Object.getOwnPropertyNames(type) : [];
    const entries = keys.map((key) => [key, type[key]]);
    if (entries.length === 0 || !entries.every(([, value]) => Number.isInteger(value))) {
      throw new TypeError("Invalid first argument, expected enum");
    }
    return entries;
  };
  const enumFound = (found) => {
    if (found.length === 0) {
      throw new ReferenceError("Invalid second argument, entry is not defined");
    }
    return found;
  };
  function enumStringToValue(type, key) {
    takes(2, arguments.length);
    return enumFound(enumEntries(type).filter(([name]) => name === key))[0][1];
  }
  function enumValueToStrings(type, value) {
    takes(2, arguments.length);
    const entries = enumEntries(type).filter(([, of]) => of === Number(value));
    return enumFound(entries).map(([name]) => name);
  }
  function enumValueToString(type, value) {
    takes(2, arguments.length);
    return enumValueToStrings(type, value)[0];
  }
  const hostObject = g.__ljos_isObject;
  function isQtObject(o) {
    takes(1, arguments.length);
    return typeof o === "object" && o !== null && (objects.has(o) || hostObject(o));
  }
  // The engine made it, with the enums' keys as members no listing has.
  const Qt = Object.assign(g.Qt, {
    rgba, hsla, hsva, btoa, atob, url, md5, escapeHtml, exit,
    enumStringToValue, enumValueToString, enumValueToStrings,
    rgb: (r, gr, b) => hostColor(to16(r), to16(gr), to16(b), 65535),
    // point, size, rect, the vectors, quaternion, font.
    ...g.__ljos_faces.qt,
    binding(f) {
      if (typeof f !== "function") throw new TypeError("Qt.binding(): argument must be a function");
      return Object.freeze({ __ljosBinding: f });
    },
    callLater(f) { g.__ljos_callLater(f, Array.prototype.slice.call(arguments, 1)); },
    quit() { g.__ljos_quit(); },
    // formatDateTime, formatDate and formatTime write with a locale's
    // formats, so the localisation prelude (i18n.rs) defines them.
    isQtObject,
  });
  // Not Qt's, so not in its list either.
  g.__ljos_unlisted("rgb");
  objects.add(Qt);

  // What `match` and `is` are lowered to (docs/DIALECT.md §4.18), after
  // the pattern-matching proposal at ba73ffe. The engine has no
  // `Symbol.customMatcher` yet, so it is given one.
  if (typeof Symbol.customMatcher !== "symbol") {
    Object.defineProperty(Symbol, "customMatcher", { value: Symbol("Symbol.customMatcher") });
  }
  // The proposal's matchers of the primitive constructors: a value of the
  // type, which is the one item of its list. Kept here rather than put on
  // the constructors, which a script would then see.
  const primitive = new Map([[String, "string"], [Number, "number"], [Boolean, "boolean"]]);
  if (typeof BigInt === "function") primitive.set(BigInt, "bigint");
  primitive.set(Symbol, "symbol");
  const matcherOf = (p) =>
    (typeof p === "object" && p !== null) || typeof p === "function" ? p[Symbol.customMatcher] : undefined;
  // A pattern that is a name asks its custom matcher with the hint
  // "boolean", or calls it with the subject alone when it is a function,
  // so a predicate's own optional parameters keep their defaults;
  // otherwise it compares, and `Object.is` makes NaN match NaN and keeps
  // 0 and -0 apart.
  Object.defineProperty(g, "$is", {
    value: (s, p) => {
      const type = primitive.get(p);
      if (type !== undefined) return typeof s === type;
      const f = matcherOf(p);
      if (f !== undefined) return !!f.call(p, s, "boolean");
      return typeof p === "function" ? !!p(s) : Object.is(s, p);
    },
  });
  // An extractor, `p(…)`: the list `p`'s matcher gives with the hint
  // "list", or `undefined` where it gives `false` or a list whose length
  // the `n` items do not match. `reads` is how far the list is read: one
  // past the items (0), the items alone for `...` (1), all of it for
  // `...let r` (2). An iterator left before its end is closed.
  Object.defineProperty(g, "$extract", {
    value: (s, p, n, reads) => {
      let list;
      const type = primitive.get(p);
      if (type !== undefined) {
        list = typeof s === type ? [s] : false;
      } else {
        const f = matcherOf(p);
        if (f !== undefined) list = f.call(p, s, "list");
        else if (typeof p === "function") list = p(s, "list");
        else throw new TypeError("an extractor's pattern has no custom matcher: give it a `[Symbol.customMatcher]` method");
      }
      if (list === false) return undefined;
      if ((typeof list !== "object" || list === null) && typeof list !== "function") {
        throw new TypeError("a custom matcher gives `false` or a list for the hint \"list\", not " + typeof list);
      }
      const it = list[Symbol.iterator]();
      const want = reads === 2 ? Infinity : reads === 1 ? n : n + 1;
      const out = [];
      let done = false;
      while (out.length < want) {
        const r = it.next();
        if (r.done) { done = true; break; }
        out.push(r.value);
      }
      if (!done && typeof it.return === "function") it.return();
      return (reads === 0 ? out.length === n : out.length >= n) ? out : undefined;
    },
  });
  Object.defineProperty(g, "$nomatch", {
    value: (s) => {
      let shown;
      try { shown = typeof s === "string" ? JSON.stringify(s) : String(s); } catch (e) { shown = typeof s; }
      throw new TypeError("no arm of the `match` matches " + shown);
    },
  });

  // What `Ljos.Core` gives a file that imports it (docs/DIALECT.md §4.3).
  // Not globals: the compiled file takes the ones it names from here, so a
  // file that does not import `Ljos.Core` has none of them. `App` reads
  // `Qt` when asked, which the platform fills in after this.
  // `App` is the application object (`Qt.application`, which the
  // platform installs) with what was on `Qt` about the application in
  // front of it: its own members first, then the application's.
  const appOwn = Object.freeze({
    get platform() { return g.Qt.platform; },
    get inputMethod() { return g.Qt.inputMethod; },
    get hints() { return g.Qt.styleHints; },
    get language() { return g.Qt.uiLanguage; },
    set language(name) { g.Qt.uiLanguage = name; },
    // `aboutToQuit`, said as what happens.
    get quitting() { return g.Qt.application?.aboutToQuit; },
    openUrlExternally(url) { return g.Qt.openUrlExternally(url); },
    quit() { g.Qt.quit(); },
    exit(code) { g.__ljos_quit(code | 0); },
  });
  const application = () => g.Qt.application;
  const App = new Proxy(appOwn, {
    get(own, key) {
      if (key in own) return Reflect.get(own, key);
      const app = application();
      return app == null ? undefined : app[key];
    },
    set(own, key, value) {
      if (key in own) return Reflect.set(own, key, value);
      const app = application();
      if (app == null) return false;
      app[key] = value;
      return true;
    },
    has(own, key) {
      const app = application();
      return key in own || (app != null && key in app);
    },
    defineProperty: () => false,
    deleteProperty: () => false,
  });
  // The messages' macros are written out by the compiler where it can
  // read them; the localisation prelude, which runs after this, has what
  // is left to the program.
  const choice = (name) => function () {
    throw new Error(name + "() is a part of a message: write it in t`…` or msg`…`");
  };
  Object.defineProperty(g, "__ljos_core", {
    value: Object.freeze({
      later: Qt.callLater,
      point: Qt.point, size: Qt.size, rect: Qt.rect,
      vector2d: Qt.vector2d, vector3d: Qt.vector3d, vector4d: Qt.vector4d,
      quaternion: Qt.quaternion,
      rgba, hsla, hsva,
      App,
      // docs/DIALECT.md §4.3.1: what was `Qt`'s.
      bind: Qt.binding,
      matrix4x4: (...a) => g.Qt.matrix4x4(...a),
      Color: Object.freeze({ of: (v) => g.Qt.color(v) }),
      t(...args) { return g.__ljos_t(...args); },
      msg(...args) { return g.__ljos_msgOf(...args); },
      plural: choice("plural"), select: choice("select"), selectOrdinal: choice("selectOrdinal"),
    }),
  });

  // What a type of Ljos.Core or Ljos.Ui has of what was `Qt`'s, by
  // `module.name` (incubator/types.rs). Read when the type is first named,
  // after the platform has filled `Qt` in.
  Object.defineProperty(g, "__ljos_typeStatics", {
    value: Object.freeze({
      "QtQml.Locale": Object.freeze({
        get current() { return g.Qt.locale(); },
        named: (name) => g.Qt.locale(name),
      }),
      "QtQuick.Font": Object.freeze({
        of: (v) => g.Qt.font(v),
        families: () => g.Qt.fontFamilies(),
      }),
      // clock_global.rs, put in after this prelude.
      "Ljos.Core.Clock": Object.freeze({
        now: (resolution) => g.__ljos_clockStatics.now(resolution),
      }),
      "Ljos.Core.Instant": Object.freeze({
        of: (ms) => g.__ljos_instantStatics.of(ms),
        parseIso: (text) => g.__ljos_instantStatics.parseIso(text),
        parseRfc2822: (text) => g.__ljos_instantStatics.parseRfc2822(text),
      }),
    }),
  });

  // JSON.stringify as Qt's: a QObject is written with the properties a
  // for-in sees, in its order, its signals and methods aside; walking into
  // an object it is already inside throws, unless the replacer keeps the
  // walk out of it; a list of keys for a replacer is not heeded. Data with
  // no QObject in it takes the engine's own path: a first pass stops at
  // the first QObject, and only then a walk that tracks its place runs.
  {
    const realStringify = JSON.stringify;
    const STOP = {};
    // 1: the first pass; 2: the walk.
    let mode = 0;
    const met = new WeakSet();
    // What was written in place of a QObject, and the holder of what was written.
    const standsFor = new WeakMap();
    const holderOf = new WeakMap();
    // An item's anchor lines are [item, edge] here, an opaque value in Qt,
    // which writes them as {}.
    const LINES = new Set(["left", "right", "top", "bottom", "horizontalCenter", "verticalCenter", "baseline"]);
    const isLine = (k, v) =>
      LINES.has(k) && Array.isArray(v) && v.length === 2 && Qt.isQtObject(v[0]) && typeof v[1] === "number";
    const snapshot = (o) => {
      const s = {};
      for (const k in o) {
        let v;
        try { v = o[k]; } catch (e) { continue; }
        if (typeof v === "function") continue;
        if (isLine(k, v)) v = {};
        else if (Object.prototype.toString.call(v) === "[object QML List]") v = Array.from(v);
        s[k] = v;
      }
      return s;
    };
    Object.defineProperty(g, "__ljos_qobjectJSON", {
      value(o) {
        if (mode === 1) throw STOP;
        if (mode === 2) { met.add(o); return o; }
        return snapshot(o);
      },
    });
    const circular = () => new TypeError("Cannot convert circular structure to JSON");
    const walk = (replacer) => function (key, value) {
      const self = standsFor.get(this);
      const v = replacer ? replacer.call(self ?? this, key, value) : value;
      if (v === null || typeof v !== "object") return v;
      for (let h = this; h !== undefined; h = holderOf.get(h))
        if ((standsFor.get(h) ?? h) === v) throw circular();
      if (!met.has(v) && Qt.isQtObject(v) && typeof v.toJSON === "function") v.toJSON(key);
      if (!met.has(v)) {
        holderOf.set(v, this);
        return v;
      }
      const s = snapshot(v);
      standsFor.set(s, v);
      holderOf.set(s, this);
      return s;
    };
    const stringify = function stringify(value, replacer, space) {
      const f = typeof replacer === "function" ? replacer : undefined;
      const before = mode;
      try {
        if (!f) {
          mode = 1;
          try {
            return realStringify(value, undefined, space);
          } catch (e) {
            if (e !== STOP) throw e instanceof TypeError && e.message === "circular reference" ? circular() : e;
          }
        }
        mode = 2;
        return realStringify(value, walk(f), space);
      } finally {
        mode = before;
      }
    };
    Object.defineProperty(JSON, "stringify", { value: stringify, writable: true, configurable: true });
  }

  // Qt's engine finds no empty text in an empty one, from wherever it looks.
  {
    const realIndexOf = String.prototype.indexOf;
    method(String.prototype, "indexOf", function indexOf(search, position) {
      const i = realIndexOf.call(this, search, position);
      return i === 0 && search === "" && String(this) === "" ? -1 : i;
    });
  }

  // Qt's Math.hypot divides each number by the largest and sums the
  // squares in order, which is at times an ulp from the engine's correctly
  // rounded one; a number written out shows that ulp.
  method(Math, "hypot", function hypot(x, y) {
    const n = arguments.length;
    const xs = new Array(n);
    let most = 0;
    let nan = false;
    for (let i = 0; i < n; i++) {
      const v = Math.abs(+arguments[i]);
      xs[i] = v;
      if (v !== v) nan = true;
      else if (v > most) most = v;
    }
    if (most === Infinity) return Infinity;
    if (nan) return NaN;
    if (most === 0) return 0;
    let sum = 0;
    for (let i = 0; i < n; i++) {
      const q = xs[i] / most;
      sum += q * q;
    }
    return Math.sqrt(sum) * most;
  });
})();
"##;

/// A colour as it crosses into JS.
pub(crate) fn color_to_js(c: Color) -> JsValue {
    let channels = [c.r, c.g, c.b, c.a];
    if c.is_valid() {
        JsValue::Color(channels)
    } else {
        JsValue::InvalidColor(channels)
    }
}

/// A colour from JS; [`Color::TRANSPARENT`] for what is not one.
pub(crate) fn color_from_js(v: &JsValue) -> Color {
    match *v {
        JsValue::Color([r, g, b, a]) => Color::rgba16(r, g, b, a),
        JsValue::InvalidColor([r, g, b, a]) => Color::rgba16(r, g, b, a).invalidated(),
        _ => Color::TRANSPARENT,
    }
}

impl Engine {
    /// What a script's write that went the plain way leaves to be noted.
    fn noted_plain_write(&self, id: ObjectId, p: PropIndex) {
        if let Some(js) = &*self.inner.js.borrow() {
            js.plain_writes.set(js.plain_writes.get() + 1);
        }
        if self.inner.reload.tracking.get() {
            self.reload_note_assigned(id, p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::extends;
    use crate::TypeTag;
    use crate::meta::{MetaBuilder, PropertyFlags};

    #[test]
    fn a_type_that_narrows_an_inherited_property_keeps_its_base_accessors() {
        let base = MetaBuilder::new("Base")
            .property("implicitWidth", TypeTag::Var, PropertyFlags::empty(), true)
            .property("anchors", TypeTag::Var, PropertyFlags::GROUP, true)
            .build_shared();
        let narrowed = MetaBuilder::new("Narrowed")
            .base(base.clone())
            .readonly_inherited("implicitWidth", true)
            .build();
        assert!(extends(&narrowed, &base));
    }
}
