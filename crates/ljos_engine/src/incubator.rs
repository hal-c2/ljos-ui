//! The object creator (ARCHITECTURE.md §6.3): makes the objects of a
//! compiled component and wires them up.
//!
//! Creation runs in phases, so it can also run as a resumable
//! [`CreationJob`]:
//!
//! 1. **Allocate** every object of the component (and of the file
//!    components it uses, whose roots are the using objects), with a type
//!    made for each object that declares members, ids in a fresh context.
//! 2. **Apply**, inside one batch: aliases first, then per object its
//!    literals, grouped values, object values, children, handlers,
//!    functions, bindings and attached members. Bindings are lazy, except
//!    what an effect (a change handler) pulls; a component's own level is
//!    applied before the level that uses it. In eager mode the bindings
//!    run once all are in place, in the order Qt runs them
//!    (`Engine::run_held`), so a binding loop is reported for the same
//!    member as there.
//! 3. **Finalize**: initial properties, the required check, native
//!    completion hooks, then `Component.onCompleted` in Qt's order (each
//!    object before its children, children last first; a component's own
//!    handler before its user's).

use crate::collections::HashMap;
use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::format;
use alloc::rc::{Rc, Weak};
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_ir::{
    Arg, Attached, Binding, CompIdx, ComponentKind, ExprId, FunctionDecl, ImportSource, Literal,
    Members, ObjRef, ObjectFlags, ObjectValue, Param, PropertyBinding, PropertyDecl, SourceSpan,
    TranslationKind, TypeRef,
};
#[cfg(feature = "js")]
use ljos_js::{JsValue, Scope};
use ljos_runtime::{Fault, Job, JobCx, JobPoll, Lane, ProcId};

use crate::atom::Atom;
use crate::engine::{Engine, Held};
use crate::error::EngineError;
use crate::foreign::{ForeignMember, ForeignValue};
use crate::hooks::Placement;
use crate::ids::{ContextId, ObjectId, PropIndex};
use crate::list::ListKept;
use crate::loader::LoadedFile;
use crate::meta::{
    Declared, MemberIndex, MetaBuilder, MetaRef, OBJECT_METHODS, Place, PropertyFlags, Reset,
};
use crate::object::{AliasTarget, AliasTo, BindingLoc, LjosType, Location};
use crate::plan::{ArgPlan, MembersPlan, Slot};
use crate::qtqml::{Component, Connections};
use crate::signal::Order;
use crate::types::{TypeTag, Url};
use crate::value::{Color, Value};
use crate::{Provenance, WriteKind};
use alias_ways::{DeclaredWay, Later, OwnAliases, OwnLater, Pick};
pub use caller::Caller;
use lost::Member;
use request::{Allocated, By, Request, Source};

pub(crate) mod alias_ways;
pub(crate) mod aot;
mod caller;
#[cfg(feature = "js")]
pub(crate) mod direct_methods;
pub(crate) mod dynamic;
pub(crate) mod initial;
pub(crate) mod lists_read;
mod lost;
#[cfg(feature = "js")]
pub(crate) mod named;
pub(crate) mod outcome;
pub(crate) mod own_names;
pub(crate) mod reload;
pub(crate) mod request;
#[cfg(feature = "js")]
pub(crate) mod scripts;
pub(crate) mod singletons;
mod sliced;
pub(crate) mod tier1;
#[cfg(feature = "js")]
pub(crate) mod types;
pub(crate) mod value_members;

/// Deepest nesting of file components; deeper is a component using
/// itself.
const MAX_DEPTH: u32 = 64;

/// The objects one component instance is made of.
pub(crate) struct Instance {
    pub(crate) file: Rc<LoadedFile>,
    pub(crate) comp: CompIdx,
    pub(crate) objects: Vec<ObjectId>,
    /// Per object: the instance of the component file it is made from
    /// (`Foo {}`), whose root it is.
    inner: Vec<Option<Rc<Instance>>>,
    /// The instance a template or delegate was made inside: its ids are in
    /// sight.
    pub(crate) outer: Option<Rc<Instance>>,
    pub(crate) context: ContextId,
}

impl Instance {
    fn resolve(&self, r: ObjRef) -> Option<ObjectId> {
        let mut cur = Some(self);
        while let Some(i) = cur {
            if i.comp == r.component {
                return i.objects.get(r.object.index()).copied();
            }
            cur = i.outer.as_deref();
        }
        None
    }

    fn find(&self, comp: CompIdx) -> Option<&Instance> {
        let mut cur = Some(self);
        while let Some(i) = cur {
            if i.comp == comp {
                return Some(i);
            }
            cur = i.outer.as_deref();
        }
        None
    }

    fn url(&self) -> &Atom {
        &self.file.url
    }

    /// The instances of component files its objects are made from.
    pub(crate) fn inner(&self) -> impl Iterator<Item = &Rc<Instance>> {
        self.inner.iter().flatten()
    }
}

/// What a `Component` makes objects from.
pub(crate) struct Template {
    pub(crate) file: Rc<LoadedFile>,
    pub(crate) comp: CompIdx,
    pub(crate) outer: Option<Rc<Instance>>,
    /// The context the instances are made in when it is not the one of
    /// `outer`: QML made from text sees the names of the script that
    /// made it.
    pub(crate) context: Option<ContextId>,
}

/// The members of an attached block that are fields of a value-type
/// property, by the path of that property, and where in the block those
/// taken were written.
#[derive(Default)]
struct ValueFields {
    by_path: Vec<(Vec<ljos_ir::Text>, Members)>,
    assignments: Vec<usize>,
    bindings: Vec<usize>,
}

/// One object to apply: object `obj` of `inst`.
struct Unit {
    inst: Rc<Instance>,
    obj: usize,
}

/// `Component.onCompleted` handlers and the creation tree they run over.
#[derive(Default)]
struct CompletionNode {
    handlers: Vec<(Rc<Instance>, ExprId)>,
    /// `Component.onReloaded`: run instead of `handlers` for an object
    /// that a dev reload kept.
    reloaded: Vec<(Rc<Instance>, ExprId)>,
    children: Vec<ObjectId>,
}

/// The imports a name is looked up in, and the dialect that says in which
/// order.
#[derive(Clone, Copy)]
struct Imports<'a> {
    list: &'a [ljos_ir::Import],
    dialect: ljos_ir::Dialect,
}

impl<'a> Imports<'a> {
    fn of(ir: &'a ljos_ir::CompiledFile) -> Self {
        Self {
            list: &ir.imports,
            dialect: ir.dialect,
        }
    }
}

/// Who gives the initial properties of an object being made, which
/// decides how they are set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Initial {
    /// Native code: each names a property of the root, and one that
    /// cannot be set stops the creation.
    #[default]
    Native,
    /// `createObject`: one that cannot be set is a warning, and a member
    /// of a value given `Qt.binding` takes the value it gives then. A
    /// name an object on a path lacks is told at the place of the call:
    /// the one given, or that of the script running now. A reload, which
    /// runs no script, makes the object again with the place its call had.
    /// A type that attaches (`Layout.fillWidth`) is one the script that
    /// calls has by its name, or else the component's file.
    Created(Option<Box<Caller>>),
    /// `incubateObject`, and `Loader.setSource`, which Qt sets the same
    /// way: as `createObject`, except that such a member follows its
    /// binding, and what cannot be set is an error of the script that
    /// called, told at the place of the call (`file:line`), or by its file
    /// alone for a path that leads nowhere.
    Incubated(Option<Box<Caller>>),
}

impl Initial {
    /// [`Initial::Created`] by the script running now. Its stack is taken
    /// only for a name that may begin with a type.
    pub(crate) fn created_here(engine: &Engine, props: &[(String, Value)]) -> Self {
        let named = props
            .iter()
            .any(|(n, _)| n.starts_with(|c: char| c.is_ascii_uppercase()) && n.contains('.'));
        Self::Created(if named { engine.caller() } else { None }.map(Box::new))
    }

    /// [`Initial::Incubated`] at the place of the script running now,
    /// which an asynchronous creation is past by the time it sets `props`.
    /// Nothing to set, nothing to tell: no stack is taken.
    pub fn incubated_here(engine: &Engine, props: &[(String, Value)]) -> Self {
        let at = if props.is_empty() {
            None
        } else {
            engine.caller()
        };
        Self::Incubated(at.map(Box::new))
    }
}

#[derive(Default)]
struct Creation {
    units: Vec<Unit>,
    /// In allocation order.
    all: Vec<ObjectId>,
    nodes: crate::collections::FxHashMap<ObjectId, CompletionNode>,
    /// The instance the creation was asked for.
    top: Option<Rc<Instance>>,
    /// Eager mode: the bindings installed so far, not yet run.
    held: Vec<Held>,
    /// The aliases that go through an object a property holds.
    ways: Vec<DeclaredWay>,
    /// What those are given, which waits until everything else is.
    later: Vec<Later>,
    /// What objects give the aliases they declare, which waits until the
    /// objects written in them are through; the outer ones first.
    own: Vec<OwnLater>,
    /// Properties declared in QML that a file gives an array or an object.
    /// Qt runs those as bindings: each tells of its value once when the
    /// object is made, in every file's handlers, which a number or a string
    /// written there does not. Told when all files have given theirs.
    told: Vec<Target>,
}

/// Puts the hold of an outer creation back when an inner one is through,
/// also if it panics.
struct HoldGuard<'a> {
    engine: &'a Engine,
    outer: Option<Vec<Held>>,
}

impl Drop for HoldGuard<'_> {
    fn drop(&mut self) {
        *self.engine.inner.eager_hold.borrow_mut() = self.outer.take();
    }
}

enum RootSpec {
    New(Option<ObjectId>),
    /// The object that uses the component (`Foo {}`), already made.
    Existing(ObjectId),
}

/// One component in the making: [`Engine::allocate_step`] makes its
/// objects one at a time.
struct AllocFrame {
    file: Rc<LoadedFile>,
    comp: CompIdx,
    root: RootSpec,
    outer: Option<Rc<Instance>>,
    ctx: ContextId,
    /// The objects made so far.
    objects: Vec<ObjectId>,
    inner: Vec<Option<Rc<Instance>>>,
    /// Once every object exists: the instance, and the next object to
    /// note for applying and completion.
    closing: Option<(Rc<Instance>, usize)>,
    /// A reload in place: the objects that exist already, with what they
    /// are made of, by index. Those are neither made nor noted again.
    given: Vec<Option<(ObjectId, Option<Rc<Instance>>)>>,
}

impl AllocFrame {
    fn new(
        file: Rc<LoadedFile>,
        comp: CompIdx,
        root: RootSpec,
        outer: Option<Rc<Instance>>,
        ctx: ContextId,
    ) -> Self {
        let n = file.ir.component(comp).objects.len();
        Self {
            file,
            comp,
            root,
            outer,
            ctx,
            objects: Vec::with_capacity(n),
            inner: Vec::with_capacity(n),
            closing: None,
            given: Vec::new(),
        }
    }
}

/// An allocation that can stop between any two objects: the components
/// being made, each inside the one before it. A list of work rather than
/// a recursion, so a job can cut it where its slice ends.
struct Allocation {
    stack: Vec<AllocFrame>,
}

fn instance_key(inst: &Instance) -> usize {
    core::ptr::from_ref(inst) as usize
}

/// The bindings of object `obj` of `inst` and of everything written in
/// it, as (instance, offset of the name), in the order Qt sets them up:
/// the component the object is made from first; then what the object is
/// given by name, from the last written to the first, an object value
/// set up where it stands; then the objects written in it, first to
/// last; then what it gives attached objects, and last its groups, each
/// from the last written to the first.
fn setup_order(inst: &Rc<Instance>, obj: usize, out: &mut Vec<(usize, u32)>) {
    if let Some(Some(inner)) = inst.inner.get(obj) {
        setup_order(inner, 0, out);
    }
    let def = inst.file.ir.component(inst.comp);
    let Some(od) = def.objects.get(obj) else {
        return;
    };
    members_order(inst, &od.members, out);
    for v in &od.children {
        if let ObjectValue::Object(j) = v {
            setup_order(inst, j.index(), out);
        }
    }
    let mut sets: Vec<&Members> = od.attached.iter().map(|a| &a.members).collect();
    sets.sort_by_key(|m| core::cmp::Reverse(first_binding(inst, m)));
    for m in sets {
        members_order(inst, m, out);
    }
    let mut sets: Vec<&Members> = od.grouped.iter().map(|g| &g.members).collect();
    sets.sort_by_key(|m| core::cmp::Reverse(first_binding(inst, m)));
    for m in sets {
        members_order(inst, m, out);
    }
}

/// The offset of the first binding of `m`.
fn first_binding(inst: &Instance, m: &Members) -> u32 {
    m.bindings
        .iter()
        .map(|pb| name_place(pb, inst.file.ir.expr(pb.expr).span).start)
        .min()
        .unwrap_or(u32::MAX)
}

/// The binding `members` gives the whole of the value-type property `path`
/// names, as `font: other.font` beside `font.underline: true`.
fn whole_binding<'m>(members: &'m Members, path: &[ljos_ir::Text]) -> Option<&'m PropertyBinding> {
    let [name] = path else { return None };
    members.bindings.iter().find(|pb| &pb.name == name)
}

/// [`setup_order`] for one set of members.
fn members_order(inst: &Rc<Instance>, m: &Members, out: &mut Vec<(usize, u32)>) {
    let def = inst.file.ir.component(inst.comp);
    // (offset, the objects given there; none for a binding)
    let mut steps: Vec<(u32, &[ObjectValue])> = m
        .bindings
        .iter()
        .map(|pb| {
            let at = name_place(pb, inst.file.ir.expr(pb.expr).span).start;
            (at, &[][..])
        })
        .collect();
    for oa in &m.objects {
        let at = oa.values.iter().find_map(|v| match v {
            ObjectValue::Object(j) => def.objects.get(j.index()).map(|o| o.span.start),
            ObjectValue::Component(_) => None,
        });
        if let Some(at) = at {
            steps.push((at, &oa.values));
        }
    }
    steps.sort_by_key(|s| core::cmp::Reverse(s.0));
    for (at, values) in steps {
        if values.is_empty() {
            out.push((instance_key(inst), at));
        }
        for v in values {
            if let ObjectValue::Object(j) = v {
                setup_order(inst, j.index(), out);
            }
        }
    }
}

/// Where the handler of expression `expr` is written: at its name.
fn handler_place(file: &ljos_ir::CompiledFile, expr: ExprId) -> SourceSpan {
    let at = |m: &ljos_ir::Members| {
        m.handlers
            .iter()
            .find(|h| h.expr == expr)
            .map(|h| h.name_span)
    };
    file.components
        .iter()
        .flat_map(|c| &c.objects)
        .find_map(|od| {
            at(&od.members)
                .or_else(|| od.grouped.iter().find_map(|g| at(&g.members)))
                .or_else(|| od.attached.iter().find_map(|a| at(&a.members)))
        })
        .unwrap_or(file.expr(expr).span)
}

/// What the handler of expression `expr` is called where it is written:
/// `onClicked`, `font.onPixelSizeChanged`, `Component.onCompleted`.
impl Engine {
    /// Without a JS engine, a file the compiler left a script in is
    /// refused when it loads, never run with the script passed over: each
    /// of its bindings, handlers and functions is run by tier 0, tier 1 or
    /// AOT code registered by then, and it imports no script file. The
    /// first that is not names its place. With the JS engine linked, only
    /// while it is kept off ([`Engine::set_without_js`]).
    pub(crate) fn refuse_scripts(&self, file: &LoadedFile) -> Result<(), EngineError> {
        use crate::js::NEEDS_JS;
        // A script compiled whole runs as the file's code calls it.
        if let Some(script) = file
            .ir
            .scripts
            .iter()
            .find(|s| !self.aot_has_script(file, &s.key))
        {
            let named = if script.path.is_empty() {
                &script.key
            } else {
                &script.path
            };
            return Err(EngineError::Load(format!(
                "{}: script \"{named}\" {NEEDS_JS}, and {}",
                file.url,
                self.aot_script_miss(file, &script.key)
            )));
        }
        for (i, b) in file.ir.exprs.iter().enumerate() {
            if file.tier0.runs(b) || self.tier1_covers(file, i) || self.aot_covers(file, i) {
                continue;
            }
            let label = kind_label(b.kind);
            let named = match b.kind {
                ljos_ir::BindingKind::Handler => handler_called(&file.ir, ExprId(i as u32))
                    .map(|name| format!(" ({name})"))
                    .unwrap_or_default(),
                _ => String::new(),
            };
            return Err(EngineError::Load(format!(
                "{}:{}:{}: {label}{named}, which the compiler lowered to neither tier 0, tier 1 nor AOT code, {NEEDS_JS}",
                file.url, b.span.line, b.span.column
            )));
        }
        Ok(())
    }
}

/// Whether [`Engine::arg_value`] gives `arg` a value: the rest is what a
/// script is handed as JavaScript. What the running program supplies counts,
/// though it may turn out to have nothing of the name.
pub(crate) fn has_value(arg: &Arg) -> bool {
    match arg {
        Arg::Object(_)
        | Arg::Property { .. }
        | Arg::Attached { .. }
        | Arg::Singleton(_)
        | Arg::Context { .. }
        | Arg::MadeIn { writes: None, .. } => true,
        Arg::MadeIn {
            writes: Some(_), ..
        }
        | Arg::Type(_)
        | Arg::Namespace { .. }
        | Arg::Types { .. }
        | Arg::Holder { .. }
        | Arg::Dynamic(_)
        | Arg::Core(_) => false,
    }
}

/// What a refusal or a dispatch calls an expression of this kind.
fn kind_label(kind: ljos_ir::BindingKind) -> &'static str {
    match kind {
        ljos_ir::BindingKind::Property => "binding",
        ljos_ir::BindingKind::Handler => "signal handler",
        ljos_ir::BindingKind::Function => "function",
    }
}

fn handler_called(file: &ljos_ir::CompiledFile, expr: ExprId) -> Option<String> {
    let at = |m: &ljos_ir::Members| {
        m.handlers
            .iter()
            .find(|h| h.expr == expr)
            .map(|h| crate::qtqml::handler_name(&h.signal))
    };
    file.components
        .iter()
        .flat_map(|c| &c.objects)
        .find_map(|od| {
            at(&od.members)
                .or_else(|| {
                    od.grouped
                        .iter()
                        .find_map(|g| at(&g.members).map(|n| format!("{}.{n}", g.path.join("."))))
                })
                .or_else(|| {
                    od.attached
                        .iter()
                        .find_map(|a| at(&a.members).map(|n| format!("{}.{n}", a.written)))
                })
        })
}

/// Where Qt says a binding is: at its name. IR built by hand may leave
/// the name's place out; the expression's is the next best.
fn name_place(pb: &PropertyBinding, expr: SourceSpan) -> SourceSpan {
    if pb.name_span.line == 0 {
        expr
    } else {
        pb.name_span
    }
}

/// A property (or a dotted group leaf) to write.
struct Target {
    obj: ObjectId,
    prop: PropIndex,
}

/// A binding, where it goes and the place [`Engine::install_binding`] takes.
type ToBind<'a> = (&'a PropertyBinding, Target, Option<(u32, u32)>);

