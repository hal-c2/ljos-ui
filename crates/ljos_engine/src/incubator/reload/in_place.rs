//! A reload whose patch only gives objects other values, bindings,
//! handler bodies or function bodies is applied to the objects where they
//! stand, instead of making the roots again: every object goes on with
//! everything it holds (an animation half way, a delegate's scroll
//! position, what the user typed), and the cost is the edit's, not the
//! page's.
//!
//! The patch qualifies when every op is a `PropertyChanged` of a plain
//! name the new file gives as a value or an expression, a
//! `HandlerChanged`, or a `DeclarationChanged` of a function that takes
//! the same arguments; and the changed files are the old ones but for
//! those members: the same imports, pragmas, scripts, components (but
//! for a template that comes or goes with the object it is written in),
//! objects and declarations, wherever they now are. Then what is in effect
//! is the edit alone. A member no longer given goes back to what a new
//! object of its type has. A `ListElement` added, removed, moved or given
//! other values is the model's own insert, remove, move or set, so a view
//! keeps the delegates of the rows that stay. A declared property
//! renamed, when no other file reads or sets it by either name, gives its
//! object the new file's type, laid out as the old, and starts as a fresh
//! one does. Anything else (a declaration, a signal) is made again by
//! [`Engine::reload`].
//!
//! The objects keep the bindings they have. The edited members and
//! functions are installed from the new file, and so are the `Component`s,
//! so that a delegate made later is made from the new file. A binding,
//! handler or method made while tracking runs through a [`CodeSlot`],
//! which is pointed at the new file: an edited body runs on the next
//! signal, and what fails is told at the line it is now on. A value made a
//! binding moves the expressions after it, so an old expression is found
//! in the new file by its place among the object's; and the objects and
//! bindings are told where they now are written.

use alloc::borrow::Cow;
use alloc::borrow::ToOwned;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::string::ToString;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::collections::FxHashMap as HashMap;
use ljos_ir::{
    CompIdx, CompiledFile, ComponentDef, ComponentKind, ComponentSignature, ExprId, Group, Literal,
    Members, ObjIdx, ObjRef, ObjectDef, ObjectKey, ObjectValue, PropertyBinding, PropertyDecl,
    ReloadOp, ReloadPatch, Resolved, SourceSpan, TypeRef,
};
use ljos_reactive::NodeId;

use super::{Phases, ReloadOutcome, resets};
use crate::engine::{By, Engine, Free, Onto};
use crate::ids::ObjectId;
use crate::incubator::lost::{self, Member};
use crate::incubator::value_members::Given;
use crate::incubator::{AllocFrame, Allocation, Creation, Instance, RootSpec, Target, Template};
use crate::loader::LoadedFile;
use crate::meta::{MetaRef, PropName, PropertyAccess};
use crate::object::LjosType;
use crate::qtqml::Component;
use crate::types::TypeTag;
use crate::value::Value;
use crate::{EngineError, PropIndex, WriteKind};

/// Where the dead instances and components are first swept out.
const FIRST_SWEEP: usize = 1024;

/// Where an edited member is written.
enum Placed<'d> {
    /// `leaf` of `members` gives `at`.
    Member {
        at: Target,
        members: Cow<'d, Members>,
        leaf: String,
    },
    /// A field of the value-type property `path` of `on`, which `at` is.
    Value {
        at: Target,
        on: ObjectId,
        members: Cow<'d, Members>,
        path: Vec<ljos_ir::Text>,
    },
}

impl Placed<'_> {
    fn at(&self) -> &Target {
        match self {
            Placed::Member { at, .. } | Placed::Value { at, .. } => at,
        }
    }
}

/// The code a binding, handler or method made while tracking runs.
pub(crate) type CodeSlot = RefCell<(Rc<Instance>, ExprId)>;

/// What a closure the incubator installs runs: an expression of an
/// instance, through a slot a reload in place points at the new file
/// while tracking.
#[derive(Clone)]
pub(crate) enum Code {
    Fixed(Rc<Instance>, ExprId),
    Slot(Rc<CodeSlot>),
}

impl Code {
    /// The instance and expression to run now. Not borrowed while it
    /// runs: a handler may reload.
    pub(crate) fn get(&self) -> (Rc<Instance>, ExprId) {
        match self {
            Code::Fixed(i, e) => (i.clone(), *e),
            Code::Slot(s) => s.borrow().clone(),
        }
    }
}

/// The members the edit gives an object of a changed file anew.
struct Edit {
    /// Its component in the old file.
    comp: CompIdx,
    /// Its index in the new file, and in the old.
    obj: usize,
    was: usize,
    names: Vec<String>,
    functions: Vec<ljos_ir::Text>,
    /// (old name, new name): a declared property the edit renamed.
    renamed: Vec<(String, String)>,
    /// Edited members whose binding reads an id that is gone: they start
    /// as a fresh load starts them, before the binding is run.
    fresh: Vec<String>,
}

/// What an op edits of an object.
enum Edited<'a> {
    Property(&'a str),
    Handler,
    Function(&'a str),
}

/// A changed file that is loaded: its old and new forms and the edits.
struct Changed {
    old: Rc<LoadedFile>,
    new: Arc<CompiledFile>,
    edits: Vec<Edit>,
    /// (component, object, alias name): an alias that stands for a whole
    /// edited object. A user that sets `name.member` through it outranks
    /// the file.
    whole: Vec<(CompIdx, usize, String)>,
    /// Per expression of the old file, the one at its place in the new.
    remap: Vec<Option<ExprId>>,
    /// The places of the old file that moved to where the new file has
    /// them.
    moved: Moves,
    /// Per component of the old file, the same one in the new: a template
    /// goes with the object it is written in. The other indices of a
    /// change are the old file's components.
    comps: Rc<[Option<CompIdx>]>,
    /// Per component, where the old objects are in the new file.
    objects: Vec<Objects>,
    /// (component, old index, new index): a `ListModel` whose elements
    /// the edit added, removed, moved or gave other values.
    models: Vec<(CompIdx, usize, usize)>,
    /// (component, new index, alias name): an alias of an object that
    /// stays, whose object is made again; it is pointed at the new one.
    realias: Vec<(CompIdx, usize, String)>,
    /// (file, names): another file whose bindings that name a renamed
    /// property, by its old name or its new, are bound again.
    rebind: Vec<(String, Vec<String>)>,
}

/// Where the objects of a component of the old file are in the new one.
/// An object is the same one when the compiler gives it the same key.
struct Objects {
    /// Per old object, its index in the new file; `None` when removed.
    to_new: Vec<Option<usize>>,
    /// Per new object, its index in the old file; `None` when added.
    to_old: Vec<Option<usize>>,
    /// (old, new): one of the same key and type made again elsewhere,
    /// which goes on with what the old one was given.
    carry: Vec<(usize, usize)>,
}

impl Changed {
    /// Component `comp` of the old file in the new; one that stays.
    fn now(&self, comp: CompIdx) -> CompIdx {
        self.comps[comp.index()].unwrap_or(comp)
    }
}

impl Objects {
    /// Those of a component the new file no longer has.
    fn gone(len: usize) -> Self {
        Objects {
            to_new: vec![None; len],
            to_old: Vec::new(),
            carry: Vec::new(),
        }
    }

    fn same(&self) -> bool {
        self.to_new.len() == self.to_old.len()
            && self.to_new.iter().enumerate().all(|(i, n)| *n == Some(i))
    }

    /// The added objects written in one that stays, by new index.
    fn added_tops<'a>(&'a self, comp: &'a ComponentDef) -> impl Iterator<Item = usize> + 'a {
        (0..self.to_old.len()).filter(move |&j| {
            self.to_old[j].is_none()
                && comp.objects[j]
                    .parent
                    .is_some_and(|p| self.to_old[p.index()].is_some())
        })
    }

    /// The removed objects that were written in one that stays, by old
    /// index.
    fn removed_tops<'a>(&'a self, comp: &'a ComponentDef) -> impl Iterator<Item = usize> + 'a {
        (0..self.to_new.len()).filter(move |&i| {
            self.to_new[i].is_none()
                && comp.objects[i]
                    .parent
                    .is_some_and(|p| self.to_new[p.index()].is_some())
        })
    }
}

/// An instance an edit adds objects to or removes them from: made again
/// around the objects that stay.
struct Grown {
    old: Rc<Instance>,
    new: Rc<Instance>,
    cr: Creation,
    /// The added objects written in one that stays, by new index.
    tops: Vec<usize>,
    /// The removed objects that were written in one that stays.
    gone: Vec<ObjectId>,
    /// An id came or went: what the others bind to may have.
    ids: bool,
    /// The ids the file no longer writes, with the objects they named.
    unset: Vec<(String, ObjectId)>,
    /// (old, new): a moved object and the one made for it.
    carry: Vec<(ObjectId, ObjectId)>,
}

/// A changed file as it is loaded now, with per component of the old
/// file the same one in it.
struct Renewed {
    file: Rc<LoadedFile>,
    comps: Rc<[Option<CompIdx>]>,
}

impl Renewed {
    /// The file and component an instance or a template of component
    /// `comp` is made from now; `None` when the file no longer has it.
    fn of(&self, comp: CompIdx) -> Option<(Rc<LoadedFile>, CompIdx)> {
        let to = self.comps.get(comp.index()).copied().flatten()?;
        Some((self.file.clone(), to))
    }
}

/// The changed files, by the old ones.
type Files = HashMap<*const LoadedFile, Renewed>;

/// (instance, object, member): a binding to make again.
type Rebind = (Rc<Instance>, usize, String);

/// An instance that uses a component as the type of its object, and the
/// object's index.
type User = (Rc<Instance>, usize);

/// The [`User`] of each instance, by the instance.
type Users = HashMap<*const Instance, User>;

/// What [`renew`] made of each instance, by the old one.
type Renewals = HashMap<*const Instance, Rc<Instance>>;

/// (line, column) of the old file to (line, column) of the new.
type Moves = HashMap<(u32, u32), (u32, u32)>;

/// An object of a live instance the edit is applied to.
struct EditedObject<'a> {
    inst: Rc<Instance>,
    /// Its index in the new file, and in the old.
    obj: usize,
    was: usize,
    def: &'a ObjectDef,
    /// As the old file writes it.
    old: &'a ObjectDef,
    names: Vec<String>,
    functions: Vec<ljos_ir::Text>,
    renamed: Vec<(String, String)>,
    fresh: Vec<String>,
    /// Edited members through a name the object does not have: told of
    /// again, as a fresh load tells of them.
    missing: Vec<String>,
    /// With a property renamed: the type the old file gave the object,
    /// and the user whose object's type, built on it, the object has.
    renames: Option<(MetaRef, Option<User>)>,
}

impl Engine {
    /// Sweeps what reloads track when a list of it, `len` long now, has
    /// grown to the mark of the next sweep.
    #[inline]
    fn reload_sweep_if_due(&self, len: usize) {
        if len >= self.inner.reload.sweep_at.get().max(FIRST_SWEEP) {
            self.reload_sweep();
        }
    }

    /// Notes the instance a creation made and those it is made of.
    pub(super) fn reload_note_instances(&self, top: &Rc<Instance>) {
        let st = &self.inner.reload;
        let mut all = st.instances.borrow_mut();
        let mut stack = vec![top.clone()];
        while let Some(inst) = stack.pop() {
            stack.extend(inst.inner.iter().flatten().cloned());
            all.push(inst);
        }
        let len = all.len();
        drop(all);
        self.reload_sweep_if_due(len);
    }

    pub(crate) fn reload_note_template(&self, component: ObjectId) {
        let st = &self.inner.reload;
        if !st.tracking.get() {
            return;
        }
        let mut all = st.templates.borrow_mut();
        all.push(component);
        let len = all.len();
        drop(all);
        self.reload_sweep_if_due(len);
    }

    /// What a binding, handler or method made now runs: through a slot
    /// while tracking.
    pub(crate) fn reload_code(&self, inst: &Rc<Instance>, expr: ExprId) -> Code {
        let st = &self.inner.reload;
        if !st.tracking.get() {
            return Code::Fixed(inst.clone(), expr);
        }
        let slot = Rc::new(RefCell::new((inst.clone(), expr)));
        let mut all = st.slots.borrow_mut();
        all.push(Rc::downgrade(&slot));
        let len = all.len();
        drop(all);
        self.reload_sweep_if_due(len);
        Code::Slot(slot)
    }

