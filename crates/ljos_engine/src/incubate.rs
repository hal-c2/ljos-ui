//! `Component.incubateObject`: an object made in slices, and the incubator
//! that says how far it is (ARCHITECTURE.md §6.3).
//!
//! The incubator is what Qt documents: `status` (`Component.Loading`, then
//! `Ready` or `Error`), `object` once it is made, a function assigned to
//! `onStatusChanged` that is called with the new status, and
//! `forceCompletion()`, which makes what is left before it returns.
//!
//! It belongs to the script that holds it (script_owned.rs), as in Qt:
//! it outlives its component, and goes when the script lets go of it.
//! While its object is being made the engine holds it too, so an
//! incubator nobody kept still makes its object. `onStatusChanged` is no
//! property of the type: the script's function is kept by the incubator
//! as the script sees it, so a function that closes over its own
//! incubator (what Qt's documentation shows) is collected with it.
//!
//! An asynchronous incubation is a [`CreationJob`] like a Loader's: queued
//! with [`Engine::incubate`], run by whoever runs the frame, a slice at a
//! time, charged to the boundary the parent is in. Nothing is scheduled
//! once it is done.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;
use core::cell::RefCell;

use ljos_runtime::Lane;

use crate::TypeTag;
use crate::boundary::APPLICATION_PROC;
use crate::builtins::QtObject;
use crate::cx::Cx;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::ObjectId;
use crate::incubator::outcome::Asked;
use crate::incubator::request::{By, Request};
use crate::incubator::{CreationHandle, Initial, SharedCreation};
#[cfg(feature = "js")]
use crate::js::obj_to_u64;
use crate::value::Value;
use crate::{LjosObject, WriteKind, ljos_impl};

/// `Component.Status`, as far as an incubator has one.
mod status {
    pub const READY: i32 = 1;
    pub const LOADING: i32 = 2;
    pub const ERROR: i32 = 3;
}

/// `Qt.Synchronous`; anything else is asynchronous, the default.
const SYNCHRONOUS: f64 = 1.0;

/// What `incubateObject` returns. In no module: QML cannot name it.
#[derive(Default, LjosObject)]
#[ljos(name = "ComponentIncubator", extends = QtObject, plain_object)]
pub struct Incubator {
    #[ljos(base)]
    pub base: QtObject,
    #[ljos(notify, readonly)]
    pub status: i32,
    #[ljos(notify, readonly)]
    pub object: Option<ObjectId>,
    #[ljos(skip)]
    job: Option<(SharedCreation, CreationHandle)>,
    /// The incubator as scripts see it, held while its object is being
    /// made: what keeps it then, and where `onStatusChanged` is.
    #[ljos(skip)]
    face: Option<Face>,
}

/// What holds the incubator for scripts. Without the JS engine no script
/// sees it, so there is none.
#[cfg(feature = "js")]
type Face = ljos_js::JsRef;
#[cfg(not(feature = "js"))]
type Face = crate::js::NoScriptValue;

#[cfg(feature = "js")]
/// What a script assigns the function to that is called with the status
/// when it changes.
const ON_STATUS_CHANGED: &str = "onStatusChanged";

impl core::fmt::Debug for Incubator {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Incubator")
            .field("status", &self.status)
            .field("object", &self.object)
            .finish_non_exhaustive()
    }
}

#[ljos_impl]
impl Incubator {
    /// Makes what is left of the object before it returns. Nothing
    /// happens when the incubation is done, or when it is the object
    /// being made that asks.
    #[ljos(invokable, name = "forceCompletion")]
    fn force_completion(cx: &Cx) {
        let job = cx
            .engine
            .with(cx.this, |i: &Incubator| i.job.clone())
            .ok()
            .flatten();
        if let Some((job, _)) = job {
            job.force();
        }
    }
}

/// The incubations that are still running, for [`Engine::is_half_made`].
#[derive(Default)]
struct Running {
    handles: RefCell<Vec<CreationHandle>>,
    /// Those a reload is to make again once they are made
    /// ([`Engine::finish_scripted_incubations`]).
    scripted: RefCell<Vec<(CreationHandle, SharedCreation)>>,
}

impl Engine {
    /// `component.incubateObject(parent, properties, mode)`: the
    /// incubator.
    pub(crate) fn incubate_object(
        &self,
        component: ObjectId,
        parent: Option<ObjectId>,
        props: Vec<(String, Value)>,
        synchronous: bool,
    ) -> Result<ObjectId, EngineError> {
        let inc = self.create_native_incomplete(Incubator::default(), None)?;
        self.give_to_script(inc);
        self.write_internal(
            inc,
            Incubator::STATUS.index,
            status::LOADING.into(),
            WriteKind::Initial,
        )?;
        let how = Initial::incubated_here(self, &props);
        let req = Request::component(component)
            .parent(parent)
            .props(props, how)
            .by(By::Script);
        if synchronous {
            let made = self.make(req).map(|(obj, _)| obj);
            self.incubated(inc, &made);
            return Ok(inc);
        }
        let owner = parent.map_or(APPLICATION_PROC, |p| self.proc_for(p));
        let (job, handle) = self.make_later(req, Lane::Visible, owner);
        // Made later, it is kept for a reload as one made at once is.
        let recorded = job.kept_for_reload();
        let (job, shared) = job.on_done(move |e, made| e.incubated(inc, made)).shared();
        let running = self.extension::<Running>();
        running.handles.borrow_mut().push(handle.clone());
        if recorded {
            running
                .scripted
                .borrow_mut()
                .push((handle.clone(), shared.clone()));
        }
        #[cfg(feature = "js")]
        let face = self.run_js("incubator", |s| {
            Ok(s.keep(s.wrapper(obj_to_u64(inc))?.into_value()))
        });
        #[cfg(not(feature = "js"))]
        let face = None;
        self.with_mut(inc, |i: &mut Incubator| {
            i.job = Some((shared, handle));
            i.face = face;
        })?;
        self.incubate(job);
        Ok(inc)
    }

