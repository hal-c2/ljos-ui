//! The one way in to making an object. A [`Request`] says what to make it
//! from, under what, with which initial properties and for whom.
//! [`Engine::make`] makes it at once; [`Engine::make_later`] gives a
//! [`CreationJob`] that makes it in slices. Both run the same steps
//! ([`sliced::Making`]) around the same request, and a hot reload keeps
//! the request to ask for the object again.

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::ops::Deref;

use ljos_runtime::{Lane, ProcId};

use super::initial::Settled;
use super::{Creation, CreationHandle, CreationJob, Initial, Template, sliced};
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::{ContextId, ObjectId};
use crate::value::Value;

/// What a creation makes its object from.
#[derive(Clone)]
pub(crate) enum Source {
    /// A file: a [`crate::ComponentSource`] key, or `file:///key.qml`.
    Url(String),
    /// A `Component` object. `template` is the one to make it from when
    /// it is not the component's own now: the caller has it at hand, or a
    /// reload makes again what an old component made.
    Component {
        component: ObjectId,
        template: Option<Rc<Template>>,
    },
    /// A template no `Component` object holds: QML text, a singleton.
    Template(Rc<Template>),
}

/// Who asks for an object, which decides what its making belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum By {
    /// Native code. A root it makes with no parent opens a singleton
    /// scope of its own.
    #[default]
    Native,
    /// A script (`createObject`, `incubateObject`). Its making is not the
    /// script's time, nor what the script reads. A root with no parent
    /// reads singletons in the scope of the script that asked. One made
    /// under an object of the tree is made again by a hot reload.
    Script,
}

/// Told the root of an object and its context once every object of it
/// exists, and before any binding of them has run.
pub trait Allocated {
    fn allocated(self, engine: &Engine, root: ObjectId, context: ContextId);
}

impl Allocated for () {
    fn allocated(self, _: &Engine, _: ObjectId, _: ContextId) {}
}

impl<F: FnOnce(&Engine, ObjectId, ContextId)> Allocated for F {
    fn allocated(self, engine: &Engine, root: ObjectId, context: ContextId) {
        self(engine, root, context);
    }
}

/// An object to make. See the module documentation.
#[must_use]
pub struct Request<A = ()> {
    pub(super) source: Source,
    pub(super) parent: Option<ObjectId>,
    /// See [`Request::in_scope`].
    pub(super) scope: Option<ObjectId>,
    pub(super) props: Vec<(String, Value)>,
    pub(super) how: Initial,
    pub(super) by: By,
    /// The root is a value of `parent`'s default property, as well as
    /// owned by it.
    pub(super) append: bool,
    pub(super) allocated: A,
}

impl<A> core::fmt::Debug for Request<A> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut d = f.debug_struct("Request");
        match &self.source {
            Source::Url(url) => d.field("url", url),
            Source::Component { component, .. } => d.field("component", component),
            Source::Template(_) => d.field("template", &true),
        };
        d.field("parent", &self.parent)
            .field("scope", &self.scope)
            .field("by", &self.by)
            .finish_non_exhaustive()
    }
}

impl Request {
    /// The file component at `url` (a [`crate::ComponentSource`] key, or
    /// `file:///key.qml`).
    pub fn url(url: impl Into<String>) -> Self {
        Self::from(Source::Url(url.into()))
    }

    /// What the `Component` object `component` makes.
    pub fn component(component: ObjectId) -> Self {
        Self::from(Source::Component {
            component,
            template: None,
        })
    }

    /// What `component` makes, from `template`, which the caller has at
    /// hand already.
    pub(crate) fn component_from(component: ObjectId, template: Rc<Template>) -> Self {
        Self::from(Source::Component {
            component,
            template: Some(template),
        })
    }

    /// What `template` makes, which no `Component` object holds.
    pub(crate) fn template(template: Rc<Template>) -> Self {
        Self::from(Source::Template(template))
    }