    pub(crate) fn reload_note_given(&self, root: ObjectId, props: &[(String, Value)]) {
        let st = &self.inner.reload;
        if !st.tracking.get() || props.is_empty() {
            return;
        }
        let mut given = st.given.borrow_mut();
        let names = given.entry(root).or_default();
        for (name, _) in props {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
    }

    /// Forgets the instances and components whose objects are gone. Runs
    /// when the lists have doubled since the last sweep, so it costs a
    /// constant per instance made.
    pub(super) fn reload_sweep(&self) {
        let st = &self.inner.reload;
        let mut all = st.instances.borrow_mut();
        all.retain(|i| i.objects.first().is_some_and(|o| self.is_alive(*o)));
        let mut templates = st.templates.borrow_mut();
        templates.retain(|c| self.is_alive(*c));
        let mut slots = st.slots.borrow_mut();
        slots.retain(|h| h.strong_count() > 0);
        let most = all.len().max(templates.len()).max(slots.len());
        st.sweep_at.set((2 * most).max(FIRST_SWEEP));
    }

    /// Applies `patch` to the objects where they stand when it only gives
    /// them other values; `None` when the roots are to be made again.
    pub(super) fn reload_in_place(
        &self,
        patch: &ReloadPatch,
        roots: &[ObjectId],
    ) -> Option<ReloadOutcome> {
        let st = &self.inner.reload;
        // What follows renames and moves ids one at a time.
        self.note_context_ids();
        if !patch.removed.is_empty() {
            return not_here("a file was removed");
        }
        if self.application_fault().is_some() {
            return not_here("the application has a fault");
        }
        let mut phases = Phases::start();
        let changed = self.in_place_files(patch)?;
        self.reload_sweep();
        let instances: Vec<Rc<Instance>> = st.instances.borrow().clone();
        // A file that asks for a reset starts afresh at every reload.
        if instances.iter().any(|i| resets(&i.file.ir)) {
            return not_here("a file asks for a reset");
        }
        // An instance used as the type of an object (`Foo {}`), to that
        // object's instance and index: what the user writes there
        // outranks the file.
        let mut users: Users = HashMap::default();
        for inst in &instances {
            for (i, inner) in inst.inner.iter().enumerate() {
                if let Some(inner) = inner {
                    users.insert(Rc::as_ptr(inner), (inst.clone(), i));
                }
            }
        }
        if let Some(why) = self.in_place_realias_held(&changed, &instances, &users) {
            return not_here(why);
        }
        let mut targets: Vec<EditedObject> = Vec::new();
        for c in &changed {
            for inst in instances.iter().filter(|i| Rc::ptr_eq(&i.file, &c.old)) {
                for e in c.edits.iter().filter(|e| e.comp == inst.comp) {
                    let mut t = EditedObject {
                        inst: inst.clone(),
                        obj: e.obj,
                        was: e.was,
                        def: &c.new.component(c.now(e.comp)).objects[e.obj],
                        old: &c.old.ir.component(e.comp).objects[e.was],
                        names: e.names.clone(),
                        functions: e.functions.clone(),
                        renamed: e.renamed.clone(),
                        fresh: e.fresh.clone(),
                        missing: Vec::new(),
                        renames: None,
                    };
                    if let Err(why) = self.in_place_applies(&mut t, c, &users) {
                        return not_here(why);
                    }
                    targets.push(t);
                }
            }
        }
        let rebinds = match self.in_place_rebinds(&changed, &instances) {
            Ok(r) => r,
            Err(why) => return not_here(why),
        };
        // The instances objects are added to or removed from.
        let mut growing: Vec<(Rc<Instance>, usize)> = Vec::new();
        for inst in &instances {
            let Some(c) = changed.iter().position(|c| Rc::ptr_eq(&inst.file, &c.old)) else {
                continue;
            };
            // One of a template that is gone goes with what it is made
            // in, or the file no longer making it, is let be.
            if changed[c].objects[inst.comp.index()].same()
                || changed[c].comps[inst.comp.index()].is_none()
            {
                continue;
            }
            if !self.in_place_grows(inst, roots, &users) {
                crate::diag::debug!(
                    "reload not in place: {} is grown where it is made again",
                    inst.file.ir.file
                );
                return None;
            }
            growing.push((inst.clone(), c));
        }
        phases.mark("plan");

        let saved = self.reload_patch_loader(patch, false).ok()?;
        st.epoch.set(st.epoch.get() + 1);
        let mut files: Files = HashMap::default();
        for c in &changed {
            match self.load_file(&c.old.key) {
                Ok(new) => {
                    // The declarations are the same: so are their types,
                    // at the places the objects now have.
                    *new.metas.borrow_mut() =
                        c.old
                            .metas
                            .borrow()
                            .iter()
                            .filter_map(|(&(comp, obj), meta)| {
                                let to = c.objects.get(comp as usize)?.to_new.get(obj as usize)?;
                                let to = (*to)?;
                                let now = c.comps.get(comp as usize).copied().flatten()?;
                                // One with a property renamed has the new names.
                                let renamed = c.edits.iter().any(|e| {
                                    e.comp.0 == comp && e.obj == to && !e.renamed.is_empty()
                                });
                                (!renamed).then(|| ((now.0, to as u32), meta.clone()))
                            })
                            .collect();
                    // A handler warned of once is not warned of again.
                    let warned = c.old.injected_warned.borrow();
                    new.injected_warned.borrow_mut().extend(
                        warned
                            .iter()
                            .filter_map(|e| c.remap.get(*e as usize).copied().flatten())
                            .map(|e| e.0),
                    );
                    drop(warned);
                    files.insert(
                        Rc::as_ptr(&c.old),
                        Renewed {
                            file: new,
                            comps: c.comps.clone(),
                        },
                    );
                }
                Err(_) => {
                    // The full reload tells what is wrong.
                    st.epoch.set(st.epoch.get() - 1);
                    self.reload_restore_loader(saved);
                    return not_here("a file does not load");
                }
            }
        }
        phases.mark("loader");
        // The types built on one a rename replaces are built again when
        // next asked for, in every file.
        let replaced: Vec<MetaRef> = targets
            .iter()
            .filter_map(|t| t.renames.as_ref().map(|(m, _)| m.clone()))
            .collect();
        if !replaced.is_empty() {
            let on_replaced = |m: &MetaRef| {
                let mut cur = Some(m.clone());
                while let Some(m) = cur {
                    if replaced.iter().any(|r| MetaRef::ptr_eq(r, &m)) {
                        return true;
                    }
                    cur = m.base.clone();
                }
                false
            };
            for f in self.inner.loader.borrow().files.values() {
                f.metas.borrow_mut().retain(|_, m| !on_replaced(m));
            }
        }

        let mut memo: Renewals = HashMap::default();
        // Each instance is made again around the objects that stay, the
        // ones used as types and the ones a row is made in first, so that
        // the instances that hold them hold the new ones.
        let mut grown: Vec<Grown> = Vec::new();
        let errors = self.open_creation();
        let mut failed = false;
        for (inst, c) in grow_order(&growing) {
            let c = &changed[c];
            let Some(file) = files.get(&Rc::as_ptr(&c.old)) else {
                continue;
            };
            let file = file.file.clone();
            let comp = c.now(inst.comp);
            let m = &c.objects[inst.comp.index()];
            match self.in_place_grow(inst, &file, comp, m, &files, &mut memo) {
                Some(g) => grown.push(g),
                None => {
                    failed = true;
                    break;
                }
            }
        }
        if failed {
            self.close_creation(errors);
            // What was added goes, and the full reload makes it and
            // tells what is wrong.
            for g in &grown {
                for &o in g.cr.all.iter().rev() {
                    if self.is_alive(o) {
                        self.destroy_now(o);
                    }
                }
            }
            st.epoch.set(st.epoch.get() - 1);
            self.reload_restore_loader(saved);
            return not_here("what is added cannot be made");
        }
        // The added objects complete further on, and what their bindings
        // say waits for that, as in a fresh load: a view takes its
        // `initialItem` in as it completes.
        self.pause_creation(errors);
        drop(saved);
        // A singleton of an edited file is the one it was, with the edit,
        // before anything reads it.
        self.singletons_edited(|f| files.get(&Rc::as_ptr(f)).map(|r| r.file.clone()));
        // An id the file no longer writes names what a fresh load finds
        // for it: an object further out, or nothing.
        for g in &grown {
            for (name, obj) in &g.unset {
                self.unset_context_id(g.old.context, name, *obj);
            }
        }
        phases.mark("grow");
        // An object with a property renamed takes the type the new file
        // gives it, laid out as its own: what it holds stays in place.
        for t in targets.iter().filter(|t| !t.renamed.is_empty()) {
            let inst = renew(&t.inst, &files, &mut memo);
            let id = inst.objects[t.obj];
            if !self.is_alive(id) {
                continue;
            }
            let meta = match t.renames.as_ref().and_then(|(_, by)| by.as_ref()) {
                Some((user, i)) => {
                    let user = renew(user, &files, &mut memo);
                    self.object_meta(&user.file, user.comp, *i)
                }
                None => self.object_meta(&inst.file, inst.comp, t.obj),
            };
            let renamed = meta.is_ok_and(|meta| self.rename_meta(id, meta));
            if !renamed {
                crate::diag::warning!("a renamed property's object keeps its old names");
            }
        }
        // The effects that lay out an object whose anchors change run as
        // the batch ends, and learn from this that the text was edited.
        *self.inner.reload.renewing.borrow_mut() = targets
            .iter()
            .filter(|t| {
                t.names
                    .iter()
                    .chain(&t.fresh)
                    .any(|n| n.starts_with("anchors."))
            })
            .map(|t| renew(&t.inst, &files, &mut memo).objects[t.obj])
            .collect();
        self.batch(|| {
            for t in &targets {
                let inst = renew(&t.inst, &files, &mut memo);
                let id = inst.objects[t.obj];
                if !self.is_alive(id) {
                    continue;
                }
                if self.foreign_keeper(id).is_some() {
                    for name in &t.names {
                        self.in_place_keep(&inst, id, t.def, name);
                    }
                    continue;
                }
                for name in &t.missing {
                    self.in_place_missing(&inst, id, t.def, name);
                }
                for name in &t.names {
                    if gives(t.def, name) {
                        // A fresh load's binding that fails leaves the
                        // member as it starts.
                        if t.fresh.contains(name) {
                            let _ = self.in_place_unset(&inst, t.obj, t.old, t.def, name, true);
                        }
                        self.in_place_set(&inst, id, t.def, name);
                    } else {
                        let _ = self.in_place_unset(&inst, t.obj, t.old, t.def, name, true);
                    }
                }
                if t.fresh.iter().any(|n| n.starts_with("anchors.")) {
                    let gone = |l: &str| {
                        t.fresh
                            .iter()
                            .any(|n| n.strip_prefix("anchors.") == Some(l))
                    };
                    self.in_place_unanchor(&inst, t.obj, t.def, &gone);
                }
                // Each renamed property starts as a fresh one does.
                for (_, name) in &t.renamed {
                    if gives(t.def, name) {
                        self.in_place_set(&inst, id, t.def, name);
                    } else {
                        let _ = self.in_place_unset(&inst, t.obj, t.old, t.def, name, true);
                    }
                }
                for f in t
                    .def
                    .functions
                    .iter()
                    .filter(|f| t.functions.contains(&f.name))
                {
                    self.install_function(&inst, t.obj, f);
                }
            }
            // What reads a renamed property elsewhere starts again, as on a
            // fresh load: a read of the old name finds nothing.
            for (inst, j, name) in &rebinds {
                let inst = renew(inst, &files, &mut memo);
                let id = inst.objects[*j];
                if !self.is_alive(id) {
                    continue;
                }
                let od = &inst.file.ir.component(inst.comp).objects[*j];
                let _ = self.in_place_unset(&inst, *j, od, od, name, true);
                self.in_place_set(&inst, id, od, name);
            }
        });
        self.inner.reload.renewing.borrow_mut().clear();
        // A model whose elements were edited is taken to its new rows.
        for c in changed.iter().filter(|c| !c.models.is_empty()) {
            for inst in instances.iter().filter(|i| Rc::ptr_eq(&i.file, &c.old)) {
                let now = renew(inst, &files, &mut memo);
                for &(_, i, j) in c.models.iter().filter(|m| m.0 == inst.comp) {
                    let model = now.objects[j];
                    if !self.is_alive(model) {
                        continue;
                    }
                    let was = &c.old.ir.component(inst.comp).objects[i];
                    let is = &now.file.ir.component(now.comp).objects[j];
                    let old = self.list_element_cells(inst, &was.children);
                    let new = self.list_element_cells(&now, &is.children);
                    crate::listmodel::reload_rows(self, model, old, new);
                }
            }
        }
        // An alias whose object was made again stands for the new one,
        // and what reads through it reads that.
        let mut realiased: Vec<Rc<Instance>> = Vec::new();
        // (user, its object, alias): what a user gives through an alias
        // of a component's root goes to the object it stands for now.
        let mut given: Vec<(Rc<Instance>, usize, String)> = Vec::new();
        for c in changed.iter().filter(|c| !c.realias.is_empty()) {
            for inst in instances.iter().filter(|i| Rc::ptr_eq(&i.file, &c.old)) {
                let now = renew(inst, &files, &mut memo);
                let mut any = false;
                for (_, j, name) in c.realias.iter().filter(|r| r.0 == inst.comp) {
                    let id = now.objects[*j];
                    let od = &now.file.ir.component(now.comp).objects[*j];
                    if let Some(p) = od.properties.iter().find(|p| p.name == *name)
                        && self.is_alive(id)
                    {
                        if let Some(alias) = self.alias_index(&now, *j, id, p) {
                            self.note_left_layers(id, alias);
                        }
                        if let Some(way) = self.wire_alias(&now, *j, id, p) {
                            self.tell_lost_way(&now, id, way, p.span);
                        }
                        any = true;
                        if *j == 0
                            && let Some((user, i)) = users.get(&Rc::as_ptr(inst))
                        {
                            given.push((renew(user, &files, &mut memo), *i, name.clone()));
                        }
                    }
                }
                if any {
                    realiased.push(inst.clone());
                }
            }
        }
        let assigned = self.in_place_carry(&grown);
        for g in &grown {
            for &o in &g.gone {
                if self.is_alive(o) {
                    self.remove_reloaded(o);
                }
            }
        }
        // What a template that is gone made, and outlived what it was
        // written in (an object a script made), goes too: a fresh load
        // has nothing to make it from.
        for inst in &instances {
            let Some(c) = changed.iter().find(|c| Rc::ptr_eq(&inst.file, &c.old)) else {
                continue;
            };
            if let Some(&root) = inst.objects.first()
                && c.comps[inst.comp.index()].is_none()
                && self.is_alive(root)
            {
                self.remove_reloaded(root);
            }
        }
        phases.mark("apply");

        // What is made from now on is made from the new files.
        for inst in st.instances.borrow_mut().iter_mut() {
            *inst = renew(inst, &files, &mut memo);
        }
        // And what is run: every binding, handler and method of an
        // instance of a changed file.
        let remaps: HashMap<*const LoadedFile, &[Option<ExprId>]> = changed
            .iter()
            .map(|c| (Rc::as_ptr(&c.old), c.remap.as_slice()))
            .collect();
        // An instance of a file that did not change is renewed too when
        // what is in it was: its slots must name the instance the next
        // reload finds, or that reload makes another from the old one.
        for slot in st
            .slots
            .borrow()
            .iter()
            .filter_map(alloc::rc::Weak::upgrade)
        {
            let (inst, expr) = slot.borrow().clone();
            let to = match remaps.get(&Rc::as_ptr(&inst.file)) {
                Some(r) => match r.get(expr.index()) {
                    Some(Some(to)) => *to,
                    _ => continue,
                },
                None => expr,
            };
            let now = renew(&inst, &files, &mut memo);
            if to != expr || !Rc::ptr_eq(&now, &inst) {
                *slot.borrow_mut() = (now, to);
            }
        }
        // A binding that names an id that came or went, once
        // the slots name the objects of the new instances: those of the
        // instance, and of a delegate or template made inside it, which
        // sees its ids.
        let named: Vec<&Rc<Instance>> = grown.iter().filter(|g| g.ids).map(|g| &g.new).collect();
        if !named.is_empty() {
            let sees = |i: &Instance| {
                let mut cur = Some(i);
                while let Some(c) = cur {
                    if named
                        .iter()
                        .any(|n| Rc::ptr_eq(&n.file, &c.file) && n.comp == c.comp)
                    {
                        return true;
                    }
                    cur = c.outer.as_deref();
                }
                false
            };
            let instances: Vec<Rc<Instance>> = st.instances.borrow().clone();
            let went: Vec<&str> = grown
                .iter()
                .flat_map(|g| g.unset.iter().map(|(n, _)| n.as_str()))
                .collect();
            self.batch(|| {
                for inst in instances.iter().filter(|i| sees(i)) {
                    for &id in &inst.objects {
                        if self.is_alive(id) {
                            self.in_place_refresh(id);
                        }
                    }
                    if went.is_empty() {
                        continue;
                    }
                    let comp = inst.file.ir.component(inst.comp);
                    for (j, od) in comp.objects.iter().enumerate() {
                        if j >= inst.objects.len() || !self.is_alive(inst.objects[j]) {
                            continue;
                        }
                        let gone = |l: &str| {
                            held_in(od, &format!("anchors.{l}"))
                                .and_then(|(m, l)| m.bindings.iter().find(|b| b.name == l))
                                .is_some_and(|b| {
                                    inst.file.ir.expr(b.expr).refs.iter().any(|r| {
                                        matches!(r.resolved, Resolved::Unknown)
                                            && went.contains(&r.name.as_str())
                                    })
                                })
                        };
                        self.in_place_unanchor(inst, j, od, &gone);
                    }
                }
            });
        }
        if !realiased.is_empty() {
            let mut readers: Vec<Rc<Instance>> = Vec::new();
            for inst in &realiased {
                let mut cur = inst.clone();
                while let Some((user, _)) = users.get(&Rc::as_ptr(&cur)) {
                    let now = renew(user, &files, &mut memo);
                    if !readers.iter().any(|r| Rc::ptr_eq(r, &now)) {
                        readers.push(now);
                    }
                    cur = user.clone();
                }
            }
            self.batch(|| {
                for (user, i, alias) in &given {
                    let id = user.objects[*i];
                    if !self.is_alive(id) {
                        continue;
                    }
                    let od = &user.file.ir.component(user.comp).objects[*i];
                    for name in given_names(od).filter(|n| is_or_under(n, alias)) {
                        if gives(od, &name) {
                            self.in_place_set(user, id, od, &name);
                        }
                    }
                }
                for inst in &readers {
                    for &id in &inst.objects {
                        if self.is_alive(id) {
                            self.in_place_refresh(id);
                        }
                    }
                }
            });
        }
        let added: crate::collections::FxHashSet<ObjectId> = grown
            .iter()
            .flat_map(|g| g.cr.all.iter().copied())
            .collect();
        self.in_place_relocate(&changed, &added);
        // A binding that calls an edited function gives what it gives now.
        // Only those of the function's own file are run again.
        let called: Vec<*const LoadedFile> = changed
            .iter()
            .filter(|c| c.edits.iter().any(|e| !e.functions.is_empty()))
            .filter_map(|c| files.get(&Rc::as_ptr(&c.old)).map(|r| Rc::as_ptr(&r.file)))
            .collect();
        if !called.is_empty() {
            let instances: Vec<Rc<Instance>> = st.instances.borrow().clone();
            self.batch(|| {
                for inst in instances
                    .iter()
                    .filter(|i| called.contains(&Rc::as_ptr(&i.file)))
                {
                    for &id in &inst.objects {
                        self.in_place_refresh(id);
                    }
                }
            });
        }
        let renew_template = |t: &Rc<Template>, memo: &mut HashMap<_, _>| -> Option<Rc<Template>> {
            let now = files.get(&Rc::as_ptr(&t.file)).and_then(|r| r.of(t.comp));
            let outer = t.outer.as_ref().map(|o| renew(o, &files, memo));
            let moved = outer
                .as_ref()
                .zip(t.outer.as_ref())
                .is_some_and(|(n, o)| !Rc::ptr_eq(n, o));
            if now.is_none() && !moved {
                return None;
            }
            let (file, comp) = now.unwrap_or_else(|| (t.file.clone(), t.comp));
            Some(Rc::new(Template {
                file,
                comp,
                outer,
                context: t.context,
            }))
        };
        let components: Vec<ObjectId> = st.templates.borrow().clone();
        for c in components {
            let Ok(Some(t)) = self.with::<Component, _>(c, |c| c.template.clone()) else {
                continue;
            };
            if let Some(new) = renew_template(&t, &mut memo) {
                let _ = self.with_mut::<Component, _>(c, |c| c.template = Some(new));
            }
        }
        for a in st.asked.borrow_mut().values_mut() {
            if let crate::incubator::request::Source::Component {
                template: Some(t), ..
            } = &mut a.request.source
                && let Some(new) = renew_template(t, &mut memo)
            {
                *t = new;
            }
        }
        phases.mark("templates");

        // The added objects complete as made objects do, and are known by
        // their places from now on.
        let mut tops: Vec<Rc<Instance>> = Vec::new();
        self.resume_creation(errors);
        for g in &grown {
            self.in_place_complete(g);
            let mut top = g.old.clone();
            while let Some((user, _)) = users.get(&Rc::as_ptr(&top)) {
                top = user.clone();
            }
            let top = renew(&top, &files, &mut memo);
            if !tops.iter().any(|t| Rc::ptr_eq(t, &top)) {
                tops.push(top);
            }
        }
        self.close_creation(errors);
        for top in &tops {
            self.reload_repath(top);
        }
        // What a script gave the old object is the new one's to carry
        // through the next reload, now that it has a path to be found by.
        for (obj, name) in assigned {
            if let Some(p) = self.meta_of(obj).and_then(|m| m.prop_named(&name)) {
                self.reload_note_assigned(obj, p);
            }
        }
        phases.mark("grown");

        let under = self.in_place_under_roots(roots);
        // Every object went on: each is told so, as a full reload tells
        // the objects it keeps.
        let instances: Vec<Rc<Instance>> = st.instances.borrow().clone();
        for inst in &instances {
            let def = inst.file.ir.component(inst.comp);
            for (i, od) in def.objects.iter().enumerate() {
                let id = inst.objects[i];
                for at in od.attached.iter().filter(|a| a.ty.is_component()) {
                    for h in at
                        .members
                        .handlers
                        .iter()
                        .filter(|h| h.signal == "reloaded")
                    {
                        if self.is_alive(id) && under(id) && !added.contains(&id) {
                            self.call_expr(inst, h.expr, &[]);
                        }
                    }
                }
            }
        }
        phases.mark("reloaded");
        let kept = st
            .info
            .borrow()
            .keys()
            .filter(|o| self.is_alive(**o) && under(**o) && !added.contains(*o))
            .count();
        st.generation.set(patch.generation);
        *st.last_error.borrow_mut() = None;
        phases.mark("count");
        phases.done();
        Some(ReloadOutcome {
            generation: patch.generation,
            roots: roots.iter().map(|r| (*r, *r)).collect(),
            kept,
            fresh: added.len(),
            remounted: 0,
        })
    }

    /// The changed files that are loaded, with what is edited in each;
    /// `None` when the patch does more than give members other values.
    fn in_place_files(&self, patch: &ReloadPatch) -> Option<Vec<Changed>> {
        let mut by_file: HashMap<&str, Vec<(&ObjectKey, Edited)>> = HashMap::default();
        // Per file, the old key of a moved object to its new one.
        let mut moves: HashMap<&str, HashMap<&ObjectKey, &ObjectKey>> = HashMap::default();
        for op in &patch.ops {
            if let ReloadOp::ObjectMoved { file, from, to } = op {
                moves.entry(file.as_str()).or_default().insert(from, to);
                continue;
            }
            let (file, object, what) = match op {
                ReloadOp::PropertyChanged {
                    file,
                    object,
                    property,
                } => (file, object, Edited::Property(property)),
                ReloadOp::HandlerChanged { file, object, .. } => (file, object, Edited::Handler),
                ReloadOp::DeclarationChanged { file, object, name } => {
                    (file, object, Edited::Function(name))
                }
                // Which objects came and went is read from the files: an
                // object is the same one when it has the same key, type
                // and parent, and keeps its order among its siblings. One
                // moved or retyped is removed and added.
                ReloadOp::ObjectAdded { .. }
                | ReloadOp::ObjectRemoved { .. }
                | ReloadOp::TypeChanged { .. } => continue,
                // Read from the files too: one that only renamed
                // properties is let through, and so is a template that
                // comes or goes with the object it is written in.
                ReloadOp::SignatureChanged { .. }
                | ReloadOp::ComponentAdded { .. }
                | ReloadOp::ComponentRemoved { .. } => continue,
                // Read from the loaded files below.
                ReloadOp::FileAdded { .. } => continue,
                _ => {
                    crate::diag::debug!("reload not in place: {op:?}");
                    return None;
                }
            };
            by_file
                .entry(file.as_str())
                .or_default()
                .push((object, what));
        }
        let mut out = Vec::new();
        for f in &patch.files {
            let new = &f.file;
            // A file new to the application (one that did not compile
            // before, say) that nothing loaded names is made of nothing.
            if f.added {
                let named = self
                    .inner
                    .loader
                    .borrow()
                    .files
                    .values()
                    .any(|l| names_file(&l.ir, &new.file));
                if named {
                    return not_here(format_args!("{} is new", new.file));
                }
                continue;
            }
            if resets(new) {
                return not_here(format_args!("{} asks for a reset", new.file));
            }
            let old = self
                .inner
                .loader
                .borrow()
                .files
                .get(new.file.as_str())
                .cloned();
            // Nothing is made of it.
            let Some(old) = old else { continue };
            let Some(comps) = match_components(&old.ir, new) else {
                crate::diag::debug!("reload not in place: {} changed its components", new.file);
                return None;
            };
            let mut at: HashMap<ObjectKey, (CompIdx, usize)> = HashMap::default();
            for (c, to) in comps.iter().enumerate() {
                let Some(to) = *to else { continue };
                for i in 0..new.component(to).objects.len() {
                    let r = ObjRef {
                        component: to,
                        object: ObjIdx(i as u32),
                    };
                    at.insert(new.object_key(r), (CompIdx(c as u32), i));
                }
            }
            let mut edits: Vec<Edit> = Vec::new();
            for (key, what) in by_file.get(new.file.as_str()).into_iter().flatten() {
                let (comp, obj) = *at.get(*key)?;
                let i = match edits.iter().position(|e| e.comp == comp && e.obj == obj) {
                    Some(i) => i,
                    None => {
                        edits.push(Edit {
                            comp,
                            obj,
                            was: obj,
                            names: Vec::new(),
                            functions: Vec::new(),
                            renamed: Vec::new(),
                            fresh: Vec::new(),
                        });
                        edits.len() - 1
                    }
                };
                match what {
                    Edited::Property(name) => edits[i].names.push((*name).to_owned()),
                    Edited::Function(name) => edits[i].functions.push((*name).into()),
                    // Its slot runs the new body: nothing to install.
                    Edited::Handler => {}
                }
            }
            let Some(Same {
                whole,
                remap,
                moved,
                objects,
                models,
                realias,
            }) = same_but_edits(
                &old.ir,
                new,
                &comps,
                &mut edits,
                moves.get(new.file.as_str()).unwrap_or(&HashMap::default()),
            )
            else {
                crate::diag::debug!("reload not in place: {} changed its shape", new.file);
                return None;
            };
            let rebind = match self.in_place_renamed_elsewhere(&old, &edits, patch) {
                Ok(rebind) => rebind,
                Err(why) => return not_here(why),
            };
            out.push(Changed {
                old,
                new: Arc::new(new.clone()),
                edits,
                whole,
                remap,
                moved,
                comps: comps.into(),
                objects,
                models,
                realias,
                rebind,
            });
        }
        Some(out)
    }

    /// Why a property `edits` rename cannot be renamed where it stands:
    /// another file sets it by either name, or its signal, a script reads
    /// it, or its type has a member of one. Else the other files whose
    /// bindings may read it, with the names to look for.
    fn in_place_renamed_elsewhere(
        &self,
        file: &Rc<LoadedFile>,
        edits: &[Edit],
        patch: &ReloadPatch,
    ) -> Result<Vec<(String, Vec<String>)>, String> {
        // Before the loader is held: finding a type may load its file.
        let bases: Vec<Option<MetaRef>> = edits
            .iter()
            .map(|e| {
                let od = &file.ir.component(e.comp).objects[e.was];
                self.type_meta(file, &od.ty).ok()
            })
            .collect();
        let loader = self.inner.loader.borrow();
        let mut rebind: Vec<(String, Vec<String>)> = Vec::new();
        for (e, base) in edits.iter().zip(bases) {
            for (from, to) in &e.renamed {
                let names = [from.clone(), to.clone()];
                let signals = [
                    format!("{from}Changed"),
                    format!("{to}Changed"),
                    format!("on{}Changed", capitalized(from)),
                    format!("on{}Changed", capitalized(to)),
                ];
                let why = |other: &str| {
                    Err(format!(
                        "the property {from} of {} renamed to {to} is read or set in {other}",
                        file.key
                    ))
                };
                if let Some(base) = &base
                    && [from, to].iter().any(|n| {
                        base.property_index(n).is_some()
                            || base.signal_index(n).is_some()
                            || base.method_index(n).is_some()
                    })
                {
                    return Err(format!(
                        "the property {from} of {} renamed to {to} names a member of its type",
                        file.key
                    ));
                }
                let any = |text: &str, words: &[String]| words.iter().any(|w| mentions(text, w));
                // A script reaches it through an object it is handed.
                if file
                    .ir
                    .scripts
                    .iter()
                    .any(|s| any(&s.source, &names) || any(&s.source, &signals))
                {
                    return why("a script of its own file");
                }
                for other in loader.files.values().filter(|f| f.key != file.key) {
                    let ir = &other.ir;
                    let js = ir.js.source.as_str();
                    // What is connected to the signal, or set by the name,
                    // a fresh load refuses: the full path tells of it.
                    let set = || {
                        ir.components
                            .iter()
                            .flat_map(|c| &c.objects)
                            .flat_map(written_names)
                            .any(|n| names.iter().chain(&signals).any(|w| w == n))
                    };
                    if any(js, &signals)
                        || ir
                            .scripts
                            .iter()
                            .any(|s| any(&s.source, &names) || any(&s.source, &signals))
                        || set()
                    {
                        return why(&other.key);
                    }
                    if !any(js, &names) {
                        continue;
                    }
                    if patch.files.iter().any(|f| f.file.file == other.key) {
                        return why(&other.key);
                    }
                    match rebind.iter_mut().find(|(k, _)| *k == other.key) {
                        Some((_, words)) => words.extend(names.iter().cloned()),
                        None => rebind.push((other.key.clone(), names.to_vec())),
                    }
                }
            }
        }
        Ok(rebind)
    }

    /// (instance, object, member): the bindings of live objects of other
    /// files that name a renamed property, by its old name or its new.
    /// One a script has since replaced stays replaced. Why not, when one
    /// cannot be bound again where it stands.
    fn in_place_rebinds(
        &self,
        changed: &[Changed],
        instances: &[Rc<Instance>],
    ) -> Result<Vec<Rebind>, &'static str> {
        let mut out = Vec::new();
        for (key, words) in changed.iter().flat_map(|c| &c.rebind) {
            for inst in instances.iter().filter(|i| i.file.key == *key) {
                let ir = &inst.file.ir;
                for (j, od) in ir.component(inst.comp).objects.iter().enumerate() {
                    let Some(&id) = inst.objects.get(j) else {
                        continue;
                    };
                    if !self.is_alive(id) {
                        continue;
                    }
                    for name in given_names(od) {
                        if !binds_to(ir, od, &name, words) {
                            continue;
                        }
                        if self.foreign_keeper(id).is_some() {
                            return Err("a state or a Binding gives what reads a renamed property");
                        }
                        let Some(placed) =
                            self.untrack(|| self.in_place_placed(inst, id, od, &name))
                        else {
                            continue;
                        };
                        let (o, p) = self.redirect(placed.at().obj, placed.at().prop);
                        let replaced = self
                            .inner
                            .reload
                            .assigned
                            .borrow()
                            .get(&o)
                            .is_some_and(|props| props.contains(&p));
                        if replaced {
                            continue;
                        }
                        self.untrack(|| self.in_place_unset(inst, j, od, od, &name, false))?;
                        out.push((inst.clone(), j, name));
                    }
                }
            }
        }
        Ok(out)
    }