/// What of a declaration's members goes to aliases
/// ([`Engine::apply_members`]).
#[derive(Default)]
struct ToAliases<'a> {
    assignments: Vec<(&'a ljos_ir::Assignment, Target)>,
    objects: Vec<(&'a ljos_ir::ObjectAssignment, Target)>,
    bindings: Vec<ToBind<'a>>,
}

impl Engine {
    /// Makes the file component at `url` (a [`crate::ComponentSource`]
    /// key, or `file:///key.qml`), owned by `parent`, with
    /// `initial_props` set before completion (they count for `required`).
    /// [`Engine::make`] with [`Request::url`] says more.
    pub fn create_from_url(
        &self,
        url: &str,
        parent: Option<ObjectId>,
        initial_props: Vec<(String, Value)>,
    ) -> Result<ObjectId, EngineError> {
        self.make(
            Request::url(url)
                .parent(parent)
                .props(initial_props, Initial::Native),
        )
        .map(|(root, _)| root)
    }

    /// A context for what is made in `scope`; see [`Request::in_scope`].
    /// It goes with the object made in it.
    fn scope_context(&self, scope: ObjectId) -> ContextId {
        let ctx = self.create_context(self.context_of(scope));
        self.set_context_root(ctx, scope);
        ctx
    }

    /// A `Component` object for the file at `url` (`Qt.createComponent`).
    pub fn create_component(
        &self,
        url: &str,
        owner: Option<ObjectId>,
    ) -> Result<ObjectId, EngineError> {
        let template = self.file_template(url)?;
        self.make_component_object(owner, template)
    }

    fn file_template(&self, url: &str) -> Result<Template, EngineError> {
        let key = self.url_key(url);
        let file = match self.load_file(&key) {
            // A file written since the program was built, or one of the
            // user's: Qt loads whatever is at the address. Not in a shaken
            // build, whose files are the ones it saw.
            Err(EngineError::Load(why)) if why.ends_with(": No such file") && !self.is_shaken() => {
                self.load_file_from_disk(&key, url, why)?
            }
            loaded => loaded?,
        };
        let comp = file
            .find_component(None)
            .ok_or_else(|| EngineError::Load(format!("{}: no component", file.url)))?;
        Ok(Template {
            file,
            comp,
            outer: None,
            context: None,
        })
    }

    /// Makes every object of an instance of `template` under `parent`.
    /// Without `append` the root is owned by `parent` but is not a value
    /// of its default property (a view's delegates are not its children).
    /// On an error nothing of it is left, as for a [`CreationJob`]. A
    /// `host` root with no parent opens a singleton scope ([`By::Native`]).
    fn allocate_template(
        &self,
        cr: &mut Creation,
        template: &Template,
        parent: Option<ObjectId>,
        append: bool,
        host: bool,
    ) -> Result<ObjectId, EngineError> {
        let mut a = self.template_allocation(template, parent)?;
        // As in a job's allocation: a panic in a constructor gives back
        // what was allocated before it goes on.
        let made = crate::unwind::catch_unwind(crate::unwind::AssertUnwindSafe(|| {
            loop {
                match self.allocate_step(cr, &mut a) {
                    Ok(Some(inst)) => {
                        break self.allocated_template(cr, inst, parent, append, host);
                    }
                    Ok(None) => {}
                    Err(e) => break Err(e),
                }
            }
        }));
        let made = made.unwrap_or_else(|payload| {
            self.discard_allocation(cr, &a);
            crate::unwind::resume_unwind(payload)
        });
        if made.is_err() {
            self.discard_allocation(cr, &a);
        }
        made
    }

    /// Starts the allocation of an instance of `template` under `parent`.
    fn template_allocation(
        &self,
        template: &Template,
        parent: Option<ObjectId>,
    ) -> Result<Allocation, EngineError> {
        if let Some(p) = parent.filter(|p| !self.is_alive(*p)) {
            return Err(EngineError::DeadObject(p));
        }
        let ctx_parent = template.context.unwrap_or_else(|| {
            template
                .outer
                .as_ref()
                .map_or_else(|| self.root_context(), |o| o.context)
        });
        Ok(self.allocation(
            template.file.clone(),
            template.comp,
            RootSpec::New(parent),
            template.outer.clone(),
            ctx_parent,
        ))
    }

    /// What is left once every object of a template's instance exists:
    /// the root keeps the instance and takes its place under `parent`.
    fn allocated_template(
        &self,
        cr: &mut Creation,
        inst: Rc<Instance>,
        parent: Option<ObjectId>,
        append: bool,
        host: bool,
    ) -> Result<ObjectId, EngineError> {
        let root = inst.objects[0];
        cr.top = Some(inst.clone());
        self.singleton_scope_enter(&inst, parent, host);
        // The instance (and so its contexts) lives as long as its root.
        self.keep_with(root, inst);
        if append && let Some(p) = parent {
            match self.offer_placed_under(root, p) {
                // A parent without a default property (a Loader) places
                // what it makes itself, when it is done.
                Placement::Default if self.default_property(p).is_ok() => {
                    self.list_append_default(p, root)?;
                }
                Placement::OutOfScene if !host => self.warn_out_of_scene(root),
                _ => {}
            }
        }
        Ok(root)
    }

    /// Says of an item a script made that it is in no scene, at once and
    /// whatever parent it is given later, as Qt does.
    fn warn_out_of_scene(&self, made: ObjectId) {
        let mut meta = self.meta_of(made);
        while let Some(m) = meta.as_ref().filter(|m| m.declared.is_some()) {
            meta = m.base.clone();
        }
        let native = meta.map_or_else(String::new, |m| crate::js_common::qt_class(&m));
        let ty = self.warning_type_name(made, &native);
        let at = self.declared_at(made).unwrap_or_default();
        self.warn(format!(
            "{at}QML {ty}: Created graphical object was not placed in the graphics scene."
        ));
    }

    /// Every required property left unset, one line each, as Qt tells
    /// them: at its `required property` declaration, or at the object
    /// for `required name` of a property it inherits.
    fn check_required(&self, cr: &Creation) -> Result<(), EngineError> {
        let mut unset = Vec::new();
        for &o in &cr.all {
            let Some(meta) = self.meta_of(o) else {
                continue;
            };
            for &prop in meta.required() {
                let Some(p) = meta.property(prop) else {
                    continue;
                };
                let set = self.is_bound(o, prop)
                    || self
                        .provenance(o, prop)
                        .is_some_and(|p| p != Provenance::Default);
                if !set {
                    let at = match meta.required_at(prop) {
                        Some(at) => at.to_string(),
                        None => self.declared_at(o).unwrap_or_default(),
                    };
                    unset.push(format!(
                        "{at}Required property {} was not initialized",
                        p.name
                    ));
                }
            }
        }
        if unset.is_empty() {
            Ok(())
        } else {
            Err(EngineError::RequiredNotSet(unset.join("\n")))
        }
    }

    /// Keeps in each declaration's plan how many nodes its object's scope
    /// came to, which the next object made from it reserves.
    fn note_scope_sizes(&self, cr: &Creation) {
        for u in &cr.units {
            let id = u.inst.objects[u.obj];
            let scope = match self.inner.store.borrow().objects.get(id) {
                Some(h) => h.scope,
                None => continue,
            };
            let Some(scope) = scope else {
                continue;
            };
            let plans = u.inst.file.plans();
            if let Some(plan) = plans.object(&u.inst.file.ir, u.inst.comp.0, u.obj) {
                let n = u32::try_from(self.inner.graph.scope_len(scope)).unwrap_or(u32::MAX);
                if n > plan.nodes.get() {
                    plan.nodes.set(n);
                }
            }
        }
    }

    pub(crate) fn keep_with(&self, obj: ObjectId, data: Rc<dyn core::any::Any>) {
        if let Some(h) = self.inner.store.borrow_mut().objects.get_mut(obj) {
            h.ext_mut().keep.push(data);
        }
    }

    /// Notes the declaration `obj` is made from: object `i` of `comp`. The
    /// first is the root, which whoever makes the component answers for.
    fn set_made(&self, obj: ObjectId, file: &Rc<LoadedFile>, comp: CompIdx, i: usize) {
        if let Some(h) = self.inner.store.borrow_mut().objects.get_mut(obj) {
            h.made = Some(crate::object::Made {
                file: file.clone(),
                comp: comp.0,
                obj: i as u32,
                bound: 0,
            });
            if i != 0 {
                h.flags |= crate::object::ObjectFlags::SCRIPT_MAY_DESTROY;
            }
        }
    }

    /// Notes where the binding now on `prop` is written; an earlier
    /// binding's place (the base file's, say) is forgotten.
    fn set_binding_loc(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        inst: &Instance,
        at: SourceSpan,
        member: Option<Atom>,
    ) {
        if let Some(h) = self.inner.store.borrow_mut().objects.get_mut(obj) {
            let locs = &mut h.ext_mut().binding_locs;
            locs.retain(|l| l.prop != prop);
            locs.push(BindingLoc {
                prop,
                at: Location {
                    url: inst.url().clone(),
                    line: at.line,
                    column: at.column,
                },
                member,
            });
        }
        self.hold_installed(obj, prop, inst, at);
    }

    /// Notes that binding `k` of declaration object `def` of `inst` is on
    /// `prop` of `obj`, which made from that object reads its place back
    /// from there. `false` when `obj` was made from another declaration
    /// (the root of a component file's instance) or `k` is past what the
    /// bits count.
    fn note_bound(
        &self,
        obj: ObjectId,
        prop: PropIndex,
        inst: &Instance,
        def: u32,
        k: u32,
    ) -> bool {
        let mut store = self.inner.store.borrow_mut();
        let Some(h) = store.objects.get_mut(obj) else {
            return false;
        };
        let Some(made) = h.made.as_mut() else {
            return false;
        };
        if k >= crate::object::Made::BITS
            || !Rc::ptr_eq(&made.file, &inst.file)
            || made.comp != inst.comp.0
            || made.obj != def
        {
            return false;
        }
        made.bound |= 1 << k;
        // What was noted before is no longer the binding there.
        if let Some(ext) = h.ext.as_deref_mut() {
            ext.binding_locs.retain(|l| l.prop != prop);
        }
        true
    }

    /// A binding installed just now that Qt runs after the others.
    fn hold_installed(&self, obj: ObjectId, prop: PropIndex, inst: &Instance, at: SourceSpan) {
        // The binding was installed just now, so it is at the end.
        let node = match self.inner.eager_hold.borrow_mut().as_mut() {
            Some(held) => held
                .iter_mut()
                .rev()
                .find(|h| h.obj == obj && h.prop == prop)
                .map(|h| {
                    h.place = Some((instance_key(inst), at.start));
                    h.node
                }),
            None => None,
        };
        // Qt installs this one after the others have run; until then
        // the property reads as what it was.
        if let Some(n) = node
            && self.is_qt_bindable(obj, prop)
        {
            let _ = self.inner.graph.hold(n);
        }
    }

    /// Runs `f` with eager evaluation held back and returns the bindings
    /// it installed that run eagerly: all of them in eager mode, else those
    /// of a property whose setter does more than store
    /// ([`Engine::binding_installed`]).
    fn hold_eager<R>(&self, f: impl FnOnce() -> R) -> (R, Vec<Held>) {
        let outer = self.inner.eager_hold.replace(Some(Vec::new()));
        let guard = HoldGuard {
            engine: self,
            outer,
        };
        let r = f();
        let held = self.inner.eager_hold.borrow_mut().take();
        drop(guard);
        (r, held.unwrap_or_default())
    }

    /// Indices into `cr.held`: the held bindable ones in set-up order, or
    /// the others from the last set up to the first.
    fn held_order(&self, cr: &Creation, bindable: bool) -> Vec<usize> {
        if cr.held.is_empty() {
            return Vec::new();
        }
        let mut places: HashMap<(usize, u32), usize> = HashMap::new();
        if let Some(top) = &cr.top {
            let mut order = Vec::new();
            setup_order(top, 0, &mut order);
            places = order.into_iter().enumerate().map(|(i, k)| (k, i)).collect();
        }
        // A binding replaced by a later one (the using file's) is gone.
        let mut last: HashMap<_, usize> = HashMap::new();
        for (i, h) in cr.held.iter().enumerate() {
            last.insert(h.node, i);
        }
        let g = &self.inner.graph;
        let mut run: Vec<(u8, usize, usize)> = cr
            .held
            .iter()
            .enumerate()
            .filter(|(i, h)| last[&h.node] == *i && g.is_held(h.node) == bindable)
            .map(|(i, h)| match h.place.and_then(|p| places.get(&p)) {
                Some(&at) if bindable => (0, at, i),
                Some(&at) => (0, usize::MAX - at, i),
                // Installed by a native type: after the written ones, in
                // the order they came.
                None => (1, 0, i),
            })
            .collect();
        run.sort_unstable();
        run.into_iter().map(|r| r.2).collect()
    }

    fn add_context(&self, obj: ObjectId, ctx: ContextId) {
        if let Some(h) = self.inner.store.borrow_mut().objects.get_mut(obj) {
            h.ext_mut().contexts.push(ctx);
        }
    }

    // ---------------------------------------------------------- allocation

    /// Starts an allocation: nothing exists yet but the context of the
    /// component.
    fn allocation(
        &self,
        file: Rc<LoadedFile>,
        comp: CompIdx,
        root: RootSpec,
        outer: Option<Rc<Instance>>,
        ctx_parent: ContextId,
    ) -> Allocation {
        let ctx = self.create_context(Some(ctx_parent));
        Allocation {
            stack: vec![AllocFrame::new(file, comp, root, outer, ctx)],
        }
    }

    /// One step of an allocation: makes one object, or notes one object
    /// of a component whose objects all exist for applying and
    /// completion. Gives the instance when nothing is left.
    ///
    /// The order is the one of a walk into each object's component as
    /// soon as the object is made: `cr.all`, `cr.units` and so the order
    /// bindings are installed in depend on it.
    fn allocate_step(
        &self,
        cr: &mut Creation,
        a: &mut Allocation,
    ) -> Result<Option<Rc<Instance>>, EngineError> {
        let depth = a.stack.len();
        let Some(f) = a.stack.last_mut() else {
            return Err(EngineError::Load("nothing is being allocated".into()));
        };
        let def = f.file.ir.component(f.comp);
        if let Some((inst, next)) = &mut f.closing {
            if let Some(od) = def.objects.get(*next) {
                let i = *next;
                *next += 1;
                let id = inst.objects[i];
                // One that exists has been through all of this.
                if !matches!(f.given.get(i), Some(Some(_))) {
                    let node = cr.nodes.entry(id).or_default();
                    let completion = od.flags.contains(ObjectFlags::COMPLETION);
                    for at in od.attached.iter().filter(|_| completion) {
                        if at.ty.is_component() {
                            for h in &at.members.handlers {
                                if h.signal == "completed" {
                                    node.handlers.push((inst.clone(), h.expr));
                                } else if h.signal == "reloaded" {
                                    node.reloaded.push((inst.clone(), h.expr));
                                }
                            }
                        }
                    }
                    if let Some(p) = od.parent {
                        let parent = inst.objects[p.index()];
                        cr.nodes.entry(parent).or_default().children.push(id);
                    }
                    cr.units.push(Unit {
                        inst: inst.clone(),
                        obj: i,
                    });
                }
                if *next < def.objects.len() {
                    return Ok(None);
                }
            }
            let inst = inst.clone();
            a.stack.pop();
            return Ok(match a.stack.last_mut() {
                // The object made last is the one this component is the
                // type of.
                Some(user) => {
                    if let Some(slot) = user.inner.last_mut() {
                        *slot = Some(inst);
                    }
                    None
                }
                None => Some(inst),
            });
        }
        let i = f.objects.len();
        if let Some(Some((id, inner))) = f.given.get(i) {
            f.objects.push(*id);
            f.inner.push(inner.clone());
            return Ok(None);
        }
        let Some(od) = def.objects.get(i) else {
            if let Some(&root_id) = f.objects.first()
                && f.given.is_empty()
            {
                self.add_context(root_id, f.ctx);
            }
            let inst = Rc::new(Instance {
                file: f.file.clone(),
                comp: f.comp,
                objects: core::mem::take(&mut f.objects),
                inner: core::mem::take(&mut f.inner),
                outer: f.outer.take(),
                context: f.ctx,
            });
            if f.given.is_empty() {
                self.set_context_slots(f.ctx, &inst);
            } else {
                self.set_context_instance(f.ctx, &inst);
            }
            if let Some(&root) = inst.objects.first() {
                self.set_context_root(f.ctx, root);
                self.note_library_root(root, &inst.file.url);
            }
            f.closing = Some((inst, 0));
            return Ok(None);
        };
        let meta = self.object_meta(&f.file, f.comp, i)?;
        let id = match (i, &f.root) {
            (0, RootSpec::Existing(id)) => *id,
            (0, RootSpec::New(owner)) => {
                let id = self.create(meta, *owner)?;
                self.set_context(id, f.ctx)?;
                id
            }
            _ => {
                let owner = od.parent.map(|p| f.objects[p.index()]);
                let id = self.create(meta, owner)?;
                self.set_context(id, f.ctx)?;
                id
            }
        };
        if !matches!((i, &f.root), (0, RootSpec::Existing(_))) {
            self.set_made(id, &f.file, f.comp, i);
            // A `baseUrl` is the file's address from the start.
            self.give_absent(id);
            cr.all.push(id);
        }
        // A reload in place writes ids down one by one; a new instance's
        // context finds them by slot once all its objects exist.
        if let Some(name) = &od.id
            && !f.given.is_empty()
        {
            self.set_context_id(f.ctx, name, id);
        }
        f.objects.push(id);
        f.inner.push(None);
        // A component file, or a module type that is written in QML
        // (`Engine::register_file_type`).
        let component = match &od.ty {
            TypeRef::Component { file: key, inline } => {
                Some((key.as_str().to_owned(), inline.clone()))
            }
            TypeRef::Native { module, name } => self.qml_type_key(module, name).map(|k| (k, None)),
            TypeRef::Unresolved(name) => self
                .imported_type(&f.file.ir, name)
                .and_then(|(module, name)| self.qml_type_key(&module, &name))
                .map(|k| (k, None)),
        };
        if let Some((key, inline)) = &component {
            let inner_file = if *key == f.file.key {
                f.file.clone()
            } else {
                self.load_file(key)?
            };
            let inner_comp = inner_file
                .find_component(inline.as_deref())
                .ok_or_else(|| EngineError::Load(format!("{}: no component {key}", f.file.url)))?;
            if depth as u32 >= MAX_DEPTH {
                return Err(EngineError::Load(format!(
                    "{}: the component instantiates itself",
                    inner_file.url
                )));
            }
            let ctx = self.create_context(Some(f.ctx));
            let frame = AllocFrame::new(inner_file, inner_comp, RootSpec::Existing(id), None, ctx);
            a.stack.push(frame);
        }
        Ok(None)
    }

    /// The type of object `obj` of `comp`: its declared type, or a type
    /// made for it when it declares members or roots a component.
    pub(crate) fn object_meta(
        &self,
        file: &Rc<LoadedFile>,
        comp: CompIdx,
        obj: usize,
    ) -> Result<MetaRef, EngineError> {
        if let Some(m) = file.metas.borrow().get(&(comp.0, obj as u32)) {
            return Ok(m.clone());
        }
        let def = file.ir.component(comp);
        let od = &def.objects[obj];
        let base = self.type_meta(file, &od.ty)?;
        let roots = obj == 0 && matches!(def.kind, ComponentKind::File | ComponentKind::Inline);
        let declares = !od.properties.is_empty()
            || !od.signals.is_empty()
            || !od.functions.is_empty()
            || !od.enums.is_empty()
            || !od.required.is_empty();
        let meta = if declares || roots {
            let name = if roots {
                def.name.as_str().to_owned()
            } else {
                base.name.to_string()
            };
            let declared = match def.kind {
                ComponentKind::File if roots => Declared::File,
                ComponentKind::Inline if roots => Declared::Inline,
                _ => Declared::Object,
            };
            let own_enums: Vec<&str> = od.enums.iter().map(|e| e.name.as_str()).collect();
            let aliases: Vec<&str> = file
                .ir
                .imports
                .iter()
                .filter_map(|i| i.alias.as_deref())
                .collect();
            let mut b = MetaBuilder::new(&name).base(base).declared(declared);
            if roots {
                b = b.place(Place {
                    url: file.url.clone(),
                    inline: (def.kind == ComponentKind::Inline).then(|| Atom::intern(&def.name)),
                });
            }
            for e in &od.enums {
                let keys: Vec<(&str, i64)> = e.keys.iter().map(|(k, v)| (k.as_str(), *v)).collect();
                b = b.enumeration(&e.name, &keys);
            }
            for p in &od.properties {
                let mut flags = PropertyFlags::empty();
                if p.is_readonly {
                    flags |= PropertyFlags::READONLY;
                }
                if p.is_required {
                    flags |= PropertyFlags::REQUIRED;
                }
                let ty = if p.alias.is_some() {
                    flags |= PropertyFlags::ALIAS;
                    TypeTag::Var
                } else if p.is_list {
                    flags |= PropertyFlags::LIST;
                    if file.ir.dialect == ljos_ir::Dialect::Ljos {
                        flags |= PropertyFlags::LJOS_LIST;
                    }
                    let inner_ty =
                        p.ty.strip_prefix("list<")
                            .and_then(|r| r.strip_suffix('>'))
                            .unwrap_or(&p.ty);
                    let inner = (!p.names_component)
                        .then(|| self.faced_name(file, inner_ty))
                        .flatten();
                    // `Controls.Button`, where `Controls` is an import's
                    // name, is `Button`, as a property of the type is.
                    let bare = match property_type(inner_ty, &own_enums, &aliases) {
                        TypeTag::Object(Some(name)) => Some(name),
                        _ => None,
                    };
                    TypeTag::List(Some(match inner {
                        Some(inner) => Atom::intern(&inner),
                        None => bare.unwrap_or_else(|| Atom::intern(inner_ty)),
                    }))
                } else {
                    let tag = property_type(&p.ty, &own_enums, &aliases);
                    if p.names_component {
                        tag
                    } else {
                        self.faced(file, &p.ty, tag)
                    }
                };
                if p.is_default {
                    flags |= PropertyFlags::DEFAULT;
                }
                let unset = file.ir.dialect == ljos_ir::Dialect::Ljos
                    && p.alias.is_none()
                    && matches!(ty, TypeTag::Object(_));
                b = b.property(&p.name, ty, flags, true);
                if unset {
                    // Ljós's API has no `null`: an object property of a
                    // `.ljos` file holds `undefined` until it is given an
                    // object, and `null` given it is `undefined` too
                    // (docs/DIALECT.md §4.23).
                    b = b.reset(Reset::Absent {
                        absent: |v| matches!(v, Value::Null),
                        value: |_, _, _| Value::Undefined,
                    });
                }
                if p.is_required {
                    let at = format!("{}:{}:{}: ", file.url, p.span.line, p.span.column);
                    b = b.required_at(Atom::new(&at));
                }
                if p.is_default {
                    b = b.default_property(&p.name);
                }
            }
            for name in &od.required {
                b = b.require(name);
            }
            for s in &od.signals {
                let params = s
                    .params
                    .iter()
                    .map(|p| {
                        (
                            Atom::new(&p.name),
                            p.ty.as_deref().map_or(TypeTag::Var, |t| {
                                let tag = property_type(t, &own_enums, &aliases);
                                if p.names_component {
                                    tag
                                } else {
                                    self.faced(file, t, tag)
                                }
                            }),
                        )
                    })
                    .collect();
                b = b.signal(&s.name, params);
            }
            for f in &od.functions {
                let params = file
                    .ir
                    .expr(f.expr)
                    .args
                    .iter()
                    .map(|a| (Atom::new(a), TypeTag::Var))
                    .collect();
                b = b.method(&f.name, params, TypeTag::Var, None);
            }
            b.build_shared()
        } else {
            base
        };
        if roots && matches!(def.kind, ComponentKind::File) {
            self.note_library_type(file, &meta);
        }
        #[cfg(feature = "js")]
        self.note_shadowed(&meta);
        file.metas
            .borrow_mut()
            .insert((comp.0, obj as u32), meta.clone());
        Ok(meta)
    }

    /// A declared object type `tag` names, as the type it holds: a face
    /// (`Object`, Ljos.Core's `QtObject`) holds what the type it faces
    /// holds, so the check of what is assigned asks for that type's name.
    fn faced(&self, file: &LoadedFile, written: &str, tag: TypeTag) -> TypeTag {
        match &tag {
            // As written, so that `Controls.AbstractControl` is looked up
            // through the import named `Controls`.
            TypeTag::Object(Some(_)) => match self.faced_name(file, written) {
                Some(faced) => TypeTag::parse(&faced),
                None => tag,
            },
            _ => tag,
        }
    }

    /// The name of the type `name` (`Core.Object` or `Object`) is a face
    /// of, or is registered for under another name, in a module the file
    /// imports; none for a name that is neither.
    /// Only native modules are asked: a file's own component is no face.
    fn faced_name(&self, file: &LoadedFile, name: &str) -> Option<String> {
        let (alias, bare) = match name.split_once('.') {
            Some((alias, bare)) => (Some(alias), bare),
            None => (None, name),
        };
        let mut meta = self.selected_native(&file.ir, alias, bare)?;
        // A type registered under another name (`AbstractControl` for the
        // templates' `Control`), static or shared, is that type, which
        // objects inherit by its own name. A face resolves to what it is
        // the face of, below.
        if meta.face_of().is_none() {
            return (*meta.name != *bare).then(|| meta.name.to_string());
        }
        while let Some(of) = meta.face_of() {
            meta = of.clone();
        }
        Some(meta.name.to_string())
    }

    /// The native type the name `bare`, read through the import named
    /// `alias`, is in the file `ir`, chosen as the compiler chose it: the imports
    /// the file writes, from the last to the first, an `import Ljos.Ui`
    /// among them in its place, then the prelude the compiler added to a
    /// `.ljos` file ([`ljos_ir::Import::implicit`]). In a `.qml` file
    /// `QtQuick.Controls`, whose controls are all its style's, comes after
    /// the others, as in the compiler. A name the compiler
    /// found a component of the project's for (`names_component`) is never
    /// asked: the runtime has no list of what the project's modules export,
    /// nor of every file a directory holds. A module of the project's own
    /// is passed by.
    fn selected_native(
        &self,
        ir: &ljos_ir::CompiledFile,
        alias: Option<&str>,
        bare: &str,
    ) -> Option<MetaRef> {
        self.import_with(Imports::of(ir), alias, |module| {
            self.lookup_type(module, bare)
        })
    }

    /// What `found` says of the first module that has it, of those
    /// imported as `alias`, in the order [`Engine::selected_native`] asks
    /// them.
    fn import_with<T>(
        &self,
        imports: Imports<'_>,
        alias: Option<&str>,
        found: impl Fn(&str) -> Option<T>,
    ) -> Option<T> {
        let named = |i: &&ljos_ir::Import| i.alias.as_deref() == alias;
        let module = |i: &ljos_ir::Import| match &i.source {
            ljos_ir::ImportSource::Module(m) if !i.in_project => found(m),
            _ => None,
        };
        let gives_way = |i: &&ljos_ir::Import| {
            imports.dialect != ljos_ir::Dialect::Ljos
                && matches!(&i.source, ljos_ir::ImportSource::Module(m) if m == "QtQuick.Controls")
        };
        let written = || {
            imports
                .list
                .iter()
                .rev()
                .filter(named)
                .filter(|i| !i.implicit)
        };
        written()
            .filter(|i| !gives_way(i))
            .find_map(module)
            .or_else(|| written().filter(gives_way).find_map(module))
            .or_else(|| {
                imports
                    .list
                    .iter()
                    .filter(named)
                    .filter(|i| i.implicit)
                    .find_map(module)
            })
    }

    /// The module `ir` has the type `written` from (`Theme`, `C.Theme`
    /// after `import Ljos.Controls as C`), with the name it has there: a
    /// name the compiler left to be looked up as the program runs. Only
    /// what the file imports has names in it, whatever else the program
    /// registers.
    pub(crate) fn imported_type(
        &self,
        ir: &ljos_ir::CompiledFile,
        written: &str,
    ) -> Option<(String, String)> {
        self.type_by(Imports::of(ir), written)
    }

    /// [`Engine::imported_type`] by `imports`.
    fn type_by(&self, imports: Imports<'_>, written: &str) -> Option<(String, String)> {
        let (alias, bare) = match written.split_once('.') {
            Some((alias, bare)) => (Some(alias), bare),
            None => (None, written),
        };
        // `None` inside: the first module to have the type has it in a
        // library that cannot be loaded. The search ends there, since a
        // later import's type of the same name is another type.
        let module: Option<String> = self.import_with(imports, alias, |module| {
            self.brought(module, &mut |m| {
                if self.lookup_type(m, bare).is_some() {
                    return Some(Some(m.to_owned()));
                }
                // A type's name begins with a capital: any other name is
                // no reason to ask what the program's set has.
                if !bare.starts_with(|c: char| c.is_ascii_uppercase()) {
                    return None;
                }
                match self.load_type(m, bare) {
                    Ok(loaded) => {
                        (loaded && self.lookup_type(m, bare).is_some()).then(|| Some(m.to_owned()))
                    }
                    Err(why) => {
                        self.say_library_missing(&EngineError::LibraryNotLoaded {
                            uri: m.to_owned(),
                            name: bare.to_owned(),
                            why,
                        });
                        Some(None)
                    }
                }
            })
        })?;
        Some((module?, bare.to_owned()))
    }

    /// The type a path in a string begins with in the file that declares
    /// `at` (`Layout` of `"Layout.fillWidth"`, `L.Layout` of
    /// `"L.Layout.fillWidth"` after `import QtQuick.Layouts as L`), and the
    /// rest of the path. An object native code made has no file and so no
    /// imports: a type of any module is found for it.
    ///
    /// The file is the one the object was made from, not the one loaded
    /// from its address: a text made into an object may be given the
    /// address of another.
    pub fn type_of_path<'p>(&self, at: ObjectId, path: &'p str) -> Option<(MetaRef, &'p str)> {
        let file = self.document_url(at).and_then(|url| {
            self.context_of(at)
                .and_then(|ctx| self.context_instance(ctx))
                .map(|inst| inst.file.clone())
                .filter(|file| file.url == url)
                .or_else(|| self.file_at(&url))
        });
        match file {
            Some(file) => self.imported_path(Imports::of(&file.ir), path),
            None => {
                let (ty, rest) = path.split_once('.')?;
                Some((self.lookup_type_any(ty)?, rest))
            }
        }
    }

    /// [`Engine::type_of_path`] by `imports`.
    fn imported_path<'p>(&self, imports: Imports<'_>, path: &'p str) -> Option<(MetaRef, &'p str)> {
        let (first, mut rest) = path.split_once('.')?;
        let mut written = first;
        if imports
            .list
            .iter()
            .any(|i| i.alias.as_deref() == Some(first))
        {
            let (ty, after) = rest.split_once('.')?;
            written = &path[..first.len() + 1 + ty.len()];
            rest = after;
        }
        let (module, ty) = self.type_by(imports, written)?;
        Some((self.lookup_type(&module, &ty)?, rest))
    }

    /// The file whose instance has the context `ctx`.
    pub(crate) fn file_of_context(&self, ctx: ContextId) -> Option<Rc<LoadedFile>> {
        if let Some(inst) = self.context_instance(ctx) {
            return Some(inst.file.clone());
        }
        self.file_at(&self.context_file(ctx)?)
    }

    /// The loaded file whose address is `url`.
    pub(crate) fn file_at(&self, url: &str) -> Option<Rc<LoadedFile>> {
        let loader = self.inner.loader.borrow();
        loader
            .files
            .values()
            .chain(loader.qml_types.loaded())
            .find(|file| &*file.url == url)
            .cloned()
    }

    /// The type a [`TypeRef`] names, seen from `file`.
    fn type_meta(&self, file: &Rc<LoadedFile>, ty: &TypeRef) -> Result<MetaRef, EngineError> {
        match ty {
            TypeRef::Native { module, name } => self.native_meta(module, name),
            TypeRef::Component { file: f, inline } => {
                let lf = if *f == file.key {
                    file.clone()
                } else {
                    self.load_file(f)?
                };
                let c = lf
                    .find_component(inline.as_deref())
                    .ok_or_else(|| EngineError::Load(format!("{}: no component {f}", file.url)))?;
                self.object_meta(&lf, c, 0)
            }
            TypeRef::Unresolved(name) => self
                .imported_type(&file.ir, name)
                .and_then(|(module, name)| self.lookup_type(&module, &name))
                .ok_or_else(|| self.unknown_type("", name)),
        }
    }

    /// The default property of type `ty`, as an index that holds on any
    /// type derived from it.
    fn children_default(
        &self,
        file: &Rc<LoadedFile>,
        ty: &TypeRef,
    ) -> Result<PropIndex, EngineError> {
        let meta = self.type_meta(file, ty)?;
        meta.default_property_index()
            .ok_or_else(|| EngineError::UnknownProperty {
                ty: meta.name.to_string(),
                name: "default property".into(),
            })
    }

    /// The type `name` of `module`, or of a module that one brings.
    fn native_meta(&self, module: &str, name: &str) -> Result<MetaRef, EngineError> {
        self.found_or_loaded(module, name, || {
            self.brought(module, &mut |m| self.lookup_type(m, name))
        })
    }

    /// What the type `name` of `module` attaches to `obj`, made on first
    /// use: `other.Layout` in a script.
    pub(crate) fn attached_by_name(
        &self,
        obj: ObjectId,
        module: &str,
        name: &str,
    ) -> Option<ObjectId> {
        let meta = self.type_for_script(self.native_meta(module, name))?;
        self.attached_by_type(obj, &meta)
    }

    fn attached_by_type(&self, obj: ObjectId, meta: &MetaRef) -> Option<ObjectId> {
        meta.attacher()?;
        self.attached_object(obj, meta).ok()
    }

    // --------------------------------------------------------------- apply

    fn apply_aliases(&self, cr: &mut Creation) {
        for u in &cr.units {
            let od = &u.inst.file.ir.component(u.inst.comp).objects[u.obj];
            let id = u.inst.objects[u.obj];
            for p in &od.properties {
                if let Some(prop) = self.wire_alias(&u.inst, u.obj, id, p) {
                    cr.ways.push(DeclaredWay {
                        inst: u.inst.clone(),
                        obj: id,
                        prop,
                        at: p.span,
                    });
                }
            }
        }
    }

    /// The alias `p` that `id`, object `obj` of `inst`, declares, not one
    /// of the same name a type derived from it declares again: the index is
    /// the one seen from this definition's own type, and it holds on
    /// derived ones.
    pub(super) fn alias_index(
        &self,
        inst: &Rc<Instance>,
        obj: usize,
        id: ObjectId,
        p: &PropertyDecl,
    ) -> Option<PropIndex> {
        self.object_meta(&inst.file, inst.comp, obj)
            .ok()
            .and_then(|m| m.property_index(&p.name))
            .or_else(|| self.property_index(id, &p.name).ok())
    }

    /// Points the alias `p` of `id`, object `obj` of `inst`, at what it
    /// stands for; nothing when `p` is no alias. Gives the property where
    /// that is found anew each time, through an object a property holds:
    /// whether it leads anywhere is not known yet
    /// ([`Engine::tell_lost_way`]).
    pub(super) fn wire_alias(
        &self,
        inst: &Rc<Instance>,
        obj: usize,
        id: ObjectId,
        p: &PropertyDecl,
    ) -> Option<PropIndex> {
        let alias = p.alias.as_ref()?;
        let Some(target) = alias.object.and_then(|r| inst.resolve(r)) else {
            self.warn(format!(
                "{}:{}:{}: Invalid alias reference. Unable to find id \"{}\"",
                inst.url(),
                p.span.line,
                p.span.column,
                alias.id
            ));
            return None;
        };
        let me = self.alias_index(inst, obj, id, p)?;
        let mut by_way = false;
        let r = match alias.path.split_last() {
            None => self.set_alias(id, me, target, None),
            Some((name, through)) if self.finds_its_way(inst, target, through) => {
                by_way = true;
                self.set_alias_way(inst, (id, me), target, through, name)
            }
            Some((name, through)) => self
                .place_at(inst, target, through, name)
                .and_then(|to| self.set_alias_to(id, me, AliasTo::Place(to))),
        };
        if let Err(e) = r {
            self.warn(format!(
                "{}:{}:{}: Invalid alias target location: {e}",
                inst.url(),
                p.span.line,
                p.span.column
            ));
            return None;
        }
        by_way.then_some(me)
    }

    fn apply_unit(&self, cr: &mut Creation, i: usize) {
        self.apply_declaration(cr, i);
        self.apply_own_aliases(cr, i);
    }

    /// Ends the applying, once every unit is through.
    fn units_applied(&self, cr: &mut Creation) {
        self.apply_by_way(cr);
        for t in core::mem::take(&mut cr.told) {
            // A binding put in its place tells of its own first value.
            if !self.is_bound(t.obj, t.prop) {
                // Nothing happens when no handler was connected.
                let _ = self.notify(t.obj, t.prop);
            }
        }
    }

    fn apply_declaration(&self, cr: &mut Creation, i: usize) {
        let inst = &cr.units[i].inst.clone();
        let obj = cr.units[i].obj;
        let od = &inst.file.ir.component(inst.comp).objects[obj];
        let id = inst.objects[obj];
        // Data for its ListModel, read from the IR below: what it is given
        // are role values, not properties.
        if od.flags.contains(ObjectFlags::LIST_ELEMENT) {
            return;
        }
        let list_model = od.flags.contains(ObjectFlags::LIST_MODEL);
        if list_model {
            // Before the members, so `onCountChanged` does not hear of the
            // rows the model is declared with.
            let rows = self.list_element_rows(inst, id, &od.children);
            crate::listmodel::declare_rows(self, id, rows);
        }
        let plans = inst.file.plans();
        let plan = plans.object(&inst.file.ir, inst.comp.0, obj);
        if let Some(n) = plan.map(|p| p.nodes.get()).filter(|n| *n > 0)
            && let Ok(scope) = self.ensure_scope(id)
        {
            self.inner.graph.reserve_scope(scope, n as usize);
        }
        let plan_members = plan.map(|p| &p.members);
        let mut own_aliases = OwnAliases::new(&od.properties);
        let waits = self.wait_for_aliases(cr, i, inst, id, &od.members, None, &mut own_aliases);
        if let Some(pick) = waits.now() {
            let told = &mut cr.told;
            self.apply_members(inst, id, &od.members, &[], id, plan_members, pick, told);
        }
        let mut apply_group = |cr: &mut Creation, k: usize, g: &ljos_ir::Group, own: bool| {
            let gp = plan.and_then(|p| p.grouped.get(k));
            let whole = whole_binding(&od.members, &g.path);
            let group = Some((k, &g.path[..]));
            let waits = self.wait_for_aliases(cr, i, inst, id, &g.members, group, &mut own_aliases);
            let Some(pick) = waits.now() else { return };
            if own || !self.apply_value_members(inst, id, &g.members, &g.path, whole, None) {
                let gp = gp.map(|g| &g.members);
                let told = &mut cr.told;
                self.apply_members(inst, id, &g.members, &g.path, id, gp, pick, told);
            }
        };
        // What a type makes when it is reached may depend on the children:
        // a `ScrollView` scrolls the one Flickable declared in it, and makes
        // one of its own for anything else. So they are there first, as they
        // are on Qt.
        let mut after_children = Vec::new();
        for (k, g) in od.grouped.iter().enumerate() {
            // A group of the object's own (`anchors`) is no value: what
            // finds out whether it is need not be asked each time.
            let own = plan
                .and_then(|p| p.grouped.get(k))
                .is_some_and(|gp| self.own_group(inst, id, &g.path, &gp.head));
            if !own && !od.children.is_empty() && self.to_be_made_when_reached(inst, id, &g.path[0])
            {
                after_children.push((k, g));
            } else {
                apply_group(cr, k, g, own);
            }
        }
        // Children written here go to the default property of the type
        // this definition extends. One the definition declares itself is
        // for its users' children: `default property alias content:
        // body.data` must not take `body` from the file that declares it.
        let mut memo = None;
        let mut children_default = || {
            memo.get_or_insert_with(|| {
                let linked = plan.and_then(|p| {
                    self.linked(id, &p.children_default, |_| {
                        self.children_default(&inst.file, &od.ty).ok()
                    })
                });
                match linked {
                    Some(p) => Ok(p),
                    None => self.children_default(&inst.file, &od.ty),
                }
            })
            .clone()
        };
        for v in &od.children {
            match v {
                ObjectValue::Object(_) if list_model => {}
                ObjectValue::Object(j) => {
                    let child = inst.objects[j.index()];
                    let child_def = &inst.file.ir.component(inst.comp).objects[j.index()];
                    if let Some(on) = &child_def.on {
                        if !self.source_waits(cr, i, inst, id, on, j.index()) {
                            self.apply_value_source(inst, id, child, on);
                        }
                        continue;
                    }
                    let to = children_default();
                    if !matches!(to, Ok(p) if self.child_waits(cr, i, (id, p), child)) {
                        self.append_child(id, to, child);
                    }
                }
                ObjectValue::Component(c) => {
                    let t = Template {
                        file: inst.file.clone(),
                        comp: *c,
                        outer: Some(inst.clone()),
                        context: None,
                    };
                    if self.is::<Component>(id) {
                        self.set_template(id, t);
                    } else if let Ok(c) = self.make_component_object(Some(id), t)
                        && let Ok(prop) = children_default()
                        && !self.child_waits(cr, i, (id, prop), c)
                    {
                        let _ = self.list_append(id, prop, c);
                    }
                }
            }
        }
        for (k, g) in after_children {
            apply_group(cr, k, g, false);
        }
        Engine::leave_own_aliases(cr, i, own_aliases);
        for f in &od.functions {
            self.install_function(inst, obj, f);
        }
        for at in &od.attached {
            self.apply_attached(inst, id, at, &mut cr.told);
        }
    }

    /// Puts `child` in `obj`'s default property.
    fn append_child(&self, obj: ObjectId, to: Result<PropIndex, EngineError>, child: ObjectId) {
        if let Err(e) = to.and_then(|prop| self.list_append(obj, prop, child)) {
            self.warn(format!(
                "{}Cannot assign to non-existent default property ({e})",
                self.declared_at(child).unwrap_or_default()
            ));
        }
    }

    /// `Type on property { }`: `source` is not a value of the property but
    /// operates on it (an animation, a Behavior). It stays owned by `obj`
    /// and goes to whoever registered for its kind.
    fn apply_value_source(
        &self,
        inst: &Instance,
        obj: ObjectId,
        source: ObjectId,
        on: &[ljos_ir::Text],
    ) {
        let Some((name, path)) = on.split_last() else {
            return;
        };
        // Only a warning names the place.
        let at = || self.declared_at(source).unwrap_or_default();
        let target = self
            .member_target(Some(inst), obj, path, name)
            .or_else(|e| self.attached_target(&inst.file, obj, path, name).ok_or(e));
        match target {
            Ok(t) => {
                if !self.offer_value_source(source, t.obj, t.prop) {
                    let ty = self.meta_of(source).map(|m| m.name.to_string());
                    self.warn(format!(
                        "{}\"{}\" cannot operate on \"{}\"",
                        at(),
                        ty.unwrap_or_default(),
                        on.join(".")
                    ));
                }
            }
            // `font.pixelSize`: a member of a value.
            Err(_)
                if let Some((t, ty)) = self.value_target(Some(inst), obj, path)
                    && Value::shows_member(&ty, name) =>
            {
                if !Value::has_member(&ty, name) {
                    self.not_assignable(format!(
                        "{}{}",
                        at(),
                        EngineError::ReadOnly(name.to_string())
                    ));
                } else if !self.offer_member_value_source(source, t.obj, t.prop, name) {
                    let ty = self.meta_of(source).map(|m| m.name.to_string());
                    self.warn(format!(
                        "{}\"{}\" cannot operate on \"{}\"",
                        at(),
                        ty.unwrap_or_default(),
                        on.join(".")
                    ));
                }
            }
            Err(_) => {
                let lost = Member {
                    inst,
                    owner: obj,
                    on: obj,
                    attached: None,
                    names: on.to_vec(),
                    is_handler: false,
                    at: at(),
                };
                self.lost_member(&lost, &mut Vec::new());
            }
        }
    }

    /// `Layout.leftMargin` of `obj`, `Q.Layout.leftMargin` where the module
    /// is imported as `Q`: the member of what the type the path starts with
    /// attaches to `obj`, found among the modules the file imports.
    fn attached_target(
        &self,
        file: &LoadedFile,
        obj: ObjectId,
        path: &[ljos_ir::Text],
        name: &str,
    ) -> Option<Target> {
        let (alias, ty, rest) = match path {
            [a, t, rest @ ..]
                if file
                    .ir
                    .imports
                    .iter()
                    .any(|i| i.alias.as_deref() == Some(a)) =>
            {
                (Some(a.as_str()), t, rest)
            }
            [t, rest @ ..] => (None, t, rest),
            [] => return None,
        };
        if !ty.starts_with(|c: char| c.is_ascii_uppercase()) {
            return None;
        }
        let att = match self.selected_native(&file.ir, alias, ty) {
            Some(meta) => self.attached_by_type(obj, &meta),
            // One a module only brings (`Component` with `QtQuick`), which
            // the runtime files under the other.
            None => file.ir.imports.iter().find_map(|i| match &i.source {
                ImportSource::Module(uri) if i.alias.as_deref() == alias => {
                    self.attached_by_name(obj, uri, ty)
                }
                _ => None,
            }),
        }?;
        self.member_target(None, att, rest, name).ok()
    }

    /// The rows the `ListElement`s among `values` declare, as role names
    /// and values. A list of elements given to a role is a model of its
    /// own, owned by `model`.
    fn list_element_rows(
        &self,
        inst: &Rc<Instance>,
        model: ObjectId,
        values: &[ObjectValue],
    ) -> Vec<Vec<(String, Value)>> {
        let cells = self.list_element_cells(inst, values);
        crate::listmodel::restored_rows(self, model, cells)
    }

    /// The rows the `ListElement`s among `values` declare, a list of
    /// elements given to a role by its rows: nothing is made.
    fn list_element_cells(
        &self,
        inst: &Rc<Instance>,
        values: &[ObjectValue],
    ) -> crate::listmodel::CarriedRows {
        use crate::listmodel::CarriedCell;
        let comp = inst.file.ir.component(inst.comp);
        let mut rows = Vec::new();
        for v in values {
            let ObjectValue::Object(j) = v else { continue };
            let ed = &comp.objects[j.index()];
            if !matches!(&ed.ty, TypeRef::Native { name, .. } if name == "ListElement") {
                continue;
            }
            let mut row = Vec::new();
            for a in &ed.members.assignments {
                let v = self.literal_value(inst, &a.value);
                row.push((a.name.as_str().to_owned(), CarriedCell::Plain(v)));
            }
            // `cost: -1` is an expression to the compiler. Qt allows only
            // constants here, so once is enough.
            for b in &ed.members.bindings {
                if let Some(v) = self.eval_expr(inst, b.expr, &TypeTag::Var, &[]) {
                    row.push((b.name.as_str().to_owned(), CarriedCell::Plain(v)));
                }
            }
            for oa in &ed.members.objects {
                let nested = self.list_element_cells(inst, &oa.values);
                row.push((oa.name.as_str().to_owned(), CarriedCell::Nested(nested)));
            }
            // Qt numbers an element's new roles from its last one (measured
            // on Qt 6.11: `{ a; b }` makes `b` role 0), which is the order
            // `get()` lists them in and the ids `dataChanged` gives.
            row.reverse();
            rows.push(row);
        }
        rows
    }

    /// Gives `id` the function `f` of `inst`'s file. A reload in place
    /// calls it again for a function it edits: a program that ran the old
    /// body in place finds the closure it was noted with gone, and calls.
    pub(super) fn install_function(&self, inst: &Rc<Instance>, obj: usize, f: &FunctionDecl) {
        let id = inst.objects[obj];
        // The function this definition declares: one a type derived from it
        // declares again keeps its body, whichever is given last.
        let own = (self.object_meta(&inst.file, inst.comp, obj).ok())
            .and_then(|m| m.method_index(&f.name));
        let Some(m) = own.or_else(|| self.method_index(id, &f.name).ok()) else {
            return;
        };
        let noted = tier1::Noted::of(inst, f.expr).or_else(|| self.aot_noted(inst, f.expr));
        let code = self.reload_code(inst, f.expr);
        #[cfg(feature = "js")]
        if let reload::in_place::Code::Fixed(i, e) = &code {
            self.set_direct_method(id, m, i.clone(), *e);
        }
        let _ = self.set_script_method(
            id,
            m,
            Rc::new(move |e, _obj, args| {
                let (i, expr) = code.get();
                Ok(e.call_function(&i, expr, args))
            }),
        );
        self.tier1_note_method(id, m, noted);
    }

    fn apply_attached(
        &self,
        inst: &Rc<Instance>,
        id: ObjectId,
        at: &Attached,
        told: &mut Vec<Target>,
    ) {
        if at.ty.is_component() {
            // `onCompleted` runs from the completion pass.
            for h in &at.members.handlers {
                if h.signal != "destruction" {
                    continue;
                }
                let Ok(att) = self
                    .attached_object(id, &MetaRef::Static(<Component as LjosType>::static_meta()))
                else {
                    continue;
                };
                self.connect_handler(inst, att, "destruction", h, id, Order::Own);
            }
            return;
        }
        // `Layout.fillWidth: true` in a PropertyChanges is its target's.
        if self.foreign_keeper(id).is_some()
            && let Ok(meta) = self.type_meta(&inst.file, &at.ty)
            && meta.attacher().is_some()
        {
            for a in &at.members.assignments {
                self.keep_foreign_literal_of(inst, id, &[], a, Some(meta.clone()));
            }
            for pb in &at.members.bindings {
                self.keep_foreign_binding_of(inst, id, &[], pb, Some(meta.clone()));
            }
            return;
        }
        let att = self
            .type_meta(&inst.file, &at.ty)
            .and_then(|m| self.attached_object(id, &m));
        match att {
            Ok(att) => {
                let fields = self.value_fields_of(att, &at.members);
                self.apply_members(
                    inst,
                    att,
                    &at.members,
                    &[],
                    id,
                    None,
                    Pick::NoFields(&fields),
                    told,
                );
                for (path, m) in &fields.by_path {
                    self.apply_value_members(inst, att, m, path, None, None);
                }
            }
            Err(e) => self.warn(format!(
                "{}{}: {e}",
                self.declared_at(id).unwrap_or_default(),
                at.written
            )),
        }
    }

    /// Applies `m` to `obj` (under the group `path`); handlers die with
    /// `scope`. `plan` links the names of `m` where it is given. What
    /// `pick` leaves out is applied elsewhere. `told` is
    /// [`Creation::told`].
    ///
    /// What goes to an alias goes last, as on Qt: it wins over what is
    /// given to the property itself, and the handlers are told of it.
    #[allow(clippy::too_many_arguments)]
    fn apply_members(
        &self,
        inst: &Rc<Instance>,
        obj: ObjectId,
        m: &Members,
        path: &[ljos_ir::Text],
        scope: ObjectId,
        plan: Option<&MembersPlan>,
        pick: Pick<'_>,
        told: &mut Vec<Target>,
    ) {
        let slot =
            |slots: fn(&MembersPlan) -> &[Slot], k: usize| plan.and_then(|p| slots(p).get(k));
        let mut to_aliases = ToAliases::default();
        let lost = |name: &str, is_handler, at| Member {
            inst,
            owner: scope,
            on: obj,
            attached: (obj != scope)
                .then(|| self.attached_as(inst, scope, |of| core::ptr::eq(of, m)))
                .flatten(),
            names: lost::names(path, name),
            is_handler,
            at,
        };
        let place = |at: SourceSpan| format!("{}:{}:{}: ", inst.url(), at.line, at.column);
        // What was said of the members that are not there.
        let mut said: Vec<String> = Vec::new();
        for (k, a) in m.assignments.iter().enumerate() {
            if !pick.assignment(k) {
                continue;
            }
            let at = slot(|p| &p.assignments, k);
            match self.planned_target(inst, obj, path, &a.name, at) {
                Ok((t, _)) if self.is_alias(&t) => to_aliases.assignments.push((a, t)),
                Ok((t, _)) => self.apply_assignment(inst, a, t, told),
                Err(_) => {
                    if !self.keep_foreign_literal(inst, obj, path, a) {
                        self.lost_member(&lost(&a.name, false, place(a.span)), &mut said);
                    }
                }
            }
        }
        for (k, oa) in m.objects.iter().enumerate() {
            if !pick.object(k) {
                continue;
            }
            let at = slot(|p| &p.objects, k);
            match self.planned_target(inst, obj, path, &oa.name, at) {
                Ok((t, _)) if self.is_alias(&t) => to_aliases.objects.push((oa, t)),
                Ok((t, _)) => self.apply_object_values(inst, oa, &t),
                Err(_) => {
                    let at = self.declared_at(scope).unwrap_or_default();
                    self.lost_member(&lost(&oa.name, false, at), &mut said);
                }
            }
        }
        for (k, h) in m.handlers.iter().enumerate() {
            if !pick.handler(k) {
                continue;
            }
            // `onClicked` of what a PropertyChanges aims at, or
            // `button.onClicked` of another object.
            let own = path.is_empty() && self.signal_index(obj, &h.signal).is_ok();
            if !own && self.keep_foreign_handler(inst, obj, path, h, scope) {
                continue;
            }
            // What is attached is written with its whole path
            // (`vertical.positionChanged` of `ScrollBar`).
            let whole: Vec<ljos_ir::Text>;
            let (path, signal) = match h.signal.rsplit_once('.') {
                Some((through, signal)) if path.is_empty() => {
                    whole = through.split('.').map(ljos_ir::Text::from).collect();
                    (&whole[..], signal)
                }
                _ => (path, h.signal.as_str()),
            };
            if path.is_empty() {
                self.connect_handler(inst, obj, signal, h, scope, Order::OwnMade);
                continue;
            }
            // `form.button.onClicked`: the group is a property that holds an
            // object (an alias of an id, often), and the handler is that
            // object's, written where the group is used. A group itself
            // (`border.onWidthChanged`) has the signal by its dotted name.
            let found = self
                .place_of_path(Some(inst), obj, path)
                .and_then(|(at, group)| {
                    if group.is_empty() {
                        return Some((at, signal.to_owned()));
                    }
                    let signal = format!("{group}.{signal}");
                    self.signal_index(at, &signal).ok()?;
                    Some((at, signal))
                });
            if let Some((at, signal)) = found {
                self.connect_handler(inst, at, &signal, h, scope, Order::OwnMade);
            } else {
                let at = place(inst.file.ir.expr(h.expr).span);
                self.lost_member(&lost(&h.signal, true, at), &mut said);
            }
        }
        for (k, pb) in m.bindings.iter().enumerate() {
            if !pick.binding(k) {
                continue;
            }
            let at = slot(|p| &p.bindings, k);
            let (t, planned) = match self.planned_target(inst, obj, path, &pb.name, at) {
                Ok(t) => t,
                Err(_) => {
                    if !self.keep_foreign_binding(inst, obj, path, pb) {
                        let at = place(inst.file.ir.expr(pb.expr).span);
                        self.lost_member(&lost(&pb.name, false, at), &mut said);
                    }
                    continue;
                }
            };
            // A binding found through the plan is on the object it is
            // written on, by the name written: its place can be read back
            // from the declaration.
            let derived = plan
                .filter(|_| planned)
                .map(|p| (p.obj, p.first + k as u32));
            if self.is_alias(&t) {
                to_aliases.bindings.push((pb, t, derived));
            } else {
                self.install_binding(inst, &t, pb, derived);
            }
        }
        for (a, t) in to_aliases.assignments {
            self.apply_assignment(inst, a, t, told);
        }
        for (oa, t) in &to_aliases.objects {
            self.apply_object_values(inst, oa, t);
        }
        for (pb, t, derived) in &to_aliases.bindings {
            self.install_binding(inst, t, pb, *derived);
        }
    }

    fn is_alias(&self, t: &Target) -> bool {
        let store = self.inner.store.borrow();
        store
            .objects
            .get(t.obj)
            .is_some_and(|h| h.alias(t.prop).is_some())
    }

    fn apply_assignment(
        &self,
        inst: &Rc<Instance>,
        a: &ljos_ir::Assignment,
        t: Target,
        told: &mut Vec<Target>,
    ) {
        if matches!(a.value, Literal::Undefined) {
            // Qt runs `undefined` as a binding, and so reports what
            // refuses it where it is written.
            let r = self.write_internal(t.obj, t.prop, Value::Undefined, WriteKind::Initial);
            if let Err(e) = r {
                let (line, col) = (a.span.line, a.span.column);
                self.warn(format!("{}:{line}:{col}: {e}", inst.url()));
            }
            return;
        }
        self.apply_literal(inst, &t, &a.value, (a.span.line, a.span.column));
        let tells = matches!(a.value, Literal::List(_) | Literal::Object(_))
            && self.is_declared_in_qml(t.obj, t.prop);
        if tells || !told.is_empty() {
            let t = self.unalias(t);
            told.retain(|x| (x.obj, x.prop) != (t.obj, t.prop));
            if tells {
                told.push(t);
            }
        }
    }

    fn apply_object_values(&self, inst: &Rc<Instance>, oa: &ljos_ir::ObjectAssignment, t: &Target) {
        // An alias of a list (`alias control: row.data`) takes one object
        // the way the list does: appended, so the list's hook parents it.
        let (to, tp) = self.redirect(t.obj, t.prop);
        let is_list = oa.is_list
            || self.is_list_property(to, tp)
            || self
                .meta_of(to)
                .and_then(|mm| mm.property(tp).map(|p| p.is_list()))
                .unwrap_or(false);
        for v in &oa.values {
            let value = match v {
                ObjectValue::Object(j) => Some(inst.objects[j.index()]),
                ObjectValue::Component(c) => self
                    .make_component_object(
                        Some(t.obj),
                        Template {
                            file: inst.file.clone(),
                            comp: *c,
                            outer: Some(inst.clone()),
                            context: None,
                        },
                    )
                    .ok(),
            };
            let Some(value) = value else { continue };
            let r = if is_list {
                self.list_append(t.obj, t.prop, value)
            } else {
                self.write_internal(t.obj, t.prop, Value::Object(value), WriteKind::Initial)
            };
            if let Err(e) = r {
                let at = self.declared_at(value).unwrap_or_default();
                if matches!(e, EngineError::FixedList(_)) {
                    self.not_assignable(format!("{at}Cannot assign object to read only list"));
                } else {
                    self.warn(format!("{at}{e}"));
                }
            }
        }
    }

    /// What is attached is written with its whole path (`hotSpot.x` of
    /// `Drag.hotSpot.x: 10`): the members that are fields of a value-type
    /// property of `att`, by the path of that property. The rest are
    /// applied from `m` itself, so a literal stays where the file keeps it
    /// (an enum's number is kept by that place).
    fn value_fields_of(&self, att: ObjectId, m: &Members) -> ValueFields {
        // The path of the value `name` is a field of, and the field.
        let field_of = |name: &str| -> Option<(Vec<ljos_ir::Text>, ljos_ir::Text)> {
            let (through, leaf) = name.rsplit_once('.')?;
            let path: Vec<ljos_ir::Text> = through.split('.').map(ljos_ir::Text::from).collect();
            self.value_target(None, att, &path)?;
            Some((path, leaf.into()))
        };
        fn of(
            fields: &mut Vec<(Vec<ljos_ir::Text>, Members)>,
            path: Vec<ljos_ir::Text>,
        ) -> &mut Members {
            let at = match fields.iter().position(|(p, _)| *p == path) {
                Some(at) => at,
                None => {
                    fields.push((path, Members::default()));
                    fields.len() - 1
                }
            };
            &mut fields[at].1
        }
        let mut fields = ValueFields::default();
        for (k, a) in m.assignments.iter().enumerate() {
            if let Some((path, name)) = field_of(&a.name) {
                of(&mut fields.by_path, path)
                    .assignments
                    .push(ljos_ir::Assignment { name, ..a.clone() });
                fields.assignments.push(k);
            }
        }
        for (k, pb) in m.bindings.iter().enumerate() {
            if let Some((path, name)) = field_of(&pb.name) {
                of(&mut fields.by_path, path)
                    .bindings
                    .push(PropertyBinding { name, ..pb.clone() });
                fields.bindings.push(k);
            }
        }
        fields
    }

    /// The value-type property `path` leads to from `obj` (`font`, or
    /// `textureSize` of `layer.textureSize`), and its type.
    fn value_target(
        &self,
        from: Option<&Instance>,
        obj: ObjectId,
        path: &[ljos_ir::Text],
    ) -> Option<(Target, TypeTag)> {
        let (name, through) = path.split_last()?;
        let t = self.unalias(self.member_target(from, obj, through, name).ok()?);
        let ty = self.meta_of(t.obj).and_then(|mm| {
            mm.property(t.prop)
                .filter(|p| !p.flags.contains(PropertyFlags::GROUP))
                .map(|p| p.ty.clone())
        })?;
        matches!(
            ty,
            TypeTag::Font
                | TypeTag::Color
                | TypeTag::Point
                | TypeTag::Size
                | TypeTag::Rect
                | TypeTag::Vector2d
                | TypeTag::Vector3d
                | TypeTag::Vector4d
                | TypeTag::Quaternion
                | TypeTag::Custom(_)
        )
        .then_some((t, ty))
    }

    /// The object the group `id` of a keeper written in `inst` is, when it
    /// is an id: one of the component, or the nearest one around where it
    /// is made.
    pub(crate) fn keeper_id(&self, inst: &Instance, id: &str) -> Option<ObjectId> {
        let ir = &inst.file.ir;
        let own = ir
            .component(inst.comp)
            .objects
            .iter()
            .position(|o| o.id.as_deref() == Some(id));
        if let Some(i) = own {
            return inst.objects.get(i).copied();
        }
        if ir.dialect == ljos_ir::Dialect::Ljos {
            // What a `.ljos` file may name is in the file.
            return match self.untrack(|| self.context_id(inst.context, inst.url(), id)) {
                Some(Value::Object(o)) => Some(o),
                _ => None,
            };
        }
        // Qt 6.11: an id of the file that uses this one is in sight too.
        self.resolve_id(inst.context, id)
    }

    /// Hands a member `obj`'s type does not have to the type's keeper
    /// (foreign.rs). False when the type keeps none.
    fn keep_foreign(
        &self,
        inst: &Rc<Instance>,
        obj: ObjectId,
        (path, name): (&[ljos_ir::Text], &str),
        span: SourceSpan,
        value: ForeignValue,
        attached: Option<MetaRef>,
    ) -> bool {
        let Some(keep) = self.foreign_keeper(obj) else {
            return false;
        };
        // `box.width`: `box` may be an id in sight or a group of whatever
        // the keeper aims at.
        let named = path.first().and_then(|id| self.keeper_id(inst, id));
        let (object, id, rest) = match named {
            Some(object) => (Some(object), path.first().cloned(), &path[1..]),
            None => (None, None, path),
        };
        let name = if rest.is_empty() {
            name.to_owned()
        } else {
            format!("{}.{name}", rest.join("."))
        };
        let at = format!("{}:{}:{}", inst.url(), span.line, span.column);
        let member = ForeignMember {
            object,
            id,
            name,
            attached,
            value,
            at,
        };
        keep(self, obj, member);
        true
    }

    fn keep_foreign_literal(
        &self,
        inst: &Rc<Instance>,
        obj: ObjectId,
        path: &[ljos_ir::Text],
        a: &ljos_ir::Assignment,
    ) -> bool {
        self.keep_foreign_literal_of(inst, obj, path, a, None)
    }

    fn keep_foreign_literal_of(
        &self,
        inst: &Rc<Instance>,
        obj: ObjectId,
        path: &[ljos_ir::Text],
        a: &ljos_ir::Assignment,
        attached: Option<MetaRef>,
    ) -> bool {
        // Asked first: a literal is not made for a type that keeps none.
        if self.foreign_keeper(obj).is_none() {
            return false;
        }
        let value = match &a.value {
            Literal::Translatable(tr) if tr.kind != TranslationKind::NoOp => {
                // A binding, so that it runs again when the language changes.
                let tr = tr.clone();
                ForeignValue::Binding(Rc::new(move |e, _| {
                    Some(Value::String(Atom::new(&e.translate_literal(&tr))))
                }))
            }
            lit => ForeignValue::Value(self.literal_value(inst, lit)),
        };
        self.keep_foreign(inst, obj, (path, &a.name), a.span, value, attached)
    }

    fn keep_foreign_binding(
        &self,
        inst: &Rc<Instance>,
        obj: ObjectId,
        path: &[ljos_ir::Text],
        pb: &PropertyBinding,
    ) -> bool {
        self.keep_foreign_binding_of(inst, obj, path, pb, None)
    }

    fn keep_foreign_binding_of(
        &self,
        inst: &Rc<Instance>,
        obj: ObjectId,
        path: &[ljos_ir::Text],
        pb: &PropertyBinding,
        attached: Option<MetaRef>,
    ) -> bool {
        if self.foreign_keeper(obj).is_none() {
            return false;
        }
        let expr = pb.expr;
        let span = name_place(pb, inst.file.ir.expr(expr).span);
        let code = self.reload_code(inst, expr);
        let value = ForeignValue::Binding(Rc::new(move |e, hint| {
            // A `var` holds the array the expression gives, not a copy.
            let kept = matches!(hint, TypeTag::Var);
            let (i, expr) = code.get();
            e.eval_expr_as(&i, expr, hint, &[], false, kept)
        }));
        self.keep_foreign(inst, obj, (path, &pb.name), span, value, attached)
    }

    fn keep_foreign_handler(
        &self,
        inst: &Rc<Instance>,
        obj: ObjectId,
        path: &[ljos_ir::Text],
        h: &ljos_ir::Handler,
        scope: ObjectId,
    ) -> bool {
        if self.foreign_keeper(obj).is_none() {
            return false;
        }
        let span = handler_place(&inst.file.ir, h.expr);
        let value = ForeignValue::Handler(self.make_handler(inst, obj, &h.signal, h, scope));
        self.keep_foreign(inst, obj, (path, &h.signal), span, value, None)
    }

    fn no_property(
        &self,
        inst: &Instance,
        line: u32,
        col: u32,
        path: &[ljos_ir::Text],
        name: &str,
    ) {
        let full = if path.is_empty() {
            name.to_owned()
        } else {
            format!("{}.{name}", path.join("."))
        };
        self.not_assignable(format!(
            "{}:{line}:{col}: Cannot assign to non-existent property \"{full}\"",
            inst.url()
        ));
    }

    /// [`Engine::member_target`] through `slot`: a member of `obj` itself
    /// is found by index once the slot is linked. Says whether it was.
    fn planned_target(
        &self,
        inst: &Instance,
        obj: ObjectId,
        path: &[ljos_ir::Text],
        name: &str,
        slot: Option<&Slot>,
    ) -> Result<(Target, bool), EngineError> {
        let linked = slot.and_then(|slot| {
            self.linked(obj, slot, |m| {
                if path.is_empty() {
                    m.property_seen(inst.level(obj, m), name)
                } else {
                    m.property_index(&dotted(path, name))
                }
            })
        });
        match linked {
            Some(prop) => Ok((Target { obj, prop }, true)),
            None => self
                .member_target(Some(inst), obj, path, name)
                .map(|t| (t, false)),
        }
    }

    /// The property `path.name` of `obj`: a dotted group leaf
    /// (`border.width`), or a property of the object a path leads to, as
    /// the code of `from` finds it on `obj`.
    fn member_target(
        &self,
        from: Option<&Instance>,
        obj: ObjectId,
        path: &[ljos_ir::Text],
        name: &str,
    ) -> Result<Target, EngineError> {
        if path.is_empty() {
            return match self.property_from(from, obj, name) {
                Ok(prop) => Ok(Target { obj, prop }),
                // What is attached is written with its whole path, which
                // may lead through an object: `ScrollBar.vertical.policy`.
                Err(e) => match name.rsplit_once('.') {
                    Some((through, leaf)) => {
                        let through: Vec<ljos_ir::Text> =
                            through.split('.').map(ljos_ir::Text::from).collect();
                        self.member_target(from, obj, &through, leaf)
                    }
                    None => Err(e),
                },
            };
        }
        // A group leaf is a property of that dotted name (`anchors.fill`).
        let dotted = dotted(path, name);
        if let Some(prop) = self.find_property(obj, &dotted) {
            return Ok(Target { obj, prop });
        }
        let unknown = |cur: ObjectId| EngineError::UnknownProperty {
            ty: self
                .meta_of(cur)
                .map(|m| m.name.to_string())
                .unwrap_or_default(),
            name: dotted.clone(),
        };
        // `frame.color` where `frame` is an alias of `box.border`: the
        // member is the group's, on the object the alias leads to.
        if let Some((target, held, group)) = self.aliased_property(from, obj, &path[0]) {
            let mut through = vec![ljos_ir::Text::from(&*group)];
            // By its name another property may be found there than the one
            // the alias leads to, so an object is gone through by what that
            // one holds, and where it holds none there is nothing to give a
            // value to.
            if self.has_shadowed(target)
                && !self
                    .property_flags(target, held)
                    .contains(PropertyFlags::GROUP)
            {
                self.make_when_reached(target, &through);
                let held = (self.untrack(|| self.read(target, held)).as_object())
                    .ok_or_else(|| unknown(target))?;
                return self.member_target(from, held, &path[1..], name);
            }
            through.extend_from_slice(&path[1..]);
            return self.member_target(from, target, &through, name);
        }
        self.make_when_reached(obj, path);
        let mut cur = obj;
        // The segments read so far that name no object yet: a group of
        // `cur`'s own, whose members are written dotted (`up.indicator` of
        // a `SpinBox`, where `up` is a group and `indicator` an object).
        let mut group = String::new();
        for (i, seg) in path.iter().enumerate() {
            if !group.is_empty() {
                group.push('.');
            }
            group.push_str(seg);
            let found = self.property_from(from, cur, &group).ok();
            let is_group =
                found.is_some_and(|p| self.property_flags(cur, p).contains(PropertyFlags::GROUP));
            if is_group {
                continue;
            }
            cur = found
                .map_or(Value::Undefined, |p| self.untrack(|| self.read(cur, p)))
                .as_object()
                .ok_or_else(|| unknown(cur))?;
            group.clear();
            self.make_when_reached(cur, &path[i + 1..]);
        }
        let prop = if group.is_empty() {
            self.property_from(from, cur, name)?
        } else {
            self.find_property(cur, &format!("{group}.{name}"))
                .ok_or_else(|| unknown(cur))?
        };
        Ok(Target { obj: cur, prop })
    }

    /// Where the alias `name` of `obj` leads when it names a whole property
    /// (`box.border`, `label.font`): that object, the property and its name.
    /// None for anything else, an alias of an object or of one member.
    fn aliased_property(
        &self,
        from: Option<&Instance>,
        obj: ObjectId,
        name: &str,
    ) -> Option<(ObjectId, PropIndex, Atom)> {
        let prop = self.property_from(from, obj, name).ok()?;
        let t = self.unalias(Target { obj, prop });
        if (t.obj, t.prop) == (obj, prop) {
            return None;
        }
        let name = self.meta_of(t.obj)?.property(t.prop)?.name.clone();
        Some((t.obj, t.prop, name))
    }

    /// The property a whole-property alias (`frame: box.border`) leads to,
    /// through any aliases before it; `t` itself for any other property,
    /// an alias of an alias of one member too.
    fn unalias(&self, t: Target) -> Target {
        let mut at = (t.obj, t.prop);
        // Bounded as `redirect` is.
        for _ in 0..32 {
            match self.alias_target(at.0, at.1) {
                Some(AliasTarget {
                    object,
                    prop: Some(prop),
                    member: None,
                }) => at = (object, prop),
                Some(AliasTarget {
                    member: Some(_), ..
                }) => return t,
                _ => break,
            }
        }
        let (obj, prop) = at;
        Target { obj, prop }
    }

    /// The object `path` leads to from `obj` through properties that hold
    /// objects, and through groups to a member of theirs that holds one
    /// (`up.indicator`). None where the path ends in a group of the
    /// object's own (`border`), or a step holds no object.
    fn object_at_path(
        &self,
        from: Option<&Instance>,
        obj: ObjectId,
        path: &[ljos_ir::Text],
    ) -> Option<ObjectId> {
        let (at, group) = self.place_of_path(from, obj, path)?;
        group.is_empty().then_some(at)
    }

    /// The object `path` leads to from `obj`, and the group of it the path
    /// ends in, by its dotted name: `box.border` is the `border` of what
    /// `box` holds, and so is `frame`, an alias of it. The name is empty
    /// where the path ends in the object. None where a step holds none.
    fn place_of_path(
        &self,
        from: Option<&Instance>,
        obj: ObjectId,
        path: &[ljos_ir::Text],
    ) -> Option<(ObjectId, String)> {
        self.make_when_reached(obj, path);
        let is_group = |obj, p| self.property_flags(obj, p).contains(PropertyFlags::GROUP);
        let mut cur = obj;
        let mut name = String::new();
        for (i, seg) in path.iter().enumerate() {
            if !name.is_empty() {
                name.push('.');
            }
            name.push_str(seg);
            let p = self.property_from(from, cur, &name).ok()?;
            if is_group(cur, p) {
                continue;
            }
            if let Some((target, held, aliased)) = self.aliased_property(from, cur, &name)
                && is_group(target, held)
            {
                (cur, name) = (target, aliased.to_string());
                continue;
            }
            let held = self.untrack(|| self.read(cur, p)).as_object()?;
            if !self.is_alive(held) {
                return None;
            }
            cur = held;
            name.clear();
            self.make_when_reached(cur, &path[i + 1..]);
        }
        Some((cur, name))
    }

    fn apply_literal(&self, inst: &Rc<Instance>, t: &Target, lit: &Literal, at: (u32, u32)) {
        if let Literal::Translatable(tr) = lit
            && tr.kind != TranslationKind::NoOp
        {
            // A binding, so that it runs again when the language changes.
            let tr = tr.clone();
            let r = self.bind_fallible(t.obj, t.prop, move |e| {
                Some(Value::String(Atom::new(&e.translate_literal(&tr))))
            });
            if let Err(e) = r {
                self.warn(e.to_string());
            }
            return;
        }
        let object = matches!(lit, Literal::Object(_));
        let v = match self.declared_type(t).filter(|_| object) {
            // An object written in the file holds no number to a real.
            Some(TypeTag::Real) => Value::Real(f64::NAN),
            Some(ty) => self.typed(self.literal_value(inst, lit), &ty),
            None => self.literal_value(inst, lit),
        };
        let v = self.resolved_on_assignment(inst, t, v);
        if let Err(e) = self.write_internal(t.obj, t.prop, v, WriteKind::Initial) {
            if object {
                // Qt runs an object as a binding, and says so where it is.
                let (line, col) = at;
                self.warn(format!("{}:{line}:{col}: {e}", inst.url()));
                return;
            }
            let at = self.declared_at(t.obj).unwrap_or_default();
            self.warn(format!("{at}{e}"));
        }
    }

    /// `v`, written in `inst`'s file to `t`, with a relative address made
    /// whole against that file when the engine resolves urls on assignment
    /// and what `t` stands for, through its aliases, holds urls. The file
    /// that writes the address is the one it was written beside; the file
    /// of an alias's target, whose `Image` would resolve it otherwise, is
    /// not.
    fn resolved_on_assignment(&self, inst: &Rc<Instance>, t: &Target, v: Value) -> Value {
        if !self.inner.resolve_urls_on_assignment.get() {
            return v;
        }
        let (obj, prop) = self.redirect(t.obj, t.prop);
        let ty = self.declared_type(&Target { obj, prop });
        let join = |s: &Atom| match s.as_str() {
            "" => Value::String(s.clone()),
            rel => Value::String(Atom::new(&self.join_from(inst.url(), rel))),
        };
        match (ty, v) {
            (Some(TypeTag::Url), Value::String(s)) => join(&s),
            (Some(TypeTag::List(Some(elem))), Value::List(items)) if elem.as_str() == "url" => {
                Value::list(
                    items
                        .iter()
                        .map(|item| match item {
                            Value::String(s) => join(s),
                            other => other.clone(),
                        })
                        .collect(),
                )
            }
            (_, v) => v,
        }
    }

    fn declared_type(&self, t: &Target) -> Option<TypeTag> {
        let store = self.inner.store.borrow();
        let info = store.objects.get(t.obj)?.meta.property(t.prop)?;
        Some(info.ty.clone())
    }

    fn literal_value(&self, inst: &Rc<Instance>, lit: &Literal) -> Value {
        match lit {
            Literal::Undefined => Value::Undefined,
            Literal::Null => Value::Null,
            Literal::Bool(b) => Value::Bool(*b),
            Literal::Number(n) => crate::types::number_value(*n),
            Literal::String(s) => Value::String(Atom::new(s)),
            Literal::Color(s) => {
                Color::parse(s).map_or_else(|| Value::String(Atom::new(s)), Value::Color)
            }
            Literal::Enum(e) => {
                // A native type's keys do not change while the file is
                // loaded; a component's may, with a reload of its file.
                let native = matches!(e.ty, TypeRef::Native { .. });
                let at = core::ptr::from_ref(e) as usize;
                // The place alone is not enough: a literal that is not in
                // the file's IR (a copy, or another file's) may be where a
                // kept one was, so the kept number is the one for this
                // type and key.
                let kept = || {
                    let kept = inst.file.enum_numbers.borrow();
                    let (ty, key, n) = kept.get(&at)?;
                    (*ty == e.ty && *key == e.key).then_some(*n)
                };
                let v = e.value.or_else(|| native.then(kept).flatten()).or_else(|| {
                    let meta = self.type_for_script(self.type_meta(&inst.file, &e.ty));
                    // `Qt` is a namespace, not a registered type.
                    let of_qt = matches!(&e.ty, TypeRef::Native { name, .. } if name == "Qt");
                    let named = |key: &str| {
                        meta.as_ref()
                            .and_then(|m| m.enum_key(key))
                            .or_else(|| of_qt.then(|| crate::js::qt_enum_key(key)).flatten())
                    };
                    // A string written for a flags property names several
                    // keys: "LeftButton|RightButton".
                    let found = e
                        .key
                        .split('|')
                        .map(named)
                        .try_fold(0, |all, one| Some(all | one?));
                    if let (true, Some(n)) = (native, found) {
                        let kept = (e.ty.clone(), e.key.clone(), n);
                        inst.file.enum_numbers.borrow_mut().insert(at, kept);
                    }
                    found
                });
                Value::Int(v.and_then(|v| i32::try_from(v).ok()).unwrap_or(0))
            }
            Literal::Translatable(t) => Value::String(Atom::new(&t.source)),
            Literal::List(items) => {
                Value::list(items.iter().map(|i| self.literal_value(inst, i)).collect())
            }
            #[cfg(feature = "js")]
            Literal::Object(_) => self
                .run_js("object literal", |s| {
                    let v = literal_js(lit);
                    Ok(self.js_to_value(s, v, &TypeTag::Var))
                })
                .unwrap_or(Value::Undefined),
            // The record a script would have made of it, field by field.
            #[cfg(not(feature = "js"))]
            Literal::Object(fields) => Value::map(
                fields
                    .iter()
                    .map(|(k, v)| (Atom::new(k), self.literal_value(inst, v))),
            ),
        }
    }

    /// The handler `h` written in `obj` makes, dying with `scope`.
    fn make_handler(
        &self,
        inst: &Rc<Instance>,
        obj: ObjectId,
        signal: &str,
        h: &ljos_ir::Handler,
        scope: ObjectId,
    ) -> crate::Handler {
        let expr = h.expr;
        // The first of the signal's parameters the handler uses without
        // declaring them, which Qt has deprecated.
        let injected = inst
            .file
            .ir
            .expr(expr)
            .refs
            .iter()
            .find(|r| matches!(r.resolved, ljos_ir::Resolved::Local))
            .map(|r| Atom::new(&r.name));
        let code = self.reload_code(inst, expr);
        let signal_name = Atom::new(signal);
        Rc::new(move |e: &Engine, args: &[Value]| {
            // Dev reload: the tree being replaced, or the one being
            // made, is not to act on what the other does.
            if e.reload_muted(scope) {
                return;
            }
            let (i, expr) = code.get();
            if let Some(name) = &injected {
                e.warn_injected(&i, expr, name);
            }
            let at = || {
                let at = handler_place(&i.file.ir, expr);
                Some(format!("{}:{}:{}", i.url(), at.line, at.column))
            };
            let _profiled = e.profile_handler(scope, obj, expr.0, &signal_name, at);
            let _journaled = e.journal_handler(scope, &signal_name, at);
            let _phase = e.turn_handler(&signal_name, obj, at);
            e.call_expr(&i, expr, args);
        })
    }

    fn connect_handler(
        &self,
        inst: &Rc<Instance>,
        obj: ObjectId,
        signal: &str,
        h: &ljos_ir::Handler,
        scope: ObjectId,
        order: Order,
    ) {
        let handler = self.make_handler(inst, obj, signal, h, scope);
        let expr = h.expr;
        // Every handler of a `Connections` is for its target, also one
        // named like a change of its own (`onTargetChanged`), as in Qt.
        let connections = self.is::<Connections>(obj);
        if connections {
            if let Err(e) = self.connections_add(obj, signal, handler) {
                self.warn(e.to_string());
            }
            return;
        }
        match self.handled_signal(inst, obj, signal) {
            Ok(s) => {
                if let Err(e) = self.connect_ordered(obj, s, Some(scope), handler, order) {
                    self.warn(e.to_string());
                }
            }
            Err(_) => {
                let of = |m: &Members| m.handlers.iter().any(|h| h.expr == expr);
                let at = inst.file.ir.expr(expr).span;
                let lost = Member {
                    inst,
                    owner: scope,
                    on: obj,
                    attached: (obj != scope)
                        .then(|| self.attached_as(inst, scope, of))
                        .flatten(),
                    names: lost::names(&[], signal),
                    is_handler: true,
                    at: format!("{}:{}:{}: ", inst.url(), at.line, at.column),
                };
                self.lost_member(&lost, &mut Vec::new());
            }
        }
    }

    /// Once for each handler of a file, the first time it runs: it uses
    /// the signal's parameter `name` without declaring it.
    fn warn_injected(&self, inst: &Instance, expr: ExprId, name: &str) {
        if !inst.file.injected_warned.borrow_mut().insert(expr.0) {
            return;
        }
        let at = handler_place(&inst.file.ir, expr);
        self.log(
            crate::LogLevel::Warning,
            "qt.qml.context",
            format!(
                "{}:{}:{} Parameter \"{name}\" is not declared. Injection of parameters into \
                 signal handlers is deprecated. Use JavaScript functions with formal parameters \
                 instead.",
                inst.url(),
                at.line,
                at.column
            ),
        );
    }

    /// `icon: control.icon`: a group is not a value here, so a whole group
    /// written from another object's group of the same kind is its members,
    /// each bound to the member of the source that was given a value (what
    /// was not stays the target's own, and a control that follows another's
    /// leaves reads those from it). False when `expr` is not such a path.
    fn copy_group(&self, inst: &Rc<Instance>, t: &Target, expr: ExprId) -> bool {
        let b = inst.file.ir.expr(expr);
        let Some(t0) = inst.file.tier0.get(b.js_fn) else {
            return false;
        };
        let Some((last, walk)) = t0.path.split_last() else {
            return false;
        };
        let Some(param) = b.params.get(t0.param) else {
            return false;
        };
        let Some(mut cur) = self.arg_value(inst, &param.arg) else {
            return false;
        };
        if self.is_whole_group(t.obj, t.prop) {
            return self.follow_group(inst, param, t, cur, &t0.path);
        }
        // A bare name is the property of the file it is written in.
        let mut from: &Instance = inst.reader(param);
        for name in walk {
            let Value::Object(o) = cur else { return false };
            let Ok(p) = self.property_from(Some(from), o, name) else {
                return false;
            };
            cur = self.untrack(|| self.read(o, p));
            from = inst;
        }
        let Value::Object(src) = cur else {
            return false;
        };
        if !self.is_alive(src) || self.property_from(Some(from), src, last).is_err() {
            return false;
        }
        let Some(name) = self
            .meta_of(t.obj)
            .and_then(|m| m.property(t.prop).map(|p| p.name.to_string()))
        else {
            return false;
        };
        let Some(leaves) = self.meta_of(t.obj).map(|m| {
            m.properties
                .iter()
                .filter_map(|p| p.name.strip_prefix(&format!("{name}.")).map(str::to_string))
                .collect::<Vec<_>>()
        }) else {
            return false;
        };
        for leaf in leaves {
            let (Ok(to), Ok(from)) = (
                self.property_index(t.obj, &format!("{name}.{leaf}")),
                self.property_from(Some(from), src, &format!("{last}.{leaf}")),
            ) else {
                continue;
            };
            let given = self.untrack(|| self.provenance(src, from));
            if matches!(
                given,
                Some(Provenance::Default | Provenance::Animated | Provenance::Host) | None
            ) {
                continue;
            }
            let r = self.bind_fallible(t.obj, to, move |e| Some(e.read(src, from)));
            if let Err(e) = r {
                self.warn(e.to_string());
            }
        }
        true
    }

    /// `palette: a.palette`, `palette.active: a.palette.active`: a group
    /// given whole follows the source's (`whole_group.rs`). `path` is read
    /// from `cur` until what is left of it names a group there.
    fn follow_group(
        &self,
        inst: &Instance,
        param: &Param,
        t: &Target,
        mut cur: Value,
        path: &[impl AsRef<str>],
    ) -> bool {
        let mut from = inst.reader(param);
        for (i, name) in path.iter().enumerate() {
            let Value::Object(o) = cur else { return false };
            let rest = path[i..]
                .iter()
                .map(AsRef::as_ref)
                .collect::<Vec<_>>()
                .join(".");
            if self.group_at_name(from, o, &rest) {
                if let Err(e) =
                    self.assign_group(Some(from), t.obj, t.prop, o, &format!("{rest}."), true)
                {
                    self.warn(e.to_string());
                }
                return true;
            }
            let Ok(p) = self.property_from(Some(from), o, name.as_ref()) else {
                return false;
            };
            cur = self.untrack(|| self.read(o, p));
            from = inst;
        }
        false
    }

    /// Whether `obj` has a group named `name`.
    fn group_at_name(&self, from: &Instance, obj: ObjectId, name: &str) -> bool {
        self.property_from(Some(from), obj, name)
            .is_ok_and(|p| self.group_at(obj, p).is_some())
    }

    /// `derived`: the declaration object and binding ordinal `pb` is, when
    /// its place can be read back from there (see [`crate::object::Made`]).
    fn install_binding(
        &self,
        inst: &Rc<Instance>,
        t: &Target,
        pb: &PropertyBinding,
        derived: Option<(u32, u32)>,
    ) {
        let expr = pb.expr;
        let b = inst.file.ir.expr(expr);
        let hint = self
            .meta_of(t.obj)
            .and_then(|m| m.property(t.prop).map(|p| p.ty.clone()))
            .unwrap_or(TypeTag::Var);
        if matches!(hint, TypeTag::Group(_)) && self.copy_group(inst, t, expr) {
            return;
        }
        let code = self.reload_code(inst, expr);
        if self.is_script_property(t.obj, t.prop) {
            // A statement to run when asked, not a value to keep current.
            self.set_script(
                t.obj,
                t.prop,
                Rc::new(move |e| {
                    let (i, expr) = code.get();
                    e.call_expr(&i, expr, &[]);
                }),
            );
            return;
        }
        // A `var` holds the array the expression gives, not a copy of it.
        let kept = matches!(hint, TypeTag::Var);
        let (obj, prop) = (t.obj, t.prop);
        let kept_by = self.list_kept(obj, prop);
        if kept_by == Some(ListKept::Fixed) {
            self.warn(format!(
                "{}:{}:{}: {}",
                inst.url(),
                b.span.line,
                b.span.column,
                EngineError::ReadOnly(pb.name.to_string())
            ));
            return;
        }
        if kept_by == Some(ListKept::Hooked) {
            // What such a list holds is what its hook made of each entry
            // (`data: root.things` makes each item a child), not the
            // value given: each run gives the list again, entry by entry,
            // as assigning to a list property does in Qt.
            let given = move |e: &Engine| {
                let (i, expr) = code.get();
                e.run_binding(obj, prop, || {
                    e.eval_expr_as(&i, expr, &hint, &[], false, kept)
                })
            };
            let r = self.bind_list(obj, prop, Box::new(given));
            if let Err(e) = r {
                self.warn(format!(
                    "{}:{}:{}: {e}",
                    inst.url(),
                    b.span.line,
                    b.span.column
                ));
            }
            return;
        }
        let r = self.bind_fallible(t.obj, t.prop, move |e| {
            let (i, expr) = code.get();
            e.run_binding(obj, prop, || {
                e.eval_expr_as(&i, expr, &hint, &[], false, kept)
            })
        });
        match r {
            Ok(()) => {
                let (obj, prop) = self.redirect(t.obj, t.prop);
                let derived = derived.filter(|_| (obj, prop) == (t.obj, t.prop));
                if !derived.is_some_and(|(o, k)| self.note_bound(obj, prop, inst, o, k)) {
                    self.set_binding_loc(obj, prop, inst, name_place(pb, b.span), None);
                } else {
                    self.hold_installed(obj, prop, inst, name_place(pb, b.span));
                }
            }
            Err(e) => self.warn(format!(
                "{}:{}:{}: {e}",
                inst.url(),
                b.span.line,
                b.span.column
            )),
        }
    }

    // ---------------------------------------------------------- evaluation

    /// Runs a handler or function; its value, or `undefined` on error.
    pub(crate) fn call_expr(&self, inst: &Instance, expr: ExprId, args: &[Value]) -> Value {
        self.eval_expr(inst, expr, &TypeTag::Var, args)
            .unwrap_or(Value::Undefined)
    }

    /// Runs a function declared in QML. Called from JS, what it throws is
    /// the caller's to catch: the exception stays pending in the JS
    /// context and `faults.thrown` says so (see `EngineHost::call`).
    pub(crate) fn call_function(&self, inst: &Instance, expr: ExprId, args: &[Value]) -> Value {
        let propagate = self.inner.faults.propagate.take();
        // The caller gets the array the function returns, not a copy.
        self.eval_expr_as(inst, expr, &TypeTag::Var, args, propagate, true)
            .unwrap_or(Value::Undefined)
    }

    /// Runs `expr`: in Rust when it is a property path, else its JS
    /// function. `None` when it threw (the warning is logged).
    fn eval_expr(
        &self,
        inst: &Instance,
        expr: ExprId,
        hint: &TypeTag,
        args: &[Value],
    ) -> Option<Value> {
        self.eval_expr_as(inst, expr, hint, args, false, false)
    }

    /// `kept`: an array the expression gives stays the script's own array
    /// (script_arrays.rs); otherwise the result is a list of its entries.
    pub(super) fn eval_expr_as(
        &self,
        inst: &Instance,
        expr: ExprId,
        hint: &TypeTag,
        args: &[Value],
        propagate: bool,
        kept: bool,
    ) -> Option<Value> {
        let file = &inst.file;
        let b = file.ir.expr(expr);
        // A fault in it is one of the object it belongs to (fault.rs).
        let _origin = self.origin(inst.resolve(b.scope));
        // And what its script makes is its plugin's, if it is in one.
        #[cfg(feature = "js")]
        let _owner = self.charge_script_to(file);
        let plans = file.plans();
        let planned = plans.args(&file.ir, expr.index());
        if args.is_empty()
            && let Some(t0) = file.tier0.get(b.js_fn)
            && let Some(v) =
                self.tier0_eval(inst, b, t0, planned, kept && matches!(hint, TypeTag::Var))
        {
            return v.map(|v| self.typed(v, hint));
        }
        if let Some(v) = self.aot_eval(inst, expr, hint, args, propagate, kept) {
            return v.map(|v| self.typed(v, hint));
        }
        if let Some(v) = self.tier1_eval(inst, expr, hint, args, kept) {
            return v.map(|v| self.typed(v, hint));
        }
        self.script_eval(inst, expr, planned, hint, args, propagate, kept)
    }

    /// What none of the compiled tiers ran, run as the script it was
    /// written as.
    #[cfg(feature = "js")]
    #[allow(clippy::too_many_arguments)]
    fn script_eval(
        &self,
        inst: &Instance,
        expr: ExprId,
        planned: &[ArgPlan],
        hint: &TypeTag,
        args: &[Value],
        propagate: bool,
        kept: bool,
    ) -> Option<Value> {
        let file = &inst.file;
        let b = file.ir.expr(expr);
        let f = match file.function(self, b.js_fn) {
            Ok(f) => f,
            Err(e) => {
                // Named where it is written, as a build without the JS
                // engine names it: with the engine kept off, a stop of
                // compiled code lands here and must not pass unseen.
                self.warn(format!(
                    "{}:{}:{}: {}: {e}",
                    file.url,
                    b.span.line,
                    b.span.column,
                    kind_label(b.kind)
                ));
                return None;
            }
        };
        let this = inst
            .resolve(b.scope)
            .map_or(JsValue::Undefined, |o| self.to_js(&Value::Object(o)));
        let _calling = self.calling(inst);
        // A handler's dispatch includes every binding its writes wake, so
        // it is told apart from a binding, and both are named by their line.
        let label = kind_label(b.kind);
        let what = || {
            let at = format!("{}:{}:{}", file.url, b.span.line, b.span.column);
            match b.kind {
                ljos_ir::BindingKind::Handler => match handler_called(&file.ir, expr) {
                    Some(name) => format!("{at} ({name})"),
                    None => at,
                },
                _ => at,
            }
        };
        // Only here does a binding or handler run its own script: the
        // tiers above are compiled code (profile.rs).
        let _script = self.profile_script();
        self.run_js_naming(label, what, |s| {
            let mut a: Vec<JsValue> = Vec::with_capacity(b.params.len() + args.len());
            for (k, p) in b.params.iter().enumerate() {
                a.push(match p.found_on() {
                    Some(at) => self.named_js(s, inst, at),
                    None => self.arg_js_at(s, inst, &p.arg, planned.get(k)),
                });
            }
            a.extend(args.iter().map(|v| self.arg_to_js(v)));
            let out = match s.call_with_this(f, &this, &a) {
                Ok(out) => out,
                Err(ljos_js::rquickjs::Error::Exception) => {
                    if let Some(js) = file.ir.js.functions.get(b.js_fn.index()) {
                        // A parameter a local of the method shadows is no
                        // name of it: the empty name matches nothing.
                        let local = |n: &str| {
                            b.refs.iter().any(|r| {
                                r.name == n && matches!(r.resolved, ljos_ir::Resolved::Local)
                            })
                        };
                        let names: Vec<&str> = b
                            .params
                            .iter()
                            .map(|p| if local(&p.name) { "" } else { p.name.as_str() })
                            .collect();
                        let takes: Vec<&str> = b.args.iter().map(String::as_str).collect();
                        s.retell_failed_call(&file.url, &js.export, &names, &takes, &a);
                    }
                    if !propagate {
                        return Err(ljos_js::rquickjs::Error::Exception);
                    }
                    self.inner.faults.thrown.set(true);
                    self.note_thrown_through(self.running_origin());
                    return Ok(None);
                }
                Err(e) => return Err(e),
            };
            Ok(Some(if kept {
                self.js_to_value_kept(s, out, hint)
            } else {
                self.js_to_value(s, out, hint)
            }))
        })
        .flatten()
    }

    /// With no JS engine nothing runs what the compiled tiers did not: a
    /// file the compiler left any script in is refused when it loads
    /// (`Engine::refuse_scripts`), so this is compiled code that gave up
    /// on a value it does not take while running. Said with its place
    /// and the reason, never passed over in silence.
    #[cfg(not(feature = "js"))]
    #[allow(clippy::too_many_arguments)]
    fn script_eval(
        &self,
        inst: &Instance,
        expr: ExprId,
        _planned: &[ArgPlan],
        _hint: &TypeTag,
        _args: &[Value],
        _propagate: bool,
        _kept: bool,
    ) -> Option<Value> {
        let file = &inst.file;
        let b = file.ir.expr(expr);
        self.warn(format!(
            "{}:{}:{}: {} {}",
            file.url,
            b.span.line,
            b.span.column,
            kind_label(b.kind),
            crate::js::NEEDS_JS
        ));
        None
    }

    /// A property path read in Rust. `None`: not expressible here, use JS.
    /// `Some(None)`: it failed as JS would (logged). `keeps`: it is a `var`
    /// that is given the value (lists_read.rs).
    fn tier0_eval(
        &self,
        inst: &Instance,
        b: &Binding,
        t0: &crate::loader::Tier0,
        planned: &[ArgPlan],
        keeps: bool,
    ) -> Option<Option<Value>> {
        let param = b.params.get(t0.param)?;
        let plan = planned.get(t0.param);
        // The name of a type kept by itself keeps the type's keys, which the
        // object it attached has not: JavaScript's wrapper has both.
        #[cfg(feature = "js")]
        if t0.path.is_empty()
            && let Arg::Attached { ty, .. } = &param.arg
            && self
                .attacher(inst, ty, plan)
                .is_some_and(|meta| named::adds_keys(&meta))
        {
            return None;
        }
        let mut cur = self.arg_value_at(inst, &param.arg, plan)?;
        // The instance whose file the next name is written in.
        let mut reader = inst.reader(param);
        // The property `cur` was read from.
        let mut from = None;
        let mut i = 0;
        let path = &t0.path;
        while i < path.len() {
            let name = &path[i];
            let o = match &cur {
                Value::Object(o) if self.is_alive(*o) => *o,
                Value::Null | Value::Undefined | Value::Object(_) => {
                    let what = if matches!(cur, Value::Undefined) {
                        "undefined"
                    } else {
                        "null"
                    };
                    // What JavaScript would have thrown, to the place its
                    // exceptions go: a boundary that asks for exceptions
                    // is told of this one as well (fault.rs).
                    let message = format!("TypeError: Cannot read property '{name}' of {what}");
                    #[cfg(feature = "js")]
                    self.report_js_fault(
                        &ljos_js::JsFault::JsException {
                            message,
                            stack: String::new(),
                            file: Some(inst.url().to_string()),
                            line: Some(b.span.line),
                            thrown: None,
                        },
                        None,
                    );
                    #[cfg(not(feature = "js"))]
                    self.report_thrown(message, Some(inst.url().to_string()), b.span.line);
                    return Some(None);
                }
                // A record, an object literal of the file among them: its
                // field, and on down the path from there.
                Value::Map(fields) => {
                    cur = tier1::record_field(fields, name)?;
                    from = None;
                    i += 1;
                    continue;
                }
                _ => return None,
            };
            match self.linked_property(reader, o, &t0.steps[i], name) {
                Some(p) => {
                    if self.property_flags(o, p).contains(PropertyFlags::GROUP) {
                        let leaf = path.get(i + 1)?;
                        let p = self.linked_from(reader, o, &t0.leaves[i], |m, level| {
                            m.property_seen(level, &format!("{name}.{leaf}"))
                        })?;
                        cur = self.read(o, p);
                        reader = inst;
                        from = Some((o, p));
                        i += 2;
                        continue;
                    }
                    cur = self.read(o, p);
                    // An alias of a group.
                    if self.read_a_group(&cur, o, p) {
                        return None;
                    }
                    from = Some((o, p));
                }
                None if name.as_str() == "parent" && self.find_member(o, name).is_none() => {
                    cur = self.visual_parent(o).map_or(Value::Null, Value::Object);
                }
                None => return None,
            }
            reader = inst;
            i += 1;
        }
        if keeps && matches!(cur, Value::List(_)) {
            if path.is_empty() {
                from = self.arg_property(inst, &param.arg);
            }
            if let Some(held) = from.and_then(|(o, p)| self.kept_list_value(o, p)) {
                cur = held;
            }
        }
        Some(Some(cur))
    }

    /// A name the running program supplies. One tied to a component is
    /// a context property of that component's instance (a model role);
    /// one that is not may also be an id of whatever the instance was
    /// made in.
    fn context_arg(
        &self,
        inst: &Instance,
        component: Option<CompIdx>,
        name: &str,
    ) -> Option<Value> {
        match component {
            Some(c) => {
                let ctx = inst.find(c).map_or(inst.context, |i| i.context);
                self.context_property(ctx, name)
            }
            None => self.context_name(inst.context, name),
        }
    }

    /// A parameter as an engine value, for tier 0. `None` for what only JS
    /// can supply.
    fn arg_value(&self, inst: &Instance, arg: &Arg) -> Option<Value> {
        self.arg_value_at(inst, arg, None)
    }

    /// [`Engine::arg_value`], with what `plan` linked of it.
    fn arg_value_at(&self, inst: &Instance, arg: &Arg, plan: Option<&ArgPlan>) -> Option<Value> {
        match arg {
            Arg::Object(r) => Some(inst.resolve(*r).map_or(Value::Null, Value::Object)),
            Arg::Property { object, name } => {
                let o = inst.resolve(*object)?;
                let of = inst.named_in(object.component);
                // A group on its own is a JS object made for the occasion.
                let read = |p| {
                    let v = self.read(o, p);
                    (!self.read_a_group(&v, o, p)).then_some(v)
                };
                if let Some(p) = plan.and_then(|p| self.linked_property(of, o, &p.prop, name)) {
                    return read(p);
                }
                match self.member_from(of, o, name) {
                    Some(MemberIndex::Property(p)) => read(p),
                    Some(MemberIndex::Method(_) | MemberIndex::Signal(_)) => None,
                    None if OBJECT_METHODS.contains(&name.as_str()) => None,
                    None if self.is_alive(o) => Some(Value::Undefined),
                    None => Some(Value::Null),
                }
            }
            Arg::Context {
                component,
                name,
                fallback,
            } => match self.context_arg(inst, *component, name) {
                Some(v) => Some(v),
                None => self.arg_value_at(inst, fallback.as_deref()?, plan),
            },
            // What a script assigns through is made for it as JavaScript.
            Arg::MadeIn {
                writes: Some(_), ..
            } => None,
            Arg::MadeIn { name, fallback, .. } => {
                match self.context_id(inst.context, &inst.file.url, name) {
                    Some(v) => Some(v),
                    None => self.arg_value_at(inst, fallback.as_deref()?, plan),
                }
            }
            Arg::Attached { ty, object } => {
                let o = inst.resolve(*object)?;
                let meta = self.attacher(inst, ty, plan)?;
                let attached = self.attached_object(o, &meta).ok()?;
                Some(Value::Object(attached))
            }
            // Made here if this is the first read; a type with no object
            // is JavaScript's to answer for.
            Arg::Singleton(ty) => self
                .singleton_object(ty, Some(inst.context))
                .map(Value::Object),
            _ => None,
        }
    }

    /// The type of [`Arg::Attached`], as `plan` linked it.
    fn attacher(&self, inst: &Instance, ty: &TypeRef, plan: Option<&ArgPlan>) -> Option<MetaRef> {
        match plan {
            Some(p) => p
                .meta
                .get_or_init(|| self.type_for_script(self.type_meta(&inst.file, ty)))
                .clone(),
            None => self.type_for_script(self.type_meta(&inst.file, ty)),
        }
    }

    #[cfg(feature = "js")]
    /// `name` of the object `object` when a script finds a function by it: a
    /// signal as it is, and any other bound to the object. A name a delegate
    /// may have from its model falls back to the root around it this way, and
    /// `add(1)` written there calls the root's `add` with the root as `this`.
    fn method_js(
        &self,
        s: &Scope<'_>,
        inst: &Instance,
        object: ObjRef,
        name: &str,
    ) -> Option<JsValue> {
        use ljos_js::rquickjs::{Function, Value as Js, function::This};
        let o = inst.resolve(object)?;
        let signal = match self.member_from(inst.named_in(object.component), o, name) {
            Some(MemberIndex::Property(_)) => return None,
            Some(MemberIndex::Signal(_)) => true,
            Some(MemberIndex::Method(_)) => false,
            None if OBJECT_METHODS.contains(&name) => false,
            None => return None,
        };
        let wrapper = s.to_value(&self.to_js(&Value::Object(o))).ok()?;
        let f: Js = wrapper.as_object()?.get(name).ok()?;
        if signal {
            // It knows its object, and `connect` is a member of it.
            return s.from_value(&f).ok();
        }
        let f: Function = f.into_function()?;
        let bind: Function = f.get("bind").ok()?;
        let bound: Js = bind.call((This(f), wrapper)).ok()?;
        s.from_value(&bound).ok()
    }

    #[cfg(feature = "js")]
    /// A parameter as JS sees it.
    fn arg_js(&self, s: &Scope<'_>, inst: &Instance, arg: &Arg) -> JsValue {
        self.arg_js_at(s, inst, arg, None)
    }

    #[cfg(feature = "js")]
    /// [`Engine::arg_js`], with what `plan` linked of it.
    fn arg_js_at(
        &self,
        s: &Scope<'_>,
        inst: &Instance,
        arg: &Arg,
        plan: Option<&ArgPlan>,
    ) -> JsValue {
        match arg {
            // A `list<T>` declared in QML is the property's own list to a
            // script (list_faces.rs); the read is what a binding follows.
            Arg::Property { object, name } => {
                // A property linked once is no method.
                let of = inst.named_in(object.component);
                let linked = plan.and_then(|p| {
                    let o = inst.resolve(*object)?;
                    self.linked_property(of, o, &p.prop, name)
                });
                if linked.is_none()
                    && let Some(f) = self.method_js(s, inst, *object, name)
                {
                    return f;
                }
                let Some(v) = self.arg_value_at(inst, arg, plan) else {
                    // A group is an object made for the script.
                    return inst
                        .resolve(*object)
                        .and_then(|o| {
                            let p =
                                linked.or_else(|| self.property_from(Some(of), o, name).ok())?;
                            let (owner, group) = self.group_at(o, p)?;
                            crate::js::group_proxy(s, self, owner, &group).ok()
                        })
                        .unwrap_or(JsValue::Undefined);
                };
                // A native list is read through to the property.
                let face = matches!(v, Value::List(_))
                    .then(|| {
                        let o = inst.resolve(*object)?;
                        let p = linked.or_else(|| self.property_from(Some(of), o, name).ok())?;
                        let js = self.inner.js.borrow().clone()?;
                        match self.script_list(o, p) {
                            Some((owner, list)) => self.list_face(s, &js, owner, list).ok(),
                            None => self.native_list(o, p),
                        }
                    })
                    .flatten();
                face.unwrap_or_else(|| self.to_js(&v))
            }
            Arg::Object(_) => self
                .arg_value_at(inst, arg, plan)
                .map_or(JsValue::Undefined, |v| self.to_js(&v)),
            // Where nothing is attached (the object is going) the name is
            // still the type's, and has its keys.
            Arg::Attached { ty, .. } => match self.attacher(inst, ty, plan) {
                Some(meta) => match self.arg_value_at(inst, arg, plan) {
                    Some(Value::Object(attached)) => {
                        self.attached_js(s, &meta, attached, &inst.file)
                    }
                    _ => self.type_face(s, &meta, Some(&inst.file.url), inst.file.is_ljos_ui()),
                },
                None => JsValue::Undefined,
            },
            Arg::Type(t) => match self.type_for_script(self.type_meta(&inst.file, t)) {
                Some(m) => self.type_face(s, &m, Some(&inst.file.url), inst.file.is_ljos_ui()),
                None => JsValue::Undefined,
            },
            // What stands for the object: the script asks for it where the
            // name is written (`__ljos_single`), and it is made then.
            Arg::Singleton(t) => {
                JsValue::Number(self.singleton_handle(t, Some(inst.context)) as f64)
            }
            Arg::Namespace {
                source: ljos_ir::ImportSource::Path(path),
                ..
            } if ljos_ir::is_script_path(path) => self.script_object(s, inst, path),
            // A type read through it has a parameter of its own, so what
            // a script reads off the namespace itself is a name the
            // compiler did not know there: looked up as it is read.
            Arg::Namespace { alias, .. } => {
                let reader = named::Reader::of(inst, inst.objects.first().copied());
                self.types_behind(s, &inst.file, reader, alias, &[], &[])
            }
            Arg::Types {
                alias,
                object,
                types,
                scripts,
            } => {
                let reader = named::Reader::of(inst, inst.resolve(*object));
                self.types_behind(s, &inst.file, reader, alias, types, scripts)
            }
            Arg::Context {
                component,
                name,
                fallback,
            } => match self.context_arg(inst, *component, name) {
                Some(v) => self.to_js(&v),
                None => match fallback.as_deref() {
                    // The script has the name as it is: nothing asks.
                    Some(Arg::Singleton(t)) => self.singleton_value_js(t, inst.context),
                    Some(f) => self.arg_js_at(s, inst, f, plan),
                    None => global(s, name),
                },
            },
            Arg::Core(name) => core(s, name),
            Arg::MadeIn {
                name,
                writes: Some(object),
                ..
            } => {
                let target = self.named_js(s, inst, *object);
                match self.context_id(inst.context, &inst.file.url, name) {
                    Some(id) => {
                        let id = self.to_js(&id);
                        s.globals()
                            .get::<_, ljos_js::rquickjs::Function>(MADE_IN)
                            .and_then(|f| {
                                let target = s.to_value(&target)?;
                                let id = s.to_value(&id)?;
                                f.call::<_, ljos_js::rquickjs::Value>((target, name.as_str(), id))
                            })
                            .ok()
                            .and_then(|v| s.from_value(&v).ok())
                            .unwrap_or(target)
                    }
                    None => target,
                }
            }
            Arg::MadeIn { name, fallback, .. } => {
                match self.context_id(inst.context, &inst.file.url, name) {
                    Some(v) => self.to_js(&v),
                    None => match fallback.as_deref() {
                        Some(f) => self.arg_js_at(s, inst, f, plan),
                        None if has_global(s, name) => global(s, name),
                        None => global(s, NOWHERE),
                    },
                }
            }
            Arg::Dynamic(name) => match self.context_name(inst.context, name) {
                Some(v) => self.to_js(&v),
                None => match self.singleton_named(name, &inst.file.ir, inst.context) {
                    Some(o) => self.to_js(&Value::Object(o)),
                    // Nothing has the name: the script throws where it
                    // reads it (`__ljos_named`), which a value could not
                    // say, `undefined` being a value a name may have.
                    None if has_global(s, name) => global(s, name),
                    None => global(s, NOWHERE),
                },
            },
            Arg::Holder {
                component,
                name,
                fallback,
                core: from_core,
            } => {
                let ctx = match component {
                    Some(c) => inst.find(*c).map_or(inst.context, |i| i.context),
                    None => inst.context,
                };
                let held = |v: JsValue| JsValue::Map(vec![(name.clone(), v)]);
                match self.context_holder(ctx, name, component.is_none()) {
                    Some(Ok(o)) => self.holder_js(s, ctx, o),
                    Some(Err(v)) => held(self.to_js(&v)),
                    None => match fallback.filter(|r| inst.resolve(*r).is_some()) {
                        Some(r) => self.named_js(s, inst, r),
                        None if *from_core => held(core(s, name)),
                        None if has_global(s, name) => held(global(s, name)),
                        // Nothing has the name: there is nothing to assign
                        // to, and reading it is the error it is anywhere.
                        None => s
                            .globals()
                            .get::<_, ljos_js::rquickjs::Function>(UNHELD)
                            .and_then(|f| f.call::<_, ljos_js::rquickjs::Value>((name.as_str(),)))
                            .ok()
                            .and_then(|v| s.from_value(&v).ok())
                            .unwrap_or_else(|| held(JsValue::Undefined)),
                    },
                }
            }
        }
    }

    // ---------------------------------------------------------- components

    pub(crate) fn make_component_object(
        &self,
        owner: Option<ObjectId>,
        template: Template,
    ) -> Result<ObjectId, EngineError> {
        let c = self.create(
            MetaRef::Static(<Component as LjosType>::static_meta()),
            owner,
        )?;
        self.let_scripts_destroy(c);
        self.set_template(c, template);
        Ok(c)
    }

    fn set_template(&self, c: ObjectId, template: Template) {
        let url = template.file.url.clone();
        let _ = self.with_mut::<Component, _>(c, |comp| {
            comp.template = Some(Rc::new(template));
            comp.url = Url(url);
        });
        self.reload_note_template(c);
        let _ = self.write_internal(
            c,
            Component::STATUS.index,
            Value::Int(1),
            WriteKind::Initial,
        );
    }
}

