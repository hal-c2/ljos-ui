use std::{cell::RefCell, rc::Rc};

use rquickjs::{Ctx, Exception, qjs};

use crate::{JsRef, JsValue, Scope};

/// Identifies a registered host type (a prototype with accessors).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HostTypeId(pub(crate) u32);

/// One accessor property on a host type. `id` is opaque to this crate and is
/// handed back to [`HostObjects`]; the Engine uses its own property index.
#[derive(Debug, Clone)]
pub struct PropDef {
    pub name: String,
    pub id: u32,
    /// Without a setter, assignment throws a `TypeError` in strict code.
    pub writable: bool,
    /// Read and written by its name, but neither listed nor the object's
    /// own: a part of a group (`anchors.margins`), which the group lists.
    pub part: bool,
}

/// One method on a host type.
#[derive(Debug, Clone, Default)]
pub struct MethodDef {
    pub name: String,
    pub id: u32,
    /// The arguments it takes by copy, by position (bit 0 the first): an
    /// object or an array in one crosses as what [`Scope::copy_of`] makes
    /// of it, and holds nothing of the script's.
    ///
    /// [`Scope::copy_of`]: crate::Scope::copy_of
    pub copied: u32,
    /// The object's own, but not listed: what every object is given
    /// (`destroy`) beside the members its type declares.
    pub hidden: bool,
}

/// One signal on a host type. JS reads it as a function: calling it emits,
/// and it has `connect` and `disconnect` methods.
#[derive(Debug, Clone)]
pub struct SignalDef {
    pub name: String,
    pub id: u32,
}

/// The shape of one QML type as JS sees it. One prototype per type keeps the
/// QuickJS shapes stable (section 9.2).
#[derive(Debug, Clone, Default)]
pub struct TypeDef {
    pub name: String,
    pub props: Vec<PropDef>,
    pub methods: Vec<MethodDef>,
    pub signals: Vec<SignalDef>,
    /// Prints as a plain object (`[object Object]`), not as a QObject.
    pub plain: bool,
    /// The type whose prototype's entries this one's is given, listed
    /// before its own: only what differs is given here.
    pub base: Option<HostTypeId>,
    /// One of a fixed set of types, each registered once and never let go,
    /// so making it is no dispatch's share of the heap
    /// (`JsConfig::dispatch_heap_share`). Never set for a type a script can
    /// cause more of: one declared in QML, or made from names a script
    /// gives.
    pub engine_owned: bool,
    /// The names that are not one member to every script: each read or
    /// write of one asks [`HostObjects::seen`]. Those of its base are
    /// among them.
    pub shadowed: Vec<String>,
}

/// What a name of [`TypeDef::shadowed`] is to a script ([`HostObjects::seen`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// The module is none of the program's own files: whoever called it is
    /// who asks.
    Elsewhere,
    /// What the type has by the name.
    AsEveryone,
    /// This property, whatever the type has by the name.
    Property { id: u32, writable: bool },
}

/// Failure of a host callback.
#[derive(Debug, thiserror::Error)]
pub enum HostError {
    /// Becomes a JS `Error` with this message thrown at the access site.
    #[error("{0}")]
    Message(String),
    /// Becomes a JS `TypeError` with this message.
    #[error("{0}")]
    Type(String),
    /// Becomes a JS `RangeError` with this message.
    #[error("{0}")]
    Range(String),
    /// A JS-side failure (typically `scope.call(..)?`) passed through. The
    /// pending JS exception is kept intact, so the original error and stack
    /// reach the outer `enter`.
    #[error("JS error: {0}")]
    Js(#[from] rquickjs::Error),
    /// The heap had no room: QuickJS's own out-of-memory error is thrown,
    /// so the run is judged to have run out, not to have thrown.
    #[error("out of memory")]
    OutOfMemory,
}

impl HostError {
    pub fn msg(m: impl Into<String>) -> Self {
        Self::Message(m.into())
    }

    pub fn type_error(m: impl Into<String>) -> Self {
        Self::Type(m.into())
    }

    pub(crate) fn into_js(self, ctx: &Ctx<'_>) -> rquickjs::Error {
        match self {
            Self::Message(m) => Exception::throw_message(ctx, &m),
            Self::Type(m) => Exception::throw_type(ctx, &m),
            Self::Range(m) => Exception::throw_range(ctx, &m),
            Self::Js(e) => e,
            Self::OutOfMemory => {
                // SAFETY: a live context, entered for the call.
                unsafe { rquickjs::qjs::JS_ThrowOutOfMemory(ctx.as_raw().as_ptr()) };
                rquickjs::Error::Exception
            }
        }
    }
}

/// A value [`HostObjects::get_plain`] and [`HostObjects::set_plain`]
/// pass: one QuickJS holds with no reference, or a text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlainValue {
    /// As [`crate::JsValue::Number`].
    Number(f64),
    /// As [`crate::JsValue::Double`].
    Double(f64),
    Bool(bool),
    /// A text, which `get_plain` gave to the reader it was handed. Never
    /// written with `set_plain`.
    Text,
}