    fn from(source: Source) -> Self {
        Self {
            source,
            parent: None,
            scope: None,
            props: Vec::new(),
            how: Initial::Native,
            by: By::Native,
            append: true,
            allocated: (),
        }
    }
}

impl<A> Request<A> {
    /// Owned by `parent`, and a value of its default property when it has
    /// one.
    pub fn parent(mut self, parent: Option<ObjectId>) -> Self {
        self.parent = parent;
        self
    }

    /// `props` set before the object completes (they count for
    /// `required`), as `how` says.
    pub fn props(mut self, props: Vec<(String, Value)>, how: Initial) -> Self {
        self.props = props;
        self.how = how;
        self
    }

    /// A file made in a context of `scope`'s own, which a name the file
    /// cannot place finds the members of `scope` in, and then what `scope`
    /// finds: a Loader's item reads the Loader's members first (checked on
    /// qml6). The context goes with the object made in it. Only a file
    /// ([`Request::url`]) has a context to give.
    pub fn in_scope(mut self, scope: ObjectId) -> Self {
        self.scope = Some(scope);
        self
    }

    pub fn by(mut self, by: By) -> Self {
        self.by = by;
        self
    }

    /// A view's delegate, owned by `parent` but not its child. `setup` is
    /// the place to give the context its row and the root its visual
    /// parent.
    pub(crate) fn delegate<B: Allocated>(self, setup: B) -> Request<B> {
        let mut req = self.allocated(setup);
        req.append = false;
        req
    }

    /// `allocated` is told the root and its context once they exist.
    pub(crate) fn allocated<B: Allocated>(self, allocated: B) -> Request<B> {
        let Self {
            source,
            parent,
            scope,
            props,
            how,
            by,
            append,
            allocated: _,
        } = self;
        Request {
            source,
            parent,
            scope,
            props,
            how,
            by,
            append,
            allocated,
        }
    }

    /// The request without what it tells, and what it tells.
    pub(super) fn split(self) -> (Request, A) {
        let Self {
            source,
            parent,
            scope,
            props,
            how,
            by,
            append,
            allocated,
        } = self;
        (
            Request {
                source,
                parent,
                scope,
                props,
                how,
                by,
                append,
                allocated: (),
            },
            allocated,
        )
    }
}

impl Request {
    /// `f` is told the root once every object of it exists, and before any
    /// binding of them has run: whoever asks can know its own content
    /// while that is still being made.
    pub fn placed(
        self,
        f: impl FnOnce(&Engine, ObjectId) + 'static,
    ) -> Request<impl Allocated + 'static> {
        self.allocated(move |e: &Engine, root: ObjectId, _: ContextId| f(e, root))
    }

    /// Whether a reload makes the object again as one a script made: what
    /// a `Component` makes, asked for by a script. A file is made again as
    /// a root of its own, whoever asked for it.
    pub(super) fn remade_as_script(&self) -> bool {
        matches!(self.source, Source::Component { .. }) && self.by == By::Script
    }

    /// Whether the object is the root of a file native code loads for
    /// itself ([`ObjectFlags::LOADED`]). A `Loader` asks for a file too,
    /// but in a scope of its own.
    pub(super) fn loads_a_root(&self) -> bool {
        matches!(self.source, Source::Url(_)) && self.scope.is_none() && self.by == By::Native
    }

    /// The request again, for a reload to ask with.
    pub(super) fn copy(&self) -> Self {
        Self {
            source: self.source.clone(),
            parent: self.parent,
            scope: self.scope,
            props: self.props.clone(),
            how: self.how.clone(),
            by: self.by,
            append: self.append,
            allocated: (),
        }
    }
}

/// A template a creation makes its object from: a file's, its own, or
/// one a component holds.
pub(super) enum Made {
    File(Template),
    Shared(Rc<Template>),
}

impl Deref for Made {
    type Target = Template;

    fn deref(&self) -> &Template {
        match self {
            Self::File(t) => t,
            Self::Shared(t) => t,
        }
    }
}

impl Made {
    pub(super) fn into_rc(self) -> Rc<Template> {
        match self {
            Self::File(t) => Rc::new(t),
            Self::Shared(t) => t,
        }
    }
}

