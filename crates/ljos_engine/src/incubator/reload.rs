//! Dev hot reload on the engine's side (ARCHITECTURE.md §12.1).
//!
//! A [`ReloadPatch`] is applied by making the application's roots again
//! from the patched files and carrying across what the old objects held,
//! object by object. The old roots go away only once every new one stands
//! ("the new root is created before the old one is deleted"), so a patch
//! applies whole or not at all: when a root cannot be made, what was made
//! is destroyed, the files are put back and the old objects never notice.
//!
//! **Identity.** While [`Engine::set_reload_tracking`] is on, every object
//! made from QML gets a path: where it is, in terms that survive an edit.
//! Inside one component instance that is the object's `id`, else its
//! `objectName` or its type and place among its siblings below its
//! parent's path (the `KeySeg` order of preference). A component used as
//! a type continues the path of the object that uses it; a delegate, a
//! `Loader` item or anything else made later continues the path of its
//! owner with its component and, for a delegate, its row.
//!
//! An object of the new tree is **kept** when the old tree had an object
//! of the same path made from the same types, **remounted** when the path
//! is the same and the types are not (or its file says `pragma
//! LjosReload: reset`), and new otherwise. Everything below a remounted
//! object is remounted with it.
//!
//! **What a kept object carries** (and nothing else: bindings and handler
//! bodies are always the new file's):
//!
//! - what a script assigned (a write from JavaScript or
//!   [`Engine::write_by_name`]), unless the new file gives the property
//!   another declaration than the old one did;
//! - the properties registered with [`Engine::register_reload_state`]
//!   (`Timer.running`, a `Loader`'s `source`, a button's `checked`), under
//!   the same condition and only where the new file binds nothing;
//! - whatever its native type carries itself through [`Migrate`]
//!   (`ListModel`'s rows).
//!
//! A kept object does not run `Component.onCompleted` again; it runs
//! `Component.onReloaded`.

use crate::collections::{FxHashMap as HashMap, FxHashSet as HashSet};
use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::format;
use alloc::rc::{Rc, Weak};
use alloc::string::String;
use alloc::string::ToString;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::any::Any;
use core::cell::{Cell, RefCell};
use core::fmt::Write as _;

use ljos_ir::{CompiledFile, KeySeg, ObjIdx, ObjRef, ObjectKey, ReloadOp, ReloadPatch};
#[cfg(feature = "js")]
use ljos_js::Bytecode;

pub(super) mod in_place;

use super::request::{By, Request, Source};
use super::{Creation, Initial, Instance, Template};
use crate::atom::Atom;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::{ContextId, ObjectId, PropIndex};
use crate::loader::{ComponentSource, LoadedFile};
use crate::meta::{MetaObject, MetaRef, PropName, PropertyFlags};
use crate::object::LjosType;
use crate::types::TypeTag;
use crate::value::Value;
use crate::{Provenance, WriteKind};

/// State of a native type that a reload carries from the old object to
/// the one that takes its place (ARCHITECTURE.md §12.1, "Rust state").
///
/// Properties need none of this: a script's assignments and the
/// properties named with [`Engine::register_reload_state`] are carried by
/// name. Implement `Migrate` for what a type keeps outside its properties
/// (a model's rows, an editor's undo stack, a view's stack of pages) and
/// register it with [`Engine::register_migrate`].
///
/// ```
/// use ljos_engine::{Engine, Migrate, ObjectId, LjosObject, QtObject};
///
/// #[derive(Debug, Default, LjosObject)]
/// #[ljos(module = "Example", name = "Tally", extends = QtObject)]
/// pub struct Tally {
///     #[ljos(base)]
///     object: QtObject,
///     #[ljos(skip)]
///     marks: Vec<u32>,
/// }
///
/// impl Migrate for Tally {
///     const VERSION: u32 = 1;
///     type State = Vec<u32>;
///
///     fn snapshot(engine: &Engine, obj: ObjectId) -> Option<Vec<u32>> {
///         engine.with::<Tally, _>(obj, |t| t.marks.clone()).ok()
///     }
///
///     fn migrate(engine: &Engine, obj: ObjectId, _from: u32, marks: Vec<u32>) -> Result<(), String> {
///         engine
///             .with_mut::<Tally, _>(obj, |t| t.marks = marks)
///             .map_err(|e| e.to_string())
///     }
/// }
///
/// let engine = Engine::new();
/// engine.register_migrate::<Tally>();
/// ```
pub trait Migrate: LjosType {
    /// Bumped when [`Migrate::State`] changes its meaning. `migrate` is
    /// told the version the state was taken at.
    const VERSION: u32;
    type State: 'static;

    /// What `obj` holds that is worth keeping; `None` for nothing.
    fn snapshot(engine: &Engine, obj: ObjectId) -> Option<Self::State>;

    /// Gives `obj`, freshly made from the new file, what the old object
    /// held. On `Err` the object stays as the file declares it and counts
    /// as new; the failure is logged.
    fn migrate(
        engine: &Engine,
        obj: ObjectId,
        from_version: u32,
        state: Self::State,
    ) -> Result<(), String>;
}

type SnapshotFn = dyn Fn(&Engine, ObjectId) -> Option<Box<dyn Any>>;
type MigrateFn = dyn Fn(&Engine, ObjectId, Box<dyn Any>) -> Result<(), String>;

pub(super) struct Migrator {
    meta: &'static MetaObject,
    snapshot: Box<SnapshotFn>,
    migrate: Box<MigrateFn>,
}

/// Where a reload went wrong, for a developer to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReloadFault {
    /// The file's path from the project's root, with `.qml`; empty when
    /// the fault is not in one file.
    pub file: String,
    /// 1-based; 0 when unknown.
    pub line: u32,
    pub column: u32,
    pub message: String,
}

impl core::fmt::Display for ReloadFault {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match (self.file.is_empty(), self.line) {
            (true, _) => f.write_str(&self.message),
            (false, 0) => write!(f, "{}: {}", self.file, self.message),
            (false, _) => write!(
                f,
                "{}:{}:{}: {}",
                self.file, self.line, self.column, self.message
            ),
        }
    }
}

/// Why [`Engine::reload`] applied nothing.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ReloadError {
    #[error("reload tracking is off: Engine::set_reload_tracking(true) comes before the objects")]
    NotTracking,
    #[error("the engine has no component source to patch")]
    NoSource,
    /// The patch was computed against another generation than the engine
    /// is at; its ops would name the wrong objects.
    #[error("the patch is for generation {patch}, the engine is at {engine}")]
    Stale { patch: u64, engine: u64 },
    /// A root that was not made by [`Engine::create_from_url`] while
    /// tracking was on.
    #[error("object {0:?} is not a root this engine can make again")]
    UnknownRoot(ObjectId),
    /// The new files do not make the application. The old one is intact.
    #[error("{0}")]
    Failed(ReloadFault),
}

/// What [`Engine::reload`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReloadOutcome {
    pub generation: u64,
    /// (the root that is gone, the root that took its place), in the
    /// order the roots were given.
    pub roots: Vec<(ObjectId, ObjectId)>,
    /// Objects that went on with what they held.
    pub kept: usize,
    /// Objects the old tree had nothing for.
    pub fresh: usize,
    /// Objects made anew although the old tree had one at their place.
    pub remounted: usize,
}

struct Info {
    path: Rc<str>,
    /// The types the object is made from, outermost first.
    print: Rc<str>,
    /// Which making of the tree it belongs to: an old and a new object
    /// share a path while a reload runs.
    tree: u64,
}

/// What an object was asked for with ([`Engine::make`]), to ask for it
/// again: a root of a file, which a reload makes again from the file as
/// it is now, or an object a script made under an object of the tree
/// (`createObject`, `incubateObject`), which nothing in the new tree
/// makes, made again under the object that goes on for its parent.
struct Asked {
    /// For a script's, the order they were made in, which is the order
    /// they are made again: one may be the parent of the next.
    serial: u64,
    request: Request,
}

#[derive(Clone)]
struct Carried {
    name: PropName,
    ty: TypeTag,
    value: Value,
    /// Assigned by a script, which outranks a binding of the new file.
    script: bool,
}

/// What a reload carries from an object to the one that goes on for it.
pub(super) struct Taken {
    values: Vec<Carried>,
    /// (index of the migrator, its state).
    native: Vec<(usize, Box<dyn Any>)>,
}

struct Snap {
    old: ObjectId,
    print: Rc<str>,
    values: Vec<Carried>,
    /// (index of the migrator, its state).
    native: Vec<(usize, Box<dyn Any>)>,
    /// The new object that goes on for the old one. One on its way out (a
    /// row a view made again) leaves the place to the next one made.
    taker: Option<ObjectId>,
}

/// A reload from the moment the old tree is read until the host says the
/// new one has settled ([`Engine::finish_reload`]): objects made in
/// between (delegates, `Loader` items) are still matched to the old ones.
#[derive(Default)]
struct Pending {
    snaps: HashMap<Rc<str>, Snap>,
    /// (file key, object) to the properties whose declaration changed.
    changed: HashMap<(String, ObjectKey), Vec<String>>,
    /// Objects that had an object added, removed, moved or edited
    /// directly inside them.
    children_changed: HashSet<(String, ObjectKey)>,
    changed_files: HashSet<String>,
    /// New object to its path.
    kept: HashMap<ObjectId, Rc<str>>,
    /// Old object to the new one that goes on for it.
    counterpart: HashMap<ObjectId, ObjectId>,
    remounted: HashSet<ObjectId>,
    fresh: usize,
    /// The roots being made again: what they own goes with them.
    old_roots: HashSet<ObjectId>,
    /// Those of `old_roots` not made again yet.
    unmade: HashSet<ObjectId>,
    /// What an object made again is given once every root stands: values
    /// that name an object of a root made after it.
    later: Vec<(ObjectId, PropIndex, Carried)>,
    /// A root's initial properties that name an object of a root made
    /// after it, given once every root stands.
    later_given: Vec<LaterGiven>,
    /// Every root and what scripts made under them stand: nothing more of
    /// the old tree gets an object that goes on for it.
    settled: bool,
    /// What [`Engine::reload_remake_scripted`] took off the record to make
    /// again, put back if the reload fails after it.
    scripted_taken: Vec<(ObjectId, Asked)>,
}

/// A root made again, the initial properties that name an object of a
/// root made after it, and how the root was asked for.
type LaterGiven = (ObjectId, Vec<(String, Value)>, Initial);

/// What a full reload does with a root it makes again, as things stand.
enum Again {
    /// Made as the request asks; the properties beside it name what is
    /// still to be made and are given once every root stands.
    Make(Request, Vec<(String, Value)>),
    /// Its owner, its scope or a required property names what is still to
    /// be made: tried again once more of the new tree stands.
    Wait,
    /// Its owner or scope goes, and nothing goes on for it.
    Goes,
}

struct Overlay {
    installed: Rc<dyn ComponentSource>,
    base: Rc<dyn ComponentSource>,
    files: HashMap<String, Option<Arc<CompiledFile>>>,
}