    /// Whether objects can be added to `inst` and removed from it where it
    /// stands: it is of the tree a reload tracks. A row of a view, or what
    /// a `Loader` made from its `sourceComponent`, is tracked by itself.
    fn in_place_grows(&self, inst: &Rc<Instance>, roots: &[ObjectId], users: &Users) -> bool {
        let mut cur = inst.clone();
        while let Some((user, _)) = users.get(&Rc::as_ptr(&cur)) {
            cur = user.clone();
        }
        // One made from a file's address (a page a `StackView` pushed) is
        // made once, as a root is, and the next one is made from the file
        // as it is now.
        cur.objects
            .first()
            .is_some_and(|r| roots.contains(r) || self.inner.reload.info.borrow().contains_key(r))
    }

    /// Makes `old` again from `file` around the objects that stay: the
    /// added ones are made and given what the file writes, under the
    /// object they are written in. `None`, with nothing made left, when
    /// one cannot be.
    fn in_place_grow(
        &self,
        old: &Rc<Instance>,
        file: &Rc<LoadedFile>,
        now: CompIdx,
        m: &Objects,
        files: &Files,
        memo: &mut Renewals,
    ) -> Option<Grown> {
        let comp = file.ir.component(now);
        let was = old.file.ir.component(old.comp);
        let tops: Vec<usize> = m.added_tops(comp).collect();
        // One that goes before a sibling needs a list that can put it
        // there; the others are appended, as a creation does.
        for &j in &tops {
            let od = &comp.objects[j];
            let (Some(p), None) = (od.parent, &od.on) else {
                continue;
            };
            if is_element(od) {
                continue;
            }
            if anchor(comp, m, j).is_none() {
                continue;
            }
            let i = m.to_old[p.index()]?;
            let takes = self
                .in_place_list_prop(old, file, &comp.objects[p.index()], j, old.objects[i])
                .is_ok_and(|prop| self.list_takes_insert(old.objects[i], prop));
            if !takes {
                crate::diag::debug!(
                    "reload not in place: {} puts an object where its parent cannot",
                    file.ir.file
                );
                return None;
            }
        }
        let mut frame = AllocFrame::new(
            file.clone(),
            now,
            RootSpec::Existing(old.objects[0]),
            old.outer.as_ref().map(|o| renew(o, files, memo)),
            old.context,
        );
        frame.given = m
            .to_old
            .iter()
            .map(|o| {
                o.map(|i| {
                    let inner = old.inner[i].as_ref().map(|x| renew(x, files, memo));
                    (old.objects[i], inner)
                })
            })
            .collect();
        let mut a = Allocation { stack: vec![frame] };
        let mut cr = Creation::default();
        let undo = |cr: &Creation| {
            for &o in cr.all.iter().rev() {
                if self.is_alive(o) {
                    self.destroy_now(o);
                }
            }
        };
        let new = loop {
            match self.allocate_step(&mut cr, &mut a) {
                Ok(Some(inst)) => break inst,
                Ok(None) => {}
                Err(_) => {
                    undo(&cr);
                    return None;
                }
            }
        };
        memo.insert(Rc::as_ptr(old), new.clone());
        cr.top = Some(new.clone());
        for j in (0..comp.objects.len()).filter(|&j| m.to_old[j].is_none()) {
            if let Some(inner) = &new.inner[j] {
                self.reload_note_instances(inner);
            }
        }
        self.batch(|| {
            let ((), held) = self.hold_eager(|| {
                for &j in tops.iter().filter(|&&j| !is_element(&comp.objects[j])) {
                    let before = anchor(comp, m, j).map(|k| new.objects[k]);
                    self.in_place_attach(&new, j, before);
                }
                self.apply_aliases(&mut cr);
                for i in 0..cr.units.len() {
                    self.apply_unit(&mut cr, i);
                }
                self.units_applied(&mut cr);
            });
            cr.held = held;
            self.run_held(&cr);
        });
        self.release_held(&cr);
        if self
            .check_reached(&cr.all)
            // An animation that was added may be on a member of one that stays.
            .and_then(|()| self.check_reached(&new.objects))
            .and_then(|()| self.check_required(&cr))
            .and_then(|()| self.check_assignable())
            .is_err()
        {
            undo(&cr);
            return None;
        }
        let unset = (0..was.objects.len())
            .filter(|&i| m.to_new[i].is_none())
            .filter_map(|i| Some((was.objects[i].id.as_deref()?.to_owned(), old.objects[i])))
            .collect();
        let gone: Vec<usize> = m.removed_tops(was).collect();
        let ids = tops.iter().any(|&j| comp.objects[j].id.is_some())
            || (0..was.objects.len()).any(|i| m.to_new[i].is_none() && was.objects[i].id.is_some())
            || (0..comp.objects.len())
                .any(|j| m.to_old[j].is_none() && comp.objects[j].id.is_some());
        Some(Grown {
            old: old.clone(),
            gone: gone.into_iter().map(|i| old.objects[i]).collect(),
            carry: m
                .carry
                .iter()
                .map(|&(i, j)| (old.objects[i], new.objects[j]))
                .collect(),
            new,
            cr,
            tops,
            ids,
            unset,
        })
    }