impl Engine {
    /// Makes what `req` asks for at once. The object comes with what
    /// became of its initial properties.
    pub fn make<A: Allocated>(&self, req: Request<A>) -> Result<(ObjectId, Settled), EngineError> {
        // There is a copy of this per hook, so the making is not in it.
        let (req, allocated) = req.split();
        let mut allocated = Some(allocated);
        self.make_telling(req, &mut |engine, root, context| {
            if let Some(allocated) = allocated.take() {
                allocated.allocated(engine, root, context);
            }
        })
    }

    /// [`Engine::make`], with the request's [`Allocated`] apart from it.
    fn make_telling(
        &self,
        req: Request,
        allocated: &mut dyn FnMut(&Engine, ObjectId, ContextId),
    ) -> Result<(ObjectId, Settled), EngineError> {
        match req.by {
            By::Native => self.make_now(req, allocated),
            By::Script => {
                let made = self.native_for_script(|| self.make_now(req, allocated));
                if let Ok((obj, settled)) = &made
                    && !settled.withheld
                {
                    self.script_made(*obj);
                }
                made
            }
        }
    }

    /// Calls `f` with each object a script makes at once
    /// (`createObject`), once it is complete and before the script holds
    /// it: what an object's completion only asked for, as active focus
    /// for an item made with `focus: true`, is there when the script
    /// reads it (Qt 6.12), even inside a creation still running.
    pub fn on_script_made(&self, f: impl Fn(&Engine, ObjectId) + 'static) {
        self.inner
            .script_made_listeners
            .borrow_mut()
            .push(Rc::new(f));
    }

    /// One listener at a time, by index: every `createObject` passes here,
    /// and a copy of the list would be an allocation each (the budget's
    /// `ten_plain_items`). A listener may still add one while it runs.
    fn script_made(&self, obj: ObjectId) {
        self.let_scripts_destroy(obj);
        let mut at = 0;
        loop {
            let Some(l) = self.inner.script_made_listeners.borrow().get(at).cloned() else {
                break;
            };
            l(self, obj);
            at += 1;
        }
    }

