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
//! A name can also be hidden and no more: a function in no listing, which a
//! script writes, defines and deletes as any member.
//!
//! An object made *over* one has everything the first has, as its own, and
//! members of its own in place of some. It is for a file whose members know
//! the file. What it answers for is what it does not keep itself: a member
//! put on it is an ordinary property in every way, a setter and a frozen one
//! too, and with that deleted it has the first's again. Its listings have
//! the first's members and then its own.

use std::cell::RefCell;
use std::ffi::c_int;
use std::mem::MaybeUninit;

use rquickjs::function::Rest;
use rquickjs::{Exception, Function, Object, Persistent, Value, qjs};

use super::{JsHost, Scope, raw_number};
use crate::JsFault;
use crate::objects::{JS_KeepsProperty, JS_SetClassOwnFlags};

/// A name of a namespace that is in no listing.
#[derive(Clone, Copy)]
struct Unlisted {
    atom: qjs::JSAtom,
    /// Whether it stays what it is, or is only hidden.
    constant: bool,
}

/// Those of a namespace, sorted by atom: its opaque. An object made over one
/// has none.
type Names = RefCell<Vec<Unlisted>>;

/// How a namespace has a name, if it does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Listing {
    /// As an ordinary member, or not at all.
    Listed,
    /// As a member no listing has.
    Hidden,
    /// As a constant.
    Constant,
}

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

/// What `obj` is: a namespace, or an object over one, and how the namespace
/// has the name asked.
enum Kind {
    Namespace(Listing),
    /// The namespace is `obj`'s prototype.
    Over {
        base: qjs::JSValue,
        listing: Listing,
    },
    /// Over something else by now: a script gave it another prototype.
    Neither,
}

/// How the namespace `obj` has `atom`, or nothing where `obj` is none.
///
/// # Safety
/// `obj` is a live value.
unsafe fn listing(class: qjs::JSClassID, obj: qjs::JSValue, atom: qjs::JSAtom) -> Option<Listing> {
    // SAFETY: the opaque of the class is a live `Names`, or null.
    let names = unsafe { qjs::JS_GetOpaque(obj, class).cast::<Names>().as_ref() }?;
    let names = names.borrow();
    Some(match names.binary_search_by_key(&atom, |n| n.atom) {
        Err(_) => Listing::Listed,
        Ok(at) if names[at].constant => Listing::Constant,
        Ok(_) => Listing::Hidden,
    })
}

/// # Safety
/// A live context and an object of the class: QuickJS calls the class's
/// methods only with one.
unsafe fn kind(ctx: *mut qjs::JSContext, obj: qjs::JSValue, atom: qjs::JSAtom) -> Kind {
    // SAFETY: as the caller's. The prototype is alive while `obj` is, so
    // the reference taken of it is let go at once.
    unsafe {
        let class = qjs::JS_GetClassID(obj);
        if let Some(listing) = listing(class, obj, atom) {
            return Kind::Namespace(listing);
        }
        let base = qjs::JS_GetPrototype(ctx, obj);
        qjs::JS_FreeValue(ctx, base);
        match listing(class, base, atom) {
            Some(listing) => Kind::Over { base, listing },
            None => Kind::Neither,
        }
    }
}

/// The own property `atom` of the namespace `base`, whose values the caller
/// frees with [`free`].
///
/// # Safety
/// A live context and value.
unsafe fn descriptor(
    ctx: *mut qjs::JSContext,
    base: qjs::JSValue,
    atom: qjs::JSAtom,
) -> Option<qjs::JSPropertyDescriptor> {
    let mut d = MaybeUninit::uninit();
    // SAFETY: as the caller's; filled in where the property is found.
    unsafe {
        (qjs::JS_GetOwnProperty(ctx, d.as_mut_ptr(), base, atom) > 0).then(|| d.assume_init())
    }
}