    /// Puts the added object `j` of `inst` where the file writes it: on
    /// the default property of the object it is written in, before
    /// `before` or after what that holds, or on the property it operates
    /// on.
    fn in_place_attach(&self, inst: &Rc<Instance>, j: usize, before: Option<ObjectId>) {
        let comp = inst.file.ir.component(inst.comp);
        let od = &comp.objects[j];
        let Some(p) = od.parent else { return };
        let (parent, child) = (inst.objects[p.index()], inst.objects[j]);
        if let Some(on) = &od.on {
            self.apply_value_source(inst, parent, child, on);
            return;
        }
        let r = self
            .in_place_list_prop(inst, &inst.file, &comp.objects[p.index()], j, parent)
            .and_then(
                |prop| match before.or_else(|| self.in_place_first_part(parent, prop)) {
                    Some(a) => self.list_insert(parent, prop, child, a).map(drop),
                    None => self.list_append(parent, prop, child),
                },
            );
        if let Err(e) = r {
            self.warn(format!(
                "{}Cannot assign to non-existent default property ({e})",
                self.declared_at(child).unwrap_or_default()
            ));
        }
    }

    /// The first object in `parent`'s list `prop` that one of its native
    /// properties holds (a control's `background`, `contentItem`): a
    /// control takes those in when it completes, after what the file
    /// writes in it, so an object the file adds last goes before them.
    fn in_place_first_part(&self, parent: ObjectId, prop: PropIndex) -> Option<ObjectId> {
        let meta = self.meta_of(parent)?;
        self.untrack(|| {
            let Value::List(items) = self.read(parent, prop) else {
                return None;
            };
            let parts: Vec<ObjectId> = meta
                .properties
                .iter()
                .enumerate()
                .filter(|(_, p)| {
                    matches!(p.access, PropertyAccess::Field { .. })
                        && matches!(p.ty, TypeTag::Object(_))
                        && !p.is_alias()
                })
                .filter_map(|(i, _)| self.read(parent, PropIndex(i as u32)).as_object())
                .collect();
            items
                .iter()
                .filter_map(Value::as_object)
                .find(|o| parts.contains(o))
        })
    }

    /// The list property of `parent` (written as `def`) the object `j` is
    /// written in.
    fn in_place_list_prop(
        &self,
        inst: &Instance,
        file: &Rc<LoadedFile>,
        def: &ObjectDef,
        j: usize,
        parent: ObjectId,
    ) -> Result<PropIndex, EngineError> {
        match place(def, j).and_then(|(name, _, _)| name) {
            Some(name) => self.property_from(Some(inst), parent, name),
            None => self.children_default(file, &def.ty),
        }
    }

    /// What a creation does last, for the added objects of `g`: their
    /// types complete, the last made first, and then their
    /// `Component.onCompleted` runs.
    fn in_place_complete(&self, g: &Grown) {
        for &o in g.cr.all.iter().rev() {
            if self.is_alive(o)
                && let Err(e) = self.complete(o)
            {
                self.warn(e.to_string());
            }
        }
        let mut stack: Vec<ObjectId> = g.tops.iter().rev().map(|&j| g.new.objects[j]).collect();
        while let Some(o) = stack.pop() {
            let Some(node) = g.cr.nodes.get(&o) else {
                continue;
            };
            for (inst, expr) in &node.handlers {
                if self.is_alive(o) {
                    self.call_expr(inst, *expr, &[]);
                }
            }
            if let Some(att) = self.existing_attached_object(
                o,
                &MetaRef::Static(<Component as LjosType>::static_meta()),
            ) {
                let _ = self.emit_by_name(att, "completed", &[]);
            }
            stack.extend(node.children.iter().copied());
        }
    }