/// A QML property type: enum types are ints. `T.Control`, where `T` is an
/// import's alias, is an object type; a qualified enum has a type between
/// the alias and its name.
fn property_type(ty: &str, own_enums: &[&str], aliases: &[&str]) -> TypeTag {
    if let Some((alias, name)) = ty.split_once('.')
        && aliases.contains(&alias)
        && !name.contains('.')
    {
        return TypeTag::parse(name);
    }
    if ty.contains('.') || own_enums.contains(&ty) {
        return TypeTag::Int;
    }
    TypeTag::parse(ty)
}

#[cfg(feature = "js")]
/// The global that stands for a name nothing has (the prelude in `js.rs`).
const NOWHERE: &str = "__ljos_nowhere";
#[cfg(feature = "js")]
/// The global that makes what a script assigns to such a name through.
const UNHELD: &str = "__ljos_unheld";
#[cfg(feature = "js")]
/// The global that makes what a Bound inline component reads an id and
/// assigns its own property through.
const MADE_IN: &str = "__ljos_made_in";

#[cfg(feature = "js")]
fn has_global(s: &Scope<'_>, name: &str) -> bool {
    s.globals().contains_key(name).unwrap_or(false)
}

#[cfg(feature = "js")]
fn global(s: &Scope<'_>, name: &str) -> JsValue {
    s.globals()
        .get::<_, ljos_js::rquickjs::Value>(name)
        .ok()
        .and_then(|v| s.from_value(&v).ok())
        .unwrap_or(JsValue::Undefined)
}