/// # Safety
/// A live context, and values that are owned and not used again.
unsafe fn free(ctx: *mut qjs::JSContext, d: &qjs::JSPropertyDescriptor) {
    for v in [d.value, d.getter, d.setter] {
        // SAFETY: as the caller's.
        unsafe { qjs::JS_FreeValue(ctx, v) };
    }
}

/// The flags of a member with `flags` that `obj` has and lists nowhere, or
/// has from the namespace it is over: `Object.freeze` finds the first in no
/// listing and stops the second by stopping `obj`, so on an object that
/// takes no more members either stays as it is.
///
/// # Safety
/// A live context and value.
unsafe fn flags_on(ctx: *mut qjs::JSContext, obj: qjs::JSValue, flags: c_int) -> c_int {
    // SAFETY: as the caller's; no proxy, so no script runs.
    if unsafe { qjs::JS_IsExtensible(ctx, obj) } > 0 {
        return flags;
    }
    flags & !((qjs::JS_PROP_WRITABLE | qjs::JS_PROP_CONFIGURABLE) as c_int)
}

/// The flags of a name the class answers for (`JS_SetClassOwnFlags`): an
/// unlisted one of a namespace, and every own one of the namespace an
/// object is over, unless the object keeps a member of its own by the name.
unsafe extern "C" fn own_flags(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
) -> c_int {
    let all = qjs::JS_PROP_C_W_E as c_int;
    // SAFETY: QuickJS calls with a live context and an object of the class;
    // the descriptor's values are owned.
    unsafe {
        match kind(ctx, obj, atom) {
            Kind::Namespace(Listing::Listed) | Kind::Neither => -1,
            Kind::Namespace(Listing::Hidden) => flags_on(ctx, obj, all),
            Kind::Namespace(Listing::Constant) => all,
            // Kept or not: `get` keeps one that was read.
            Kind::Over {
                listing: Listing::Constant,
                ..
            } => all,
            Kind::Over { .. } if JS_KeepsProperty(obj, atom) != 0 => -1,
            Kind::Over { base, .. } => {
                let Some(d) = descriptor(ctx, base, atom) else {
                    return -1;
                };
                free(ctx, &d);
                flags_on(ctx, obj, d.flags & all)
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
            Kind::Namespace(Listing::Listed) | Kind::Neither => 0,
            // Kept, so found before the class is asked again.
            Kind::Namespace(listing) => described(ctx, desc, obj, atom, obj, listing),
            Kind::Over { base, listing } => described(ctx, desc, obj, atom, base, listing),
        }
    }
}

/// The property `atom` of `at` as `obj` has it.
///
/// # Safety
/// As [`own`]'s, with `at` alive.
unsafe fn described(
    ctx: *mut qjs::JSContext,
    desc: *mut qjs::JSPropertyDescriptor,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
    at: qjs::JSValue,
    listing: Listing,
) -> c_int {
    // SAFETY: as the caller's.
    unsafe {
        let found = qjs::JS_GetOwnProperty(ctx, desc, at, atom);
        if found > 0
            && listing != Listing::Constant
            && let Some(d) = desc.as_mut()
        {
            d.flags = flags_on(ctx, obj, d.flags);
        }
        found
    }
}

/// Before a hidden member of a namespace that takes no more members is
/// written or deleted: makes it what `Object.freeze` would have, so that
/// QuickJS refuses it in its own words.
///
/// # Safety
/// A live context and a live namespace that has `atom`.
unsafe fn settle(ctx: *mut qjs::JSContext, obj: qjs::JSValue, atom: qjs::JSAtom) {
    // SAFETY: as the caller's; no value is given.
    unsafe {
        if qjs::JS_IsExtensible(ctx, obj) != 0 {
            return;
        }
        let Some(was) = descriptor(ctx, obj, atom) else {
            return;
        };
        free(ctx, &was);
        let mut flags = qjs::JS_PROP_HAS_CONFIGURABLE | qjs::JS_PROP_NO_EXOTIC;
        if was.flags & qjs::JS_PROP_GETSET as c_int == 0 {
            flags |= qjs::JS_PROP_HAS_WRITABLE;
        }
        let none = qjs::JS_UNDEFINED;
        qjs::JS_DefineProperty(ctx, obj, atom, none, none, none, flags as c_int);
    }
}

/// The names of the class's: none of a namespace's, whose listed members
/// are ordinary ones, and the listed ones of what an object is over but for
/// those it keeps itself, which are ordinary ones of its own.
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
                if qjs::JS_GetOwnPropertyNames(ctx, table, len, base, all) < 0 {
                    return -1;
                }
                let mut left = 0;
                for at in 0..len.read() as usize {
                    let name = (*table).add(at);
                    let atom = (*name).atom;
                    if JS_KeepsProperty(obj, atom) != 0 {
                        qjs::JS_FreeAtom(ctx, atom);
                    } else {
                        std::ptr::swap((*table).add(left), name);
                        left += 1;
                    }
                }
                len.write(left as u32);
                0
            }
            Kind::Namespace(_) | Kind::Neither => 0,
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
        let Kind::Over { base, listing } = kind else {
            return inherited(ctx, obj, atom, receiver);
        };
        // Kept alive while a getter of its runs.
        let base = qjs::JS_DupValue(ctx, base);
        let value = qjs::JS_GetProperty(ctx, base, atom);
        qjs::JS_FreeValue(ctx, base);
        if listing == Listing::Constant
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
/// a constant stays what it is.
unsafe extern "C" fn define(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
    value: qjs::JSValue,
    getter: qjs::JSValue,
    setter: qjs::JSValue,
    flags: c_int,
) -> c_int {
    let flags = flags | qjs::JS_PROP_NO_EXOTIC as c_int;
    // SAFETY: as in `own_flags`; the values are borrowed, here and by the
    // call, and those of the descriptor live until after it.
    unsafe {
        let (base, listing) = match kind(ctx, obj, atom) {
            Kind::Namespace(Listing::Constant)
            | Kind::Over {
                listing: Listing::Constant,
                ..
            } => return 1,
            Kind::Over { base, listing } => (base, listing),
            other @ (Kind::Namespace(_) | Kind::Neither) => {
                if matches!(other, Kind::Namespace(Listing::Hidden)) {
                    settle(ctx, obj, atom);
                }
                return qjs::JS_DefineProperty(ctx, obj, atom, value, getter, setter, flags);
            }
        };
        let Some(was) = descriptor(ctx, base, atom) else {
            return qjs::JS_DefineProperty(ctx, obj, atom, value, getter, setter, flags);
        };
        let done = define_over(
            ctx,
            obj,
            atom,
            [value, getter, setter],
            flags,
            &was,
            listing,
        );
        free(ctx, &was);
        done
    }
}

