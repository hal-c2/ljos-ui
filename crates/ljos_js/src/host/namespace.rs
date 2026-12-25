//! A global object with a great many constants ([`JsHost::set_namespace`]),
//! as Qt's `Qt` is: every constant is an own property of it, and no listing
//! has one. `Object.keys` gives what the object does, not a thousand names
//! of numbers, and says so of the constants alone.
//!
//! The constants are ordinary properties, so that reading one costs what
//! any object's property does: the class is exotic only for what QuickJS
//! asks a class after an object's own properties, and for the names the
//! class says are its own (`JS_SetClassOwnFlags`), which no listing takes
//! from the object. A constant stays what it is: a write, a definition and
//! a `delete` of one are done without an error and change nothing, as on
//! Qt.
//!
//! An object made *over* one has everything the first has, as its own and
//! in the first's order, and members of its own in place of some. It is for
//! a file whose members know the file.

use std::cell::RefCell;
use std::ffi::c_int;
use std::mem::MaybeUninit;

use rquickjs::function::Rest;
use rquickjs::{Exception, Function, Object, Value, qjs};

use super::{JsHost, Scope, raw_number};
use crate::JsFault;
use crate::objects::JS_SetClassOwnFlags;

/// The names of a namespace that are in no listing, sorted: its opaque. An
/// object made over one has none.
type Unlisted = RefCell<Vec<qjs::JSAtom>>;

/// Registers the class in `rt` and gives its id.
///
/// # Safety
/// `rt` is a live runtime.
pub(super) unsafe fn register(rt: *mut qjs::JSRuntime) -> Option<qjs::JSClassID> {
    let mut id: qjs::JSClassID = 0;
    let def = qjs::JSClassDef {
        class_name: c"Object".as_ptr(),
        finalizer: Some(finalize),
        gc_mark: None,
        call: None,
        // QuickJS keeps the pointer and never writes through it.
        exotic: (&raw const EXOTIC).cast_mut(),
    };
    // SAFETY: as the caller's; QuickJS copies the definition.
    unsafe {
        qjs::JS_NewClassID(rt, &raw mut id);
        if qjs::JS_NewClass(rt, id, &raw const def) != 0 {
            return None;
        }
        JS_SetClassOwnFlags(rt, id, own_flags);
        Some(id)
    }
}

static EXOTIC: qjs::JSClassExoticMethods = qjs::JSClassExoticMethods {
    get_own_property: Some(own),
    get_own_property_names: Some(names),
    delete_property: Some(delete),
    define_own_property: Some(define),
    has_property: None,
    get_property: Some(get),
    set_property: None,
};

/// What `obj` is: a namespace with its unlisted names, or an object over
/// one.
enum Kind {
    /// Whether `obj`'s own property of the name asked is unlisted.
    Namespace { unlisted: bool },
    /// The namespace, which is `obj`'s prototype, and whether the name is
    /// unlisted there.
    Over { base: qjs::JSValue, unlisted: bool },
    /// Over something else by now: a script gave it another prototype.
    Neither,
}

/// Whether `atom` is among the unlisted names of the namespace `obj`, or
/// nothing where `obj` is none.
///
/// # Safety
/// `obj` is a live value.
unsafe fn unlisted(class: qjs::JSClassID, obj: qjs::JSValue, atom: qjs::JSAtom) -> Option<bool> {
    // SAFETY: the opaque of the class is a live `Unlisted`, or null.
    unsafe {
        let names = qjs::JS_GetOpaque(obj, class).cast::<Unlisted>();
        (!names.is_null()).then(|| (*names).borrow().binary_search(&atom).is_ok())
    }
}