#[cfg(feature = "js")]
/// What `Ljos.Core` has under `name`, as the module of a file that imports
/// it reads it.
fn core(s: &Scope<'_>, name: &str) -> JsValue {
    s.globals()
        .get::<_, ljos_js::rquickjs::Object>("__ljos_core")
        .ok()
        .and_then(|core| core.get::<_, ljos_js::rquickjs::Value>(name).ok())
        .and_then(|v| s.from_value(&v).ok())
        .unwrap_or(JsValue::Undefined)
}

#[cfg(feature = "js")]
/// An object literal (`{a: 1}`) as a JS value.
fn literal_js(lit: &Literal) -> JsValue {
    match lit {
        Literal::Undefined => JsValue::Undefined,
        Literal::Null => JsValue::Null,
        Literal::Bool(b) => JsValue::Bool(*b),
        Literal::Number(n) => JsValue::Number(*n),
        Literal::String(s) | Literal::Color(s) => JsValue::String(s.as_str().to_owned()),
        Literal::Enum(e) => JsValue::Number(e.value.unwrap_or(0) as f64),
        Literal::Translatable(t) => JsValue::String(t.source.as_str().to_owned()),
        Literal::List(items) => JsValue::Array(items.iter().map(literal_js).collect()),
        Literal::Object(fields) => JsValue::Map(
            fields
                .iter()
                .map(|(k, v)| (k.as_str().to_owned(), literal_js(v)))
                .collect(),
        ),
    }
}