/// The files of the application with every reload so far on top.
struct PatchedSource {
    base: Rc<dyn ComponentSource>,
    files: HashMap<String, Option<Arc<CompiledFile>>>,
}

impl ComponentSource for PatchedSource {
    fn load(&self, key: &str) -> Option<Arc<CompiledFile>> {
        match self.files.get(key) {
            Some(f) => f.clone(),
            None => self.base.load(key),
        }
    }

    fn failure(&self, key: &str) -> Option<String> {
        // A file of the patch compiled, or is gone.
        if self.files.contains_key(key) {
            None
        } else {
            self.base.failure(key)
        }
    }

    fn url(&self, key: &str) -> String {
        self.base.url(key)
    }

    fn key(&self, url: &str) -> String {
        self.base.key(url)
    }

    #[cfg(feature = "js")]
    fn bytecode(&self, key: &str) -> Option<Bytecode> {
        // Bytecode of the build is for the build's source, not the edit's.
        if self.files.contains_key(key) {
            None
        } else {
            self.base.bytecode(key)
        }
    }

    fn refuse_step_up(&self, base: &str, rel: &str) -> Option<String> {
        // Where a file may reach is the application's rule, edited or not.
        self.base.refuse_step_up(base, rel)
    }

    fn on_disk(&self, key: &str, url: &str) -> crate::OnDisk {
        self.base.on_disk(key, url)
    }
}

type MetaCache = crate::collections::FxHashMap<(u32, u32), MetaRef>;

/// What [`Engine::reload`] puts back when the new files do not work.
struct SavedLoader {
    source: Rc<dyn ComponentSource>,
    files: crate::collections::HashMap<String, Rc<LoadedFile>>,
    metas: Vec<(Rc<LoadedFile>, MetaCache)>,
    overlay: Option<Overlay>,
    /// What stood in before: a file the attempt loaded may add to it.
    stood_in: crate::collections::HashSet<String>,
}

/// The names of a replaced type's members, by index. Without a JS engine
/// no script holds a replaced object, so none is made.
#[cfg_attr(not(feature = "js"), allow(dead_code))]
pub(crate) struct OldMembers {
    pub(crate) props: Vec<PropName>,
    pub(crate) methods: Vec<Atom>,
}

#[derive(Default)]
pub(crate) struct ReloadState {
    pub(crate) tracking: Cell<bool>,
    /// Whether the engine's own reload state is registered: other crates
    /// register migrators of their own before tracking is turned on.
    builtins: Cell<bool>,
    /// An object a reload replaced that a script may still hold, to the
    /// one that went on for it and the old type, which names the members
    /// a script asks for.
    forwards: RefCell<HashMap<ObjectId, (ObjectId, Rc<OldMembers>)>>,
    /// Whether any handler is muted at all: one read for the usual case.
    muting: Cell<bool>,
    muted_all: Cell<bool>,
    muted: RefCell<HashSet<ObjectId>>,
    generation: Cell<u64>,
    /// Counts reload attempts. JS modules are named with it, as a module
    /// name cannot be loaded twice and a module cannot be unloaded.
    pub(crate) epoch: Cell<u64>,
    tree: Cell<u64>,
    serial: Cell<u64>,
    /// Where to start looking for a free number for the next root a
    /// script makes at a path: every one below was taken when last
    /// looked. Forgotten whenever a place may have come free, so a game
    /// that makes hundreds of pieces does not count past all of them for
    /// each one.
    numbered: RefCell<HashMap<String, u32>>,
    info: RefCell<HashMap<ObjectId, Info>>,
    by_path: RefCell<HashMap<Rc<str>, ObjectId>>,
    /// What scripts assigned, by the object that holds the value.
    assigned: RefCell<HashMap<ObjectId, Vec<PropIndex>>>,
    asked: RefCell<HashMap<ObjectId, Asked>>,
    /// The path of the root made next: the one it replaces.
    forced: RefCell<Option<Rc<str>>>,
    /// The row a view is making a delegate for, where the delegate has
    /// no `index` in sight (it takes its roles as required properties).
    rows: RefCell<HashMap<ObjectId, i64>>,
    pending: RefCell<Option<Pending>>,
    last_error: RefCell<Option<ReloadFault>>,
    /// (type name or empty for any, property name).
    state_props: RefCell<Vec<(String, String)>>,
    migrators: RefCell<Vec<Rc<Migrator>>>,
    overlay: RefCell<Option<Overlay>>,
    /// Every component instance made while tracking, in the order made:
    /// where a reload that only gives objects other values finds them
    /// (in_place.rs). Held until their objects are gone and a sweep sees it.
    pub(crate) instances: RefCell<Vec<Rc<Instance>>>,
    /// `Component` objects given a template while tracking.
    templates: RefCell<Vec<ObjectId>>,
    /// The code of every binding, handler and method made while tracking,
    /// which a reload in place points at the file as it is now.
    slots: RefCell<Vec<Weak<in_place::CodeSlot>>>,
    /// The length of `instances`, `templates` and `slots` at which the dead ones
    /// are swept out next.
    sweep_at: Cell<usize>,
    /// The properties whoever made a root gave it, which outrank what its
    /// file says.
    given: RefCell<HashMap<ObjectId, Vec<String>>>,
    /// What a native type binds a property to when it is not given one,
    /// which a member taken away by a reload is bound to again.
    defaults: RefCell<HashMap<(ObjectId, PropIndex), DefaultBinding>>,
    /// Objects whose layout a reload in place is giving again, while it
    /// does: see [`Engine::reload_renewing`].
    pub(crate) renewing: RefCell<HashSet<ObjectId>>,
    /// Whether an object is being destroyed because its file no longer
    /// has it: see [`Engine::reload_removing`].
    removing: Cell<bool>,
    /// Roots a full reload makes again beside the ones its host gives, and
    /// whom to tell: see [`Engine::remake_on_reload`].
    remade: RefCell<Vec<(ObjectId, Remade)>>,
}

/// Told (old, new) when a reload made a root marked with
/// [`Engine::remake_on_reload`] again.
type Remade = Rc<RefCell<dyn FnMut(&Engine, ObjectId, ObjectId)>>;

/// A native type's binding for a property it was not given.
pub(crate) type DefaultBinding = Rc<dyn Fn(&Engine) -> Value>;

// Paths and prints are made for every object a reload makes, so they are
// pushed piece by piece rather than formatted.
fn push_seg(out: &mut String, seg: &KeySeg) {
    match seg {
        KeySeg::Id(id) => {
            out.push('#');
            out.push_str(id);
        }
        KeySeg::Named(name) => {
            out.push('\'');
            out.push_str(name);
            out.push('\'');
        }
        KeySeg::ModelRow(row) => {
            let _ = write!(out, "[{row}]");
        }
        KeySeg::Typed { ty, nth } => {
            out.push_str(ty);
            let _ = write!(out, "[{nth}]");
        }
    }
}

fn push_type(out: &mut String, ty: &ljos_ir::TypeRef) {
    match ty {
        ljos_ir::TypeRef::Native { module, name } => {
            out.push_str("N:");
            out.push_str(module);
            out.push(':');
            out.push_str(name);
        }
        ljos_ir::TypeRef::Component { file, inline } => {
            out.push_str("C:");
            out.push_str(file);
            if let Some(i) = inline {
                out.push(':');
                out.push_str(i);
            }
        }
        ljos_ir::TypeRef::Unresolved(name) => {
            out.push_str("U:");
            out.push_str(name);
        }
    }
}

fn resets(file: &CompiledFile) -> bool {
    file.pragmas
        .iter()
        .any(|p| p.name == "LjosReload" && p.value.as_deref() == Some("reset"))
}

/// The objects of one creation with their paths and types.
#[derive(Default)]
struct Walk {
    /// Owners before what they own.
    order: Vec<ObjectId>,
    path: HashMap<ObjectId, String>,
    print: HashMap<ObjectId, String>,
    reset: HashSet<ObjectId>,
    seen: HashMap<String, u32>,
}

impl Walk {
    /// `prefix` is the path of the instance's root. Without `owns_root`
    /// the root is the object of another instance that uses this
    /// component as its type, and has its path from there.
    fn instance(&mut self, inst: &Rc<Instance>, prefix: &str, owns_root: bool) {
        let def = inst.file.ir.component(inst.comp);
        let reset = resets(&inst.file.ir);
        let mut local: Vec<String> = Vec::with_capacity(def.objects.len());
        for (i, od) in def.objects.iter().enumerate() {
            let id = inst.objects[i];
            let mut p = match (&od.key, od.parent) {
                (_, None) => prefix.to_owned(),
                (KeySeg::Id(name), _) => {
                    let mut p = String::with_capacity(prefix.len() + name.len() + 1);
                    p.push_str(prefix);
                    p.push('#');
                    p.push_str(name);
                    p
                }
                (seg, Some(parent)) => {
                    let above = &local[parent.index()];
                    let mut p = String::with_capacity(above.len() + 16);
                    p.push_str(above);
                    p.push('/');
                    push_seg(&mut p, seg);
                    p
                }
            };
            if i > 0 || owns_root {
                // Two siblings of one objectName: numbered, as the
                // compiler's diff numbers them.
                let n = match self.seen.get_mut(p.as_str()) {
                    Some(n) => {
                        *n += 1;
                        *n
                    }
                    None => {
                        self.seen.insert(p.clone(), 1);
                        1
                    }
                };
                if n > 1 {
                    let _ = write!(p, "~{n}");
                }
                self.order.push(id);
                self.path.insert(id, p.clone());
            }
            let print = self.print.entry(id).or_default();
            print.push_str(&inst.file.key);
            print.push('|');
            print.push_str(&def.id);
            print.push('|');
            push_type(print, &od.ty);
            print.push(';');
            if reset {
                self.reset.insert(id);
            }
            if let Some(Some(inner)) = inst.inner.get(i) {
                let mut below = p.clone();
                below.push('>');
                below.push_str(&inner.file.key);
                below.push('|');
                below.push_str(&inner.file.ir.component(inner.comp).id);
                self.instance(inner, &below, false);
            }
            local.push(p);
        }
    }
}

/// `v` for the new tree: an object of the old tree is the object that
/// goes on for it, or, in a list or record, `null` when nothing does. An
/// object the reload does not make again is itself, and so it is with a
/// property's list that is held (`list_on` gives the new object's). `None`
/// when `v` is an object of the old tree that nothing goes on for.
fn translate(
    v: Value,
    alive: &dyn Fn(ObjectId) -> bool,
    new_for: &dyn Fn(ObjectId) -> Option<Option<ObjectId>>,
    list_on: &dyn Fn(ObjectId, PropIndex, ObjectId) -> Option<Value>,
) -> Option<Value> {
    if let Some((o, prop)) = crate::list_faces::held_list(&v) {
        return match new_for(o) {
            Some(new) => list_on(o, prop, new?),
            None => alive(o).then_some(v),
        };
    }
    match v {
        Value::Object(o) => match new_for(o) {
            Some(new) => new.map(Value::Object),
            None => alive(o).then_some(Value::Object(o)),
        },
        Value::List(items) if items.iter().any(holds_object) => Some(Value::List(Arc::new(
            items
                .iter()
                .map(|i| translate(i.clone(), alive, new_for, list_on).unwrap_or(Value::Null))
                .collect(),
        ))),
        Value::Map(fields) if fields.iter().any(|(_, v)| holds_object(v)) => {
            Some(Value::Map(Arc::new(
                fields
                    .iter()
                    .map(|(k, v)| {
                        (
                            k.clone(),
                            translate(v.clone(), alive, new_for, list_on).unwrap_or(Value::Null),
                        )
                    })
                    .collect(),
            )))
        }
        v => Some(v),
    }
}