/// What a script reads for a method of an object
/// ([`HostObjects::method_face`]).
#[derive(Debug)]
pub enum MethodFace<'js> {
    /// A function of the script's own to call instead, usually made with
    /// [`Scope::direct_method`]. The object keeps it.
    Direct(rquickjs::Function<'js>),
    /// A function that calls [`HostObjects::call`]. `keep`: the object
    /// keeps it; otherwise the next read asks again.
    Call { keep: bool },
}

/// What the Engine implements so that JS accessors reach the object store.
///
/// Methods take `&self` because they run while the Engine is mid-dispatch;
/// implementations use interior mutability. They must not call
/// [`crate::JsHost`] methods; to run JS from a callback use the [`Scope`],
/// which re-enters the already-locked context (re-entrancy is supported and
/// tested).
///
/// The host is stored as `Rc<dyn HostObjects>`. If the implementor can reach
/// the `JsHost` (it normally lives inside the Engine that owns it), give it a
/// `Weak` back-reference to avoid a cycle.
pub trait HostObjects {
    /// The type of object `obj`, used to pick a prototype when JS first sees
    /// it. `None` for dead objects; an error when its type could not be
    /// made for scripts, [`HostError::OutOfMemory`] when the heap had no
    /// room for it, so the run that met the object is told it ran out.
    fn type_of(&self, obj: u64) -> Result<Option<HostTypeId>, HostError>;