    /// Makes now what is left of each incubation a script asked for that a
    /// reload would make again. A reload that makes the tree anew reads
    /// what scripts made from the objects they were given; one still being
    /// made has none yet, and would be finished under the old tree after it.
    pub(crate) fn finish_scripted_incubations(&self) {
        let jobs: Vec<SharedCreation> = self
            .extension::<Running>()
            .scripted
            .borrow()
            .iter()
            .filter(|(h, _)| !h.is_done())
            .map(|(_, job)| job.clone())
            .collect();
        for job in jobs {
            job.force();
        }
    }

    /// Publishes what an incubation made, or that it could not.
    fn incubated(&self, inc: ObjectId, made: &Result<ObjectId, EngineError>) {
        let running = self.extension::<Running>();
        running.handles.borrow_mut().retain(|h| !h.is_done());
        running.scripted.borrow_mut().retain(|(h, _)| !h.is_done());
        // Whoever left the half-made object out looks again.
        if let Ok(obj) = made {
            self.let_scripts_destroy(*obj);
            let listeners = self.inner.incubated_listeners.borrow().clone();
            for l in listeners {
                l(self, *obj);
            }
        }
        if !self.is_alive(inc) {
            // Nobody can reach what was made.
            if let Ok(obj) = made {
                self.destroy(*obj);
            }
            return;
        }
        // From here on only a script keeps the incubator.
        let face = self
            .with_mut(inc, |i: &mut Incubator| {
                i.job = None;
                i.face.take()
            })
            .ok()
            .flatten();
        let status = match made {
            Ok(obj) => {
                let _ = self.write_internal(
                    inc,
                    Incubator::OBJECT.index,
                    Value::Object(*obj),
                    WriteKind::Imperative,
                );
                status::READY
            }
            // Qt says nothing of a required property left out, nor of a
            // member given to no object: the incubator's status is all the
            // script is told. Nor of a tree let go while the object was
            // made of a component in it: a component that is asked after
            // that is refused with a warning before there is an incubator.
            Err(
                EngineError::RequiredNotSet(_)
                | EngineError::NullMember(_)
                | EngineError::InvalidContext,
            ) => status::ERROR,
            Err(e) => {
                self.warn(format!("Component.incubateObject: {e}"));
                status::ERROR
            }
        };
        let _ = self.write_internal(
            inc,
            Incubator::STATUS.index,
            status.into(),
            WriteKind::Imperative,
        );
        #[cfg(feature = "js")]
        {
            let callback = face.and_then(|face| {
                self.run_js("incubator", |s| {
                    let f = s.get_field(&face, ON_STATUS_CHANGED)?;
                    Ok(self.js_to_value(s, f, &TypeTag::Var))
                })
            });
            if let Some(callback @ Value::Js(_)) = callback {
                let _origin = self.origin(Some(inc));
                self.call_js(&callback, &[status.into()]);
            }
        }
        #[cfg(not(feature = "js"))]
        let _ = face;
    }

    /// Whether any incubation is running: the cheap question to ask before
    /// [`Engine::is_half_made`] of many objects.
    pub fn has_half_made(&self) -> bool {
        let running = self.extension::<Running>();
        let mut handles = running.handles.borrow_mut();
        // One called off ends without anybody being told.
        handles.retain(|h| !h.is_done());
        !handles.is_empty()
    }

    /// Calls `f` with the root of each incubation that ends whole: whoever
    /// left it out while it was half made ([`Engine::is_half_made`]) looks
    /// again.
    pub fn on_incubated(&self, f: impl Fn(&Engine, ObjectId) + 'static) {
        self.inner.incubated_listeners.borrow_mut().push(Rc::new(f));
    }

    /// Whether `obj` is the root of an incubation that is not done: it is
    /// in the tree already, half applied, and must not be shown.
    pub fn is_half_made(&self, obj: ObjectId) -> bool {
        let running = self.extension::<Running>();
        let handles = running.handles.borrow();
        !handles.is_empty() && handles.iter().any(|h| h.half_made() == Some(obj))
    }
}

/// `Component.incubateObject` as the method sees it.
pub(crate) fn incubate_object(cx: &Cx, parent: Value, props: Value, mode: Value) -> Value {
    let e = cx.engine;
    if e.component_refuses(cx.this, Asked::Incubated) {
        e.warn("QQmlComponent: Component is not ready".to_owned());
        return Value::Null;
    }
    let props = e.js_initial_values(&props);
    // As `createObject` asks it.
    if e.past_making(cx.this) {
        e.warn(EngineError::InvalidContext.to_string());
        return Value::Null;
    }
    let synchronous =
        !matches!(mode, Value::Undefined | Value::Null) && mode.to_number() == SYNCHRONOUS;
    // A group (`rect.border`) is a parent too.
    let parent = e.typed(parent, &TypeTag::Object(None)).as_object();
    match e.incubate_object(cx.this, parent, props, synchronous) {
        Ok(inc) => Value::Object(inc),
        Err(err) => {
            e.warn(format!("Component.incubateObject: {err}"));
            Value::Null
        }
    }
}