/// Whether an object `v` holds is one `which` picks.
fn names_any(v: &Value, which: &dyn Fn(ObjectId) -> bool) -> bool {
    if let Some((o, _)) = crate::list_faces::held_list(v) {
        return which(o);
    }
    match v {
        Value::Object(o) => which(*o),
        Value::List(items) => items.iter().any(|i| names_any(i, which)),
        Value::Map(fields) => fields.iter().any(|(_, v)| names_any(v, which)),
        _ => false,
    }
}

/// The pairs of `done` whose old root is one of `roots`, in that order: a
/// reload makes roots in the order they need each other, which is not the
/// order the host gave.
fn in_given_order(roots: &[ObjectId], done: &[(ObjectId, ObjectId)]) -> Vec<(ObjectId, ObjectId)> {
    roots
        .iter()
        .filter_map(|r| done.iter().find(|(old, _)| old == r).copied())
        .collect()
}

fn holds_object(v: &Value) -> bool {
    match v {
        Value::Object(_) => true,
        Value::List(items) => items.iter().any(holds_object),
        Value::Map(fields) => fields.iter().any(|(_, v)| holds_object(v)),
        v => crate::list_faces::held_list(v).is_some(),
    }
}

impl Engine {
    /// Turns dev reload on or off. While it is on, the engine notes for
    /// every object made from QML where it stands and what scripts assign
    /// to it, which [`Engine::reload`] needs. It costs memory per object
    /// and nothing runs for it between events; a shipped application
    /// leaves it off. Objects made before it was turned on are unknown to
    /// a reload.
    pub fn set_reload_tracking(&self, on: bool) {
        let st = &self.inner.reload;
        st.tracking.set(on);
        if on && !st.builtins.replace(true) {
            self.register_reload_state("Timer", "running");
            self.register_migrate::<crate::listmodel::ListModel>();
        }
    }

    pub fn reload_tracking(&self) -> bool {
        self.inner.reload.tracking.get()
    }

    /// Whether a reload in place is giving `obj` what the new text says
    /// of its layout (its `anchors`) right now. What lays an item out
    /// leaves it where a fresh load of the new text would, not where it
    /// stands, as taking a line away at run time does: the text was
    /// edited, the item was not moved.
    pub fn reload_renewing(&self, obj: ObjectId) -> bool {
        let renewing = self.inner.reload.renewing.borrow();
        !renewing.is_empty() && renewing.contains(&obj)
    }

    /// Whether what is being destroyed right now goes because a reload in
    /// place found its text taken out of the file. What takes another
    /// object with it as it goes leaves that one be: the new text may
    /// still have it, as a fresh load would.
    pub fn reload_removing(&self) -> bool {
        self.inner.reload.removing.get()
    }

    /// Destroys `obj`, which its file no longer has.
    pub(crate) fn remove_reloaded(&self, obj: ObjectId) {
        self.tell_removed(obj);
        let before = self.inner.reload.removing.replace(true);
        self.destroy_now(obj);
        self.inner.reload.removing.set(before);
    }

    /// The generation of the last patch applied; 0 before any.
    pub fn reload_generation(&self) -> u64 {
        self.inner.reload.generation.get()
    }

    /// Names a property that holds what the user did rather than what the
    /// file says, so a reload carries it: `("Loader", "source")`,
    /// `("AbstractButton", "checked")`. `type_name` is the name of a type
    /// or of one it derives from; empty means any type with a property of
    /// that name. The value is carried when it was given (not the
    /// default), is not bound, and the reloaded file neither binds the
    /// property nor declares it differently than before.
    pub fn register_reload_state(&self, type_name: &str, property: &str) {
        let mut props = self.inner.reload.state_props.borrow_mut();
        let entry = (type_name.to_owned(), property.to_owned());
        if !props.contains(&entry) {
            props.push(entry);
        }
    }

    /// Lets `T` carry its own state across a reload ([`Migrate`]).
    pub fn register_migrate<T: Migrate>(&self) {
        let meta = T::static_meta();
        let mut all = self.inner.reload.migrators.borrow_mut();
        if all.iter().any(|m| core::ptr::eq(m.meta, meta)) {
            return;
        }
        all.push(Rc::new(Migrator {
            meta,
            snapshot: Box::new(|e, o| T::snapshot(e, o).map(|s| Box::new(s) as Box<dyn Any>)),
            migrate: Box::new(|e, o, state| match state.downcast::<T::State>() {
                Ok(s) => T::migrate(e, o, T::VERSION, *s),
                Err(_) => Err("the state is of another type".to_owned()),
            }),
        }));
    }

    /// The last reload that failed, until one succeeds: what a dev
    /// overlay shows.
    pub fn last_reload_error(&self) -> Option<ReloadFault> {
        self.inner.reload.last_error.borrow().clone()
    }

    /// [`last_reload_error`](Self::last_reload_error) lent rather than
    /// copied, for a caller that looks after every frame and seldom finds
    /// it changed.
    pub fn with_last_reload_error<R>(&self, f: impl FnOnce(Option<&ReloadFault>) -> R) -> R {
        f(self.inner.reload.last_error.borrow().as_ref())
    }

    /// Records a reload that failed before it reached the engine (the
    /// file did not compile), or clears the error.
    pub fn set_last_reload_error(&self, fault: Option<ReloadFault>) {
        *self.inner.reload.last_error.borrow_mut() = fault;
    }

    /// Moves the generation from `base` to `generation` for a reload that
    /// changed no object of the tree (a theme set the roles again), so a
    /// patch computed before it is refused as stale and whoever waits on
    /// the generation sees it move. The error stays: it may be another
    /// file's.
    ///
    /// # Errors
    /// [`ReloadError::Stale`] when the engine is not at `base`.
    pub fn advance_reload(&self, base: u64, generation: u64) -> Result<(), ReloadError> {
        let st = &self.inner.reload;
        if base != st.generation.get() {
            return Err(ReloadError::Stale {
                patch: base,
                engine: st.generation.get(),
            });
        }
        st.generation.set(generation);
        Ok(())
    }

    /// The stable path of an object made from QML while tracking is on:
    /// the same for the object that takes its place after a reload.
    pub fn reload_path(&self, obj: ObjectId) -> Option<String> {
        let info = self.inner.reload.info.borrow();
        info.get(&obj).map(|i| i.path.to_string())
    }

    /// The object that went on for `old` in the last reload, until
    /// [`Engine::finish_reload`]. `old` may be gone already.
    pub fn reload_counterpart(&self, old: ObjectId) -> Option<ObjectId> {
        let pending = self.inner.reload.pending.borrow();
        let new = pending.as_ref()?.counterpart.get(&old).copied()?;
        self.is_alive(new).then_some(new)
    }

    /// Ends the time in which newly made objects are matched to the old
    /// tree. Call it once the application has settled after
    /// [`Engine::reload`] (after the frame that follows it); the next
    /// reload does it otherwise.
    pub fn finish_reload(&self) {
        *self.inner.reload.pending.borrow_mut() = None;
    }

    /// Asks that a reload make `root` again too, with the roots its host
    /// gives: a root the application made with [`Engine::create_from_url`]
    /// while tracking was on and keeps beside the one its host shows, as a
    /// window of its own. A reload in place applies to it as it stands; a
    /// full one makes it again and tells `replaced` (old, new) once every
    /// new root stands, before the old ones go, where the application moves
    /// whatever points at it (its window's content). The mark moves to the
    /// new root. A root destroyed is let go of. While the host gives a
    /// marked root too, its `swap` is what hears of the new one, and
    /// `replaced` is not called. A root made with an owner is made again
    /// under what goes on for its owner, and goes with its owner when
    /// nothing goes on for that. Each root is made after the roots whose
    /// objects it was made with: its owner's, its scope's, and those its
    /// initial properties name. Its owner, scope and required properties
    /// are waited for, what a script made under another root included; any
    /// other initial property that names what is still to be made is given
    /// once every root stands.
    ///
    /// With tracking off nothing is made again, and nothing is kept.
    ///
    /// # Errors
    /// [`ReloadError::UnknownRoot`] when tracking is on and `root` is not
    /// one a reload can make again.
    pub fn remake_on_reload(
        &self,
        root: ObjectId,
        replaced: impl FnMut(&Engine, ObjectId, ObjectId) + 'static,
    ) -> Result<(), ReloadError> {
        let st = &self.inner.reload;
        if !st.tracking.get() {
            return Ok(());
        }
        if self.reload_origin(root).is_none() {
            return Err(ReloadError::UnknownRoot(root));
        }
        let replaced: Remade = Rc::new(RefCell::new(replaced));
        let mut remade = st.remade.borrow_mut();
        remade.retain(|(r, _)| *r != root);
        remade.push((root, replaced));
        Ok(())
    }

    /// What `root` was made from and where it stands, when a reload can
    /// make it again.
    fn reload_origin(&self, root: ObjectId) -> Option<(Request, Rc<str>)> {
        let st = &self.inner.reload;
        let origin = st
            .asked
            .borrow()
            .get(&root)
            .filter(|a| matches!(a.request.source, Source::Url(_)))
            .map(|a| a.request.copy())?;
        let path = st.info.borrow().get(&root).map(|i| i.path.clone())?;
        self.is_alive(root).then_some((origin, path))
    }

    /// The roots marked with [`Engine::remake_on_reload`] that still stand
    /// and are not among `given`; a mark whose root is gone is dropped.
    fn reload_marked(&self, given: &[ObjectId]) -> Vec<ObjectId> {
        let mut remade = self.inner.reload.remade.borrow_mut();
        remade.retain(|(r, _)| {
            self.flags(*r)
                .is_some_and(|f| !f.contains(crate::ObjectFlags::PENDING_DELETE))
        });
        remade
            .iter()
            .map(|(r, _)| *r)
            .filter(|r| !given.contains(r))
            .collect()
    }