    /// A job that makes what `req` asks for in slices, for a scheduler
    /// ([`Engine::incubate`]).
    pub fn make_later<A: Allocated + 'static>(
        &self,
        req: Request<A>,
        lane: Lane,
        owner: ProcId,
    ) -> (CreationJob, CreationHandle) {
        let (mut req, allocated) = req.split();
        let record = self.reload_asked(&mut req);
        CreationJob::asked(self, req, allocated, record, lane, owner)
    }

    /// The template `source` makes its object from, and the context made
    /// for `scope`, which goes with the object once it exists.
    ///
    /// A `Component` written in a tree that was told it is going makes
    /// nothing, nor does a file asked for from inside one, as in Qt: what
    /// it made would name objects that are half torn down.
    pub(super) fn template_of(
        &self,
        source: &Source,
        scope: Option<ObjectId>,
    ) -> Result<(Made, Option<ContextId>), EngineError> {
        if self.source_let_go(source, scope, None) {
            return Err(EngineError::InvalidContext);
        }
        match source {
            Source::Url(url) => {
                let mut t = self.file_template(url)?;
                let ctx = scope.map(|s| self.scope_context(s));
                t.context = ctx;
                Ok((Made::File(t), ctx))
            }
            Source::Component {
                template: Some(t), ..
            } => Ok((Made::Shared(t.clone()), None)),
            Source::Component {
                component,
                template: None,
            } => Ok((Made::Shared(self.component_template(*component)?), None)),
            Source::Template(t) => Ok((Made::Shared(t.clone()), None)),
        }
    }

    /// Whether the tree `source` is written in, or the one `scope` asks
    /// for a file from, was told it is going. `written` is the context of
    /// the component, for one that is gone: destroyed by itself it leaves
    /// its tree standing, and what is made of it goes on for as long as
    /// that tree does.
    pub(super) fn source_let_go(
        &self,
        source: &Source,
        scope: Option<ObjectId>,
        written: Option<ContextId>,
    ) -> bool {
        match source {
            Source::Url(_) => scope.is_some_and(|s| self.past_making(s)),
            Source::Component {
                component,
                template: None,
            } => {
                if self.is_alive(*component) {
                    self.past_making(*component)
                } else {
                    written.is_some_and(|c| self.context_let_go(c))
                }
            }
            Source::Component { .. } | Source::Template(_) => false,
        }
    }

    /// The steps of a [`CreationJob`] ([`sliced::Making`]) with nothing to
    /// stop them, on the stack.
    fn make_now(
        &self,
        mut req: Request,
        allocated: &mut dyn FnMut(&Engine, ObjectId, ContextId),
    ) -> Result<(ObjectId, Settled), EngineError> {
        let record = self.reload_asked(&mut req);
        let scripted = record.as_ref().is_some_and(Request::remade_as_script);
        let loaded = req.loads_a_root();
        let Request {
            source,
            parent,
            scope,
            props,
            how,
            by,
            append,
            allocated: (),
        } = req;
        let made = self.not_script_time(|| {
            let errors = self.open_creation();
            // The root once it is allocated: a panic in a making step
            // leaves it alive, and nothing would reach it again.
            let allocated_root = core::cell::Cell::new(None);
            let made = crate::unwind::catch_unwind(crate::unwind::AssertUnwindSafe(|| {
                let (template, ctx) = self.template_of(&source, scope)?;
                let mut cr = Creation::default();
                let host = by == By::Native;
                let root = self
                    .allocate_template(&mut cr, &template, parent, append, host)
                    .inspect_err(|_| {
                        if let Some(ctx) = ctx {
                            self.destroy_context(ctx);
                        }
                    })?;
                allocated_root.set(Some(root));
                if loaded {
                    self.mark_loaded(root);
                }
                if let Some(ctx) = ctx {
                    self.add_context(root, ctx);
                }
                if let Some(top) = &cr.top {
                    allocated(self, root, top.context);
                }
                // After `allocated`: a delegate's path has its row in it.
                self.reload_assign(&cr, root, scripted);
                // Made while a binding evaluates (a singleton its
                // expression names first): the flushes the creation runs
                // run only what it changes, and what was queued before
                // waits until the binding has its value. Run there, an
                // observer queued earlier (a 3D node's position, say)
                // reads the binding while it is still being worked out,
                // which faults in JS; qml6 says nothing.
                let _own = self
                    .graph()
                    .binding_evaluating()
                    .then(|| self.own_queue(self.changes_so_far()));
                let mut making = sliced::Making::new(cr, root, props, how);
                loop {
                    if let Some(r) = making.step(self, &|| false) {
                        let withheld = making.withheld();
                        return r.map(|root| (root, Settled { withheld }));
                    }
                }
            }));
            // What a panic left half made goes, as a job's does when it
            // is dropped mid-making. A destruction that panics too must not
            // keep the creation open; the first panic is the one that goes on.
            if made.is_err()
                && let Some(root) = allocated_root.get()
                && self.is_alive(root)
            {
                let _ = crate::unwind::catch_unwind(crate::unwind::AssertUnwindSafe(|| {
                    self.destroy_now(root);
                }));
            }
            // A panic ends the creation too: left open, it would hold the
            // warnings of every creation after it, and what waits for no
            // creation to be running would never run.
            self.close_creation(errors);
            made.unwrap_or_else(|payload| crate::unwind::resume_unwind(payload))
        });
        if let (Ok((root, _)), Some(record)) = (&made, record) {
            self.reload_note_asked(*root, record);
        }
        made
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file is a root of its own whoever asks for it; a reload that
    /// took it for a script's object would find no component to make it
    /// from, and drop it.
    #[test]
    fn only_what_a_component_makes_for_a_script_is_made_again_as_a_script_s() {
        let c = ObjectId::default();
        assert!(Request::component(c).by(By::Script).remade_as_script());
        assert!(!Request::component(c).remade_as_script());
        assert!(
            !Request::url("Page")
                .parent(Some(c))
                .by(By::Script)
                .remade_as_script()
        );
        assert!(!Request::url("Page").remade_as_script());
    }

    /// Only what native code loads for itself is a root an application
    /// shows; it is known as one before anything in it runs.
    #[test]
    fn a_file_native_code_loads_is_marked_as_loaded() {
        use crate::object::ObjectFlags;
        let e = engine();
        let loaded = |o| e.flags(o).is_some_and(|f| f.contains(ObjectFlags::LOADED));
        let early = Rc::new(Cell::new(false));
        let seen = early.clone();
        let (root, _) = e
            .make(Request::url("Main").placed(move |e, o| {
                seen.set(e.flags(o).is_some_and(|f| f.contains(ObjectFlags::LOADED)));
            }))
            .unwrap();
        assert!(loaded(root) && early.get());
        let kid = e.read_by_name(root, "kid").as_object().expect("the kid");
        assert!(!loaded(kid), "what is declared in it is no root");
        let (owned, _) = e.make(Request::url("Main").parent(Some(root))).unwrap();
        assert!(loaded(owned), "whoever owns it");
        let (scoped, _) = e.make(Request::url("Main").in_scope(root)).unwrap();
        assert!(!loaded(scoped), "a Loader's");
        let (scripts, _) = e.make(Request::url("Main").by(By::Script)).unwrap();
        assert!(!loaded(scripts), "a script's");
    }

    use alloc::rc::Rc;
    use core::cell::Cell;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    fn engine() -> Engine {
        let project = {
            let mut p = ljos_compiler::Project::new(ljos_front::QtTypeOracle);
            p.add(
                "Main",
                "import QtQml\nQtObject { property QtObject kid: QtObject {} }\n",
            );
            p
        };
        let c = ljos_compiler::compile_file(&project, "Main").expect("compiles");
        assert!(!c.has_errors(), "{:?}", c.diagnostics);
        let mut source = crate::MapSource::new();
        source.insert("Main", c.file);
        let e = Engine::new();
        e.set_component_source(source);
        e
    }

    /// Whether no creation is open: what waits for none runs at once.
    fn no_creation_open(e: &Engine) -> bool {
        let ran = Rc::new(Cell::new(false));
        let set = ran.clone();
        e.after_creation(move |_| set.set(true));
        ran.get()
    }

    /// A step that panics once the tree is allocated, as the hook a
    /// delegate or a singleton is made with may.
    fn breaks_once_allocated(e: &Engine) -> std::thread::Result<()> {
        catch_unwind(AssertUnwindSafe(|| {
            let _ = e.make(Request::url("Main").allocated(
                |_: &Engine, _: ObjectId, _: crate::ContextId| panic!("broke once allocated"),
            ));
        }))
    }

    #[test]
    fn a_making_that_panics_after_its_tree_is_allocated_leaves_none_of_it() {
        let e = engine();
        let before = e.object_count();
        assert!(breaks_once_allocated(&e).is_err(), "the panic goes on");
        assert_eq!(e.object_count(), before, "the half-made tree is gone");
        assert!(!e.has_half_made());
        assert!(no_creation_open(&e));
        assert!(
            e.make(Request::url("Main")).is_ok(),
            "made whole the next time"
        );
    }

    #[test]
    fn a_making_whose_cleanup_panics_too_still_ends_its_creation() {
        let e = engine();
        let breaks = Rc::new(Cell::new(true));
        let on = breaks.clone();
        e.on_destroyed(move |_, _| assert!(!on.get(), "broke as it was destroyed"));
        let panic = breaks_once_allocated(&e).expect_err("the panic goes on");
        breaks.set(false);
        assert_eq!(
            panic.downcast_ref::<&str>(),
            Some(&"broke once allocated"),
            "the making's panic, not the cleanup's"
        );
        assert!(no_creation_open(&e));
        assert!(e.make(Request::url("Main")).is_ok());
    }
}