/// # Safety
/// A live context and an object of the class: QuickJS calls the class's
/// methods only with one.
unsafe fn kind(ctx: *mut qjs::JSContext, obj: qjs::JSValue, atom: qjs::JSAtom) -> Kind {
    // SAFETY: as the caller's. The prototype is alive while `obj` is, so
    // the reference taken of it is let go at once.
    unsafe {
        let class = qjs::JS_GetClassID(obj);
        if let Some(unlisted) = unlisted(class, obj, atom) {
            return Kind::Namespace { unlisted };
        }
        let base = qjs::JS_GetPrototype(ctx, obj);
        qjs::JS_FreeValue(ctx, base);
        match unlisted(class, base, atom) {
            Some(unlisted) => Kind::Over { base, unlisted },
            None => Kind::Neither,
        }
    }
}

/// The flags of a name the class answers for (`JS_SetClassOwnFlags`): an
/// unlisted one of a namespace, and every own one of the namespace an
/// object is over.
unsafe extern "C" fn own_flags(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
) -> c_int {
    // SAFETY: QuickJS calls with a live context and an object of the class;
    // the descriptor's values are owned.
    unsafe {
        match kind(ctx, obj, atom) {
            Kind::Namespace { unlisted: true } => qjs::JS_PROP_C_W_E as c_int,
            Kind::Namespace { unlisted: false } | Kind::Neither => -1,
            Kind::Over { base, .. } => {
                let mut d = MaybeUninit::<qjs::JSPropertyDescriptor>::uninit();
                if qjs::JS_GetOwnProperty(ctx, d.as_mut_ptr(), base, atom) <= 0 {
                    return -1;
                }
                let d = d.assume_init();
                for v in [d.value, d.getter, d.setter] {
                    qjs::JS_FreeValue(ctx, v);
                }
                d.flags & qjs::JS_PROP_C_W_E as c_int
            }
        }
    }
}

/// The own property `atom` of an object of the class that the object does
/// not keep, or that a write asks the class for.
unsafe extern "C" fn own(
    ctx: *mut qjs::JSContext,
    desc: *mut qjs::JSPropertyDescriptor,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
) -> c_int {
    // SAFETY: as in `own_flags`; `desc` is null or room for a descriptor.
    unsafe {
        match kind(ctx, obj, atom) {
            // Kept, so found before the class is asked again.
            Kind::Namespace { unlisted: true } => qjs::JS_GetOwnProperty(ctx, desc, obj, atom),
            Kind::Namespace { unlisted: false } | Kind::Neither => 0,
            Kind::Over { base, .. } => qjs::JS_GetOwnProperty(ctx, desc, base, atom),
        }
    }
}

/// The names of the class's: none of a namespace's, whose listed members
/// are ordinary ones, and all the listed ones of what an object is over.
unsafe extern "C" fn names(
    ctx: *mut qjs::JSContext,
    table: *mut *mut qjs::JSPropertyEnum,
    len: *mut u32,
    obj: qjs::JSValue,
) -> c_int {
    // SAFETY: as in `own_flags`; QuickJS frees the table and its atoms.
    unsafe {
        table.write(std::ptr::null_mut());
        len.write(0);
        match kind(ctx, obj, qjs::JS_ATOM_NULL as _) {
            Kind::Over { base, .. } => {
                let all = (qjs::JS_GPN_STRING_MASK | qjs::JS_GPN_SYMBOL_MASK) as c_int;
                qjs::JS_GetOwnPropertyNames(ctx, table, len, base, all)
            }
            Kind::Namespace { .. } | Kind::Neither => 0,
        }
    }
}