    /// `plan` in the order its roots can be made in: each after the roots
    /// whose objects it is made with (its owner, its scope, an object an
    /// initial property names), and otherwise as it was. Such an object
    /// stood before the root that names it was made, so only an object
    /// moved to another owner since closes a circle. The circle is broken
    /// at a root that needs none of the others for its owner, its scope or
    /// a required property: the properties it waits for no longer are
    /// given once every root stands.
    fn reload_order(
        &self,
        plan: Vec<(ObjectId, Request, Rc<str>)>,
    ) -> Vec<(ObjectId, Request, Rc<str>)> {
        let of = |o: ObjectId, root: ObjectId| {
            core::iter::successors(Some(o), |c| self.owner(*c)).any(|c| c == root)
        };
        // (j, whether i cannot be made before j at all).
        let needs: Vec<Vec<(usize, bool)>> = plan
            .iter()
            .enumerate()
            .map(|(i, (old_root, req, _))| {
                let required = self.reload_required(*old_root);
                plan.iter()
                    .enumerate()
                    .filter(|&(j, _)| j != i)
                    .filter_map(|(j, (root, ..))| {
                        let root = *root;
                        let names = |v: &Value| names_any(v, &|o| of(o, root));
                        let placed = req.parent.into_iter().chain(req.scope).any(|o| of(o, root));
                        let hard = placed
                            || req
                                .props
                                .iter()
                                .any(|(k, v)| required.iter().any(|r| r.as_str() == k) && names(v));
                        (hard || req.props.iter().any(|(_, v)| names(v))).then_some((j, hard))
                    })
                    .collect()
            })
            .collect();
        let mut placed = vec![false; plan.len()];
        let mut order = Vec::with_capacity(plan.len());
        while order.len() < plan.len() {
            let ready = |i: usize, hard_only: bool| {
                !placed[i]
                    && needs[i]
                        .iter()
                        .all(|(j, hard)| placed[*j] || (hard_only && !hard))
            };
            let next = (0..plan.len())
                .find(|i| ready(*i, false))
                .or_else(|| (0..plan.len()).find(|i| ready(*i, true)))
                .or_else(|| (0..plan.len()).find(|i| !placed[*i]))
                .expect("a root is left to place");
            placed[next] = true;
            order.push(next);
        }
        let mut plan: Vec<Option<_>> = plan.into_iter().map(Some).collect();
        order.into_iter().filter_map(|i| plan[i].take()).collect()
    }

    /// The names of `root`'s required properties.
    fn reload_required(&self, root: ObjectId) -> Vec<Atom> {
        let Some(meta) = self.meta_of(root) else {
            return Vec::new();
        };
        meta.required()
            .iter()
            .filter_map(|p| meta.property(*p).map(|i| i.name.clone()))
            .collect()
    }

    /// What `origin`, the request of `old_root`, makes in a full reload: its
    /// owner, scope and initial properties are the objects that go on for
    /// theirs. The properties that name what is still to be made are given
    /// apart, once every root stands, but for a required one, which the
    /// root waits for as it waits for its owner and scope. One whose owner
    /// or scope goes, with nothing going on for it, goes too, but for a
    /// root the host gives (`given`), which stays one with neither.
    /// `force` makes it with what stands, to break a circle of roots that
    /// wait for each other.
    fn reload_again(
        &self,
        old_root: ObjectId,
        origin: &Request,
        given: bool,
        force: bool,
    ) -> Again {
        let mut again = origin.copy();
        // `Err(true)` while what goes on for it is still to be made.
        let place = |o: Option<ObjectId>| -> Result<Option<ObjectId>, bool> {
            let Some(o) = o else {
                return Ok(None);
            };
            match self
                .reload_translate(Value::Object(o))
                .and_then(|v| v.as_object())
            {
                Some(new) => Ok(Some(new)),
                None => Err(!force && self.reload_still_to_make(o)),
            }
        };
        match (place(origin.parent), place(origin.scope)) {
            (Ok(parent), Ok(scope)) => (again.parent, again.scope) = (parent, scope),
            (Err(true), _) | (_, Err(true)) => return Again::Wait,
            _ if given => (again.parent, again.scope) = (None, None),
            _ => return Again::Goes,
        }
        let required = self.reload_required(old_root);
        let mut later = Vec::new();
        let mut props = Vec::with_capacity(origin.props.len());
        for (k, v) in &origin.props {
            if holds_object(v) && self.reload_names_still_to_make(v) {
                if !force && required.iter().any(|r| r.as_str() == k) {
                    return Again::Wait;
                }
                later.push((k.clone(), v.clone()));
            } else if let Some(v) = self.reload_translate(v.clone()) {
                props.push((k.clone(), v));
            }
        }
        again.props = props;
        Again::Make(again, later)
    }

    /// Whether `v` names an object of the old tree that is still to be
    /// given one that goes on for it ([`Engine::reload_still_to_make`]).
    fn reload_names_still_to_make(&self, v: &Value) -> bool {
        names_any(v, &|o| self.reload_still_to_make(o))
    }

    /// Whether `o`, of the old tree, may still be given an object that goes
    /// on for it: nothing has yet, and it is of a root still to be made
    /// again or of what a script made, which is made again once its parent
    /// stands. An object a made root no longer has gets none.
    fn reload_still_to_make(&self, o: ObjectId) -> bool {
        let st = &self.inner.reload;
        let pending = st.pending.borrow();
        let Some(p) = pending.as_ref().filter(|p| !p.settled) else {
            return false;
        };
        if p.counterpart.contains_key(&o)
            || st
                .info
                .borrow()
                .get(&o)
                .is_none_or(|i| i.tree == st.tree.get())
        {
            return false;
        }
        let asked = st.asked.borrow();
        let (mut goes, mut coming) = (false, false);
        for c in core::iter::successors(Some(o), |c| self.owner(*c)) {
            goes |= p.old_roots.contains(&c);
            coming |= p.unmade.contains(&c)
                || asked.get(&c).is_some_and(|a| a.request.remade_as_script());
        }
        goes && coming
    }

    /// Gives what was kept back until every root stood, and what a script
    /// made with them was made again: a root's initial properties
    /// (`Pending::later_given`), and what [`Engine::reload_give`] carried
    /// (`Pending::later`). An initial property is given as it is at once
    /// ([`Engine::make`]): one the root's file no longer takes fails the
    /// reload.
    fn reload_give_later(&self) -> Result<(), EngineError> {
        let st = &self.inner.reload;
        let (later, given) = match st.pending.borrow_mut().as_mut() {
            Some(p) => (
                core::mem::take(&mut p.later),
                core::mem::take(&mut p.later_given),
            ),
            None => return Ok(()),
        };
        if later.is_empty() && given.is_empty() {
            return Ok(());
        }
        // Set while it is made, an initial property is heard by no handler.
        let was_muting = (st.muting.get(), st.muted_all.get());
        st.muting.set(true);
        st.muted_all.set(true);
        let given = self.batch(|| {
            for (root, props, how) in given {
                if !self.is_alive(root) {
                    continue;
                }
                let props: Vec<(String, Value)> = props
                    .into_iter()
                    .filter_map(|(k, v)| self.reload_translate(v).map(|v| (k, v)))
                    .collect();
                self.set_properties_as(root, &props, &how)?;
                self.reload_note_given(root, &props);
                // On record as it was asked for, for the next reload.
                if let Some(a) = st.asked.borrow_mut().get_mut(&root) {
                    a.request.props.extend(props);
                }
            }
            for (to, tp, c) in later {
                if !self.is_alive(to) {
                    continue;
                }
                // A binding made since outranks what was carried, as it
                // does when the value is given at once.
                if !c.script && self.is_bound(to, tp) {
                    continue;
                }
                let Some(v) = self.reload_translate(c.value) else {
                    continue;
                };
                if self
                    .write_internal(to, tp, v, WriteKind::Imperative)
                    .is_ok()
                    && c.script
                {
                    self.reload_note_assigned(to, tp);
                }
            }
            Ok(())
        });
        st.muting.set(was_muting.0);
        st.muted_all.set(was_muting.1);
        given
    }

    /// Applies `patch` as one transaction: every root in `roots` is made
    /// again from the patched files, takes over what its old objects
    /// held, and replaces the old root, which is destroyed. `swap` is
    /// called with (old, new) for each root once all of them stand and
    /// before any old one goes: where the host moves whatever points at
    /// the root (a window's content, its own list of roots).
    ///
    /// What a script's `incubateObject` is still making is finished first,
    /// so that a full reload has it on record to make again. On `Err`
    /// nothing else has changed: the old objects, files and generation
    /// are as they were, and [`Engine::last_reload_error`] says why.
    ///
    /// Roots marked with [`Engine::remake_on_reload`] are made again with
    /// them; [`ReloadOutcome::roots`] names only the ones given here. What
    /// a root is made with (its owner, its properties) is translated to
    /// what goes on for it; a given root whose owner goes with nothing
    /// going on for it is made with none. Each root is made after those it
    /// is made with (see [`Engine::remake_on_reload`]); a value that still
    /// names what is still to be made, an initial property among them, is
    /// given once every root, and what scripts made under them, stands.
    /// [`ReloadOutcome::roots`] keeps the order of `roots`, whatever order
    /// the roots were made in.
    ///
    /// Call it between frames, outside any batch, with roots made by
    /// [`Engine::create_from_url`] while tracking was on.
    pub fn reload(
        &self,
        patch: &ReloadPatch,
        roots: &[ObjectId],
        swap: &mut dyn FnMut(&Engine, ObjectId, ObjectId),
    ) -> Result<ReloadOutcome, ReloadError> {
        let st = &self.inner.reload;
        if !st.tracking.get() {
            return Err(ReloadError::NotTracking);
        }
        if patch.base != st.generation.get() {
            return Err(ReloadError::Stale {
                patch: patch.base,
                engine: st.generation.get(),
            });
        }
        let marked = self.reload_marked(roots);
        let mut plan: Vec<(ObjectId, Request, Rc<str>)> =
            Vec::with_capacity(roots.len() + marked.len());
        for &root in roots {
            match self.reload_origin(root) {
                Some((o, p)) => plan.push((root, o, p)),
                None => return Err(ReloadError::UnknownRoot(root)),
            }
        }
        // A marked root was one a reload can make again when it was marked,
        // and stays one while it stands.
        for &root in &marked {
            if let Some((o, p)) = self.reload_origin(root) {
                plan.push((root, o, p));
            }
        }
        let plan = self.reload_order(plan);
        let all: Vec<ObjectId> = plan.iter().map(|(root, ..)| *root).collect();
        *st.pending.borrow_mut() = None;
        if let Some(mut done) = self.reload_in_place(patch, &all) {
            done.roots = in_given_order(roots, &done.roots);
            self.recount_modules();
            return Ok(done);
        }
        // What a script asked to be made later is made now, so that it is
        // on record to be made again with the rest.
        self.finish_scripted_incubations();
        let mut phases = Phases::start();
        let mut pending = self.reload_snapshot(patch);
        pending.old_roots = plan.iter().map(|(root, ..)| *root).collect();
        pending.unmade = pending.old_roots.clone();
        phases.mark("snapshot");
        let old: HashSet<ObjectId> = st.info.borrow().keys().copied().collect();
        let saved = self.reload_patch_loader(patch, true)?;
        phases.mark("loader");
        st.epoch.set(st.epoch.get() + 1);
        st.tree.set(st.tree.get() + 1);
        st.numbered.borrow_mut().clear();
        *st.pending.borrow_mut() = Some(pending);
        // The old tree hears nothing of the new one being made beside it.
        *st.muted.borrow_mut() = old;
        st.muting.set(true);

        let mut made: Vec<(ObjectId, ObjectId)> = Vec::with_capacity(plan.len());
        let mut failure = None;
        // A root waits while its owner, scope or a required property is
        // still to be made: a root after it in the plan, or what a script
        // made under one, which is made again after each pass.
        let mut waiting: Vec<usize> = (0..plan.len()).collect();
        let mut force = false;
        'make: while !waiting.is_empty() {
            let mut still = Vec::with_capacity(waiting.len());
            let mut moved = false;
            for (n, &i) in waiting.iter().enumerate() {
                let (old_root, origin, path) = &plan[i];
                // A root the host shows stays one, with no owner; a marked
                // root goes with its owner.
                let given = roots.contains(old_root);
                // When no root moved on in the last pass, they wait for
                // each other: the first is made with what stands.
                let (again, later) =
                    match self.reload_again(*old_root, origin, given, force && n == 0) {
                        Again::Wait => {
                            still.push(i);
                            continue;
                        }
                        Again::Goes => {
                            if let Some(p) = st.pending.borrow_mut().as_mut() {
                                p.unmade.remove(old_root);
                            }
                            moved = true;
                            continue;
                        }
                        Again::Make(again, later) => (again, later),
                    };
                if let Some(p) = st.pending.borrow_mut().as_mut() {
                    p.unmade.remove(old_root);
                }
                moved = true;
                let how = again.how.clone();
                *st.forced.borrow_mut() = Some(path.clone());
                // The window keeps its singletons.
                self.singleton_scope_adopt(*old_root);
                match self.make(again) {
                    Ok((new, _)) => {
                        if !later.is_empty()
                            && let Some(p) = st.pending.borrow_mut().as_mut()
                        {
                            p.later_given.push((new, later, how));
                        }
                        made.push((*old_root, new));
                    }
                    Err(e) => {
                        failure = Some(e);
                        break 'make;
                    }
                }
            }
            st.forced.borrow_mut().take();
            self.singleton_scope_adopt_none();
            // What a script made under a root is made again before what was
            // kept back is given: a value may name it, and a root may be
            // made under it.
            moved |= self.reload_remake_scripted() > 0;
            force = !moved;
            waiting = still;
        }
        st.forced.borrow_mut().take();
        self.singleton_scope_adopt_none();
        phases.mark("make");