/// Defines `atom` on `obj` in place of what the namespace has, `was`, so
/// what the definition does not say of it is as it is there: a write says
/// only the value, and `Object.seal` only that it stays.
///
/// # Safety
/// As [`define`]'s, with `was` alive.
unsafe fn define_over(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
    [mut value, mut getter, mut setter]: [qjs::JSValue; 3],
    mut flags: c_int,
    was: &qjs::JSPropertyDescriptor,
    listing: Listing,
) -> c_int {
    let [has_value, has_get, has_set, has_writable] = [
        qjs::JS_PROP_HAS_VALUE,
        qjs::JS_PROP_HAS_GET,
        qjs::JS_PROP_HAS_SET,
        qjs::JS_PROP_HAS_WRITABLE,
    ]
    .map(|f| f as c_int);
    let attributes = [
        (qjs::JS_PROP_HAS_CONFIGURABLE, qjs::JS_PROP_CONFIGURABLE),
        (qjs::JS_PROP_HAS_ENUMERABLE, qjs::JS_PROP_ENUMERABLE),
        (qjs::JS_PROP_HAS_WRITABLE, qjs::JS_PROP_WRITABLE),
    ]
    .map(|(has, is)| (has as c_int, is as c_int));
    // SAFETY: as the caller's.
    let extensible = unsafe { qjs::JS_IsExtensible(ctx, obj) } > 0;
    // SAFETY: as above.
    let mut has = unsafe { flags_on(ctx, obj, was.flags) };
    if !extensible && flags & (has_value | has_get | has_set) == 0 {
        // `Object.freeze` stops the object first and then says of each
        // member what is so by that.
        let asks_more = |(said, is): (c_int, c_int)| flags & said != 0 && (flags ^ has) & is != 0;
        if !attributes.into_iter().any(asks_more) {
            return 1;
        }
    }
    let was_access = was.flags & qjs::JS_PROP_GETSET as c_int != 0;
    if was_access && flags & (has_value | has_writable) == 0 {
        if flags & has_get == 0 {
            getter = was.getter;
        }
        if flags & has_set == 0 {
            setter = was.setter;
        }
        flags |= has_get | has_set;
    } else if !was_access && flags & (has_value | has_get | has_set) == 0 {
        value = was.value;
        flags |= has_value;
    }
    if listing == Listing::Hidden {
        // The object lists what it keeps, so one in place of a hidden
        // member is hidden by its own flag.
        has &= !(qjs::JS_PROP_ENUMERABLE as c_int);
    }
    let access = flags & (has_get | has_set) != 0;
    for (said, is) in attributes {
        if flags & said == 0 && !(access && said == has_writable) {
            flags |= said | has & is;
        }
    }
    // SAFETY: as the caller's.
    unsafe { qjs::JS_DefineProperty(ctx, obj, atom, value, getter, setter, flags) }
}