/// A read of a name the object does not keep. A constant read through an
/// object over a namespace is kept there, so that the next read of it finds
/// it as the namespace's own reads do: it never changes.
unsafe extern "C" fn get(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
    receiver: qjs::JSValue,
) -> qjs::JSValue {
    // SAFETY: as in `own_flags`; every value taken is given back or freed.
    unsafe {
        let kind = kind(ctx, obj, atom);
        let Kind::Over { base, unlisted } = kind else {
            return inherited(ctx, obj, atom, receiver);
        };
        // Kept alive while a getter of its runs.
        let base = qjs::JS_DupValue(ctx, base);
        let value = qjs::JS_GetProperty(ctx, base, atom);
        qjs::JS_FreeValue(ctx, base);
        if unlisted
            && !qjs::JS_IsException(value)
            && qjs::JS_VALUE_GET_TAG(value) != qjs::JS_TAG_OBJECT
        {
            let flags = (qjs::JS_PROP_C_W_E | qjs::JS_PROP_NO_EXOTIC) as c_int;
            let kept = qjs::JS_DupValue(ctx, value);
            if qjs::JS_DefinePropertyValue(ctx, obj, atom, kept, flags) < 0 {
                qjs::JS_FreeValue(ctx, value);
                return qjs::JS_EXCEPTION;
            }
        }
        value
    }
}

/// What `obj` has by `atom` from its prototypes, read as QuickJS reads it for
/// a class that answers no reads: an accessor (`__proto__`) is asked about
/// the object read, not about the prototype that has it.
///
/// # Safety
/// A live context, and live values, which are borrowed.
unsafe fn inherited(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
    receiver: qjs::JSValue,
) -> qjs::JSValue {
    // SAFETY: as the caller's; each prototype and what a descriptor holds
    // are owned, and are freed or given back.
    unsafe {
        let mut at = qjs::JS_GetPrototype(ctx, obj);
        while qjs::JS_VALUE_GET_TAG(at) == qjs::JS_TAG_OBJECT {
            let mut d = MaybeUninit::<qjs::JSPropertyDescriptor>::uninit();
            let found = qjs::JS_GetOwnProperty(ctx, d.as_mut_ptr(), at, atom);
            let next = qjs::JS_GetPrototype(ctx, at);
            qjs::JS_FreeValue(ctx, at);
            if found == 0 {
                at = next;
                continue;
            }
            qjs::JS_FreeValue(ctx, next);
            if found < 0 {
                return qjs::JS_EXCEPTION;
            }
            let d = d.assume_init();
            qjs::JS_FreeValue(ctx, d.setter);
            if d.flags & qjs::JS_PROP_GETSET as c_int == 0 {
                qjs::JS_FreeValue(ctx, d.getter);
                return d.value;
            }
            qjs::JS_FreeValue(ctx, d.value);
            if qjs::JS_VALUE_GET_TAG(d.getter) != qjs::JS_TAG_OBJECT {
                return qjs::JS_UNDEFINED;
            }
            let value = qjs::JS_Call(ctx, d.getter, receiver, 0, std::ptr::null_mut());
            qjs::JS_FreeValue(ctx, d.getter);
            return value;
        }
        if qjs::JS_IsException(at) {
            return at;
        }
        qjs::JS_UNDEFINED
    }
}

/// `Object.defineProperty`, and a write of a name the object does not keep:
/// an unlisted name stays what it is.
unsafe extern "C" fn define(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
    value: qjs::JSValue,
    getter: qjs::JSValue,
    setter: qjs::JSValue,
    flags: c_int,
) -> c_int {
    // SAFETY: as in `own_flags`; the values are borrowed, here and by the
    // call.
    unsafe {
        let mut flags = flags | qjs::JS_PROP_NO_EXOTIC as c_int;
        match kind(ctx, obj, atom) {
            Kind::Namespace { unlisted: true } | Kind::Over { unlisted: true, .. } => return 1,
            // In place of what the namespace has, so what the definition
            // does not say of it is as it is there: a write says only the
            // value.
            Kind::Over { .. } => {
                let was = own_flags(ctx, obj, atom);
                if was >= 0 {
                    let access = (qjs::JS_PROP_HAS_GET | qjs::JS_PROP_HAS_SET) as c_int;
                    for (has, is) in [
                        (qjs::JS_PROP_HAS_CONFIGURABLE, qjs::JS_PROP_CONFIGURABLE),
                        (qjs::JS_PROP_HAS_ENUMERABLE, qjs::JS_PROP_ENUMERABLE),
                        (qjs::JS_PROP_HAS_WRITABLE, qjs::JS_PROP_WRITABLE),
                    ] {
                        let of_a_value = is == qjs::JS_PROP_WRITABLE;
                        if flags & has as c_int == 0 && !(of_a_value && flags & access != 0) {
                            flags |= has as c_int | was & is as c_int;
                        }
                    }
                }
            }
            Kind::Namespace { unlisted: false } | Kind::Neither => {}
        }
        qjs::JS_DefineProperty(ctx, obj, atom, value, getter, setter, flags)
    }
}