        if failure.is_none() {
            if let Some(p) = st.pending.borrow_mut().as_mut() {
                p.settled = true;
            }
            failure = self.reload_give_later().err();
        }
        if let Some(e) = failure {
            // Nothing of the attempt is to be heard, also not that it ends.
            st.muted_all.set(true);
            for (_, new) in &made {
                self.destroy_now(*new);
            }
            st.muted_all.set(false);
            st.muting.set(false);
            st.muted.borrow_mut().clear();
            // What scripts made is on record again, to be made again by
            // the next reload.
            let taken = st
                .pending
                .borrow_mut()
                .take()
                .map(|p| p.scripted_taken)
                .unwrap_or_default();
            for (old, asked) in taken {
                if self.is_alive(old) {
                    st.asked.borrow_mut().insert(old, asked);
                }
            }
            st.tree.set(st.tree.get() - 1);
            st.numbered.borrow_mut().clear();
            self.reload_restore_loader(saved);
            // The attempt put its own objects at the old ones' paths.
            let tree = st.tree.get();
            let mut by_path = st.by_path.borrow_mut();
            by_path.clear();
            for (id, i) in st.info.borrow().iter() {
                if i.tree == tree {
                    by_path.insert(i.path.clone(), *id);
                }
            }
            drop(by_path);
            let fault = self.reload_fault(&e);
            *st.last_error.borrow_mut() = Some(fault.clone());
            return Err(ReloadError::Failed(fault));
        }