/// Where a [`CreationJob`] is.
enum Phase {
    Load,
    Allocate(Rc<Template>),
    /// Some of the objects exist.
    Allocating(Creation, Allocation),
    /// Every object exists: what a creation made at once does is left.
    Making(sliced::Making),
    Done,
}

#[derive(Default)]
struct HandleState {
    result: RefCell<Option<Result<ObjectId, EngineError>>>,
    cancelled: Cell<bool>,
    /// See [`CreationHandle::is_stepping`].
    stepping: Cell<bool>,
    /// Applied objects over all objects.
    progress: Cell<f64>,
    /// The root, from the moment it is allocated.
    root: Cell<Option<ObjectId>>,
    /// The kind of the last resource fault that breaks what met it (a full
    /// heap, a panic) one of the job's steps met: a byte, not the error,
    /// since a view keeps a handle for each delegate.
    fault: Cell<Option<Resource>>,
}

/// A kind of resource fault that breaks what met it
/// ([`Engine::resource_fault_since`]).
#[derive(Clone, Copy, Debug)]
enum Resource {
    OutOfMemory,
    Panic,
}

/// The result of a [`CreationJob`], readable once it is done, and the way
/// to call it off.
#[derive(Clone, Default)]
pub struct CreationHandle(Rc<HandleState>);