    /// Whether the edit can be applied to `t` as it stands: nothing that
    /// outranks the file sets the edited members, but a user of the
    /// component, whose own value or function the instance keeps (and is
    /// left out of `t`), as a fresh load gives it.
    fn in_place_applies(
        &self,
        t: &mut EditedObject,
        c: &Changed,
        users: &Users,
    ) -> Result<(), &'static str> {
        let id = t.inst.objects[t.was];
        if !self.is_alive(id) {
            return Ok(());
        }
        // A PropertyChanges keeps what it is given for its target: it is
        // handed the member again, as written now. One of its own, or one
        // no longer given, is the full path's.
        if self.foreign_keeper(id).is_some() {
            let handed = t.obj != 0
                && t.renamed.is_empty()
                && t.fresh.is_empty()
                && t.names.iter().all(|name| {
                    let first = name.split('.').next().unwrap_or(name);
                    self.property_index(id, first).is_err()
                        && keeps(t.def, name)
                        && !t.old.attached.iter().any(|a| is_or_under(name, &a.written))
                });
            if !handed {
                return Err("a state or a Binding holds the edited object");
            }
            return Ok(());
        }
        let given = self.inner.reload.given.borrow();
        let given = given.get(&id);
        let old = &c.old.ir.component(t.inst.comp).objects[t.was];
        if given.is_some_and(|g| {
            t.renamed
                .iter()
                .any(|(a, b)| g.iter().any(|n| n == a || n == b))
        }) {
            return Err("a renamed property is given where the object is made");
        }
        // A user that declares members on the object gave it a type of
        // its own, built on the old one: that is built again.
        if !t.renamed.is_empty() {
            let live = self.meta_of(id);
            let own = self.object_meta(&t.inst.file, t.inst.comp, t.was).ok();
            let (Some(live), Some(own)) = (live, own) else {
                return Err("a renamed property's object has no type of its file");
            };
            let mut by = None;
            if !MetaRef::ptr_eq(&live, &own) {
                let mut below = t.inst.clone();
                let mut root = t.was == 0;
                loop {
                    let Some((user, i)) = users.get(&Rc::as_ptr(&below)).filter(|_| root) else {
                        return Err("a renamed property's object has a type of no user");
                    };
                    let theirs = self.object_meta(&user.file, user.comp, *i);
                    if theirs.is_ok_and(|m| MetaRef::ptr_eq(&live, &m)) {
                        by = Some((user.clone(), *i));
                        break;
                    }
                    root = *i == 0;
                    below = user.clone();
                }
            }
            t.renames = Some((own, by));
        }
        for name in &t.fresh {
            self.untrack(|| self.in_place_unset(&t.inst, t.was, t.old, t.def, name, false))?;
        }
        // What took an item in (a view its page, a view or a Loader what
        // it makes, a control its part) sized and placed it as it was
        // made, from the anchors it had then, and asks again when a fresh
        // load makes it. A child its parent holds in the file is laid
        // out by what it gives itself, in place.
        if LAYING
            .iter()
            .any(|l| anchor_given(old, l) != anchor_given(t.def, l))
            && !self.in_place_held_by_parent(&t.inst, c.old.ir.component(t.inst.comp), t.was)
        {
            return Err("an item something took in is anchored anew");
        }
        let mut missing = Vec::new();
        for name in &t.names {
            if !gives(t.def, name) {
                self.untrack(|| self.in_place_unset(&t.inst, t.was, t.old, t.def, name, false))?;
                if given.is_some_and(|g| {
                    g.iter()
                        .any(|n| is_or_under(n, name) || is_or_under(name, n))
                }) {
                    return Err("an edited member is given where the object is made");
                }
                continue;
            }
            let Some(target) = self.untrack(|| self.in_place_placed(&t.inst, id, t.def, name))
            else {
                // Through a name the object has not (an alias since
                // renamed): a fresh load finds no more.
                let first = name.split('.').next().unwrap_or(name);
                if keeps(t.def, name) && self.property_index(id, first).is_err() {
                    missing.push(name.clone());
                    continue;
                }
                return Err("an edited member is not found");
            };
            let target = target.at();
            // A member the file did not give may be held by what took it
            // over (a view sizes a page that has no size of its own),
            // which decides again when the object is made again. The
            // anchors the file gave hold what they lay out, and decide
            // again in place.
            if !sets(old, name) && self.taken_over(target.obj, target.prop) {
                return Err("an edited member is held by what took it over");
            }
            if given.is_some_and(|g| {
                g.iter()
                    .any(|n| is_or_under(n, name) || is_or_under(name, n))
            }) {
                return Err("an edited member is given where the object is made");
            }
        }
        t.names.retain(|n| !missing.contains(n));
        t.missing = missing;
        let wholes: Vec<&str> = c
            .whole
            .iter()
            .filter(|(comp, obj, _)| *comp == t.inst.comp && *obj == t.obj)
            .map(|(.., alias)| alias.as_str())
            .collect();
        // Up the objects that use the component as their type, while the
        // edited object is the root of the one below. Only the first sees
        // the aliases of the component's root.
        let mut below = t.inst.clone();
        let mut root = t.obj == 0;
        let mut first = true;
        while let Some((user, i)) = users.get(&Rc::as_ptr(&below)) {
            let ud = &user.file.ir.component(user.comp).objects[*i];
            // Its own function of the name is the one the object has.
            if root {
                t.functions
                    .retain(|f| !ud.functions.iter().any(|d| d.name == *f));
            }
            let mut kept = Vec::new();
            for name in &t.names {
                if root && aliased(&user.file.ir, user.comp, *i, name) {
                    return Err("a user of the component has an alias of the edited member");
                }
                // What the user gives outranks the file. One that gives a
                // part of the edited member alone has it written on the
                // file's, which only a fresh object starts from.
                if root && sets(ud, name) {
                    if !covers(ud, name) {
                        return Err("a user of the component sets a part of the edited member");
                    }
                    kept.push(name.clone());
                }
                if first && let Some(a) = wholes.iter().find(|a| sets_through(ud, a, name)) {
                    if !covers(ud, &format!("{a}.{name}")) {
                        return Err("a user of the component sets a part of the edited member");
                    }
                    kept.push(name.clone());
                }
                // A member of a value no longer given takes the value back
                // whole, the user's members in it too.
                if !kept.contains(name)
                    && (!gives(t.def, name) || t.fresh.contains(name))
                    && let Some((value, _)) = name.rsplit_once('.')
                    && (root && sets(ud, value)
                        || first && wholes.iter().any(|a| sets_through(ud, a, value)))
                    && self.is_value(&t.inst, id, value)
                {
                    return Err("a user of the component sets another member of the value");
                }
            }
            t.names.retain(|n| !kept.contains(n));
            first = false;
            root = root && *i == 0;
            if !root {
                break;
            }
            below = user.clone();
        }
        Ok(())
    }

    /// Whether object `j` of `inst` (`comp` as the old file writes it) is
    /// a child its parent holds in the file, and stands in it as an item
    /// there: not a page, a part, a delegate or a root, which what made
    /// them took in.
    fn in_place_held_by_parent(&self, inst: &Instance, comp: &ComponentDef, j: usize) -> bool {
        let Some(p) = comp.objects[j].parent else {
            return false;
        };
        let Ok(k) = u32::try_from(j) else {
            return false;
        };
        let written = comp.objects[p.index()]
            .children
            .contains(&ObjectValue::Object(ObjIdx(k)));
        let id = inst.objects[j];
        written && self.untrack(|| self.visual_parent(id)) == Some(inst.objects[p.index()])
    }

    /// Where `od` writes the member `name` of `obj`: among its own, in a
    /// group (`font.pixelSize`) or on what is attached (`Layout.fillWidth`).
    fn in_place_placed<'d>(
        &self,
        inst: &Rc<Instance>,
        obj: ObjectId,
        od: &'d ObjectDef,
        name: &str,
    ) -> Option<Placed<'d>> {
        let Some((path, leaf)) = name.rsplit_once('.') else {
            return Some(Placed::Member {
                at: self.member_target(Some(inst), obj, &[], name).ok()?,
                members: Cow::Borrowed(&od.members),
                leaf: name.to_owned(),
            });
        };
        if let Some(g) = od.grouped.iter().find(|g| g.path.join(".") == path) {
            if let Some((at, _)) = self.value_target(Some(inst), obj, &g.path) {
                return Some(Placed::Value {
                    at,
                    on: obj,
                    members: Cow::Borrowed(&g.members),
                    path: g.path.to_vec(),
                });
            }
            return Some(Placed::Member {
                at: self.member_target(Some(inst), obj, &g.path, leaf).ok()?,
                members: Cow::Borrowed(&g.members),
                leaf: leaf.to_owned(),
            });
        }
        let (a, rest) = od.attached.iter().find_map(|a| {
            let rest = name.strip_prefix(a.written.as_str())?.strip_prefix('.')?;
            Some((a, rest))
        })?;
        if a.ty.is_component() {
            return None;
        }
        let meta = self.type_meta(&inst.file, &a.ty).ok()?;
        // Made with its object; one made later is made by what reads it.
        let att = self.existing_attached_object(obj, &meta)?;
        let fields = self.value_fields_of(att, &a.members).by_path;
        let through = rest.rsplit_once('.').map(|(t, _)| t);
        if let Some((path, m)) = fields
            .into_iter()
            .find(|(p, _)| through.is_some_and(|t| p.join(".") == t))
        {
            let (at, _) = self.value_target(None, att, &path)?;
            return Some(Placed::Value {
                at,
                on: att,
                members: Cow::Owned(m),
                path,
            });
        }
        Some(Placed::Member {
            at: self.member_target(None, att, &[], rest).ok()?,
            // A field's name is not `rest`: that was found above.
            members: Cow::Borrowed(&a.members),
            leaf: rest.to_owned(),
        })
    }

    /// Gives `obj` the member `name` as the new file writes it.
    fn in_place_set(&self, inst: &Rc<Instance>, obj: ObjectId, od: &ObjectDef, name: &str) {
        self.in_place_give(inst, obj, od, name, None);
    }

    /// [`Engine::in_place_set`], where the members of the value that is or
    /// holds `name` last gave `before`: what they give now, unless said.
    fn in_place_give(
        &self,
        inst: &Rc<Instance>,
        obj: ObjectId,
        od: &ObjectDef,
        name: &str,
        before: Option<Given>,
    ) {
        let Some(placed) = self.untrack(|| self.in_place_placed(inst, obj, od, name)) else {
            return;
        };
        let t = match placed {
            // Its fields are folded into one value, or one binding.
            Placed::Value {
                at,
                on,
                members,
                path,
            } => {
                let whole = super::super::whole_binding(&od.members, &path);
                // Members given one by one stay as they are, but the one
                // edited: a user of the component may give the others.
                let members = match name.rsplit_once('.') {
                    Some((_, leaf))
                        if whole.is_none()
                            && (members.bindings.is_empty()
                                || self.members_under(at.obj, at.prop).is_some()) =>
                    {
                        Cow::Owned(only(&members, leaf))
                    }
                    _ => members,
                };
                let before = before.unwrap_or_else(|| self.members_given(at.obj, at.prop));
                let give = || {
                    self.apply_value_members(inst, on, &members, &path, whole, Some(before));
                };
                match whole {
                    Some(_) => self.under_lent(at.obj, at.prop, give),
                    None => give(),
                }
                at
            }
            Placed::Member { at, members, leaf } => {
                let before = before.unwrap_or_else(|| self.members_given(at.obj, at.prop));
                let (o, p) = self.redirect(at.obj, at.prop);
                // What stands on the whole goes on doing so.
                let whole = members.bindings.iter().find(|b| b.name == leaf);
                let whole = whole.filter(|_| {
                    self.beside_whole(inst, obj, od, name).is_some()
                        || self.any_lent((o, p, None)) && self.is_value(inst, obj, name)
                });
                self.under_lent(at.obj, at.prop, || {
                    if whole.is_none() {
                        self.in_place_member(inst, &at, &members, &leaf);
                    }
                    self.in_place_beside(inst, obj, od, name, whole, before);
                });
                at
            }
        };
        self.reload_forget_assigned(&t);
    }

    /// The members `od` writes beside the whole value `name` of `obj`:
    /// `font.bold` beside `font`.
    fn beside_whole<'d>(
        &self,
        inst: &Rc<Instance>,
        obj: ObjectId,
        od: &'d ObjectDef,
        name: &str,
    ) -> Option<&'d Group> {
        let g = od.grouped.iter().find(|g| g.path.join(".") == name)?;
        self.is_value(inst, obj, name).then_some(g)
    }

    /// Puts the members `od` writes beside the whole value `name` on what
    /// an edit made of that: on `whole`, the binding it has now, or on the
    /// value as it is.
    fn in_place_beside(
        &self,
        inst: &Rc<Instance>,
        obj: ObjectId,
        od: &ObjectDef,
        name: &str,
        whole: Option<&PropertyBinding>,
        before: Given,
    ) {
        if let Some(g) = self.beside_whole(inst, obj, od, name) {
            self.apply_value_members(inst, obj, &g.members, &g.path, whole, Some(before));
        } else if whole.is_some() {
            let path: Vec<ljos_ir::Text> = name.split('.').map(ljos_ir::Text::from).collect();
            let none = Members::default();
            self.apply_value_members(inst, obj, &none, &path, whole, Some(before));
        }
    }

    /// Whether `path` from `obj` leads to a value with members (`font`), as
    /// the file of `inst` sees it.
    fn is_value(&self, inst: &Rc<Instance>, obj: ObjectId, path: &str) -> bool {
        let path: Vec<ljos_ir::Text> = path.split('.').map(ljos_ir::Text::from).collect();
        self.untrack(|| self.value_target(Some(inst), obj, &path))
            .is_some()
    }

    /// The edit outranks what a script assigned to `t`.
    fn reload_forget_assigned(&self, t: &Target) {
        let (o, p) = self.redirect(t.obj, t.prop);
        if let Some(props) = self.inner.reload.assigned.borrow_mut().get_mut(&o) {
            props.retain(|q| *q != p);
        }
    }

    /// Tells of the member `name` that `od` gives through a name its
    /// object has not, as a fresh load does.
    fn in_place_missing(&self, inst: &Rc<Instance>, obj: ObjectId, od: &ObjectDef, name: &str) {
        let leaf = name.rsplit('.').next().unwrap_or(name);
        let Some((m, _)) = held_in(od, name) else {
            return;
        };
        let at = match m.bindings.iter().find(|b| b.name == leaf) {
            Some(b) => inst.file.ir.expr(b.expr).span,
            None => match m.assignments.iter().find(|a| a.name == leaf) {
                Some(a) => a.span,
                None => return,
            },
        };
        let lost = Member {
            inst,
            owner: obj,
            on: obj,
            attached: None,
            names: lost::names(&[], name),
            is_handler: false,
            at: format!("{}:{}:{}: ", inst.url(), at.line, at.column),
        };
        self.lost_member(&lost, &mut Vec::new());
    }

    /// An anchor to nothing leaves an item where the anchor last put it,
    /// where a fresh load leaves it at the place it gives itself. Each axis
    /// of object `j` of `inst` that only anchors whose binding reads an id
    /// that is gone placed (`gone`, by anchor) goes back to what `od`
    /// gives, or else to what a new object of its type has.
    fn in_place_unanchor(
        &self,
        inst: &Rc<Instance>,
        j: usize,
        od: &ObjectDef,
        gone: &dyn Fn(&str) -> bool,
    ) {
        let given = |leaf: &str| anchor_given(od, leaf);
        let mut reset = Vec::new();
        for (sides, middle, pos, size) in [
            (["left", "right"], &["horizontalCenter"][..], "x", "width"),
            (
                ["top", "bottom"],
                &["verticalCenter", "baseline"][..],
                "y",
                "height",
            ),
        ] {
            let leaves: Vec<&str> = sides
                .iter()
                .chain(middle)
                .chain(&["centerIn", "fill"])
                .copied()
                .filter(|l| given(l))
                .collect();
            if leaves.is_empty() || !leaves.iter().all(|l| gone(l)) {
                continue;
            }
            reset.push(pos);
            if sides.iter().all(|l| given(l)) || given("fill") {
                reset.push(size);
            }
        }
        if reset.is_empty() {
            return;
        }
        let id = inst.objects[j];
        for name in reset {
            if gives(od, name) {
                self.in_place_set(inst, id, od, name);
            } else {
                let _ = self.in_place_unset(inst, j, od, od, name, true);
            }
        }
    }

    /// Why an alias of an object made again cannot be pointed at the new
    /// one in place: a state or a `Binding` writes through that alias of
    /// that object, or aims at the object it stands for, and holds the old
    /// one; or a user gives an object through it. The full path gives the
    /// new one all of that, as a fresh load does. Another object's alias
    /// of the same name is not this one.
    fn in_place_realias_held(
        &self,
        changed: &[Changed],
        instances: &[Rc<Instance>],
        users: &Users,
    ) -> Option<&'static str> {
        // The object that has each alias, and the alias's name.
        let mut owners: Vec<(ObjectId, &str)> = Vec::new();
        let mut olds: Vec<ObjectId> = Vec::new();
        for c in changed.iter().filter(|c| !c.realias.is_empty()) {
            for inst in instances.iter().filter(|i| Rc::ptr_eq(&i.file, &c.old)) {
                let comp = c.old.ir.component(inst.comp);
                let m = &c.objects[inst.comp.index()];
                for (_, j, name) in c.realias.iter().filter(|r| r.0 == inst.comp) {
                    let was = m.to_old.get(*j).copied().flatten();
                    owners.extend(
                        was.and_then(|i| inst.objects.get(i).copied())
                            .map(|o| (o, name.as_str())),
                    );
                    let stood = was
                        .and_then(|i| comp.objects[i].properties.iter().find(|p| p.name == *name))
                        .and_then(|p| p.alias.as_ref())
                        .filter(|a| a.path.is_empty())
                        .and_then(|a| a.object)
                        .filter(|o| o.component == inst.comp)
                        .and_then(|o| inst.objects.get(o.object.index()).copied());
                    olds.extend(stood);
                    if *j == 0
                        && let Some((user, i)) = users.get(&Rc::as_ptr(inst))
                        && gives_object_under(&user.file.ir.component(user.comp).objects[*i], name)
                    {
                        return Some("an object is given through an alias of an object made again");
                    }
                }
            }
        }
        if owners.is_empty() && olds.is_empty() {
            return None;
        }
        for inst in instances {
            let comp = inst.file.ir.component(inst.comp);
            for (j, od) in comp.objects.iter().enumerate() {
                let Some(&id) = inst.objects.get(j) else {
                    continue;
                };
                if !self.is_alive(id) || self.foreign_keeper(id).is_none() {
                    continue;
                }
                let target = self
                    .property_index(id, "target")
                    .ok()
                    .map(|p| self.untrack(|| self.read(id, p)));
                if let Some(Value::Object(o)) = target
                    && olds.contains(&o)
                {
                    return Some("a state or a Binding holds an object made again");
                }
                // A `Binding`'s `property` is written as a string.
                let named = self
                    .property_index(id, "property")
                    .ok()
                    .map(|p| self.untrack(|| self.read(id, p)))
                    .and_then(|v| match v {
                        Value::String(s) if !s.is_empty() => Some(s.to_string()),
                        _ => None,
                    });
                // `PropertyChanges { other.current.opacity: 0.5 }` has no
                // `target`: the name starts at an id in sight.
                let by_id = |n: &str| {
                    let (id, rest) = n.split_once('.')?;
                    Some((self.keeper_id(inst, id)?, rest.to_owned()))
                };
                let held = given_names(od).chain(named).any(|n| match target {
                    Some(Value::Object(t)) => self.in_place_walks_through(t, &n, &owners),
                    _ => match by_id(&n) {
                        Some((o, rest)) => {
                            olds.contains(&o) || self.in_place_walks_through(o, &rest, &owners)
                        }
                        // Where it writes is not known: by name.
                        None => n.split('.').any(|s| owners.iter().any(|(_, a)| *a == s)),
                    },
                });
                if held {
                    return Some("a state or a Binding holds an object made again");
                }
            }
        }
        None
    }

    /// Whether writing the dotted `name` on `from` goes through one of
    /// `owners`' aliases: each part read on the object the parts before it
    /// reached.
    fn in_place_walks_through(
        &self,
        from: ObjectId,
        name: &str,
        owners: &[(ObjectId, &str)],
    ) -> bool {
        let mut cur = from;
        for part in name.split('.') {
            if owners.iter().any(|&(o, a)| o == cur && a == part) {
                return true;
            }
            let next = self
                .property_index(cur, part)
                .ok()
                .map(|p| self.untrack(|| self.read(cur, p)));
            match next {
                Some(Value::Object(o)) if self.is_alive(o) => cur = o,
                _ => return false,
            }
        }
        false
    }

    /// Hands the keeper of `id` (foreign.rs), an object of `inst`, the
    /// member `name` as `od` now writes it.
    fn in_place_keep(&self, inst: &Rc<Instance>, id: ObjectId, od: &ObjectDef, name: &str) {
        let (path, leaf) = match name.rsplit_once('.') {
            Some((p, l)) => (p.split('.').map(ljos_ir::Text::from).collect(), l),
            None => (Vec::new(), name),
        };
        let Some((m, _)) = held_in(od, name) else {
            return;
        };
        if let Some(b) = m.bindings.iter().find(|b| b.name == leaf) {
            self.keep_foreign_binding(inst, id, &path, b);
        } else if let Some(a) = m.assignments.iter().find(|a| a.name == leaf) {
            self.keep_foreign_literal(inst, id, &path, a);
        }
    }

    /// Takes the member `name` of object `j` of `inst`, which `old` gave
    /// and `new` no longer gives, back to what a fresh object of its type
    /// has: what the component it is made from gives it, or else what a
    /// new native object has (its reset, or its default). With `apply`
    /// false only tells whether it can.
    fn in_place_unset(
        &self,
        inst: &Rc<Instance>,
        j: usize,
        old: &ObjectDef,
        new: &ObjectDef,
        name: &str,
        apply: bool,
    ) -> Result<(), &'static str> {
        let obj = inst.objects[j];
        if !self.is_alive(obj) {
            return Ok(());
        }
        // Whether `od` declares the member, and as an alias.
        let declared = |od: &ObjectDef| {
            od.properties
                .iter()
                .find(|p| p.name == name)
                .map(|p| p.alias.is_some())
        };
        if declared(new) == Some(true) {
            return Err("a member no longer given is an alias");
        }
        // A value (`font`) goes back whole, and what the file still gives
        // of it is put on it again.
        if let Some((path, leaf)) = name.rsplit_once('.') {
            let p: Vec<ljos_ir::Text> = path.split('.').map(ljos_ir::Text::from).collect();
            if let Some((at, ty)) = self.value_target(Some(inst), obj, &p) {
                if self.in_place_inner_sets(inst, j, path) {
                    return Err("the component an object is made from gives the value");
                }
                if apply {
                    let mut before = self.members_given(at.obj, at.prop);
                    before.forget(&ty, leaf);
                    self.in_place_reset_to_new(&at);
                    if given_names(new).any(|n| n == path) {
                        self.in_place_give(inst, obj, new, path, Some(before));
                    } else {
                        self.in_place_beside(inst, obj, new, path, None, before);
                    }
                    self.reload_forget_assigned(&at);
                }
                return Ok(());
            }
        }
        // The component it is made from, the outermost first.
        if declared(new).is_none() {
            let mut cur = inst.inner.get(j).cloned().flatten();
            while let Some(inner) = cur {
                let root = &inner.file.ir.component(inner.comp).objects[0];
                if gives(root, name) {
                    if apply {
                        let before = self.whole_let_go(inst, obj, name);
                        self.in_place_set(&inner, obj, root, name);
                        self.in_place_beside(inst, obj, new, name, None, before);
                    }
                    return Ok(());
                }
                if sets(root, name) {
                    return Err("the component an object is made from gives a part of it");
                }
                match declared(root) {
                    Some(true) => return Err("a member no longer given is an alias"),
                    Some(false) => break,
                    None => {}
                }
                cur = inner.inner.first().cloned().flatten();
            }
        }
        let at = match old.attached.iter().find_map(|a| {
            let rest = name.strip_prefix(a.written.as_str())?.strip_prefix('.')?;
            Some((a, rest))
        }) {
            Some((a, rest)) => {
                if a.ty.is_component() || rest.contains('.') {
                    return Err("a member no longer given is attached");
                }
                let meta = self
                    .type_meta(&inst.file, &a.ty)
                    .map_err(|_| "a member no longer given is attached")?;
                let att = self
                    .existing_attached_object(obj, &meta)
                    .ok_or("a member no longer given is attached")?;
                self.member_target(None, att, &[], rest)
            }
            None => match name.rsplit_once('.') {
                Some((path, leaf)) => {
                    let p: Vec<ljos_ir::Text> = path.split('.').map(ljos_ir::Text::from).collect();
                    self.member_target(Some(inst), obj, &p, leaf)
                }
                None => self.member_target(Some(inst), obj, &[], name),
            },
        }
        .map_err(|_| "a member no longer given is not found")?;
        if self.alias_target(at.obj, at.prop).is_some() {
            // What it leads to may be given where that is written.
            return Err("a member no longer given is an alias");
        }
        if apply {
            // A template written in the member goes with it: a fresh load
            // never makes its `Component`.
            let inline = held_in(old, name).is_some_and(|(m, leaf)| {
                m.objects.iter().any(|a| {
                    a.name == leaf
                        && !a.values.is_empty()
                        && a.values
                            .iter()
                            .all(|v| matches!(v, ObjectValue::Component(_)))
                })
            });
            let template = inline
                .then(|| self.untrack(|| self.read(at.obj, at.prop)).as_object())
                .flatten()
                .filter(|c| self.inner.reload.templates.borrow().contains(c));
            let before = self.whole_let_go(inst, obj, name);
            self.in_place_reset_to_new(&at);
            self.in_place_beside(inst, obj, new, name, None, before);
            let (o, p) = self.redirect(at.obj, at.prop);
            if self.is_whole_group(o, p) {
                // The group went with its members, some of which the file
                // gives on their own.
                for member in given_names(new).filter(|n| n != name && is_or_under(n, name)) {
                    self.in_place_give(inst, obj, new, &member, None);
                }
            }
            self.reload_forget_assigned(&at);
            if let Some(c) = template.filter(|c| self.is_alive(*c)) {
                self.destroy_now(c);
            }
        }
        Ok(())
    }

    /// What the members of the value `name` of `obj` last gave, once the
    /// file no longer gives the whole of it.
    fn whole_let_go(&self, inst: &Rc<Instance>, obj: ObjectId, name: &str) -> Given {
        let path: Vec<ljos_ir::Text> = name.split('.').map(ljos_ir::Text::from).collect();
        let at = self.untrack(|| self.value_target(Some(inst), obj, &path));
        let mut before = at
            .map(|(at, _)| self.members_given(at.obj, at.prop))
            .unwrap_or_default();
        before.forget_whole();
        before
    }

    /// Whether a component object `j` of `inst` is made from, or one that
    /// is made from in turn, sets `path`.
    fn in_place_inner_sets(&self, inst: &Rc<Instance>, j: usize, path: &str) -> bool {
        let mut cur = inst.inner.get(j).cloned().flatten();
        while let Some(inner) = cur {
            if sets(&inner.file.ir.component(inner.comp).objects[0], path) {
                return true;
            }
            cur = inner.inner.first().cloned().flatten();
        }
        false
    }

    /// Puts `t` as a new object of its type has it, with no binding.
    fn in_place_reset_to_new(&self, t: &Target) {
        self.under_lent(t.obj, t.prop, || {
            let (o, p) = self.redirect(t.obj, t.prop);
            let r = if self.is_whole_group(o, p) {
                self.ungive_group(o, p)
            } else {
                self.reset_own(o, p, true)
            };
            // A native type follows something of its own when not given it.
            let r = r.and_then(|()| match self.reload_default_of(t.obj, t.prop) {
                Some(f) => {
                    let f = move |e: &Engine| Some(f(e));
                    let given = (By::Type, Onto::Own);
                    self.bind_free(t.obj, t.prop, f, false, Free::Never, given)
                }
                None => Ok(()),
            });
            if let Err(e) = r {
                let at = self.declared_at(t.obj).unwrap_or_default();
                self.warn(format!("{at}{e}"));
            }
        });
    }

    fn in_place_member(&self, inst: &Rc<Instance>, t: &Target, m: &Members, name: &str) {
        if let Some(a) = m.assignments.iter().find(|a| a.name == name) {
            if matches!(a.value, Literal::Undefined) {
                if let Err(e) =
                    self.write_internal(t.obj, t.prop, Value::Undefined, WriteKind::Initial)
                {
                    let (line, col) = (a.span.line, a.span.column);
                    self.warn(format!("{}:{line}:{col}: {e}", inst.file.url));
                }
            } else {
                self.apply_literal(inst, t, &a.value, (a.span.line, a.span.column));
            }
        } else if let Some(pb) = m.bindings.iter().find(|b| b.name == name) {
            self.install_binding(inst, t, pb, None);
        }
    }

    /// Tells the objects of the changed files, and their bindings, where
    /// they are now written.
    fn in_place_relocate(
        &self,
        changed: &[Changed],
        added: &crate::collections::FxHashSet<ObjectId>,
    ) {
        let moved: HashMap<&str, &Moves> = changed
            .iter()
            .filter(|c| !c.moved.is_empty())
            .map(|c| (c.old.url.as_str(), &c.moved))
            .collect();
        if moved.is_empty() {
            return;
        }
        #[cfg(feature = "js")]
        if let Some(js) = self.inner.js.borrow().as_ref() {
            let mut lines = js.lines.borrow_mut();
            for c in changed.iter().filter(|c| !c.moved.is_empty()) {
                lines.moved(&c.old.url, &c.new, &c.moved);
            }
        }
        let shift = |l: &mut crate::object::Location| {
            if let Some(&(line, column)) = moved
                .get(l.url.as_str())
                .and_then(|m| m.get(&(l.line, l.column)))
            {
                l.line = line;
                l.column = column;
            }
        };
        let mut store = self.inner.store.borrow_mut();
        for (id, h) in store.objects.iter_mut() {
            // Made where the new file writes it.
            if added.contains(&id) {
                continue;
            }
            h.note_places();
            let Some(ext) = h.ext.as_deref_mut() else {
                continue;
            };
            if let Some(l) = &mut ext.location {
                shift(l);
            }
            for b in &mut ext.binding_locs {
                shift(&mut b.at);
            }
        }
    }

    /// Gives each moved object's new one what scripts and its state gave
    /// the old one, before the old one goes. Says which properties of the
    /// new ones a script gave.
    fn in_place_carry(&self, grown: &[Grown]) -> Vec<(ObjectId, PropName)> {
        let st = &self.inner.reload;
        let mut assigned = Vec::new();
        if grown.iter().all(|g| g.carry.is_empty()) {
            return assigned;
        }
        let state_props = st.state_props.borrow().clone();
        let migrators = st.migrators.borrow().clone();
        let was_muting = (st.muting.get(), st.muted_all.get());
        st.muting.set(true);
        st.muted_all.set(true);
        self.batch(|| {
            for &(from, to) in grown.iter().flat_map(|g| &g.carry) {
                if !self.is_alive(from) || !self.is_alive(to) {
                    continue;
                }
                if let Some(taken) = self.reload_take(from, &state_props, &migrators) {
                    assigned.extend(
                        taken
                            .values
                            .iter()
                            .filter(|c| c.script)
                            .map(|c| (to, c.name.clone())),
                    );
                    self.reload_give(to, taken, &Default::default(), &migrators);
                }
            }
        });
        st.muting.set(was_muting.0);
        st.muted_all.set(was_muting.1);
        assigned
    }

    /// Runs the bindings of `obj` again, keeping where each came from.
    fn in_place_refresh(&self, obj: ObjectId) {
        let nodes: Vec<NodeId> = {
            let store = self.inner.store.borrow();
            match store.objects.get(obj) {
                Some(h) => h.nodes.iter().collect(),
                None => return,
            }
        };
        for n in nodes {
            let _ = self.inner.graph.refresh(n);
        }
    }

    /// Whether an object is one of `roots` or owned by one, remembered per
    /// object asked about.
    fn in_place_under_roots<'a>(&'a self, roots: &'a [ObjectId]) -> impl Fn(ObjectId) -> bool + 'a {
        let seen: core::cell::RefCell<HashMap<ObjectId, bool>> = Default::default();
        move |o: ObjectId| {
            let mut walked = Vec::new();
            let mut cur = Some(o);
            let found = loop {
                let Some(c) = cur else { break false };
                if let Some(v) = seen.borrow().get(&c) {
                    break *v;
                }
                if roots.contains(&c) {
                    break true;
                }
                walked.push(c);
                cur = self.owner(c);
            };
            let mut seen = seen.borrow_mut();
            for w in walked {
                seen.insert(w, found);
            }
            found
        }
    }
}