        phases.mark("scripted");
        for (old_root, new) in &made {
            self.singleton_scope_moved(*old_root, *new);
            // The mark moves before the host or the application hears of
            // the new root, which either may mark again or destroy.
            let told = {
                let mut remade = st.remade.borrow_mut();
                remade.iter_mut().find(|(r, _)| r == old_root).map(|m| {
                    m.0 = *new;
                    Rc::clone(&m.1)
                })
            };
            // A root the host gives as well hears of it from the host's
            // `swap` only: once is what moving it into its window takes.
            if roots.contains(old_root) {
                swap(self, *old_root, *new);
            } else if let Some(told) = told {
                (told.borrow_mut())(self, *old_root, *new);
            }
        }
        phases.mark("swap");
        // An object that goes on is not told that it is destroyed; one
        // that is gone from the file is.
        let going_on: HashSet<ObjectId> = st
            .pending
            .borrow()
            .as_ref()
            .map(|p| p.counterpart.keys().copied().collect())
            .unwrap_or_default();
        *st.muted.borrow_mut() = going_on;
        // Before they go: a binding on an object that outlives the tree
        // runs again as its objects are destroyed.
        self.reload_note_forwards();
        phases.mark("forwards");
        for (old_root, _) in &made {
            self.destroy_now(*old_root);
        }
        self.reload_sweep();
        phases.mark("destroy");
        st.muting.set(false);
        st.muted.borrow_mut().clear();
        st.generation.set(patch.generation);
        *st.last_error.borrow_mut() = None;
        drop(saved);
        // The replaced files' types are held by nothing now but the
        // prototypes made for them, which would pile up reload by reload.
        #[cfg(feature = "js")]
        if let Some(js) = self.inner.js.borrow().clone() {
            js.release_unused_types();
        }
        phases.mark("types");
        self.recount_modules();
        phases.done();
        let pending = st.pending.borrow();
        let p = pending.as_ref();
        Ok(ReloadOutcome {
            generation: patch.generation,
            roots: in_given_order(roots, &made),
            kept: p.map_or(0, |p| p.kept.len()),
            fresh: p.map_or(0, |p| p.fresh),
            remounted: p.map_or(0, |p| p.remounted.len()),
        })
    }

    /// What a reload keeps of `req` to ask for its object again, once it is
    /// made: a file's root, or what a script asks for under an object.
    /// `None` when nothing is tracked or the object is not made again.
    pub(super) fn reload_asked(&self, req: &mut Request) -> Option<Request> {
        if !self.inner.reload.tracking.get() {
            return None;
        }
        match (&req.source, req.by) {
            (Source::Url(_), _) => return Some(req.copy()),
            (Source::Component { .. }, By::Script) if req.parent.is_some() => {}
            _ => return None,
        }
        // A remake runs no script to take the call's place from: it is
        // taken now, while the call runs, as incubateObject takes its own.
        // Only a path can name what an object lacks, so only a call given
        // one pays for the stack.
        if matches!(req.how, Initial::Created(None))
            && req.props.iter().any(|(n, _)| n.contains('.'))
        {
            req.how = Initial::Created(self.caller().map(Box::new));
        }
        let mut record = req.copy();
        // What the component makes now; the job asking makes what it
        // makes when its turn comes.
        if let Source::Component {
            component,
            template: t @ None,
        } = &mut record.source
        {
            *t = Some(self.component_template(*component).ok()?);
        }
        Some(record)
    }

    /// `obj` was made as `record` asks ([`Engine::reload_asked`]).
    pub(super) fn reload_note_asked(&self, obj: ObjectId, record: Request) {
        let st = &self.inner.reload;
        if !self.is_alive(obj) {
            return;
        }
        // Only a script's are made again in order; a file's root takes no
        // number, which would move the paths of the roots made after it.
        let serial = if record.remade_as_script() {
            st.serial.set(st.serial.get() + 1);
            st.serial.get()
        } else {
            0
        };
        st.asked.borrow_mut().insert(
            obj,
            Asked {
                serial,
                request: record,
            },
        );
    }

    /// The objects scripts made under objects of the old tree, made again
    /// under the ones that go on for their parents, at the same paths, so
    /// that they take what the old ones held and a script that holds an
    /// old one reaches the new. One whose parent is not of the tree stays
    /// as it is; one whose parent is gone goes with it. One whose parent is
    /// still to be made stays on record for the next pass. Returns how many
    /// were made again.
    fn reload_remake_scripted(&self) -> usize {
        let st = &self.inner.reload;
        let mut all: Vec<(ObjectId, Asked)> = st
            .asked
            .borrow_mut()
            .extract_if(|_, a| a.request.remade_as_script())
            .collect();
        all.sort_by_key(|(_, s)| s.serial);
        let tree = st.tree.get();
        let mut remade = 0;
        for (old, s) in all {
            let path = st
                .info
                .borrow()
                .get(&old)
                .filter(|i| i.tree != tree)
                .map(|i| i.path.clone());
            let counterpart = |o: ObjectId| {
                st.pending
                    .borrow()
                    .as_ref()
                    .and_then(|p| p.counterpart.get(&o).copied())
            };
            let (Some(path), Some(parent)) = (path, s.request.parent.and_then(counterpart)) else {
                if self.is_alive(old) {
                    st.asked.borrow_mut().insert(old, s);
                }
                continue;
            };
            let req = s.request.copy();
            // Off the record while it is made again; put back if the
            // reload fails after this.
            if let Some(p) = st.pending.borrow_mut().as_mut() {
                p.scripted_taken.push((old, s));
            }
            let Source::Component {
                component,
                template: Some(template),
            } = &req.source
            else {
                continue;
            };
            // A component declared in a file is the one that goes on for
            // it; one made from a file's address is made from the file as
            // it is now.
            let again = match counterpart(*component) {
                Some(c) => match self.component_template(c) {
                    Ok(t) => Request::component_from(c, t),
                    Err(_) => continue,
                },
                None if template.outer.is_none() => {
                    Request::component_from(*component, self.fresh_template(template))
                }
                None => continue,
            };
            let props: Vec<(String, Value)> = req
                .props
                .iter()
                .filter_map(|(k, v)| self.reload_translate(v.clone()).map(|v| (k.clone(), v)))
                .collect();
            *st.forced.borrow_mut() = Some(path);
            let made = self.make(
                again
                    .parent(Some(parent))
                    .props(props, req.how.clone())
                    .by(By::Script),
            );
            st.forced.borrow_mut().take();
            match made {
                // What its call's properties would keep back now is not
                // made again either (`Component::create_object`).
                Ok((o, settled)) if settled.withheld => {
                    if let Some(unset) = settled.unset {
                        self.warn(unset.to_string());
                    }
                    self.destroy_now(o);
                }
                Ok(_) => remade += 1,
                Err(e) => self.warn(format!("{e}")),
            }
        }
        remade
    }

    /// `template` made from its file as the files are now: a reload
    /// replaced the file a `Component` was made from by address.
    pub(crate) fn fresh_template(&self, template: &Rc<Template>) -> Rc<Template> {
        if template.outer.is_some()
            || template.context.is_some()
            || !self.inner.reload.tracking.get()
        {
            return template.clone();
        }
        let Ok(now) = self.load_file(&template.file.key) else {
            return template.clone();
        };
        if Rc::ptr_eq(&now, &template.file) {
            return template.clone();
        }
        let def = template.file.ir.component(template.comp);
        let inline =
            matches!(def.kind, ljos_ir::ComponentKind::Inline).then_some(def.name.as_str());
        let Some(comp) = now.find_component(inline) else {
            return template.clone();
        };
        Rc::new(Template {
            file: now,
            comp,
            outer: None,
            context: None,
        })
    }

    fn reload_note_forwards(&self) {
        let st = &self.inner.reload;
        let pending = st.pending.borrow();
        let Some(p) = pending.as_ref() else { return };
        let mut forwards = st.forwards.borrow_mut();
        for (to, _) in forwards.values_mut() {
            if let Some(new) = p.counterpart.get(to) {
                *to = *new;
            }
        }
        forwards.retain(|_, (to, _)| self.is_alive(*to));
        // Only a script holds a replaced object.
        #[cfg(feature = "js")]
        self.reload_forward_held(p, &mut forwards);
    }

    #[cfg(feature = "js")]
    fn reload_forward_held(
        &self,
        p: &Pending,
        forwards: &mut HashMap<ObjectId, (ObjectId, Rc<OldMembers>)>,
    ) {
        let Some(js) = self.inner.js.borrow().clone() else {
            return;
        };
        // Names, not the type: a type held here would keep its script
        // prototype from being released.
        let mut by_type: HashMap<*const MetaObject, Rc<OldMembers>> = HashMap::default();
        for (old, new) in &p.counterpart {
            if !js.seen(*old) {
                continue;
            }
            let Some(meta) = self.meta_of(*old) else {
                continue;
            };
            let members = by_type
                .entry(&*meta as *const MetaObject)
                .or_insert_with(|| {
                    Rc::new(OldMembers {
                        props: (0..meta.properties.len() as u32)
                            .filter_map(|p| meta.prop_name(PropIndex(p)))
                            .collect(),
                        methods: meta.methods.iter().map(|m| m.name.clone()).collect(),
                    })
                });
            forwards.insert(*old, (*new, members.clone()));
        }
    }

    /// How many replaced objects a script may still hold, each reaching
    /// the object that went on for it.
    pub fn reload_forward_count(&self) -> usize {
        self.inner.reload.forwards.borrow().len()
    }

    /// Whether `obj` is there to make objects (a `Component`) or to give a
    /// model its rows (a `ListElement`), holding no state of its own.
    fn reload_template(&self, obj: ObjectId) -> bool {
        self.meta_of(obj).is_some_and(|m| {
            m.is::<crate::qtqml::Component>() || m.is::<crate::listmodel::ListElement>()
        })
    }

    #[cfg(feature = "js")]
    /// Scripts let go of `objs`: a replaced one among them is reached no
    /// more. Every full reload replaces every object, so the forwards
    /// would otherwise grow by a tree each time.
    pub(crate) fn reload_let_go(&self, objs: &[u64]) {
        let st = &self.inner.reload;
        let Ok(mut forwards) = st.forwards.try_borrow_mut() else {
            return;
        };
        if forwards.is_empty() {
            return;
        }
        let js = self.inner.js.borrow().clone();
        for o in objs {
            let old = crate::js::u64_to_obj(*o);
            // A wrapper made again for it since still reaches it.
            if !js.as_ref().is_some_and(|js| js.seen(old)) {
                forwards.remove(&old);
            }
        }
    }

    /// The object that went on for `old`, which a reload replaced, with
    /// the names of `old`'s members; `None` for a live object or while reloads are not
    /// tracked.
    pub(crate) fn reload_forwarded(&self, old: ObjectId) -> Option<(ObjectId, Rc<OldMembers>)> {
        let st = &self.inner.reload;
        if !st.tracking.get() || self.is_alive(old) {
            return None;
        }
        let forwards = st.forwards.borrow();
        let (new, names) = forwards.get(&old)?;
        self.is_alive(*new).then(|| (*new, names.clone()))
    }

    /// Reads the old tree: what each object would carry, and what the
    /// patch says was edited.
    fn reload_snapshot(&self, patch: &ReloadPatch) -> Pending {
        let st = &self.inner.reload;
        let mut pending = Pending::default();
        for f in &patch.files {
            pending
                .changed_files
                .insert(f.file.file.as_str().to_owned());
        }
        for op in &patch.ops {
            match op {
                ReloadOp::PropertyChanged {
                    file,
                    object,
                    property,
                } => {
                    pending
                        .changed
                        .entry((file.clone(), object.clone()))
                        .or_default()
                        .push(property.clone());
                    if let Some(parent) = object.parent() {
                        pending.children_changed.insert((file.clone(), parent));
                    }
                }
                ReloadOp::ObjectAdded { file, object }
                | ReloadOp::ObjectRemoved { file, object } => {
                    if let Some(parent) = object.parent() {
                        pending.children_changed.insert((file.clone(), parent));
                    }
                }
                ReloadOp::ObjectMoved { file, from, to } => {
                    for key in [from, to] {
                        if let Some(parent) = key.parent() {
                            pending.children_changed.insert((file.clone(), parent));
                        }
                    }
                }
                _ => {}
            }
        }
        let objects: Vec<(ObjectId, Rc<str>, Rc<str>)> = st
            .info
            .borrow()
            .iter()
            .map(|(id, i)| (*id, i.path.clone(), i.print.clone()))
            .collect();
        let state_props = st.state_props.borrow().clone();
        let migrators = st.migrators.borrow().clone();
        for (obj, path, print) in objects {
            // One on its way out whose place another took (a row made
            // again) has nothing to carry.
            if st.by_path.borrow().get(&path).is_some_and(|o| *o != obj) {
                continue;
            }
            let Some(Taken { values, native }) = self.reload_take(obj, &state_props, &migrators)
            else {
                continue;
            };
            pending.snaps.insert(
                path,
                Snap {
                    old: obj,
                    print,
                    values,
                    native,
                    taker: None,
                },
            );
        }
        pending
    }

    /// What `obj` holds that a reload carries to the object that goes on
    /// for it: what scripts assigned, the registered state properties
    /// that left their default, and what its migrators keep.
    pub(super) fn reload_take(
        &self,
        obj: ObjectId,
        state_props: &[(String, String)],
        migrators: &[Rc<Migrator>],
    ) -> Option<Taken> {
        let st = &self.inner.reload;
        let meta = self.meta_of(obj)?;
        let mut values: Vec<Carried> = Vec::new();
        let assigned = st.assigned.borrow().get(&obj).cloned().unwrap_or_default();
        for prop in assigned {
            if let Some(c) = self.reload_carry(obj, &meta, prop, true) {
                values.push(c);
            }
        }
        for (ty, name) in state_props {
            if !(ty.is_empty() || meta.inherits_name(ty)) {
                continue;
            }
            let Some(prop) = meta.property_index(name) else {
                continue;
            };
            if meta
                .prop_name(prop)
                .is_some_and(|n| values.iter().any(|c| c.name == n))
            {
                continue;
            }
            if self
                .provenance(obj, prop)
                .is_none_or(|p| p == Provenance::Default)
            {
                continue;
            }
            if let Some(c) = self.reload_carry(obj, &meta, prop, false) {
                values.push(c);
            }
        }
        let mut native = Vec::new();
        for (i, m) in migrators.iter().enumerate() {
            if meta.inherits(m.meta)
                && let Some(state) = (m.snapshot)(self, obj)
            {
                native.push((i, state));
            }
        }
        Some(Taken { values, native })
    }

    fn reload_carry(
        &self,
        obj: ObjectId,
        meta: &MetaRef,
        prop: PropIndex,
        script: bool,
    ) -> Option<Carried> {
        let info = meta.property(prop)?;
        if info.is_alias() || info.flags.contains(PropertyFlags::GROUP) || self.is_bound(obj, prop)
        {
            return None;
        }
        // What an override holds (a state, a `Binding`) is not the
        // property's own value: carried, it would be what the property goes
        // back to when the new file's state lets go of it.
        if self.has_override(obj, prop) {
            return None;
        }
        // An object it holds is put right for the new tree when the value
        // is given back (`reload_adopt`).
        let value = self.untrack(|| self.read(obj, prop));
        Some(Carried {
            name: meta.prop_name(prop)?,
            ty: info.ty.clone(),
            value,
            script,
        })
    }

    /// Without `clear_metas` the types made for objects of the files stay:
    /// the patch declares nothing anew (in_place.rs).
    fn reload_patch_loader(
        &self,
        patch: &ReloadPatch,
        clear_metas: bool,
    ) -> Result<SavedLoader, ReloadError> {
        let st = &self.inner.reload;
        let mut l = self.inner.loader.borrow_mut();
        let current = l.source.clone().ok_or(ReloadError::NoSource)?;
        let previous = st.overlay.borrow_mut().take();
        let ours = previous
            .as_ref()
            .is_some_and(|o| core::ptr::addr_eq(Rc::as_ptr(&o.installed), Rc::as_ptr(&current)));
        let (base, mut files) = match &previous {
            Some(o) if ours => (o.base.clone(), o.files.clone()),
            // The host gave the engine other files since.
            _ => (current.clone(), HashMap::default()),
        };
        for f in &patch.files {
            files.insert(
                f.file.file.as_str().to_owned(),
                Some(Arc::new(f.file.clone())),
            );
        }
        for key in &patch.removed {
            files.insert(key.clone(), None);
        }
        let saved = SavedLoader {
            source: current,
            files: l.files.clone(),
            metas: l
                .files
                .values()
                .map(|f| (f.clone(), f.metas.borrow().clone()))
                .collect(),
            overlay: previous,
            stood_in: l.stood_in.clone(),
        };
        for f in &patch.files {
            l.files.remove(f.file.file.as_str());
        }
        for key in &patch.removed {
            l.files.remove(key);
        }
        // The type made for an object of an unchanged file may derive
        // from one of a changed file.
        if clear_metas {
            for f in l.files.values() {
                f.metas.borrow_mut().clear();
                f.unlink();
            }
        }
        let installed: Rc<dyn ComponentSource> = Rc::new(PatchedSource {
            base: base.clone(),
            files: files.clone(),
        });
        l.source = Some(installed.clone());
        *st.overlay.borrow_mut() = Some(Overlay {
            installed,
            base,
            files,
        });
        drop(l);
        // A singleton is no root: it is remade when its file is another.
        self.singletons_sources_changed();
        Ok(saved)
    }

    fn reload_restore_loader(&self, saved: SavedLoader) {
        let mut l = self.inner.loader.borrow_mut();
        l.source = Some(saved.source);
        l.files = saved.files;
        for (file, metas) in saved.metas {
            *file.metas.borrow_mut() = metas;
            file.unlink();
        }
        l.stood_in = saved.stood_in;
        *self.inner.reload.overlay.borrow_mut() = saved.overlay;
        drop(l);
        self.singletons_sources_changed();
    }

    /// `e` as a place and a message. The engine's errors about a file
    /// start with `url:line:column: ` or `url: `. Public for a host that
    /// makes a root itself and shows why it could not.
    pub fn reload_fault(&self, e: &EngineError) -> ReloadFault {
        let text = e.to_string();
        for (i, _) in text.match_indices(": ") {
            let head = &text[..i];
            let message = text[i + 2..].to_owned();
            let mut parts = head.rsplitn(3, ':');
            let (column, line, url) = (parts.next(), parts.next(), parts.next());
            if let (Some(c), Some(l), Some(url)) = (column, line, url)
                && let (Ok(column), Ok(line)) = (c.parse::<u32>(), l.parse::<u32>())
            {
                let dialect = ljos_ir::Dialect::of(url).unwrap_or_default();
                return ReloadFault {
                    file: dialect.file_name(&self.url_key(url)),
                    line,
                    column,
                    message,
                };
            }
            if let Some(dialect) = ljos_ir::Dialect::of(head) {
                return ReloadFault {
                    file: dialect.file_name(&self.url_key(head)),
                    line: 0,
                    column: 0,
                    message,
                };
            }
        }
        ReloadFault {
            file: String::new(),
            line: 0,
            column: 0,
            message: text,
        }
    }

    // ------------------------------------------------- hooks of creation

    /// Whether a QML handler that dies with `scope` is to stay silent
    /// now.
    pub(crate) fn reload_muted(&self, scope: ObjectId) -> bool {
        let st = &self.inner.reload;
        st.muting.get() && (st.muted_all.get() || st.muted.borrow().contains(&scope))
    }

    /// A script assigned `prop` of `obj`.
    pub(crate) fn reload_note_assigned(&self, obj: ObjectId, prop: PropIndex) {
        let st = &self.inner.reload;
        let (obj, prop) = self.redirect(obj, prop);
        if !st.info.borrow().contains_key(&obj) {
            return;
        }
        let mut assigned = st.assigned.borrow_mut();
        let props = assigned.entry(obj).or_default();
        if !props.contains(&prop) {
            props.push(prop);
        }
    }

    /// Keeps what a native type binds `prop` of `obj` to when not given
    /// it, while a reload may take a given value away.
    pub(crate) fn reload_default(&self, obj: ObjectId, prop: PropIndex, f: &DefaultBinding) {
        if self.inner.reload.tracking.get() {
            self.inner
                .reload
                .defaults
                .borrow_mut()
                .insert((obj, prop), f.clone());
        }
    }

    /// What a native type binds `prop` of `obj` to when not given it.
    pub(crate) fn reload_default_of(
        &self,
        obj: ObjectId,
        prop: PropIndex,
    ) -> Option<DefaultBinding> {
        self.inner
            .reload
            .defaults
            .borrow()
            .get(&(obj, prop))
            .cloned()
    }

    /// Objects are gone.
    pub(crate) fn reload_forget(&self, dead: &[ObjectId]) {
        let st = &self.inner.reload;
        st.numbered.borrow_mut().clear();
        let mut info = st.info.borrow_mut();
        if info.is_empty() {
            return;
        }
        let mut by_path = st.by_path.borrow_mut();
        let mut assigned = st.assigned.borrow_mut();
        let mut asked = st.asked.borrow_mut();
        let mut given = st.given.borrow_mut();
        let mut defaults = st.defaults.borrow_mut();
        for id in dead {
            if let Some(i) = info.remove(id)
                && by_path.get(&i.path) == Some(id)
            {
                by_path.remove(&i.path);
            }
            assigned.remove(id);
            asked.remove(id);
            given.remove(id);
        }
        if !defaults.is_empty() {
            let dead: HashSet<&ObjectId> = dead.iter().collect();
            defaults.retain(|(id, _), _| !dead.contains(id));
        }
        drop((info, by_path, assigned, asked, given, defaults));
    }

    /// Runs `f` with nothing that dies in it heard while a reload makes
    /// the new tree: a creation of it that fails never was
    /// ([`Engine::discard_creation`]).
    pub(crate) fn reload_hushed<R>(&self, f: impl FnOnce() -> R) -> R {
        let st = &self.inner.reload;
        if !st.muting.get() || st.muted_all.get() {
            return f();
        }
        st.muted_all.set(true);
        let r = f();
        st.muted_all.set(false);
        r
    }

    /// Says that `root` is the delegate of `row`, before its paths are
    /// given.
    pub(crate) fn reload_note_row(&self, root: ObjectId, row: usize) {
        let st = &self.inner.reload;
        if st.tracking.get() {
            st.rows.borrow_mut().insert(root, row as i64);
        }
    }

    /// The row a delegate is made for.
    fn reload_row(&self, root: ObjectId, ctx: ContextId) -> Option<i64> {
        let v = self.untrack(|| {
            self.context_name(ctx, "index").or_else(|| {
                let p = self.meta_of(root)?.property_index("index")?;
                Some(self.read(root, p))
            })
        })?;
        match v {
            Value::Int(n) => Some(i64::from(n)),
            Value::Real(n) if n.is_finite() => Some(n as i64),
            _ => None,
        }
    }

    /// Gives the objects of the tree of `top` the paths they now have,
    /// after a reload in place added objects to it or removed some: the
    /// next reload finds them by those.
    pub(super) fn reload_repath(&self, top: &Rc<Instance>) {
        let st = &self.inner.reload;
        let Some(root) = top.objects.first() else {
            return;
        };
        let Some((prefix, tree)) = st.info.borrow().get(root).map(|i| (i.path.clone(), i.tree))
        else {
            return;
        };
        let mut walk = Walk::default();
        walk.instance(top, &prefix, true);
        let mut info = st.info.borrow_mut();
        let mut by_path = st.by_path.borrow_mut();
        for id in &walk.order {
            let Some(path) = walk.path.remove(id) else {
                continue;
            };
            let print = walk.print.remove(id).unwrap_or_default();
            if let Some(i) = info.get(id) {
                if *i.path == *path && *i.print == *print {
                    continue;
                }
                if by_path.get(&i.path) == Some(id) {
                    by_path.remove(&i.path);
                }
            }
            let path: Rc<str> = Rc::from(path);
            by_path.insert(path.clone(), *id);
            info.insert(
                *id,
                Info {
                    path,
                    print: Rc::from(print),
                    tree,
                },
            );
        }
    }

    /// Gives the objects of a creation their paths, once they exist and
    /// before anything of them runs, and says which of them go on for an
    /// object of the old tree. A `scripted` root is given a path of its
    /// own beside the ones made before it from the same component under
    /// the same parent.
    pub(super) fn reload_assign(&self, cr: &Creation, root: ObjectId, scripted: bool) {
        let st = &self.inner.reload;
        if !st.tracking.get() {
            return;
        }
        let noted = st.rows.borrow_mut().remove(&root);
        let Some(top) = cr.top.clone() else {
            return;
        };
        self.reload_note_instances(&top);
        let forced = st.forced.borrow_mut().take();
        let above = self
            .owner(root)
            .and_then(|p| st.info.borrow().get(&p).map(|i| i.path.clone()));
        let mut root_path: String = match (forced, above) {
            (Some(p), _) => p.to_string(),
            (None, Some(above)) => {
                let def = top.file.ir.component(top.comp);
                let mut s = format!("{above}~{}|{}", top.file.key, def.id);
                if let Some(row) = noted.or_else(|| self.reload_row(root, top.context)) {
                    let _ = write!(s, "[{row}]");
                }
                s
            }
            (None, None) => {
                st.serial.set(st.serial.get() + 1);
                format!("@{}", st.serial.get())
            }
        };
        let tree = st.tree.get();
        // Two objects made from one component under one owner by a view
        // cannot be told apart: the later ones are not carried. A script's
        // are told apart by the order they were made in. One on its way
        // out (a row made again) gives its place up.
        let taken = |path: &str| {
            let by_path = st.by_path.borrow();
            let info = st.info.borrow();
            by_path.get(path).is_some_and(|other| {
                *other != root
                    && info.get(other).is_some_and(|i| i.tree == tree)
                    && self.is_alive(*other)
                    && !self.doomed(*other)
            })
        };
        if taken(&root_path) {
            if !scripted {
                return;
            }
            let base = core::mem::take(&mut root_path);
            let mut n = st
                .numbered
                .borrow()
                .get(base.as_str())
                .copied()
                .unwrap_or(2);
            root_path.reserve(base.len() + 4);
            loop {
                root_path.clear();
                root_path.push_str(&base);
                let _ = write!(root_path, "*{n}");
                if !taken(&root_path) {
                    break;
                }
                n += 1;
            }
            st.numbered.borrow_mut().insert(base, n + 1);
        }
        let mut walk = Walk::default();
        walk.instance(&top, &root_path, true);
        let owners: Vec<Option<ObjectId>> = walk.order.iter().map(|o| self.owner(*o)).collect();
        let mut pending = st.pending.borrow_mut();
        let mut info = st.info.borrow_mut();
        let mut by_path = st.by_path.borrow_mut();
        for (id, owner) in walk.order.iter().zip(owners) {
            let Some(path) = walk.path.remove(id) else {
                continue;
            };
            let path: Rc<str> = Rc::from(path);
            let print: Rc<str> = Rc::from(walk.print.remove(id).unwrap_or_default());
            if let Some(p) = pending.as_mut() {
                let below = owner.is_some_and(|o| p.remounted.contains(&o));
                let reset = walk.reset.contains(id);
                let free = |s: &Snap| s.taker.is_none_or(|t| self.doomed(t));
                match p.snaps.get_mut(&path) {
                    _ if below => {
                        p.remounted.insert(*id);
                    }
                    Some(s) if !reset && free(s) && s.print == print => {
                        if let Some(gone) = s.taker.replace(*id) {
                            p.kept.remove(&gone);
                        }
                        p.counterpart.insert(s.old, *id);
                        p.kept.insert(*id, path.clone());
                    }
                    Some(s) if free(s) => {
                        p.remounted.insert(*id);
                    }
                    None if reset => {
                        p.remounted.insert(*id);
                    }
                    // Often gone once it was used (a style's part made,
                    // a model's rows read): nothing in the old tree to go
                    // on for, and nothing lost.
                    _ if self.reload_template(*id) => {}
                    _ => p.fresh += 1,
                }
            }
            by_path.insert(path.clone(), *id);
            info.insert(*id, Info { path, print, tree });
        }
    }

    /// A carried value with its objects of the old tree swapped for the
    /// ones that go on for them (see [`translate`]); `None` when it is an
    /// object that is gone. An object made later than the one the value
    /// goes to (a delegate) is not known yet, and counts as gone. For a
    /// [`Migrate`] whose state holds objects; valid until
    /// [`Engine::finish_reload`].
    pub fn reload_translate(&self, v: Value) -> Option<Value> {
        let st = &self.inner.reload;
        let tree = st.tree.get();
        let pending = st.pending.borrow();
        let info = st.info.borrow();
        // An object of an earlier making that no root being made again
        // owns (a singleton's) outlives the reload as it is.
        let goes = |o: ObjectId| {
            let Some(p) = pending.as_ref() else {
                return false;
            };
            let mut cur = Some(o);
            while let Some(c) = cur {
                if p.old_roots.contains(&c) {
                    return true;
                }
                cur = self.owner(c);
            }
            false
        };
        let new_for = |o: ObjectId| {
            if let Some(new) = pending.as_ref().and_then(|p| p.counterpart.get(&o)) {
                return Some(Some(*new));
            }
            info.get(&o)
                .filter(|i| i.tree != tree && goes(o))
                .map(|_| None)
        };
        // The list of the same name: the file may have moved it.
        let list_on = |old: ObjectId, prop: PropIndex, new: ObjectId| {
            let named = self.meta_of(old)?.prop_name(prop)?;
            let prop = self.meta_of(new)?.prop_named(&named)?;
            self.held_list_value(new, prop)
        };
        translate(v, &|o| self.is_alive(o), &new_for, &list_on)
    }

    /// Gives the kept objects of a creation what their old objects held,
    /// before the creation completes. Returns the kept objects: they do
    /// not run `Component.onCompleted`.
    pub(super) fn reload_adopt(&self, cr: &Creation) -> HashSet<ObjectId> {
        let st = &self.inner.reload;
        if !st.tracking.get() || st.pending.borrow().is_none() {
            return HashSet::default();
        }
        type Work = (ObjectId, Vec<Carried>, Vec<(usize, Box<dyn Any>)>);
        let mut work: Vec<Work> = Vec::new();
        // (the object's place in the instance, the edited properties as
        // written)
        let mut edited: Vec<(Rc<Instance>, usize, Vec<String>)> = Vec::new();
        let mut inside_edited: HashSet<ObjectId> = HashSet::default();
        // (old, new) for each kept object
        let mut pairs: Vec<(ObjectId, ObjectId)> = Vec::new();
        {
            let mut pending = st.pending.borrow_mut();
            let Some(p) = pending.as_mut() else {
                return HashSet::default();
            };
            for o in &cr.all {
                let Some(path) = p.kept.get(o) else { continue };
                if let Some(s) = p.snaps.get_mut(path) {
                    // Cloned: an object made again for the same place
                    // takes them too.
                    work.push((*o, s.values.clone(), core::mem::take(&mut s.native)));
                    pairs.push((s.old, *o));
                }
            }
            if work.is_empty() {
                return HashSet::default();
            }
            for u in &cr.units {
                if !p.changed_files.contains(&u.inst.file.key) {
                    continue;
                }
                let key = (
                    u.inst.file.key.clone(),
                    u.inst.file.ir.object_key(ObjRef {
                        component: u.inst.comp,
                        object: ObjIdx(u.obj as u32),
                    }),
                );
                let id = u.inst.objects[u.obj];
                if p.children_changed.contains(&key) {
                    inside_edited.insert(id);
                }
                if let Some(props) = p.changed.get(&key) {
                    edited.push((u.inst.clone(), u.obj, props.clone()));
                }
            }
        }
        // The file's word for a property it declares differently now.
        let mut skip: HashSet<(ObjectId, PropIndex)> = HashSet::default();
        for (inst, at, props) in edited {
            let id = inst.objects[at];
            let given = &inst.file.ir.component(inst.comp).objects[at];
            let old = pairs.iter().find(|(_, new)| *new == id).map(|p| p.0);
            for written in props {
                let mut path: Vec<ljos_ir::Text> =
                    written.split('.').map(ljos_ir::Text::from).collect();
                let Some(name) = path.pop() else { continue };
                let known = path.is_empty()
                    || self
                        .meta_of(id)
                        .is_some_and(|m| m.property_index(&path[0]).is_some())
                    || self.property_index(id, &written).is_ok();
                if !known {
                    // An attached property: what attached objects hold is
                    // not carried at all.
                    continue;
                }
                if let Ok(t) = self.untrack(|| self.member_target(Some(&inst), id, &path, &name)) {
                    // The property the file declared over its base's is
                    // gone: that says nothing of the base's, unless the
                    // file gives it a value in its place.
                    if t.obj == id
                        && old.is_some_and(|old| self.reload_meant_another(&inst, old, id, t.prop))
                        && !in_place::covers(given, &written)
                    {
                        continue;
                    }
                    skip.insert(self.redirect(t.obj, t.prop));
                }
            }
        }
        let migrators = st.migrators.borrow().clone();
        let mut kept: HashSet<ObjectId> =
            HashSet::with_capacity_and_hasher(work.len(), Default::default());
        let mut failed: Vec<ObjectId> = Vec::new();
        // A value coming back is not news: `onCheckedChanged` ran when
        // the user checked the box.
        let was_muting = (st.muting.get(), st.muted_all.get());
        st.muting.set(true);
        st.muted_all.set(true);
        self.batch(|| {
            for (obj, values, native) in work {
                if !self.is_alive(obj) {
                    continue;
                }
                let native = if inside_edited.contains(&obj) {
                    Vec::new()
                } else {
                    native
                };
                if self.reload_give(obj, Taken { values, native }, &skip, &migrators) {
                    kept.insert(obj);
                } else {
                    failed.push(obj);
                }
            }
        });
        st.muting.set(was_muting.0);
        st.muted_all.set(was_muting.1);
        // A kept instance's scripts hold what the application set them up
        // with, which its kept objects do not do again. The objects of an
        // instance share its context, so each pair of contexts is told once.
        let mut told: HashSet<(ContextId, ContextId)> = HashSet::default();
        for (old, new) in pairs {
            if !kept.contains(&new) {
                continue;
            }
            if let (Some(was), Some(is)) = (self.context_of(old), self.context_of(new))
                && was != is
                && told.insert((was, is))
            {
                self.scripts_go_on(was, is);
            }
        }
        if !failed.is_empty()
            && let Some(p) = st.pending.borrow_mut().as_mut()
        {
            for o in failed {
                p.kept.remove(&o);
                p.counterpart.retain(|_, new| *new != o);
                p.fresh += 1;
            }
        }
        kept
    }

    /// Whether the name of `prop`, a property of `new`, was another file's
    /// property on `old`, which `new` goes on for, to the file `inst` is
    /// of.
    fn reload_meant_another(
        &self,
        inst: &Instance,
        old: ObjectId,
        new: ObjectId,
        prop: PropIndex,
    ) -> bool {
        let (Some(was), Some(is)) = (self.meta_of(old), self.meta_of(new)) else {
            return false;
        };
        let Some(now) = is.prop_name(prop) else {
            return false;
        };
        let root = inst.objects.first() == Some(&new);
        let level = root.then(|| inst.level_in(&was)).flatten();
        was.property_seen(level, &now.name)
            .and_then(|p| was.prop_name(p))
            .is_some_and(|before| !before.same_place(&now))
    }
}