impl core::fmt::Debug for CreationHandle {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("CreationHandle")
            .field(&*self.0.result.borrow())
            .finish()
    }
}

impl CreationHandle {
    pub fn is_done(&self) -> bool {
        self.0.result.borrow().is_some()
    }

    /// The root, or the error; `None` while still running.
    pub fn result(&self) -> Option<Result<ObjectId, EngineError>> {
        self.0.result.borrow().clone()
    }

    /// How much of the component is made, from 0 to 1.
    pub fn progress(&self) -> f64 {
        self.0.progress.get()
    }

    /// The root while it is being made: allocated, not yet complete. It
    /// is already where it belongs in the tree and must not be shown.
    pub fn half_made(&self) -> Option<ObjectId> {
        self.0.root.get().filter(|_| !self.is_done())
    }

    /// Calls the job off: at its next step it destroys what it made and
    /// ends with an error, without running its completion callback. Does
    /// nothing to a job that is done.
    pub fn cancel(&self) {
        self.0.cancelled.set(true);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.cancelled.get()
    }

    /// Whether a step of the job is running further up the stack: whoever
    /// asks is called by what it makes. Called off now
    /// ([`CreationHandle::cancel`]), it ends as that step returns, and
    /// destroys what it made.
    pub fn is_stepping(&self) -> bool {
        self.0.stepping.get()
    }