/// `delete` of a name the class answers for. A constant, and what an object
/// has from the namespace it is over, are still there after it; a hidden
/// member of a namespace is gone as any other.
unsafe extern "C" fn delete(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
) -> c_int {
    // SAFETY: as in `own_flags`; the opaque of a namespace is a live
    // `Names`, not borrowed while QuickJS runs.
    unsafe {
        match kind(ctx, obj, atom) {
            Kind::Namespace(Listing::Hidden) => settle(ctx, obj, atom),
            Kind::Over {
                listing: Listing::Listed | Listing::Hidden,
                base,
            } if qjs::JS_IsExtensible(ctx, obj) == 0 => {
                // Frozen with it: refused, where there is one.
                let there = qjs::JS_GetOwnProperty(ctx, std::ptr::null_mut(), base, atom);
                return c_int::from(there == 0);
            }
            _ => return 1,
        }
        let names = &*qjs::JS_GetOpaque(obj, qjs::JS_GetClassID(obj)).cast::<Names>();
        let find = |names: &[Unlisted]| names.binary_search_by_key(&atom, |n| n.atom);
        let Ok(at) = find(&names.borrow()) else {
            return 1;
        };
        // Listed for as long as that takes, so that it is an ordinary
        // property to QuickJS.
        let name = names.borrow_mut().remove(at);
        let gone = qjs::JS_DeleteProperty(ctx, obj, atom, 0);
        if gone > 0 {
            qjs::JS_FreeAtom(ctx, name.atom);
        } else {
            let mut names = names.borrow_mut();
            let at = find(&names).unwrap_or_else(|at| at);
            names.insert(at, name);
        }
        gone
    }
}

unsafe extern "C" fn finalize(rt: *mut qjs::JSRuntime, val: qjs::JSValue) {
    let mut class = 0;
    // SAFETY: QuickJS finalises only objects of the class, whose opaque is
    // the box `Scope::install_namespace` made, or null.
    unsafe {
        let p = qjs::JS_GetAnyOpaque(val, &raw mut class).cast::<Names>();
        if !p.is_null() {
            for name in Box::from_raw(p).into_inner() {
                qjs::JS_FreeAtomRT(rt, name.atom);
            }
        }
    }
}