impl Engine {
    /// Gives `obj` what [`Engine::reload_take`] took from the object it
    /// goes on for, but the properties of `skip`, which the file gives
    /// anew. `false`, with nothing written, when a migrator refused.
    pub(super) fn reload_give(
        &self,
        obj: ObjectId,
        taken: Taken,
        skip: &HashSet<(ObjectId, PropIndex)>,
        migrators: &[Rc<Migrator>],
    ) -> bool {
        let mut ok = true;
        for (i, state) in taken.native {
            let Some(m) = migrators.get(i) else { continue };
            if let Err(why) = (m.migrate)(self, obj, state) {
                self.warn(format!(
                    "{}reload: {} is made anew, its state could not be carried: {why}",
                    self.declared_at(obj).unwrap_or_default(),
                    m.meta.name
                ));
                ok = false;
            }
        }
        if !ok {
            return false;
        }
        for mut c in taken.values {
            // An object of a root made after this one is not there yet:
            // the value is given once every root stands.
            let later = holds_object(&c.value) && self.reload_names_still_to_make(&c.value);
            if holds_object(&c.value) && !later {
                let Some(v) = self.reload_translate(c.value) else {
                    continue;
                };
                c.value = v;
            }
            let Some(p) = self.meta_of(obj).and_then(|m| m.prop_named(&c.name)) else {
                continue;
            };
            let (to, tp) = self.redirect(obj, p);
            let same = self.meta_of(to).is_some_and(|m| {
                m.property(tp).is_some_and(|i| {
                    i.ty == c.ty
                        && !i.is_readonly()
                        && !i.is_alias()
                        && !i.flags.contains(PropertyFlags::GROUP)
                })
            });
            if !same || skip.contains(&(to, tp)) {
                continue;
            }
            if !c.script && self.is_bound(to, tp) {
                continue;
            }
            if later {
                if let Some(p) = self.inner.reload.pending.borrow_mut().as_mut() {
                    p.later.push((to, tp, c));
                }
                continue;
            }
            if self
                .write_internal(to, tp, c.value, WriteKind::Imperative)
                .is_ok()
                && c.script
            {
                self.reload_note_assigned(to, tp);
            }
        }
        true
    }
}