/// `growing` in the order it is grown in: an instance after those it
/// holds, by `inner` (one used as a type) or by `outer` (the instance a
/// row is made in), however deep.
fn grow_order(growing: &[(Rc<Instance>, usize)]) -> Vec<(&Rc<Instance>, usize)> {
    fn visit<'a>(
        inst: &Rc<Instance>,
        at: &HashMap<*const Instance, (&'a Rc<Instance>, usize)>,
        seen: &mut crate::collections::FxHashSet<*const Instance>,
        out: &mut Vec<(&'a Rc<Instance>, usize)>,
    ) {
        if !seen.insert(Rc::as_ptr(inst)) {
            return;
        }
        for held in inst.outer.iter().chain(inst.inner.iter().flatten()) {
            visit(held, at, seen, out);
        }
        if let Some(&g) = at.get(&Rc::as_ptr(inst)) {
            out.push(g);
        }
    }
    let at: HashMap<*const Instance, (&Rc<Instance>, usize)> = growing
        .iter()
        .map(|(i, c)| (Rc::as_ptr(i), (i, *c)))
        .collect();
    let mut seen = crate::collections::FxHashSet::default();
    let mut out = Vec::with_capacity(growing.len());
    for (inst, _) in growing {
        visit(inst, &at, &mut seen, &mut out);
    }
    out
}

/// `inst` with the files of `files` for theirs, and so its outer and
/// inner instances; `inst` itself when none of them changed.
fn renew(inst: &Rc<Instance>, files: &Files, memo: &mut Renewals) -> Rc<Instance> {
    if let Some(r) = memo.get(&Rc::as_ptr(inst)) {
        return r.clone();
    }
    let outer = inst.outer.as_ref().map(|o| renew(o, files, memo));
    let inner: Vec<Option<Rc<Instance>>> = inst
        .inner
        .iter()
        .map(|i| i.as_ref().map(|i| renew(i, files, memo)))
        .collect();
    // One of a template the file no longer has keeps the old file: it
    // goes with what it is made in.
    let now = files
        .get(&Rc::as_ptr(&inst.file))
        .and_then(|r| r.of(inst.comp));
    let same = |a: &Option<Rc<Instance>>, b: &Option<Rc<Instance>>| match (a, b) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    };
    let unchanged = now.is_none()
        && same(&outer, &inst.outer)
        && inner.iter().zip(&inst.inner).all(|(a, b)| same(a, b));
    let r = if unchanged {
        inst.clone()
    } else {
        let (file, comp) = now.unwrap_or_else(|| (inst.file.clone(), inst.comp));
        Rc::new(Instance {
            file,
            comp,
            objects: inst.objects.clone(),
            inner,
            outer,
            context: inst.context,
        })
    };
    memo.insert(Rc::as_ptr(inst), r.clone());
    r
}

/// `given` names `name` or a member of it (`font.bold` of `font`).
fn is_or_under(given: &str, name: &str) -> bool {
    given == name
        || given
            .strip_prefix(name)
            .is_some_and(|rest| rest.starts_with('.'))
}

/// Whether `od` gives `name` a value or a binding.
fn gives(od: &ObjectDef, name: &str) -> bool {
    held_in(od, name).is_some_and(|(m, leaf)| {
        m.assignments.iter().any(|a| a.name == leaf) || m.bindings.iter().any(|b| b.name == leaf)
    })
}

/// Whether `od` gives `name` a value or a binding of its own, not in
/// what is attached: what a keeper is handed in place.
fn keeps(od: &ObjectDef, name: &str) -> bool {
    !od.attached.iter().any(|a| is_or_under(name, &a.written)) && gives(od, name)
}

/// Whether `od` gives its object all of `name`: `name` itself or what
/// it is a member of.
pub(super) fn covers(od: &ObjectDef, name: &str) -> bool {
    given_names(od).any(|g| is_or_under(name, &g))
}

/// Whether `od` gives its object `name` in any way: `name` itself, a
/// member of it, or what it is a member of.
fn sets(od: &ObjectDef, name: &str) -> bool {
    given_names(od).any(|g| is_or_under(&g, name) || is_or_under(name, &g))
}

/// The members `od` gives, dotted under their group or what is attached.
fn given_names(od: &ObjectDef) -> impl Iterator<Item = String> + '_ {
    fn of<'m>(prefix: String, m: &'m Members) -> impl Iterator<Item = String> + 'm {
        let names = m.assignments.iter().map(|a| &a.name);
        let names = names
            .chain(m.bindings.iter().map(|b| &b.name))
            .chain(m.objects.iter().map(|o| &o.name));
        names.map(move |n| dotted(&prefix, n))
    }
    of(String::new(), &od.members)
        .chain(
            od.grouped
                .iter()
                .flat_map(|g| of(g.path.join("."), &g.members)),
        )
        .chain(
            od.attached
                .iter()
                .flat_map(|a| of(a.written.as_str().to_owned(), &a.members)),
        )
}

/// Whether an object of `file` has the id `name`.
fn names_an_object(file: &CompiledFile, name: &str) -> bool {
    file.components
        .iter()
        .flat_map(|c| &c.objects)
        .any(|o| o.id.as_deref() == Some(name))
}

/// The members of `od` the member `name` is written among, and its name
/// there: `pixelSize` of the group `font`, `fillWidth` of `Layout`.
/// Whether `od` gives the anchor line `anchors.<leaf>`.
fn anchor_given(od: &ObjectDef, leaf: &str) -> bool {
    held_in(od, &format!("anchors.{leaf}"))
        .is_some_and(|(m, l)| m.bindings.iter().any(|b| b.name == l))
}

/// The anchor lines that lay an item out, as their margins do not.
const LAYING: [&str; 9] = [
    "left",
    "right",
    "top",
    "bottom",
    "horizontalCenter",
    "verticalCenter",
    "baseline",
    "centerIn",
    "fill",
];

fn held_in<'d, 'n>(od: &'d ObjectDef, name: &'n str) -> Option<(&'d Members, &'n str)> {
    let Some((path, leaf)) = name.rsplit_once('.') else {
        return Some((&od.members, name));
    };
    if let Some(g) = od.grouped.iter().find(|g| g.path.join(".") == path) {
        return Some((&g.members, leaf));
    }
    od.attached.iter().find_map(|a| {
        let rest = name.strip_prefix(a.written.as_str())?.strip_prefix('.')?;
        Some((&a.members, rest))
    })
}

/// What `m` gives its member `leaf`, and nothing else.
fn only(m: &Members, leaf: &str) -> Members {
    Members {
        assignments: m
            .assignments
            .iter()
            .filter(|a| a.name == leaf)
            .cloned()
            .collect(),
        bindings: m
            .bindings
            .iter()
            .filter(|b| b.name == leaf)
            .cloned()
            .collect(),
        ..Members::default()
    }
}

/// Whether `od` gives an object to `name` or to a member under it.
fn gives_object_under(od: &ObjectDef, name: &str) -> bool {
    od.members
        .objects
        .iter()
        .any(|o| is_or_under(&o.name, name))
        || od.grouped.iter().any(|g| {
            let path = g.path.join(".");
            g.members
                .objects
                .iter()
                .any(|o| is_or_under(&dotted(&path, &o.name), name))
        })
}

fn dotted(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_owned()
    } else {
        format!("{prefix}.{name}")
    }
}

/// Whether `od` sets `name` of what its alias `alias` stands for:
/// `label.text: ...` or `label { text: ... }`.
fn sets_through(od: &ObjectDef, alias: &str, name: &str) -> bool {
    let dotted = format!("{alias}.{name}");
    given_names(od).any(|g| is_or_under(&g, &dotted))
}

/// Whether an alias of `file` stands for `name` of object `obj` of `comp`.
fn aliased(file: &CompiledFile, comp: CompIdx, obj: usize, name: &str) -> bool {
    let at = ObjRef {
        component: comp,
        object: ObjIdx(obj as u32),
    };
    file.components
        .iter()
        .flat_map(|c| &c.objects)
        .flat_map(|o| &o.properties)
        .filter_map(|p| p.alias.as_ref())
        .any(|a| a.object == Some(at) && a.path.first().is_some_and(|p| p == name))
}

/// What [`same_but_edits`] finds, kept as [`Changed`]'s fields of the
/// same names.
struct Same {
    whole: Vec<(CompIdx, usize, String)>,
    remap: Vec<Option<ExprId>>,
    moved: Moves,
    objects: Vec<Objects>,
    models: Vec<(CompIdx, usize, usize)>,
    realias: Vec<(CompIdx, usize, String)>,
}