impl JsHost {
    /// Defines the global object `name` with `constants`: own properties
    /// that no listing has and that stay as they are. What is put on it
    /// after that is an ordinary member.
    ///
    /// Scripts are given two more globals. `unlist(...names)` takes members
    /// it has by then out of every listing: a function, or what a getter
    /// gives, is an ordinary member otherwise, and anything else is a
    /// constant from then on. `over()` gives a new object that has all the
    /// namespace has, as its own, for members in place of some. Both are
    /// about this object, whatever a script puts under `name` later.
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
        let names = Box::into_raw(Box::<Names>::default());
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

        let at = {
            let mut all = self.state.namespaces.borrow_mut();
            all.push(Persistent::save(&self.ctx, object.clone()));
            all.len() - 1
        };
        let globals = self.ctx.globals();
        // As the language's own globals are: writable, in no listing.
        globals.prop(
            name,
            rquickjs::object::Property::from(object)
                .writable()
                .configurable(),
        )?;
        let state = std::rc::Rc::downgrade(&self.state);
        let entered = move |ctx: rquickjs::Ctx<'js>| {
            let Some(state) = state.upgrade() else {
                return Err(Exception::throw_message(&ctx, "JS host was dropped"));
            };
            let object = state.namespaces.borrow().get(at).cloned();
            let Some(object) = object else {
                return Err(Exception::throw_message(&ctx, "JS host was dropped"));
            };
            let object = object.restore(&ctx)?;
            Ok((Scope { ctx, state }, object))
        };
        let enter = entered.clone();
        let f = move |ctx: rquickjs::Ctx<'js>, names: Rest<String>| {
            let (scope, object) = enter(ctx)?;
            let atoms = names.0.iter().map(|n| scope.atom(n)).collect();
            scope.unlist(&object, atoms)
        };
        globals.set(unlist, Function::new(self.ctx.clone(), f)?)?;
        let f = move |ctx: rquickjs::Ctx<'js>| {
            let (scope, base) = entered(ctx)?;
            scope.namespace_object(Some(&base))
        };
        globals.set(over, Function::new(self.ctx.clone(), f)?)
    }

    /// A new object of the class: over `base`, or an empty one with what
    /// every object has.
    fn namespace_object(&self, base: Option<&Object<'js>>) -> rquickjs::Result<Object<'js>> {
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
    /// `object`, those of them it has. A function or an accessor among them
    /// is hidden: a script may put its own in its place. A value is a
    /// constant.
    fn unlist(
        &self,
        object: &Object<'js>,
        atoms: Vec<rquickjs::Result<qjs::JSAtom>>,
    ) -> rquickjs::Result<()> {
        let ctx = self.ctx.as_raw().as_ptr();
        let raw = object.as_raw();
        // SAFETY: the context is entered; the opaque of the class is a live
        // `Names`, or null, and no script runs while it is borrowed. An
        // atom not kept is freed.
        unsafe {
            let names = qjs::JS_GetOpaque(raw, self.state.namespace_class).cast::<Names>();
            let mut failed = Ok(());
            let mut added = Vec::with_capacity(atoms.len());
            for atom in atoms {
                match atom {
                    Err(e) => failed = Err(e),
                    Ok(atom) => {
                        // A name it does not have would read as its own.
                        let Some(d) = descriptor(ctx, raw, atom) else {
                            qjs::JS_FreeAtom(ctx, atom);
                            continue;
                        };
                        let constant = d.flags & qjs::JS_PROP_GETSET as c_int == 0
                            && !qjs::JS_IsFunction(ctx, d.value);
                        free(ctx, &d);
                        added.push(Unlisted { atom, constant });
                    }
                }
            }
            if names.is_null() {
                return failed;
            }
            let mut names = (*names).borrow_mut();
            names.append(&mut added);
            names.sort_by_key(|n| n.atom);
            // Two tables may name one constant; each held a reference.
            names.dedup_by(|a, b| {
                let same = a.atom == b.atom;
                if same {
                    qjs::JS_FreeAtom(ctx, a.atom);
                }
                same
            });
            failed
        }
    }
}