    fn get<'js>(&self, scope: &Scope<'js>, obj: u64, prop: u32) -> Result<JsValue, HostError>;

    /// [`get`](Self::get) for a property that holds a number, a bool or a
    /// text, when the host can tell without the script's scope; `None`
    /// reads it with [`get`](Self::get). A text is handed to `text` rather
    /// than copied, and read as [`PlainValue::Text`]. It runs no script.
    fn get_plain(&self, _obj: u64, _prop: u32, _text: &mut dyn FnMut(&str)) -> Option<PlainValue> {
        None
    }

    fn set<'js>(
        &self,
        scope: &Scope<'js>,
        obj: u64,
        prop: u32,
        value: JsValue,
    ) -> Result<(), HostError>;

    /// [`set`](Self::set) of a number or a bool, when the host can do it
    /// without the script's scope; `None` writes it with
    /// [`set`](Self::set) instead, as though this had not been called.
    fn set_plain(
        &self,
        _obj: u64,
        _prop: u32,
        _value: PlainValue,
    ) -> Option<Result<(), HostError>> {
        None
    }

    /// The type a script names `obj` by, as a number of the host's own:
    /// what a type attached and a singleton are written with the name of
    /// their type (`ListView.view`, `Theme.base`), and the type's keys are
    /// read off the same name. `None` for any other object. Asked where a
    /// script reads or writes a name `obj` does not have; it runs no script.
    fn named_type(&self, _obj: u64) -> Option<u32> {
        None
    }

    /// What stands for the type `ty` ([`named_type`](Self::named_type)) in
    /// a script. An object named by the type has that value's own entries
    /// beside its own members, which come first.
    fn type_statics<'js>(&self, _scope: &Scope<'js>, _ty: u32) -> Option<JsRef> {
        None
    }

    /// What a script gets for the list a [`JsRef::list`] holds: the value
    /// a read of the property gives it, with nothing of the list read.
    fn held_list<'js>(&self, _scope: &Scope<'js>, obj: u64, prop: u32) -> JsValue {
        JsValue::LiveList { obj, prop }
    }

    /// What `name` is off `obj` where the script file `script` (its
    /// module's name, or a script's address) has it in scope: what the type
    /// of that name attaches to `obj`, as `item[key]` reads it with a `key`
    /// that says `Layout`, and in a `.qml` file any other type, `Qt`, or
    /// the name of an import. Asked where a script reads a name `obj` does
    /// not have that starts with a capital. `None` for any other name, and
    /// nothing is attached for it.
    fn attached_named<'js>(
        &self,
        _scope: &Scope<'js>,
        _obj: u64,
        _name: &str,
        _script: &str,
    ) -> Option<JsValue> {
        None
    }

    /// The object that the script's own object `r` stands for, where the
    /// host has made one that is no wrapper (`rect.border`, which reads as
    /// an object to a script). `None` for any other.
    fn object_stood_for<'js>(&self, _scope: &Scope<'js>, _r: &JsRef) -> Option<u64> {
        None
    }

    /// What a script has for `obj` in place of a wrapper: the script's
    /// object that [`object_stood_for`](Self::object_stood_for) gives `obj`
    /// for. `None` for an object scripts reach by a wrapper.
    fn stands_for<'js>(&self, _scope: &Scope<'js>, _obj: u64) -> Option<JsRef> {
        None
    }

    /// How many entries the list the property `prop` of `obj` holds has
    /// now, for a script's [`JsValue::LiveList`] of it; 0 once the object
    /// is gone. A read, which a binding follows.
    fn list_len(&self, _obj: u64, _prop: u32) -> u32 {
        0
    }

    /// Entry `index` of that list; `None` past its end.
    fn list_entry(&self, _obj: u64, _prop: u32, _index: u32) -> Option<JsValue> {
        None
    }

    /// A script put `item`, an object or `null`, at the end of that list
    /// (`push`).
    fn list_append<'js>(
        &self,
        _scope: &Scope<'js>,
        _obj: u64,
        _prop: u32,
        _item: JsValue,
    ) -> Result<(), HostError> {
        Ok(())
    }

    /// A `push` gave that list items it did not take, or had already.
    fn list_left_some_out(&self, _obj: u64, _prop: u32) {}

    /// A script set that list's length to `len`, which is shorter than
    /// it: the entries after it go.
    fn list_truncate<'js>(
        &self,
        _scope: &Scope<'js>,
        _obj: u64,
        _prop: u32,
        _len: u32,
    ) -> Result<(), HostError> {
        Ok(())
    }

    /// A script set that list's length to `len`, which is longer than it.
    /// `false`, and nothing done, when the list holds no `null` to fill it
    /// with; a [`HostError::Range`] when it is longer than the host fills one.
    fn list_grow<'js>(
        &self,
        _scope: &Scope<'js>,
        _obj: u64,
        _prop: u32,
        _len: u32,
    ) -> Result<bool, HostError> {
        Ok(false)
    }

    /// Whether that list has its entries replaced ([`Self::list_replace`]).
    fn list_replaces(&self, _obj: u64, _prop: u32) -> bool {
        false
    }

    /// A script put `item` in the place of entry `index` of that list;
    /// anything but an object is a `null`. `false`, and nothing done, when
    /// the list does not have its entries replaced.
    fn list_replace<'js>(
        &self,
        _scope: &Scope<'js>,
        _obj: u64,
        _prop: u32,
        _index: u32,
        _item: JsValue,
    ) -> Result<bool, HostError> {
        Ok(false)
    }

    /// A script made the entries of that list those of `wanted` (`None` is a
    /// `null`), in that order (`sort`, `reverse`, `splice`). `false`, and
    /// nothing done, when the list has its entries replaced one after the
    /// other instead ([`Self::list_replace`]).
    fn list_arrange<'js>(
        &self,
        _scope: &Scope<'js>,
        _obj: u64,
        _prop: u32,
        _wanted: &[Option<u64>],
    ) -> Result<bool, HostError> {
        Ok(false)
    }

    fn call<'js>(
        &self,
        scope: &Scope<'js>,
        obj: u64,
        method: u32,
        args: Vec<JsValue>,
    ) -> Result<JsValue, HostError>;

    /// What a script reads for `obj.method`, the first time it reads it.
    fn method_face<'js>(&self, _scope: &Scope<'js>, _obj: u64, _method: u32) -> MethodFace<'js> {
        MethodFace::Call { keep: true }
    }

    /// What `name`, one of the names `obj`'s type is
    /// [shadowed](TypeDef::shadowed) by, is to code of the module `module`.
    /// This is called from C between a script's steps: it runs no script.
    fn seen(&self, _obj: u64, _name: &str, _module: &str) -> Seen {
        Seen::AsEveryone
    }

    /// A [`MethodFace::Direct`] method of `obj` threw out to the script
    /// that called it. The heap may be what is full, and this is called
    /// from C: it neither runs script nor panics.
    fn threw_out(&self, _obj: u64) {}

    /// The class `obj` prints as, where that is not its type's name: one
    /// type may stand for what several attach to an object.
    fn class_of(&self, _obj: u64) -> Option<String> {
        None
    }

    /// `obj.signal(args)` from JS.
    fn emit<'js>(
        &self,
        _scope: &Scope<'js>,
        _obj: u64,
        _signal: u32,
        _args: &[JsValue],
    ) -> Result<(), HostError> {
        Err(HostError::msg("this host does not support signals"))
    }

    /// `obj.signal.connect(args)`: usually one function, or an object and
    /// one of its methods.
    fn connect<'js>(
        &self,
        _scope: &Scope<'js>,
        _obj: u64,
        _signal: u32,
        _args: &[JsValue],
    ) -> Result<(), HostError> {
        Err(HostError::msg("this host does not support signals"))
    }

    /// `obj.signal.disconnect(args)`, with what was given to `connect`.
    fn disconnect<'js>(
        &self,
        _scope: &Scope<'js>,
        _obj: u64,
        _signal: u32,
        _args: &[JsValue],
    ) -> Result<(), HostError> {
        Err(HostError::msg("this host does not support signals"))
    }

    /// Whether an array a script gives this host (assigned to a property,
    /// passed to a method or a signal, returned from a function Rust
    /// called) crosses as a [`crate::JsValue::Handle`] to the script's own
    /// array instead of a copy of its entries. A host that says yes keeps
    /// the array's identity and sees what the script changes in it later;
    /// it reads the entries with [`Scope::array_items`].
    fn arrays_by_reference(&self) -> bool {
        false
    }

    /// A JS-owned wrapper (see [`Scope::new_owned`]) was garbage collected,
    /// or the wrapper of an object whose Engine-owned wrapper was dropped
    /// ([`crate::JsHost::drop_wrapper`]). Called between runs, never from inside
    /// the collector, so the Engine may destroy the object here.
    fn released(&self, _obj: u64) {}

    /// [`HostObjects::released`] for all the wrappers one collection
    /// freed, for a host that has work to do once for all of them.
    fn released_many(&self, objs: &[u64]) {
        for obj in objs {
            self.released(*obj);
        }
    }

    /// A run ended with promise jobs queued (a `then` callback, the rest
    /// of an `async` function), or a [`crate::JsHost::pump_jobs`] ran out
    /// of time before they were done. Called between runs. Nothing runs
    /// them unless the host schedules a pump: this is its cue, so that a
    /// host asleep is woken only when there is a job.
    fn jobs_queued(&self) {}
}