/// `delete` of a name the class answers for: done, and it is still there.
unsafe extern "C" fn delete(
    _ctx: *mut qjs::JSContext,
    _obj: qjs::JSValue,
    _atom: qjs::JSAtom,
) -> c_int {
    1
}

unsafe extern "C" fn finalize(rt: *mut qjs::JSRuntime, val: qjs::JSValue) {
    let mut class = 0;
    // SAFETY: QuickJS finalises only objects of the class, whose opaque is
    // the box `Scope::namespace` made, or null.
    unsafe {
        let p = qjs::JS_GetAnyOpaque(val, &raw mut class).cast::<Unlisted>();
        if !p.is_null() {
            for atom in Box::from_raw(p).into_inner() {
                qjs::JS_FreeAtomRT(rt, atom);
            }
        }
    }
}

impl JsHost {
    /// Defines the global object `name` with `constants`: own properties
    /// that no listing has and that stay as they are. What is put on it
    /// after that is an ordinary member.
    ///
    /// Scripts are given two more globals. `unlist(...names)` makes members
    /// it has by then like its constants, and `over()` gives a new object
    /// that has all the namespace has, as its own, for members in place of
    /// some.
    pub fn set_namespace<'a>(
        &self,
        name: &str,
        constants: impl IntoIterator<Item = (&'a str, i64)>,
        unlist: &str,
        over: &str,
    ) -> Result<(), JsFault> {
        self.enter("set_namespace", self.cfg.load_slice, |scope| {
            scope.install_namespace(name, constants, unlist, over)
        })
    }
}