    /// A resource fault (a full heap, a panic in native work) one of the
    /// job's steps met though the job went on: an object made all the same
    /// may not be whole, its script not loaded while it was made. A script
    /// interrupted for its time is not one: its binding runs again.
    pub fn resource_fault(&self) -> Option<EngineError> {
        let kind = self.0.fault.get()?;
        let why = "a resource fault while it was made".to_owned();
        Some(match kind {
            Resource::OutOfMemory => EngineError::JsOutOfMemory(why),
            Resource::Panic => EngineError::Panic(why),
        })
    }
}

/// What a [`CreationJob`] calls when it ends without being cancelled.
type DoneFn = Box<dyn FnOnce(&Engine, &Result<ObjectId, EngineError>)>;

/// See [`request::Allocated`].
type AllocatedFn = Box<dyn FnOnce(&Engine, ObjectId, ContextId)>;

/// What a [`CreationJob`] makes.
enum JobSource {
    /// What [`Engine::make_later`] was asked for.
    Asked(Request),
    /// The job's steps are another job's, which whoever holds its
    /// [`SharedCreation`] may also finish early.
    Shared(Rc<RefCell<CreationJob>>),
}

/// A [`CreationJob`] that can be finished before its turn
/// (`forceCompletion()`); see [`CreationJob::shared`].
#[derive(Clone)]
pub struct SharedCreation(Rc<RefCell<CreationJob>>);