/// The migrators as a boundary restart uses them (boundary.rs): the same
/// [`Migrate`] implementations, without a reload.
impl Engine {
    pub(crate) fn has_migrators(&self) -> bool {
        !self.inner.reload.migrators.borrow().is_empty()
    }

    /// What `obj`'s migrators keep, each with the migrator's index.
    pub(crate) fn migrate_snapshot(&self, obj: ObjectId) -> Vec<(usize, Box<dyn Any>)> {
        let migrators = self.inner.reload.migrators.borrow().clone();
        let Some(meta) = self.meta_of(obj) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (i, m) in migrators.iter().enumerate() {
            if meta.inherits(m.meta)
                && let Some(state) = (m.snapshot)(self, obj)
            {
                out.push((i, state));
            }
        }
        out
    }

    /// Gives `obj` a state [`Engine::migrate_snapshot`] took from an
    /// object of the same type.
    pub(crate) fn migrate_restore(
        &self,
        obj: ObjectId,
        migrator: usize,
        state: Box<dyn Any>,
    ) -> Result<(), String> {
        let m = self.inner.reload.migrators.borrow().get(migrator).cloned();
        let Some(m) = m else {
            return Err("no such migrator".to_owned());
        };
        if !self.meta_of(obj).is_some_and(|meta| meta.inherits(m.meta)) {
            return Err("the object is of another type".to_owned());
        }
        (m.migrate)(self, obj, state)
    }
}

/// How long each step of a reload took, told at debug level
/// (`LJOS_LOG=ljos_engine::incubator::reload=debug`): what to cut when a
/// reload is slow.
struct Phases {
    last: ljos_runtime::time::Instant,
    took: Vec<(&'static str, core::time::Duration)>,
}

impl Phases {
    fn start() -> Self {
        Self {
            last: ljos_runtime::time::Instant::now(),
            took: Vec::new(),
        }
    }

    fn mark(&mut self, step: &'static str) {
        let now = ljos_runtime::time::Instant::now();
        self.took.push((step, now - self.last));
        self.last = now;
    }

    /// Without the standard library nothing reads the steps.
    #[cfg(not(feature = "std"))]
    fn done(self) {}

    #[cfg(feature = "std")]
    fn done(self) {
        if tracing::enabled!(tracing::Level::DEBUG) {
            let steps: Vec<String> = self
                .took
                .iter()
                .map(|(step, d)| format!("{step} {:.1} ms", d.as_secs_f64() * 1000.0))
                .collect();
            tracing::debug!("reload steps: {}", steps.join(", "));
        }
    }
}

impl Engine {
    /// An object is on its way out: the places of a script's roots may come
    /// free (see `ReloadState::numbered`).
    pub(crate) fn reload_doomed(&self) {
        let st = &self.inner.reload;
        if st.tracking.get() {
            st.numbered.borrow_mut().clear();
        }
    }
}