impl<'js> Scope<'js> {
    fn install_namespace<'a>(
        &self,
        name: &str,
        constants: impl IntoIterator<Item = (&'a str, i64)>,
        unlist: &str,
        over: &str,
    ) -> rquickjs::Result<()> {
        let object = self.namespace_object(None)?;
        let names = Box::into_raw(Box::<Unlisted>::default());
        // SAFETY: the context is entered; the object owns the box from here.
        unsafe { qjs::JS_SetOpaque(object.as_raw(), names.cast()) };
        let atoms = constants
            .into_iter()
            .map(|(name, value)| {
                let atom = self.atom(name)?;
                let flags = (qjs::JS_PROP_C_W_E | qjs::JS_PROP_NO_EXOTIC) as c_int;
                let ctx = self.ctx.as_raw().as_ptr();
                let value = raw_number(value as f64);
                // SAFETY: as above. The class does not own the name yet, so
                // it is defined, or written again when two tables have it.
                unsafe {
                    if qjs::JS_DefinePropertyValue(ctx, object.as_raw(), atom, value, flags) < 0 {
                        qjs::JS_FreeAtom(ctx, atom);
                        return Err(rquickjs::Error::Exception);
                    }
                }
                Ok(atom)
            })
            .collect::<Vec<_>>();
        self.unlist(&object, atoms)?;

        let globals = self.ctx.globals();
        // As the language's own globals are: writable, in no listing.
        globals.prop(
            name,
            rquickjs::object::Property::from(object)
                .writable()
                .configurable(),
        )?;
        let global = name.to_owned();
        let state = std::rc::Rc::downgrade(&self.state);
        let entered = move |ctx: rquickjs::Ctx<'js>| match state.upgrade() {
            Some(state) => Ok(Scope { ctx, state }),
            None => Err(Exception::throw_message(&ctx, "JS host was dropped")),
        };
        let (of, enter) = (global.clone(), entered.clone());
        let f = move |ctx: rquickjs::Ctx<'js>, names: Rest<String>| {
            let scope = enter(ctx)?;
            let object: Object<'js> = scope.ctx.globals().get(of.as_str())?;
            let atoms = names.0.iter().map(|n| scope.atom(n)).collect();
            scope.unlist(&object, atoms)
        };
        globals.set(unlist, Function::new(self.ctx.clone(), f)?)?;
        let f = move |ctx: rquickjs::Ctx<'js>| {
            let scope = entered(ctx)?;
            let base: Value<'js> = scope.ctx.globals().get(global.as_str())?;
            scope.namespace_object(Some(&base))
        };
        globals.set(over, Function::new(self.ctx.clone(), f)?)
    }

    /// A new object of the class: over `base`, or an empty one with what
    /// every object has.
    fn namespace_object(&self, base: Option<&Value<'js>>) -> rquickjs::Result<Object<'js>> {
        let plain = Object::new(self.ctx.clone())?;
        let object_proto = plain.get_prototype();
        let proto = match base {
            Some(base) => base.as_raw(),
            None => object_proto
                .as_ref()
                .map_or(qjs::JS_NULL, |proto| proto.as_raw()),
        };
        // SAFETY: the context is entered and the class is its runtime's; the
        // opaque of a new object is null.
        unsafe {
            let ctx = self.ctx.as_raw().as_ptr();
            let o = qjs::JS_NewObjectProtoClass(ctx, proto, self.state.namespace_class);
            if qjs::JS_IsException(o) {
                return Err(rquickjs::Error::Exception);
            }
            Object::from_value(Value::from_raw(self.ctx.clone(), o))
        }
    }

    /// The atom of `name`, which the caller frees.
    fn atom(&self, name: &str) -> rquickjs::Result<qjs::JSAtom> {
        let ctx = self.ctx.as_raw().as_ptr();
        // SAFETY: the context is entered; the text is copied.
        let atom = unsafe { qjs::JS_NewAtomLen(ctx, name.as_ptr().cast(), name.len() as _) };
        if atom == qjs::JS_ATOM_NULL {
            return Err(rquickjs::Error::Exception);
        }
        Ok(atom)
    }

    /// Adds `atoms`, taken, to the unlisted names of the namespace
    /// `object`, those of them it has.
    fn unlist(
        &self,
        object: &Object<'js>,
        atoms: Vec<rquickjs::Result<qjs::JSAtom>>,
    ) -> rquickjs::Result<()> {
        let ctx = self.ctx.as_raw().as_ptr();
        let raw = object.as_raw();
        // SAFETY: the context is entered; the opaque of the class is a live
        // `Unlisted`, or null, and no script runs while it is borrowed. An
        // atom not kept is freed.
        unsafe {
            let names = qjs::JS_GetOpaque(raw, self.state.namespace_class).cast::<Unlisted>();
            let mut failed = Ok(());
            let mut added = Vec::with_capacity(atoms.len());
            for atom in atoms {
                match atom {
                    Err(e) => failed = Err(e),
                    Ok(atom) => {
                        // A name it does not have would read as its own.
                        let had = !names.is_null()
                            && qjs::JS_GetOwnProperty(ctx, std::ptr::null_mut(), raw, atom) > 0;
                        if had {
                            added.push(atom);
                        } else {
                            qjs::JS_FreeAtom(ctx, atom);
                        }
                    }
                }
            }
            if names.is_null() {
                return failed;
            }
            let mut names = (*names).borrow_mut();
            names.append(&mut added);
            names.sort_unstable();
            // Two tables may name one constant; each held a reference.
            names.dedup_by(|a, b| {
                let same = a == b;
                if same {
                    qjs::JS_FreeAtom(ctx, *a);
                }
                same
            });
            failed
        }
    }
}