/// [`Same`] when `new` is `old` but for the edited members and for
/// objects added after the children of one that stays or removed;
/// `None` otherwise. Sets the old index of each edit.
fn same_but_edits(
    old: &CompiledFile,
    new: &CompiledFile,
    comps: &[Option<CompIdx>],
    edits: &mut Vec<Edit>,
    moves: &HashMap<&ObjectKey, &ObjectKey>,
) -> Option<Same> {
    let same_imports = old.imports.len() == new.imports.len()
        && old
            .imports
            .iter()
            .zip(&new.imports)
            .all(|(a, b)| a.same_but_spans(b));
    if !same_imports
        || old.pragmas != new.pragmas
        || old.scripts != new.scripts
        || old.invocable != new.invocable
    {
        return not_here("its imports, pragmas, scripts or components changed");
    }
    // The components of both, by the old one's index; those that stay.
    let pairs = || {
        old.components
            .iter()
            .enumerate()
            .filter_map(|(c, o)| Some((c, o, new.component(comps[c]?))))
    };
    let to_new = |c: CompIdx| comps[c.index()].unwrap_or(c);
    let inline: Vec<ljos_ir::Text> = new
        .components
        .iter()
        .filter(|c| c.kind == ComponentKind::Inline)
        .map(|c| c.name.clone())
        .collect();
    let mut objects = Vec::with_capacity(old.components.len());
    for (c, o) in old.components.iter().enumerate() {
        let Some(nc) = comps[c] else {
            // What it is written in is gone, which the objects tell.
            objects.push(Objects::gone(o.objects.len()));
            continue;
        };
        let n = new.component(nc);
        let kind = match o.kind {
            ComponentKind::Template { outer, is_delegate } => ComponentKind::Template {
                outer: to_new(outer),
                is_delegate,
            },
            ref k => k.clone(),
        };
        if o.name != n.name || kind != n.kind {
            return not_here("a component's name, id or kind changed");
        }
        // A signature that differs by renamed properties alone: the
        // properties are told apart below.
        if o.signature != n.signature {
            let mut root = o.root().clone();
            let renames = renamed(&root, n.root());
            if renames.is_empty() || o.kind == ComponentKind::Inline {
                return not_here("a component's signature changed");
            }
            for p in &mut root.properties {
                if let Some((_, to)) = renames.iter().find(|(from, _)| *from == p.name) {
                    p.name = to.as_str().into();
                }
            }
            let names: &[ljos_ir::Text] = if c == 0 { &inline } else { &[] };
            if ComponentSignature::of(&root, names) != n.signature {
                return not_here("a component's signature changed");
            }
        }
        let m = match_objects(old, new, CompIdx(c as u32), nc, moves)?;
        if !m.same() && !grows_simply(n, &m) {
            return not_here("objects came or went where they cannot be put");
        }
        objects.push(m);
    }
    // An added object is made from the new file as a whole.
    edits.retain(|e| objects[e.comp.index()].to_old[e.obj].is_some());
    // The elements of a model are its rows: what they now declare is told
    // apart from what they did, not set as members.
    let mut models = Vec::new();
    for (c, o, n) in pairs() {
        let m = &objects[c];
        let comp = CompIdx(c as u32);
        let added = m.added_tops(n).filter(|&j| is_element(&n.objects[j]));
        let edited = edits
            .iter()
            .filter(|e| e.comp == comp && is_element(&n.objects[e.obj]))
            .map(|e| e.obj);
        let mut at: Vec<Option<usize>> = added.chain(edited).map(|j| model_of(n, j)).collect();
        at.extend(
            m.removed_tops(o)
                .filter(|&i| is_element(&o.objects[i]))
                .map(|i| model_of(o, i).and_then(|k| m.to_new[k])),
        );
        for j in at {
            let Some((i, j)) = j.and_then(|j| Some((m.to_old[j]?, j))) else {
                return not_here("an element is not in a model that stays");
            };
            if !models.contains(&(comp, i, j)) {
                models.push((comp, i, j));
            }
        }
    }
    edits.retain(|e| !is_element(&new.component(to_new(e.comp)).objects[e.obj]));
    // A declared property renamed: the object keeps it, by its new name.
    for (c, o, n) in pairs() {
        let m = &objects[c];
        for (i, oo) in o.objects.iter().enumerate() {
            let Some(j) = m.to_new[i] else { continue };
            let renames = renamed(oo, &n.objects[j]);
            if renames.is_empty() {
                continue;
            }
            if j == 0 && n.kind == ComponentKind::Inline {
                return not_here("a property of an inline component's root was renamed");
            }
            let comp = CompIdx(c as u32);
            let e = match edits.iter().position(|e| e.comp == comp && e.obj == j) {
                Some(k) => &mut edits[k],
                None => {
                    edits.push(Edit {
                        comp,
                        obj: j,
                        was: i,
                        names: Vec::new(),
                        functions: Vec::new(),
                        renamed: Vec::new(),
                        fresh: Vec::new(),
                    });
                    edits.last_mut()?
                }
            };
            for (a, b) in &renames {
                for name in [a, b] {
                    if !e.names.contains(name) {
                        e.names.push(name.clone());
                    }
                }
            }
            e.renamed = renames;
        }
    }
    for e in edits.iter_mut() {
        e.was = objects[e.comp.index()].to_old[e.obj]?;
        // A list of objects in both: what it holds is matched as objects
        // are, and the shapes below tell whether it only grew.
        let listed = |od: &ObjectDef, name: &str| {
            od.members
                .objects
                .iter()
                .any(|oa| oa.is_list && oa.name == name)
        };
        let (o, n) = (
            &old.component(e.comp).objects[e.was],
            &new.component(to_new(e.comp)).objects[e.obj],
        );
        e.names.retain(|name| !(listed(o, name) && listed(n, name)));
    }
    let none: Vec<String> = Vec::new();
    let mut remap = vec![None; old.exprs.len()];
    let mut moved = HashMap::default();
    let (mut was, mut now) = (Vec::new(), Vec::new());
    let (mut here, mut there) = (Vec::new(), Vec::new());
    let mut unset = Vec::new();
    let mut realias = Vec::new();
    for (c, o, n) in pairs() {
        let m = &objects[c];
        for (i, oo) in o.objects.iter().enumerate() {
            let Some(j) = m.to_new[i] else { continue };
            let no = &n.objects[j];
            if is_element(no) {
                continue;
            }
            let names = edits
                .iter()
                .find(|e| e.comp.index() == c && e.obj == j)
                .map_or(&none, |e| &e.names);
            let mut a = shape(oo, names);
            let mut b = shape(no, names);
            // Under its new names, the old object is the new one.
            let renames = edits
                .iter()
                .find(|e| e.comp.index() == c && e.obj == j)
                .map_or(&[][..], |e| &e.renamed[..]);
            for (from, to) in renames {
                for p in a.properties.iter_mut().filter(|p| p.name == *from) {
                    p.name = to.as_str().into();
                }
                let (was, now) = (format!("{from}Changed"), format!("{to}Changed"));
                for h in a.members.handlers.iter_mut().filter(|h| h.signal == was) {
                    h.signal = now.as_str().into();
                }
            }
            if !m.same()
                || comps
                    .iter()
                    .enumerate()
                    .any(|(c, n)| *n != Some(CompIdx(c as u32)))
            {
                renumber(&mut a, c, comps, &objects);
                let added = |v: &ObjectValue| matches!(v, ObjectValue::Object(k) if m.to_old[k.index()].is_none());
                b.children.retain(|v| !added(v));
                for oa in b.members.objects.iter_mut().filter(|oa| oa.is_list) {
                    oa.values.retain(|v| !added(v));
                }
                // An alias of an object made again stands for the new one.
                for (p, q) in a.properties.iter_mut().zip(&b.properties) {
                    let (Some(pa), Some(qa)) = (p.alias.as_mut(), q.alias.as_ref()) else {
                        continue;
                    };
                    let (Some(r), Some(to)) = (pa.object, qa.object) else {
                        continue;
                    };
                    let made = comps
                        .iter()
                        .position(|n| *n == Some(to.component))
                        .is_some_and(|k| objects[k].to_old[to.object.index()].is_none());
                    if r.object == ObjIdx(u32::MAX) && made && p.name == q.name {
                        pa.object = Some(to);
                        realias.push((CompIdx(c as u32), j, q.name.as_str().to_owned()));
                    }
                }
                let names = unassigned(&mut a, &b);
                if !names.is_empty() {
                    unset.push((CompIdx(c as u32), j, i, names));
                }
            }
            if a != b {
                return not_here(format_args!("an object's {} changed", differs(&a, &b)));
            }
            was.clear();
            now.clear();
            exprs_of(oo, names, &mut was);
            exprs_of(no, names, &mut now);
            if was.len() != now.len() {
                return not_here("an object has other expressions");
            }
            for (w, n) in was.iter().zip(&now) {
                *remap.get_mut(w.index())? = Some(*n);
                here.push(old.expr(*w).span);
                there.push(new.expr(*n).span);
            }
            places(oo, names, &mut here);
            places(no, names, &mut there);
            if here.len() != there.len() {
                return not_here("an object has other places");
            }
            for (h, t) in here.drain(..).zip(there.drain(..)) {
                if (h.line, h.column) != (t.line, t.column) {
                    moved.insert((h.line, h.column), (t.line, t.column));
                }
            }
        }
    }
    // A renamed property is given its value by its new name alone, once
    // the object has its new type.
    for e in edits.iter_mut().filter(|e| !e.renamed.is_empty()) {
        let renamed = &e.renamed;
        e.names
            .retain(|n| !renamed.iter().any(|(a, b)| n == a || n == b));
    }
    let mut whole = Vec::new();
    for e in edits.iter_mut() {
        let o = &old.component(e.comp).objects[e.was];
        let n = &new.component(to_new(e.comp)).objects[e.obj];
        let mut fresh = Vec::new();
        for name in &e.names {
            let written = |od: &ObjectDef| {
                held_in(od, name).is_some_and(|(m, leaf)| m.objects.iter().any(|a| a.name == leaf))
            };
            let removed = unset
                .iter()
                .any(|u| u.0 == e.comp && u.1 == e.obj && u.3.contains(name));
            if (written(n) || written(o)) && !removed {
                return not_here("a member given an object changed");
            }
            if aliased(new, to_new(e.comp), e.obj, name) {
                return not_here("an aliased member changed");
            }
            // A binding that fails keeps the value it had, where a fresh
            // load leaves the property as it starts: it starts so first.
            let reads_gone = held_in(n, name)
                .and_then(|(m, leaf)| m.bindings.iter().find(|b| b.name == leaf))
                .is_some_and(|b| {
                    new.expr(b.expr).refs.iter().any(|r| {
                        matches!(r.resolved, Resolved::Unknown) && names_an_object(old, &r.name)
                    })
                });
            if reads_gone {
                fresh.push(name.clone());
            }
        }
        e.fresh = fresh;
        // A function edited in body alone: the object's method stays.
        for name in &e.functions {
            let args = |od: &ObjectDef, f: &CompiledFile| {
                od.functions
                    .iter()
                    .find(|d| d.name == *name)
                    .map(|d| f.expr(d.expr).args.clone())
            };
            match (args(o, old), args(n, new)) {
                (Some(a), Some(b)) if a == b => {}
                _ => return not_here("a function's parameters changed"),
            }
        }
        let at = ObjRef {
            component: to_new(e.comp),
            object: ObjIdx(e.obj as u32),
        };
        // Users see the aliases of the component's root alone.
        for p in &new.component(to_new(e.comp)).objects[0].properties {
            if let Some(a) = &p.alias
                && a.object == Some(at)
                && a.path.is_empty()
            {
                whole.push((e.comp, e.obj, p.name.as_str().to_owned()));
            }
        }
    }
    // A member whose object is removed is no longer given, as one whose
    // value is not.
    for (comp, obj, was, names) in unset {
        match edits.iter_mut().find(|e| e.comp == comp && e.obj == obj) {
            Some(e) => {
                for name in names {
                    if !e.names.contains(&name) {
                        e.names.push(name);
                    }
                }
            }
            None => edits.push(Edit {
                comp,
                obj,
                was,
                names,
                functions: Vec::new(),
                renamed: Vec::new(),
                fresh: Vec::new(),
            }),
        }
    }
    Some(Same {
        whole,
        remap,
        moved,
        objects,
        models,
        realias,
    })
}

/// Takes out of `a`, an old object renumbered, the members given an
/// object of their own that is removed and that `b` no longer gives; the
/// dotted names of those.
fn unassigned(a: &mut ObjectDef, b: &ObjectDef) -> Vec<String> {
    // An object, or a template, the new file no longer has.
    let gone = |v: &ObjectValue| {
        *v == ObjectValue::Object(ObjIdx(u32::MAX))
            || *v == ObjectValue::Component(CompIdx(u32::MAX))
    };
    let mut out = Vec::new();
    let mut take = |m: &mut Members, prefix: &str| {
        m.objects.retain(|oa| {
            let removed = !oa.is_list
                && !oa.values.is_empty()
                && oa.values.iter().all(gone)
                && !given_names(b).any(|g| is_or_under(&g, &dotted(prefix, &oa.name)));
            if removed {
                out.push(dotted(prefix, &oa.name));
            }
            !removed
        });
    };
    take(&mut a.members, "");
    for g in &mut a.grouped {
        take(&mut g.members, &g.path.join("."));
    }
    for at in &mut a.attached {
        take(&mut at.members, &at.written);
    }
    a.grouped.retain(|g| !g.members.is_empty());
    a.attached.retain(|at| !at.members.is_empty());
    out
}

/// Per component of `old`, the one of `new` with its id. Only a
/// template comes or goes, with the object it is written in; `None`
/// when another component does.
fn match_components(old: &CompiledFile, new: &CompiledFile) -> Option<Vec<Option<CompIdx>>> {
    let at: HashMap<&str, usize> = new
        .components
        .iter()
        .enumerate()
        .map(|(c, n)| (n.id.as_str(), c))
        .collect();
    let comps: Vec<Option<CompIdx>> = old
        .components
        .iter()
        .map(|o| at.get(o.id.as_str()).map(|&c| CompIdx(c as u32)))
        .collect();
    let template = |c: &ComponentDef| matches!(c.kind, ComponentKind::Template { .. });
    let kept = comps.iter().flatten().count();
    let one_each = comps
        .iter()
        .flatten()
        .collect::<crate::collections::FxHashSet<_>>()
        .len()
        == kept;
    let gone_ok = old
        .components
        .iter()
        .zip(&comps)
        .all(|(o, n)| n.is_some() || template(o));
    let came_ok = new
        .components
        .iter()
        .enumerate()
        .filter(|(c, _)| !comps.contains(&Some(CompIdx(*c as u32))))
        .all(|(_, n)| template(n));
    (one_each && gone_ok && came_ok).then_some(comps)
}

/// (old name, new name): the declared properties of `old` that `new`
/// declares by another name, alike but for it, at the same place among
/// the others. Empty when the declarations differ otherwise, which the
/// shapes tell, or when a name went to another of them.
fn renamed(old: &ObjectDef, new: &ObjectDef) -> Vec<(String, String)> {
    if old.properties.len() != new.properties.len() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (a, b) in old.properties.iter().zip(&new.properties) {
        if a.name == b.name {
            continue;
        }
        let alike = PropertyDecl {
            name: b.name.clone(),
            span: b.span,
            ..a.clone()
        };
        // A view's rows are made with their required properties set,
        // and a fresh load of a renamed one makes none; the rows kept
        // here would not show that.
        if alike != *b || a.is_required {
            return Vec::new();
        }
        out.push((a.name.as_str().to_owned(), b.name.as_str().to_owned()));
    }
    let had = |od: &ObjectDef, name: &str| od.properties.iter().any(|p| p.name == name);
    if out.iter().any(|(a, b)| had(old, b) || had(new, a)) {
        return Vec::new();
    }
    out
}