/// What a wrapper object holds: QuickJS's class of its own
/// ([`register_wrapper_class`]), with this boxed as its opaque. Its `Drop`
/// is the finaliser: QuickJS frees it from inside the collector where
/// running Rust callbacks (or JS) is not allowed, so it only queues the id.
pub(crate) struct HostWrapper {
    pub(crate) id: u64,
    /// Where its collection is told. The cache keeps an Engine-owned
    /// wrapper alive, so it is collected only once the cache dropped it.
    /// None for a second wrapper of the object, one made for a name or a
    /// view ([`HostWrapper::is_view`]).
    pub(crate) release_queue: Option<Rc<RefCell<Vec<u64>>>>,
    /// Its type's names, which it answers for (host/answer.rs).
    pub(crate) listing: Option<Rc<crate::host::Listing>>,
}

impl HostWrapper {
    /// The type a script named the object by, for a wrapper made with
    /// [`Scope::named_wrapper`](crate::Scope::named_wrapper); the object's
    /// own wrapper asks the host ([`HostObjects::named_type`]).
    pub(crate) fn named(&self) -> Option<u32> {
        self.listing.as_ref()?.named
    }

    /// Whether it is a view of the object, made with
    /// [`Scope::wrap_as`](crate::Scope::wrap_as): what a script reads bare
    /// names on, and never a value it gets.
    pub(crate) fn is_view(&self) -> bool {
        self.release_queue.is_none() && self.named().is_none()
    }
}

impl Drop for HostWrapper {
    fn drop(&mut self) {
        if let Some(q) = &self.release_queue {
            // Draining uses `mem::take` and runs no JS while borrowed, so a
            // finaliser can never observe the queue borrowed.
            q.borrow_mut().push(self.id);
        }
    }
}

/// The flags of an object's own property, or -1 for a name it does not own.
pub(crate) type OwnFlags =
    unsafe extern "C" fn(*mut qjs::JSContext, qjs::JSValue, qjs::JSAtom) -> std::ffi::c_int;

/// What an object is as the `this` of a script's function: a reference of
/// its own, or an exception.
pub(crate) type AsThis = unsafe extern "C" fn(*mut qjs::JSContext, qjs::JSValue) -> qjs::JSValue;