impl core::fmt::Debug for SharedCreation {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("SharedCreation")
    }
}

impl SharedCreation {
    /// Runs what is left of the job now. False when the job is running
    /// further up the stack (what it is making asked): it carries on in
    /// its slices.
    pub fn force(&self) -> bool {
        let Ok(mut job) = self.0.try_borrow_mut() else {
            return false;
        };
        // One step without a budget runs to the end; the bound is for a
        // job that would not.
        for _ in 0..64 {
            if matches!(job.step(&|| false), JobPoll::Done) {
                break;
            }
        }
        true
    }
}

/// [`Engine::create_from_url`] as a resumable [`Job`]: loads, then
/// allocates and applies objects until the slice runs out, and finalizes.
/// A job whose parent is destroyed in between destroys what it made and
/// ends with [`EngineError::DeadObject`]. Unlike
/// the synchronous path each slice is its own batch, so a binding may see
/// a half-applied component in between (it re-runs once it is complete).
pub struct CreationJob {
    /// Weak, so a job waiting in [`Engine::incubate`]'s queue does not
    /// keep its engine alive.
    engine: Weak<crate::engine::Inner>,
    source: JobSource,
    phase: Phase,
    lane: Lane,
    owner: ProcId,
    handle: CreationHandle,
    done: Option<DoneFn>,
    /// See [`request::Allocated`].
    allocated: Option<AllocatedFn>,
    /// What its bindings say, held from the first slice to the last.
    errors: Option<crate::delayed_errors::CreationErrors>,
    /// The context made for the request's scope ([`Request::in_scope`]),
    /// until the object made in it owns it.
    scope_ctx: Option<ContextId>,
    /// The context the component it is made of is written in
    /// ([`Engine::source_let_go`]).
    written: Option<ContextId>,
    /// What a reload asks with to make the object again, once it is made.
    record: Option<Request>,
}

impl core::fmt::Debug for CreationJob {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut d = f.debug_struct("CreationJob");
        match &self.source {
            JobSource::Asked(req) => d.field("asked", req),
            JobSource::Shared(_) => d.field("shared", &true),
        };
        d.field("lane", &self.lane).finish_non_exhaustive()
    }
}

impl CreationJob {
    /// See [`Engine::make_later`].
    pub(super) fn asked(
        engine: &Engine,
        req: Request,
        allocated: impl Allocated + 'static,
        record: Option<Request>,
        lane: Lane,
        owner: ProcId,
    ) -> (Self, CreationHandle) {
        let handle = CreationHandle::default();
        let written = match req.source {
            Source::Component { component, .. } => engine.context_of(component),
            _ => None,
        };
        (
            Self {
                engine: Rc::downgrade(&engine.inner),
                source: JobSource::Asked(req),
                phase: Phase::Load,
                lane,
                owner,
                handle: handle.clone(),
                done: None,
                allocated: Some(Box::new(move |e, root, ctx| {
                    allocated.allocated(e, root, ctx);
                })),
                errors: None,
                scope_ctx: None,
                written,
                record,
            },
            handle,
        )
    }

    /// Whether a reload makes the object again as one a script made
    /// ([`Request::remade_as_script`]).
    pub(crate) fn kept_for_reload(&self) -> bool {
        self.record.as_ref().is_some_and(Request::remade_as_script)
    }

    /// Splits the job in two: the job to queue, and the means to finish
    /// it before its turn. Whichever gets to a step first runs it.
    pub fn shared(self) -> (Self, SharedCreation) {
        let (lane, owner, engine) = (self.lane, self.owner, self.engine.clone());
        let inner = Rc::new(RefCell::new(self));
        (
            Self {
                engine,
                source: JobSource::Shared(inner.clone()),
                phase: Phase::Load,
                lane,
                owner,
                handle: CreationHandle::default(),
                done: None,
                allocated: None,
                errors: None,
                scope_ctx: None,
                written: None,
                record: None,
            },
            SharedCreation(inner),
        )
    }

    /// Calls `f` with the result when the job ends, unless it was
    /// cancelled. Whoever waits for the object needs no polling.
    #[must_use]
    pub fn on_done(
        mut self,
        f: impl FnOnce(&Engine, &Result<ObjectId, EngineError>) + 'static,
    ) -> Self {
        self.done = Some(Box::new(f));
        self
    }

    fn finish(&mut self, engine: Option<&Engine>, r: Result<ObjectId, EngineError>) -> JobPoll {
        self.phase = Phase::Done;
        // Made for an object that was not made.
        if let (Some(e), Some(ctx)) = (engine, self.scope_ctx.take()) {
            e.destroy_context(ctx);
        }
        self.handle.0.progress.set(1.0);
        if let (Some(e), Ok(root), Some(record)) = (engine, &r, self.record.take()) {
            e.reload_note_asked(*root, record);
        }
        *self.handle.0.result.borrow_mut() = Some(r);
        JobPoll::Done
    }

    /// Calls whoever waits once the job has ended, after the step that
    /// ended it (so every fault the step filed is known), unless it was
    /// called off.
    fn tell(&mut self, e: &Engine) {
        let Some(r) = self.handle.0.result.borrow().clone() else {
            return;
        };
        if self.handle.is_cancelled() {
            self.done = None;
            return;
        }
        let Some(f) = self.done.take() else { return };
        f(e, &r);
    }

    /// Ends a job nobody waits for any more: what it made goes away.
    fn abandon(&mut self, engine: Option<&Engine>, why: EngineError) -> JobPoll {
        self.unmake(engine);
        if let (Some(e), Some(ctx)) = (engine, self.scope_ctx.take()) {
            e.destroy_context(ctx);
        }
        // Not `finish`: the callback belongs to whoever called it off.
        self.done = None;
        self.finish(None, Err(why))
    }

    /// Destroys what the job has made so far.
    fn unmake(&self, engine: Option<&Engine>) {
        let Some(e) = engine else { return };
        match &self.phase {
            Phase::Allocating(cr, a) => e.discard_allocation(cr, a),
            Phase::Making(m) => {
                e.destroy_now(m.root());
            }
            Phase::Load | Phase::Allocate(_) | Phase::Done => {}
        }
    }

    /// Runs one step; `check` says whether the slice is spent.
    pub fn step(&mut self, check: &dyn Fn() -> bool) -> JobPoll {
        if matches!(self.phase, Phase::Done) {
            return JobPoll::Done;
        }
        if let JobSource::Shared(inner) = &self.source {
            // Borrowed: it is being finished early further up the stack.
            let poll = match inner.try_borrow_mut() {
                Ok(mut job) => job.step(check),
                Err(_) => JobPoll::Yield,
            };
            if matches!(poll, JobPoll::Done) {
                self.phase = Phase::Done;
            }
            return poll;
        }
        let Some(e) = self.engine.upgrade().map(Engine::from_inner) else {
            return self.abandon(None, EngineError::Load("the engine is gone".into()));
        };
        let errors = match self.errors {
            Some(c) => {
                e.resume_creation(c);
                c
            }
            None => *self.errors.insert(e.open_creation()),
        };
        // As for a creation made at once: its time is not a script's
        // that forced it.
        // A panic in what the job runs ends the job as a failure, so that
        // whoever waits on it is told; the panic then goes on to whoever
        // runs the job (the scheduler reports it to the job's owner).
        let faults = e.resource_faults_seen();
        self.handle.0.stepping.set(true);
        let run = crate::unwind::catch_unwind(crate::unwind::AssertUnwindSafe(|| {
            e.not_script_time(|| self.run(&e, check))
        }));
        self.handle.0.stepping.set(false);
        // Steps run one at a time, so what was met in between is this
        // job's; told before whoever waits is.
        if let Some(f) = e.resource_fault_since(faults, self.handle.0.root.get()) {
            self.handle.0.fault.set(match f {
                EngineError::JsOutOfMemory(_) => Some(Resource::OutOfMemory),
                EngineError::Panic(_) => Some(Resource::Panic),
                _ => None,
            });
        }
        let poll = match run {
            Ok(poll) => poll,
            Err(payload) => {
                let message = match (
                    payload.downcast_ref::<&'static str>(),
                    payload.downcast_ref::<String>(),
                ) {
                    (Some(s), _) => (*s).to_owned(),
                    (_, Some(s)) => s.clone(),
                    _ => "panic with a non-string payload".to_owned(),
                };
                // Unless it panicked after it ended (in whoever waited).
                if self.handle.0.result.borrow().is_none() {
                    // What the step was making went with the step's phase.
                    if let Some(root) = self.handle.0.root.get()
                        && e.is_alive(root)
                    {
                        e.destroy_now(root);
                    }
                    self.finish(
                        Some(&e),
                        Err(EngineError::Panic(format!(
                            "a panic while an object was being made: {message}"
                        ))),
                    );
                }
                self.phase = Phase::Done;
                // Whoever waits may panic too: the creation is closed all
                // the same, and the first panic goes on. Theirs is filed
                // now, apart from the first's origin, which whoever runs
                // the job reports with it.
                e.apart_from_unwound(|| {
                    let told = crate::unwind::catch_unwind(crate::unwind::AssertUnwindSafe(|| {
                        self.tell(&e)
                    }));
                    if let Err(payload) = told {
                        e.report_fault(None, Fault::from_panic(payload));
                    }
                });
                e.close_creation(errors);
                crate::unwind::resume_unwind(payload);
            }
        };
        if matches!(poll, JobPoll::Done) {
            // Whoever waits may panic: the creation is closed all the same.
            let told =
                crate::unwind::catch_unwind(crate::unwind::AssertUnwindSafe(|| self.tell(&e)));
            e.close_creation(errors);
            if let Err(payload) = told {
                crate::unwind::resume_unwind(payload);
            }
        } else {
            e.pause_creation(errors);
        }
        poll
    }

    fn run(&mut self, e: &Engine, check: &dyn Fn() -> bool) -> JobPoll {
        let e = e.clone();
        loop {
            if self.handle.is_cancelled() {
                return self.abandon(Some(&e), EngineError::Load("creation was cancelled".into()));
            }
            let JobSource::Asked(req) = &mut self.source else {
                // Stepped in `step`, never here.
                return JobPoll::Done;
            };
            if let Some(p) = req.parent.filter(|p| !e.is_alive(*p)) {
                // Nobody called the job off, so whoever waits is told:
                // there is nowhere to put the object.
                self.unmake(Some(&e));
                return self.finish(Some(&e), Err(EngineError::DeadObject(p)));
            }
            // As in Qt, the tree the object is written in takes with it
            // what is not complete yet. What has begun to hear that it is
            // complete goes on: it would name a tree half torn down either
            // way, and it is told when it goes itself.
            let completing = matches!(&self.phase, Phase::Making(m) if m.completing());
            if !completing && e.source_let_go(&req.source, req.scope, self.written) {
                self.unmake(Some(&e));
                return self.finish(Some(&e), Err(EngineError::InvalidContext));
            }
            match core::mem::replace(&mut self.phase, Phase::Done) {
                Phase::Load => match e.template_of(&req.source, req.scope) {
                    Ok((t, ctx)) => {
                        self.scope_ctx = ctx;
                        self.phase = Phase::Allocate(t.into_rc());
                    }
                    Err(err) => return self.finish(Some(&e), Err(err)),
                },
                Phase::Allocate(t) => match e.template_allocation(&t, req.parent) {
                    Ok(a) => self.phase = Phase::Allocating(Creation::default(), a),
                    Err(err) => return self.finish(Some(&e), Err(err)),
                },
                Phase::Allocating(mut cr, mut a) => {
                    // The objects allocated so far are only `cr`'s: a panic
                    // in a constructor gives them back before it goes on.
                    let made = crate::unwind::catch_unwind(crate::unwind::AssertUnwindSafe(|| {
                        loop {
                            match e.allocate_step(&mut cr, &mut a) {
                                Ok(None) if check() => break Ok(None),
                                Ok(None) => {}
                                Ok(Some(inst)) => break Ok(Some(inst)),
                                Err(err) => break Err(err),
                            }
                        }
                    }));
                    let made = made.unwrap_or_else(|payload| {
                        e.discard_allocation(&cr, &a);
                        crate::unwind::resume_unwind(payload)
                    });
                    let inst = match made {
                        Ok(Some(inst)) => inst,
                        Ok(None) => {
                            self.phase = Phase::Allocating(cr, a);
                            return JobPoll::Yield;
                        }
                        Err(err) => {
                            e.discard_allocation(&cr, &a);
                            return self.finish(Some(&e), Err(err));
                        }
                    };
                    let host = req.by == By::Native;
                    match e.allocated_template(&mut cr, inst, req.parent, req.append, host) {
                        Ok(root) => {
                            if let Some(ctx) = self.scope_ctx.take() {
                                e.add_context(root, ctx);
                            }
                            // Before `allocated`: if it panics, the step's
                            // unwind finds the root to destroy.
                            self.handle.0.root.set(Some(root));
                            if req.loads_a_root() {
                                e.mark_loaded(root);
                            }
                            if let (Some(allocated), Some(top)) = (self.allocated.take(), &cr.top) {
                                allocated(&e, root, top.context);
                            }
                            let scripted =
                                self.record.as_ref().is_some_and(Request::remade_as_script);
                            e.reload_assign(&cr, root, scripted);
                            self.phase = Phase::Making(sliced::Making::new(
                                &e,
                                cr,
                                root,
                                core::mem::take(&mut req.props),
                                core::mem::take(&mut req.how),
                                Some(self.handle.clone()),
                            ));
                        }
                        Err(err) => {
                            e.discard_allocation(&cr, &a);
                            return self.finish(Some(&e), Err(err));
                        }
                    }
                }
                Phase::Making(mut m) => {
                    let root = m.root();
                    if e.destruction_told(root) {
                        // Gone, or told with the tree it is put in between
                        // two slices: what has yet to hear that it is
                        // complete is not to hear it after that.
                        e.destroy_now(root);
                        return self.finish(Some(&e), Err(EngineError::DeadObject(root)));
                    }
                    let ended = m.step(&e, check);
                    if self.handle.is_cancelled() {
                        // By what it made, just now.
                        self.phase = Phase::Making(m);
                        continue;
                    }
                    if let Some(r) = ended {
                        if m.ended_early() {
                            e.destroy_now(root);
                            return self.finish(Some(&e), Err(EngineError::DeadObject(root)));
                        }
                        return self.finish(Some(&e), r);
                    }
                    if let Some(p) = m.progress() {
                        self.handle.0.progress.set(p);
                    }
                    self.phase = Phase::Making(m);
                    return JobPoll::Yield;
                }
                Phase::Done => return JobPoll::Done,
            }
            if check() {
                return JobPoll::Yield;
            }
        }
    }
}

impl<C> Job<C> for CreationJob {
    fn lane(&self) -> Lane {
        self.lane
    }

    fn owner(&self) -> ProcId {
        self.owner
    }

    fn poll(&mut self, cx: &mut JobCx<'_, C>) -> JobPoll {
        let budget = cx.budget;
        self.step(&|| budget.check())
    }
}

impl Engine {
    /// Hands `job` to whoever runs the frame (a scene's incubation step):
    /// it waits here until [`Engine::take_incubations`], and the host is
    /// woken as for a timer.
    pub fn incubate(&self, job: CreationJob) {
        self.inner.loader.borrow_mut().incubating.push(job);
        self.wake_host();
    }

    /// The jobs queued by [`Engine::incubate`], for a
    /// [`ljos_runtime::Scheduler`].
    pub fn take_incubations(&self) -> Vec<CreationJob> {
        core::mem::take(&mut self.inner.loader.borrow_mut().incubating)
    }

    pub fn has_incubations(&self) -> bool {
        !self.inner.loader.borrow().incubating.is_empty()
    }
}

/// `path.name` as one string, made as it is looked up.
fn dotted(path: &[ljos_ir::Text], name: &str) -> String {
    let mut dotted =
        String::with_capacity(path.iter().map(|s| s.len() + 1).sum::<usize>() + name.len());
    for seg in path {
        dotted.push_str(seg);
        dotted.push('.');
    }
    dotted.push_str(name);
    dotted
}