fn capitalized(name: &str) -> String {
    let mut c = name.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Whether `word` is in `text` as a name of its own.
fn mentions(text: &str, word: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    text.match_indices(word).any(|(at, _)| {
        !text[..at].chars().next_back().is_some_and(part)
            && !text[at + word.len()..].chars().next().is_some_and(part)
    })
}

/// Whether the binding `od` gives `name` reads one of `words`.
fn binds_to(ir: &CompiledFile, od: &ObjectDef, name: &str, words: &[String]) -> bool {
    let Some((m, leaf)) = held_in(od, name) else {
        return false;
    };
    let Some(b) = m.bindings.iter().find(|b| b.name == leaf) else {
        return false;
    };
    let Some(js) = ir.js.functions.get(ir.expr(b.expr).js_fn.index()) else {
        return true;
    };
    let source = ir.js.source.as_str();
    let head = format!("export function {}(", js.export);
    let body = source.find(&head).map_or(source, |at| {
        let rest = &source[at + head.len()..];
        rest.find("\nexport function ")
            .map_or(rest, |end| &rest[..end])
    });
    words.iter().any(|w| mentions(body, w))
}

/// Whether `ir` may make an object of the file `key`: by its type, by a
/// name it could not resolve, or by its name in a string or a script.
fn names_file(ir: &CompiledFile, key: &str) -> bool {
    let stem = ljos_ir::files::component_name(key);
    fn says(l: &Literal, stem: &str) -> bool {
        match l {
            Literal::String(t) => t.contains(stem),
            Literal::List(l) => l.iter().any(|l| says(l, stem)),
            Literal::Object(f) => f.iter().any(|(_, l)| says(l, stem)),
            _ => false,
        }
    }
    let of = |m: &Members| m.assignments.iter().any(|a| says(&a.value, stem));
    let objects = ir.components.iter().flat_map(|c| &c.objects);
    objects.clone().any(|od| match &od.ty {
        TypeRef::Component { file, .. } => file == key,
        TypeRef::Unresolved(_) => true,
        TypeRef::Native { .. } => false,
    }) || objects.clone().any(|od| {
        of(&od.members)
            || od.grouped.iter().any(|g| of(&g.members))
            || od.attached.iter().any(|a| of(&a.members))
    }) || mentions(&ir.js.source, stem)
        || ir.scripts.iter().any(|s| mentions(&s.source, stem))
}

/// The names `od` gives members, handlers and groups by.
fn written_names(od: &ObjectDef) -> impl Iterator<Item = &str> {
    fn of(m: &Members) -> impl Iterator<Item = &str> {
        m.assignments
            .iter()
            .map(|a| a.name.as_str())
            .chain(m.bindings.iter().map(|b| b.name.as_str()))
            .chain(m.handlers.iter().map(|h| h.signal.as_str()))
            .chain(m.objects.iter().map(|o| o.name.as_str()))
    }
    of(&od.members)
        .chain(
            od.grouped
                .iter()
                .flat_map(|g| g.path.iter().map(|p| p.as_str()).chain(of(&g.members))),
        )
        .chain(od.attached.iter().flat_map(|a| of(&a.members)))
}

/// None, telling why at debug level: the reload does not go in place.
fn not_here<T>(why: impl core::fmt::Display) -> Option<T> {
    crate::diag::debug!("reload not in place: {why}");
    None
}

/// What part of an object's shape `a` and `b` differ in.
fn differs(a: &ObjectDef, b: &ObjectDef) -> &'static str {
    if a.properties != b.properties {
        "declared properties"
    } else if a.signals != b.signals {
        "signals"
    } else if a.functions != b.functions {
        "functions"
    } else if a.members.objects != b.members.objects {
        "members given objects"
    } else if a.children != b.children {
        "children"
    } else if a.members != b.members {
        "members"
    } else if a.grouped != b.grouped {
        "grouped members"
    } else if a.attached != b.attached {
        "attached members"
    } else if a.enums != b.enums || a.required != b.required {
        "enums or required members"
    } else {
        "shape"
    }
}

/// A model's element: a row of its data, not an object with members.
fn is_element(od: &ObjectDef) -> bool {
    matches!(&od.ty, TypeRef::Native { name, .. } if name == "ListElement")
}

/// The `ListModel` the element `j` of `comp` is a row of, through the
/// elements a list in a role is written as.
fn model_of(comp: &ComponentDef, mut j: usize) -> Option<usize> {
    while is_element(&comp.objects[j]) {
        j = comp.objects[j].parent?.index();
    }
    matches!(&comp.objects[j].ty, TypeRef::Native { name, .. } if name == "ListModel").then_some(j)
}

/// Pairs the objects of component `comp` of both files by their keys;
/// `None` when two objects of a file have one key.
fn match_objects(
    old: &CompiledFile,
    new: &CompiledFile,
    comp: CompIdx,
    now: CompIdx,
    moves: &HashMap<&ObjectKey, &ObjectKey>,
) -> Option<Objects> {
    let key = |f: &CompiledFile, c: CompIdx, i: usize| {
        f.object_key(ObjRef {
            component: c,
            object: ObjIdx(i as u32),
        })
    };
    let (o, n) = (old.component(comp), new.component(now));
    let mut at: HashMap<ObjectKey, usize> = HashMap::default();
    for j in 0..n.objects.len() {
        if at.insert(key(new, now, j), j).is_some() {
            return not_here("two objects have one key");
        }
    }
    let mut to_new = Vec::with_capacity(o.objects.len());
    let mut to_old = vec![None; n.objects.len()];
    let mut keyed = Vec::new();
    let mut moved = Vec::new();
    for i in 0..o.objects.len() {
        let k = key(old, comp, i);
        let j = at.remove(&k);
        keyed.extend(j.map(|j| (i, j)));
        if j.is_none()
            && let Some(to) = moves.get(&k)
        {
            moved.push((i, (*to).clone()));
        }
        if let Some(j) = j {
            to_old[j] = Some(i);
        }
        to_new.push(j);
    }
    // Two old objects of one key: the second finds it taken.
    if to_new.iter().flatten().count() != to_old.iter().flatten().count() {
        return not_here("two old objects have one key");
    }
    // One of another type, or under another parent, is another object, and
    // so is all that is in it. A parent comes before what is in it.
    for j in 0..n.objects.len() {
        let Some(i) = to_old[j] else { continue };
        let parent = match (n.objects[j].parent, o.objects[i].parent) {
            (Some(p), Some(q)) => to_old[p.index()] == Some(q.index()),
            (None, None) => true,
            _ => false,
        };
        if !parent || n.objects[j].ty != o.objects[i].ty || n.objects[j].on != o.objects[i].on {
            to_old[j] = None;
            to_new[i] = None;
        }
    }
    // Siblings in another order: the most of them that keep theirs stay,
    // the others are made again with all that is in them.
    for values in n.objects.iter().flat_map(lists) {
        let kept: Vec<(usize, usize)> = values
            .iter()
            .filter_map(|v| match v {
                ObjectValue::Object(k) => to_old[k.index()].map(|i| (k.index(), i)),
                ObjectValue::Component(_) => None,
            })
            .collect();
        let was: Vec<usize> = kept.iter().map(|&(_, i)| i).collect();
        for (&(j, i), stays) in kept.iter().zip(longest_rising(&was)) {
            if !stays {
                to_old[j] = None;
                to_new[i] = None;
            }
        }
    }
    for j in 0..n.objects.len() {
        if let Some(i) = to_old[j]
            && n.objects[j]
                .parent
                .is_some_and(|p| to_old[p.index()].is_none())
        {
            to_old[j] = None;
            to_new[i] = None;
        }
    }
    // One moved keeps its key: it is made again, but what was given to it
    // goes on, as the full path carries it.
    // One the compiler saw move to another key is found under it.
    for (i, to) in moved {
        if let Some(j) = at.remove(&to) {
            keyed.push((i, j));
        }
    }
    keyed.sort_unstable();
    // One under an object of another type starts afresh, as all below
    // that does. A parent comes before what is in it.
    let mut carried = vec![false; o.objects.len()];
    let mut carry = Vec::new();
    for (i, j) in keyed {
        let under = o.objects[i]
            .parent
            .is_none_or(|p| to_new[p.index()].is_some() || carried[p.index()]);
        if to_new[i].is_none()
            && under
            && n.objects[j].ty == o.objects[i].ty
            && n.objects[j].on == o.objects[i].on
        {
            carried[i] = true;
            carry.push((i, j));
        }
    }
    Some(Objects {
        to_new,
        to_old,
        carry,
    })
}

/// The lists of objects `od` holds in order: its children, and each list
/// given to a member.
fn lists(od: &ObjectDef) -> impl Iterator<Item = &[ObjectValue]> {
    let listed = od
        .members
        .objects
        .iter()
        .filter(|oa| oa.is_list)
        .map(|oa| oa.values.as_slice());
    core::iter::once(od.children.as_slice()).chain(listed)
}

/// Which of `seq` make up a longest rising run of it, in its order.
fn longest_rising(seq: &[usize]) -> Vec<bool> {
    // Quadratic, over the children of one object.
    let mut len = vec![1usize; seq.len()];
    let mut prev = vec![usize::MAX; seq.len()];
    for b in 0..seq.len() {
        for a in 0..b {
            if seq[a] < seq[b] && len[a] + 1 > len[b] {
                len[b] = len[a] + 1;
                prev[b] = a;
            }
        }
    }
    let mut stay = vec![false; seq.len()];
    let mut at = (0..seq.len()).max_by_key(|&k| (len[k], usize::MAX - k));
    while let Some(k) = at {
        stay[k] = true;
        at = (prev[k] != usize::MAX).then_some(prev[k]);
    }
    stay
}

/// Where `j` is written in `parent`: among the children of its default
/// property (no name) or in a list given to the member named, those
/// values, and its place among them.
fn place(parent: &ObjectDef, j: usize) -> Option<(Option<&str>, &[ObjectValue], usize)> {
    let me = ObjectValue::Object(ObjIdx(j as u32));
    if let Some(at) = parent.children.iter().position(|v| *v == me) {
        return Some((None, &parent.children, at));
    }
    parent.members.objects.iter().find_map(|oa| {
        let at = oa.values.iter().position(|v| *v == me)?;
        oa.is_list
            .then_some((Some(oa.name.as_str()), oa.values.as_slice(), at))
    })
}

/// The object that stays and comes right after the added object `j`
/// where its parent holds it, which `j` is put before.
fn anchor(comp: &ComponentDef, m: &Objects, j: usize) -> Option<usize> {
    let parent = &comp.objects[comp.objects[j].parent?.index()];
    let (_, values, at) = place(parent, j)?;
    values[at + 1..].iter().find_map(|v| match v {
        ObjectValue::Object(k) if m.to_old[k.index()].is_some() => Some(k.index()),
        _ => None,
    })
}

/// Whether the objects of `n` are those of `o` with objects added after
/// the children of one that stays and objects removed, in the same order
/// otherwise: what a reload in place can make and destroy.
fn grows_simply(n: &ComponentDef, m: &Objects) -> bool {
    // The root is the instance's own object.
    if m.to_new.first() != Some(&Some(0)) {
        return false;
    }
    let kept: Vec<usize> = m.to_new.iter().flatten().copied().collect();
    if kept.windows(2).any(|w| w[0] > w[1]) {
        return false;
    }
    for j in m.added_tops(n) {
        let od = &n.objects[j];
        let Some(p) = od.parent else { return false };
        let parent = &n.objects[p.index()];
        // A model's rows are told apart from the files.
        if is_element(od) {
            continue;
        }
        // A child of the default property or of a list a member is
        // given, put before the object that stays after it, if one does. A
        // `Component` written there is not an object of the instance to
        // put it before.
        let Some((_, values, at)) = place(parent, j) else {
            return false;
        };
        if values[at..]
            .iter()
            .any(|v| matches!(v, ObjectValue::Component(_)))
        {
            return false;
        }
    }
    true
}

/// `od` of the old file with the indices the new file gives its objects,
/// and without the children that are removed. One that has none there
/// (a removed object given to a member) is told apart by an index no
/// object has.
fn renumber(od: &mut ObjectDef, comp: usize, comps: &[Option<CompIdx>], objects: &[Objects]) {
    let to = |c: usize, i: ObjIdx| -> Option<ObjIdx> {
        objects[c].to_new[i.index()].map(|j| ObjIdx(j as u32))
    };
    let gone = ObjIdx(u32::MAX);
    // A template that is gone is one no component has.
    let template = |c: CompIdx| comps[c.index()].unwrap_or(CompIdx(u32::MAX));
    od.parent = od.parent.map(|p| to(comp, p).unwrap_or(gone));
    od.children.retain_mut(|v| match v {
        ObjectValue::Object(i) => match to(comp, *i) {
            Some(j) => {
                *i = j;
                true
            }
            None => false,
        },
        ObjectValue::Component(c) => {
            *c = template(*c);
            true
        }
    });
    let values = |m: &mut Members| {
        for oa in &mut m.objects {
            for v in &mut oa.values {
                match v {
                    ObjectValue::Object(i) => *i = to(comp, *i).unwrap_or(gone),
                    ObjectValue::Component(c) => *c = template(*c),
                }
            }
            // A list goes on without what was removed from it, as the
            // children do.
            if oa.is_list {
                oa.values.retain(|v| *v != ObjectValue::Object(gone));
            }
        }
    };
    values(&mut od.members);
    for g in &mut od.grouped {
        values(&mut g.members);
    }
    for a in &mut od.attached {
        values(&mut a.members);
    }
    for p in &mut od.properties {
        if let Some(r) = p.alias.as_mut().and_then(|a| a.object.as_mut()) {
            r.object = to(r.component.index(), r.object).unwrap_or(gone);
            r.component = template(r.component);
        }
    }
}

/// The expressions of `od` in the order both files are walked in, but
/// for the bindings of the edited `names`, which have none to match.
fn exprs_of(od: &ObjectDef, names: &[String], out: &mut Vec<ExprId>) {
    fn members(m: &Members, prefix: &str, skip: &[String], out: &mut Vec<ExprId>) {
        out.extend(
            m.bindings
                .iter()
                .filter(|b| !skip.contains(&dotted(prefix, &b.name)))
                .map(|b| b.expr),
        );
        out.extend(m.handlers.iter().map(|h| h.expr));
    }
    members(&od.members, "", names, out);
    for g in &od.grouped {
        members(&g.members, &g.path.join("."), names, out);
    }
    for a in &od.attached {
        members(&a.members, &a.written, names, out);
    }
    out.extend(od.functions.iter().map(|f| f.expr));
}

/// The places `od` writes its object and members at, but for the edited
/// `names`, in the order both files are walked in.
fn places(od: &ObjectDef, names: &[String], out: &mut Vec<SourceSpan>) {
    fn members(m: &Members, prefix: &str, skip: &[String], out: &mut Vec<SourceSpan>) {
        out.extend(
            m.assignments
                .iter()
                .filter(|a| !skip.contains(&dotted(prefix, &a.name)))
                .map(|a| a.span),
        );
        out.extend(
            m.bindings
                .iter()
                .filter(|b| !skip.contains(&dotted(prefix, &b.name)))
                .map(|b| b.name_span),
        );
        out.extend(m.handlers.iter().map(|h| h.name_span));
    }
    out.push(od.span);
    out.extend(od.properties.iter().map(|p| p.span));
    members(&od.members, "", names, out);
    for g in &od.grouped {
        members(&g.members, &g.path.join("."), names, out);
    }
    for a in &od.attached {
        members(&a.members, &a.written, names, out);
    }
}

/// `od` without the members `names`, with no places (the objects are
/// told where they now are) and with no expressions (a value made a
/// binding moves those after it; the patch tells which changed).
fn shape(od: &ObjectDef, names: &[String]) -> ObjectDef {
    let mut o = od.clone();
    let unedited = |m: &mut Members, prefix: &str| {
        m.assignments
            .retain(|a| !names.contains(&dotted(prefix, &a.name)));
        m.bindings
            .retain(|b| !names.contains(&dotted(prefix, &b.name)));
    };
    unedited(&mut o.members, "");
    for g in &mut o.grouped {
        unedited(&mut g.members, &g.path.join("."));
    }
    for a in &mut o.attached {
        unedited(&mut a.members, &a.written);
    }
    // A group the edit gave its first member or took its last is in one
    // file alone.
    o.grouped.retain(|g| !g.members.is_empty());
    o.attached.retain(|a| !a.members.is_empty());
    for f in &mut o.functions {
        f.expr = ExprId(0);
    }
    flatten(&mut o.span);
    for p in &mut o.properties {
        flatten(&mut p.span);
    }
    flatten_members(&mut o.members);
    for g in &mut o.grouped {
        flatten_members(&mut g.members);
    }
    for a in &mut o.attached {
        flatten_members(&mut a.members);
    }
    o
}

fn flatten_members(m: &mut Members) {
    for a in &mut m.assignments {
        flatten(&mut a.span);
    }
    for b in &mut m.bindings {
        flatten(&mut b.name_span);
        b.expr = ExprId(0);
    }
    for h in &mut m.handlers {
        flatten(&mut h.name_span);
        h.expr = ExprId(0);
    }
}

fn flatten(s: &mut SourceSpan) {
    *s = SourceSpan::default();
}