// Ljós's patches to the vendored quickjs.c (vendor/QUICKJS.md).
unsafe extern "C" {
    pub(crate) fn JS_SetClassOwnFlags(
        rt: *mut qjs::JSRuntime,
        class: qjs::JSClassID,
        own_flags: OwnFlags,
    );
    pub(crate) fn JS_GetAtomStart(ctx: *mut qjs::JSContext, atom: qjs::JSAtom) -> std::ffi::c_int;
    pub(crate) fn JS_KeepsProperty(obj: qjs::JSValue, prop: qjs::JSAtom) -> std::ffi::c_int;
    pub(crate) fn JS_SetComparedAsFirst(obj: qjs::JSValue) -> bool;
    fn JS_SetClassThis(rt: *mut qjs::JSRuntime, class: qjs::JSClassID, as_this: AsThis);
}

/// Registers the wrappers' class in `rt` and gives its id.
///
/// A class of its own rather than an rquickjs class: rquickjs gives every
/// Rust class one QuickJS class id and tells them apart by a table, two
/// lookups per access; here `JS_GetOpaque` with the id is the whole check.
///
/// `exotic` answers for the wrappers' properties; QuickJS keeps the
/// pointer and never writes through it. `own_flags` says which are an
/// object's own, `as_this` what a function called on one has as `this`.
///
/// # Safety
/// `rt` is a live runtime.
pub(crate) unsafe fn register_wrapper_class(
    rt: *mut qjs::JSRuntime,
    exotic: &'static qjs::JSClassExoticMethods,
    own_flags: OwnFlags,
    as_this: AsThis,
) -> Option<qjs::JSClassID> {
    let mut id: qjs::JSClassID = 0;
    let def = qjs::JSClassDef {
        class_name: c"LjosHostObject".as_ptr(),
        finalizer: Some(finalize_wrapper),
        gc_mark: None,
        call: None,
        exotic: std::ptr::from_ref(exotic).cast_mut(),
    };
    // SAFETY: as the caller's; QuickJS copies the definition.
    unsafe {
        qjs::JS_NewClassID(rt, &raw mut id);
        if qjs::JS_NewClass(rt, id, &raw const def) != 0 {
            return None;
        }
        JS_SetClassOwnFlags(rt, id, own_flags);
        JS_SetClassThis(rt, id, as_this);
        Some(id)
    }
}

unsafe extern "C" fn finalize_wrapper(_rt: *mut qjs::JSRuntime, val: qjs::JSValue) {
    let mut class = 0;
    // SAFETY: QuickJS finalises only objects of the class, whose opaque is
    // the box `new_wrapper` made, or null.
    unsafe {
        let p = qjs::JS_GetAnyOpaque(val, &raw mut class).cast::<HostWrapper>();
        if !p.is_null() {
            drop(Box::from_raw(p));
        }
    }
}

/// A new wrapper of `class` over `proto`, holding `w`.
///
/// # Safety
/// `ctx` is live and entered, `class` is [`register_wrapper_class`]'s id
/// in its runtime.
pub(crate) unsafe fn new_wrapper(
    ctx: *mut qjs::JSContext,
    class: qjs::JSClassID,
    proto: qjs::JSValue,
    w: HostWrapper,
) -> Option<qjs::JSValue> {
    // SAFETY: as the caller's; the object owns the box from here.
    unsafe {
        let o = qjs::JS_NewObjectProtoClass(ctx, proto, class);
        if qjs::JS_IsException(o) {
            return None;
        }
        qjs::JS_SetOpaque(o, Box::into_raw(Box::new(w)).cast());
        Some(o)
    }
}

/// The id of the object `v` wraps, if it is a wrapper of `class`.
///
/// # Safety
/// `class` is [`register_wrapper_class`]'s id in `v`'s runtime.
pub(crate) unsafe fn wrapper_id(class: qjs::JSClassID, v: qjs::JSValue) -> Option<u64> {
    // SAFETY: the opaque of the class is a live `HostWrapper`.
    unsafe {
        let p = qjs::JS_GetOpaque(v, class).cast::<HostWrapper>();
        (!p.is_null()).then(|| (*p).id)
    }
}

/// The type the wrapper `v` was made for the name of
/// ([`HostWrapper::named`]).
///
/// # Safety
/// As [`wrapper_id`].
pub(crate) unsafe fn wrapper_named(class: qjs::JSClassID, v: qjs::JSValue) -> Option<u32> {
    // SAFETY: as in `wrapper_id`.
    unsafe {
        let p = qjs::JS_GetOpaque(v, class).cast::<HostWrapper>();
        if p.is_null() { None } else { (*p).named() }
    }
}
