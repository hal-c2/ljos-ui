//! A wrapper answers a read or a write of its type's properties itself.
//!
//! The prototype of a type keeps an accessor per property, and QuickJS
//! reaches one by calling a function: the call, its frame and its argument
//! cost more than the read the host then does. The wrappers' class is
//! exotic instead: QuickJS asks it for any name the wrapper does not hold
//! itself, and it looks the name up in its type's slots
//! ([`Listing::slots`](super::Listing)) and reads or writes the property
//! with no call. A name it has no slot for is looked up along the
//! prototypes as QuickJS would, with the wrapper as the receiver, so
//! methods, signals and everything of `Object.prototype` read as before.
//! The prototype keeps its accessors for what asks the prototype itself.
//!
//! The members of its type are the wrapper's own, as on Qt, so every way a
//! script lists or tests an object's names comes here and gives the same
//! names in the same order ([`Listing::order`](super::Listing)). A name is
//! answered for from the slots alone: neither a listing nor a test reads a
//! property, where Qt's reads every one of them.
//!
//! An object a script names by its type, what the type attached or a
//! singleton, has the type's keys too, after everything of its own
//! ([`HostObjects::named_type`](crate::HostObjects::named_type)): nothing
//! is asked about them until a name is not found. After those comes the
//! name of a signal's handler (`item.onMoved`), for a read alone. As on Qt
//! a script that asks about such a name hears that it is the wrapper's own,
//! and no listing has it. Last comes a type in scope where the script is
//! written (`item[key]`,
//! [`HostObjects::attached_named`](crate::HostObjects::attached_named)),
//! which only a read finds, as on Qt.
//!
//! A script asks objects for names they do not have all the time
//! (`row.text ?? ""`), so how a name starts says which of these it can be
//! ([`Start`]), and one that can be none is not looked for further.
//!
//! A few types have names that are one property to one file and another to
//! the next (`TypeDef::shadowed`): the host is asked which it is to the
//! script that runs.

use std::ffi::c_int;
use std::mem::MaybeUninit;

use rquickjs::{Ctx, Exception, qjs};

use super::{
    Slot, owned_raw, prop_get, prop_seen, prop_set, raw_accessor, raw_entry, raw_out, raw_plain,
    read_only, signal_fn,
};
use crate::objects::{HostWrapper, JS_GetAtomStart};

pub(super) static EXOTIC: qjs::JSClassExoticMethods = qjs::JSClassExoticMethods {
    get_own_property: Some(own_property),
    get_own_property_names: Some(own_names),
    delete_property: None,
    define_own_property: Some(define),
    has_property: Some(has),
    get_property: Some(get),
    set_property: Some(set),
};

/// The slot `obj`'s type has for `atom`, or the one that is it to the
/// running script, and the id of the object `obj` wraps: a member is that
/// object's whoever is asked for it, as when `obj` is the prototype of what
/// `Object.create` made. An error is pending when there is no room to see
/// which script asks: the slot of everyone may be another property.
///
/// # Safety
/// A live context, and `obj` is a wrapper: QuickJS calls the class's
/// methods only with one.
#[inline]
unsafe fn slot(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
) -> Result<Option<(Slot, u64)>, ()> {
    // SAFETY: as the caller's.
    unsafe {
        let Some(w) = wrapper(obj) else {
            return Ok(None);
        };
        let Some(listing) = w.listing.as_ref() else {
            return Ok(None);
        };
        if let Some(name) = listing.shadowed_name(atom)
            && let Some(seen) = prop_seen(ctx, obj, w.id, name)?
        {
            return Ok(Some((seen, w.id)));
        }
        Ok(listing.slots.get(&atom).map(|slot| (*slot, w.id)))
    }
}

/// The property `atom` is of `v` to the running script, if `v` is a wrapper
/// and it is one. An error is pending as [`slot`] says.
///
/// # Safety
/// A live context, and `class` is the wrapper class of its runtime.
pub(super) unsafe fn property(
    ctx: *mut qjs::JSContext,
    class: qjs::JSClassID,
    v: qjs::JSValue,
    atom: qjs::JSAtom,
) -> Result<Option<u32>, ()> {
    // SAFETY: as the caller's; what is of the class is a wrapper.
    unsafe {
        if qjs::JS_GetOpaque(v, class).is_null() {
            return Ok(None);
        }
        Ok(match slot(ctx, v, atom)? {
            Some((Slot::Prop { prop, .. }, _)) => Some(prop),
            _ => None,
        })
    }
}

/// What the wrapper `obj` holds.
///
/// # Safety
/// `obj` is a wrapper, live for as long as what is given is used.
unsafe fn wrapper<'a>(obj: qjs::JSValue) -> Option<&'a HostWrapper> {
    let mut class = 0;
    // SAFETY: the opaque of the class is a live `HostWrapper`, or null.
    unsafe {
        qjs::JS_GetAnyOpaque(obj, &raw mut class)
            .cast::<HostWrapper>()
            .as_ref()
    }
}

/// What a function called on the wrapper `obj` has as its `this`: the
/// object as every script has it, for a view of it
/// ([`HostWrapper::is_view`]). So a view is only what bare names are read
/// on, and never a value that would be another object to `===`.
pub(super) unsafe extern "C" fn as_this(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
) -> qjs::JSValue {
    // SAFETY: QuickJS calls with a live context and a wrapper.
    unsafe {
        let Some(id) = wrapper(obj).filter(|w| w.is_view()).map(|w| w.id) else {
            return qjs::JS_DupValue(ctx, obj);
        };
        raw_entry(ctx, |scope| {
            let ty = scope.state.host()?.type_of(id);
            if matches!(ty, Ok(None)) {
                // A destroyed object is still the `this` of what is called
                // on it, as its own wrapper is.
                return Ok(qjs::JS_DupValue(ctx, obj));
            }
            Ok(owned_raw(scope.wrapper(id)?.into_value()))
        })
    }
}

/// Whether what `atom` names on the wrapper `obj` depends on the script
/// that asks (`TypeDef::shadowed`).
///
/// # Safety
/// `class` is the wrapper class of `obj`'s runtime.
pub(super) unsafe fn is_shadowed(
    class: qjs::JSClassID,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
) -> bool {
    // SAFETY: the opaque of the class is a live `HostWrapper`, or null.
    unsafe {
        let w = qjs::JS_GetOpaque(obj, class).cast::<HostWrapper>();
        !w.is_null()
            && (*w)
                .listing
                .as_ref()
                .is_some_and(|l| l.shadowed_name(atom).is_some())
    }
}

/// Whether a write of a name `obj`'s type has not is an error: `obj` is
/// the receiver, not the prototype of another object, and its type is a
/// QML object's.
///
/// # Safety
/// As [`slot`].
unsafe fn closed(obj: qjs::JSValue, receiver: qjs::JSValue) -> bool {
    // SAFETY: as in `slot`.
    unsafe {
        of_qml(obj)
            && qjs::JS_VALUE_GET_TAG(receiver) == qjs::JS_TAG_OBJECT
            && qjs::JS_VALUE_GET_PTR(obj) == qjs::JS_VALUE_GET_PTR(receiver)
    }
}

/// Whether `v` is an object of a host type whose members are a QML
/// object's, not the fields of plain data.
///
/// # Safety
/// `class` is the wrapper class of `v`'s runtime.
pub(crate) unsafe fn is_object(class: qjs::JSClassID, v: qjs::JSValue) -> bool {
    // SAFETY: the opaque of the class is a live `HostWrapper`.
    unsafe {
        let w = qjs::JS_GetOpaque(v, class).cast::<HostWrapper>();
        !w.is_null() && (*w).listing.as_ref().is_none_or(|l| l.closed)
    }
}

unsafe extern "C" fn get(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
    receiver: qjs::JSValue,
) -> qjs::JSValue {
    // SAFETY: QuickJS calls with a live context and a wrapper.
    unsafe {
        match slot(ctx, obj, atom) {
            Ok(Some((Slot::Prop { prop, .. }, id))) => prop_get(ctx, obj, Some(id), prop),
            Ok(Some((Slot::Member { .. }, _))) => proto_get(ctx, obj, atom, obj),
            Ok(None) => proto_get(ctx, obj, atom, receiver),
            Err(()) => qjs::JS_EXCEPTION,
        }
    }
}

/// The flags of the own property `atom` of the wrapper `obj`, or -1
/// (`JS_SetClassOwnFlags`): whether the object keeps the method it names or
/// was never asked for it, it is the same property. QuickJS hears of no
/// failure from it, so one with no room to see which script asks answers as
/// for everyone: the name is the object's own whoever does.
pub(super) unsafe extern "C" fn own_flags(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
) -> c_int {
    // SAFETY: QuickJS calls with a live context and a wrapper; the
    // exception taken is freed.
    unsafe {
        let slot = match slot(ctx, obj, atom) {
            Ok(found) => found.map(|(slot, _)| slot),
            Err(()) => {
                qjs::JS_FreeValue(ctx, qjs::JS_GetException(ctx));
                wrapper(obj)
                    .and_then(|w| w.listing.as_ref())
                    .and_then(|l| l.slots.get(&atom).copied())
            }
        };
        slot.and_then(Slot::own_flags).unwrap_or(-1)
    }
}

unsafe extern "C" fn own_property(
    ctx: *mut qjs::JSContext,
    desc: *mut qjs::JSPropertyDescriptor,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
) -> c_int {
    // SAFETY: QuickJS calls with a live context and a wrapper; `desc` is
    // null or room for a descriptor, whose value the caller frees.
    unsafe {
        let Ok(slot) = slot(ctx, obj, atom) else {
            return -1;
        };
        let Some(flags) = slot.and_then(|(slot, _)| slot.own_flags()) else {
            return match unlisted(ctx, obj, atom) {
                Err(()) => -1,
                Ok(None) => 0,
                Ok(Some(d)) if desc.is_null() => {
                    free(ctx, &d);
                    1
                }
                Ok(Some(d)) => {
                    desc.write(d);
                    1
                }
            };
        };
        if desc.is_null() {
            return 1;
        }
        let value = get(ctx, obj, atom, obj);
        if qjs::JS_IsException(value) {
            return -1;
        }
        desc.write(qjs::JSPropertyDescriptor {
            flags,
            value,
            getter: qjs::JS_UNDEFINED,
            setter: qjs::JS_UNDEFINED,
        });
        1
    }
}

/// What `obj` has by the name `atom` that is its own and in no listing: a
/// key of the type a script names it by, or the handler of a signal. The
/// descriptor has the value a read gives, where Qt's has `undefined`.
///
/// # Safety
/// As [`entry`].
unsafe fn unlisted(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
) -> Result<Option<qjs::JSPropertyDescriptor>, ()> {
    // SAFETY: as the caller's; what is found and not given back is freed.
    unsafe {
        if let Some(d) = find(ctx, obj, atom)? {
            free(ctx, &d);
            return Ok(None);
        }
        let shown = (qjs::JS_PROP_ENUMERABLE | qjs::JS_PROP_CONFIGURABLE) as c_int;
        if let Some(mut d) = key(ctx, obj, atom)? {
            d.flags = d.flags & qjs::JS_PROP_GETSET as c_int | shown;
            return Ok(Some(d));
        }
        Ok(
            handler(ctx, obj, atom)?.map(|value| qjs::JSPropertyDescriptor {
                flags: shown,
                value,
                getter: qjs::JS_UNDEFINED,
                setter: qjs::JS_UNDEFINED,
            }),
        )
    }
}

unsafe extern "C" fn own_names(
    ctx: *mut qjs::JSContext,
    table: *mut *mut qjs::JSPropertyEnum,
    len: *mut u32,
    obj: qjs::JSValue,
) -> c_int {
    let mut class = 0;
    // SAFETY: QuickJS calls with a live context and a wrapper, and frees
    // the table and the atoms in it. The type's prototype, which the
    // wrapper holds, keeps the atoms of `order`.
    unsafe {
        let w = qjs::JS_GetAnyOpaque(obj, &raw mut class).cast::<HostWrapper>();
        let listing = if w.is_null() {
            None
        } else {
            (*w).listing.clone()
        };
        let order = listing.as_ref().map_or(&[][..], |l| &l.order);
        let size = size_of::<qjs::JSPropertyEnum>() * order.len().max(1);
        let to = qjs::js_malloc(ctx, size as _).cast::<qjs::JSPropertyEnum>();
        if to.is_null() {
            return -1;
        }
        for (i, atom) in order.iter().enumerate() {
            to.add(i).write(qjs::JSPropertyEnum {
                is_enumerable: true,
                atom: qjs::JS_DupAtom(ctx, *atom),
            });
        }
        *table = to;
        *len = order.len() as u32;
        0
    }
}

/// `Object.defineProperty`. A member stays what its type declares: Qt
/// answers a script that would replace one as though it had, and changes
/// nothing. Any other name is an entry of the wrapper's.
unsafe extern "C" fn define(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
    value: qjs::JSValue,
    getter: qjs::JSValue,
    setter: qjs::JSValue,
    flags: c_int,
) -> c_int {
    // SAFETY: QuickJS calls with a live context and a wrapper; the values
    // are borrowed, here and by the call.
    unsafe {
        if own_flags(ctx, obj, atom) >= 0 {
            return 1;
        }
        let flags = flags | qjs::JS_PROP_NO_EXOTIC as c_int;
        qjs::JS_DefineProperty(ctx, obj, atom, value, getter, setter, flags)
    }
}

unsafe extern "C" fn set(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
    value: qjs::JSValue,
    receiver: qjs::JSValue,
    flags: c_int,
) -> c_int {
    // SAFETY: QuickJS calls with a live context and a wrapper; `value` is
    // borrowed, the caller frees it.
    unsafe {
        match slot(ctx, obj, atom) {
            Err(()) => -1,
            Ok(Some((
                Slot::Prop {
                    writable: true,
                    prop,
                    ..
                },
                id,
            ))) => {
                if qjs::JS_IsException(prop_set(ctx, obj, Some(id), prop, value)) {
                    -1
                } else {
                    1
                }
            }
            // What every object is given is no property of its type.
            Ok(Some((Slot::Member { hidden: true }, _))) if closed(obj, receiver) => {
                missing(ctx, atom)
            }
            Ok(Some(_)) => refuse(ctx, flags, &read_only(&name(ctx, atom))),
            Ok(None) => proto_set(
                ctx,
                obj,
                atom,
                value,
                receiver,
                flags,
                closed(obj, receiver),
            ),
        }
    }
}

/// Whether `obj` has `atom`, its own or along the prototypes, as QuickJS
/// would look.
unsafe extern "C" fn has(ctx: *mut qjs::JSContext, obj: qjs::JSValue, atom: qjs::JSAtom) -> c_int {
    // SAFETY: QuickJS calls with a live context and a wrapper; the
    // descriptor's values are owned.
    unsafe {
        let own = qjs::JS_GetOwnProperty(ctx, std::ptr::null_mut(), obj, atom);
        if own != 0 {
            return own;
        }
        match find(ctx, obj, atom) {
            Err(()) => -1,
            Ok(None) => 0,
            Ok(Some(d)) => {
                free(ctx, &d);
                1
            }
        }
    }
}

/// A write that cannot be done: a TypeError where the write throws, as
/// every write of strict code does. Ljós runs scripts strict, and QuickJS
/// does not say whether the code writing is.
unsafe fn refuse(ctx: *mut qjs::JSContext, flags: c_int, message: &str) -> c_int {
    if flags & (qjs::JS_PROP_THROW | qjs::JS_PROP_THROW_STRICT) as c_int == 0 {
        return 0;
    }
    // SAFETY: a live context.
    let ctx = unsafe { Ctx::from_raw(std::ptr::NonNull::new_unchecked(ctx)) };
    let _ = Exception::throw_type(&ctx, message);
    -1
}

/// qml6's `Error` for a write of a property the object has not, which it
/// throws whether the code writing is strict or not.
unsafe fn missing(ctx: *mut qjs::JSContext, atom: qjs::JSAtom) -> c_int {
    // SAFETY: a live context.
    unsafe {
        let text = name(ctx, atom);
        let ctx = Ctx::from_raw(std::ptr::NonNull::new_unchecked(ctx));
        let _ = Exception::throw_message(
            &ctx,
            &format!("Cannot assign to non-existent property \"{text}\""),
        );
    }
    -1
}

/// The text of `atom`, for a message.
///
/// # Safety
/// A live context.
unsafe fn name(ctx: *mut qjs::JSContext, atom: qjs::JSAtom) -> String {
    // SAFETY: as the caller's; the name's value is owned by the `Value`.
    unsafe {
        let ctx = Ctx::from_raw(std::ptr::NonNull::new_unchecked(ctx));
        let name = rquickjs::Value::from_raw(
            ctx.clone(),
            qjs::JS_AtomToString(ctx.as_raw().as_ptr(), atom),
        );
        name.get::<String>().unwrap_or_default()
    }
}

/// The entry `atom` of the first of `obj`'s prototypes that has one, or
/// none: what QuickJS reads past an object with no own entry.
///
/// # Safety
/// A live context; the descriptor's values are the caller's to free.
unsafe fn find(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
) -> Result<Option<qjs::JSPropertyDescriptor>, ()> {
    // SAFETY: as the caller's; every prototype taken is freed.
    unsafe {
        let mut p = qjs::JS_GetPrototype(ctx, obj);
        loop {
            if qjs::JS_IsException(p) {
                return Err(());
            }
            if qjs::JS_VALUE_GET_TAG(p) != qjs::JS_TAG_OBJECT {
                return Ok(None);
            }
            let mut d = MaybeUninit::<qjs::JSPropertyDescriptor>::uninit();
            let got = qjs::JS_GetOwnProperty(ctx, d.as_mut_ptr(), p, atom);
            if got != 0 {
                qjs::JS_FreeValue(ctx, p);
                return if got < 0 {
                    Err(())
                } else {
                    Ok(Some(d.assume_init()))
                };
            }
            let next = qjs::JS_GetPrototype(ctx, p);
            qjs::JS_FreeValue(ctx, p);
            p = next;
        }
    }
}

/// How a name starts, which tells what else than a member it can be.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Start {
    Symbol,
    /// The first two characters, 0 past the end and 0x7f outside ASCII.
    Text(u8, u8),
}

impl Start {
    /// # Safety
    /// A live context and an atom of its runtime.
    unsafe fn of(ctx: *mut qjs::JSContext, atom: qjs::JSAtom) -> Self {
        // SAFETY: as the caller's; it reads the atom's text.
        match unsafe { JS_GetAtomStart(ctx, atom) } {
            -1 => Self::Symbol,
            both => Self::Text((both & 0xff) as u8, (both >> 8) as u8),
        }
    }

    /// Whether it can be a type's name or an enum's key, which start with a
    /// capital.
    fn is_capital(self) -> bool {
        matches!(self, Self::Text(first, _) if first.is_ascii_uppercase() || first == 0x7f)
    }

    /// Whether it can be a signal's handler.
    fn is_on(self) -> bool {
        self == Self::Text(b'o', b'n')
    }
}

/// The entry `atom` past `obj` itself: one of its prototypes', else one of
/// the type a script names `obj` by.
///
/// # Safety
/// As [`find`]; `obj` is a wrapper.
unsafe fn entry(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
) -> Result<Option<qjs::JSPropertyDescriptor>, ()> {
    // SAFETY: as the caller's.
    unsafe {
        match find(ctx, obj, atom)? {
            Some(d) => Ok(Some(d)),
            None => key(ctx, obj, atom),
        }
    }
}

/// The key `atom` of the type a script names `obj` by.
///
/// # Safety
/// As [`entry`].
unsafe fn key(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
) -> Result<Option<qjs::JSPropertyDescriptor>, ()> {
    // SAFETY: as the caller's; the statics' value is owned and freed.
    unsafe {
        let mut class = 0;
        let w = qjs::JS_GetAnyOpaque(obj, &raw mut class).cast::<HostWrapper>();
        if w.is_null() {
            return Ok(None);
        }
        let id = (*w).id;
        // The host is asked for a name that can be a key alone. A wrapper
        // made to go by a type says so itself, and may have more of the
        // type than keys (`Component.load`).
        let named = (*w).named().or_else(|| {
            let start = Start::of(ctx, atom);
            if start != Start::Symbol && !start.is_capital() {
                return None;
            }
            raw_plain(ctx, obj, Some(id), |_, host, id| host.named_type(id))
        });
        let Some(ty) = named else {
            return Ok(None);
        };
        let statics = raw_entry(ctx, |scope| {
            let host = scope.state.host()?;
            match host.type_statics(scope, ty) {
                Some(r) => Ok(owned_raw(scope.restore(&r)?)),
                None => Ok(qjs::JS_UNDEFINED),
            }
        });
        if qjs::JS_IsException(statics) {
            return Err(());
        }
        if qjs::JS_VALUE_GET_TAG(statics) != qjs::JS_TAG_OBJECT {
            qjs::JS_FreeValue(ctx, statics);
            return Ok(None);
        }
        let mut d = MaybeUninit::<qjs::JSPropertyDescriptor>::uninit();
        let got = qjs::JS_GetOwnProperty(ctx, d.as_mut_ptr(), statics, atom);
        qjs::JS_FreeValue(ctx, statics);
        match got {
            0 => Ok(None),
            got if got < 0 => Err(()),
            _ => Ok(Some(d.assume_init())),
        }
    }
}

/// Whether the wrapper `obj` is of a QML object, which has only what its
/// type gives it, and not of what scripts see as a plain one.
///
/// # Safety
/// As [`slot`].
unsafe fn of_qml(obj: qjs::JSValue) -> bool {
    let mut class = 0;
    // SAFETY: as in `slot`.
    unsafe {
        let w = qjs::JS_GetAnyOpaque(obj, &raw mut class).cast::<HostWrapper>();
        !w.is_null() && (*w).listing.as_ref().is_some_and(|l| l.closed)
    }
}

/// What `obj` has by the name of the handler of one of its signals
/// (`Component.onCompleted`), which nothing else of it is named: owned.
///
/// # Safety
/// As [`entry`].
unsafe fn handler(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
) -> Result<Option<qjs::JSValue>, ()> {
    // SAFETY: as the caller's; the text, the atom and every value read on
    // the way are freed here.
    unsafe {
        // An incubator's `onStatusChanged` is what a script assigns it.
        if !Start::of(ctx, atom).is_on() || !of_qml(obj) {
            return Ok(None);
        }
        let mut len = 0;
        let text = qjs::JS_AtomToCStringLen(ctx, &raw mut len, atom);
        if text.is_null() {
            return Err(());
        }
        let bytes = std::slice::from_raw_parts(text.cast::<u8>(), len as usize);
        let signal = std::str::from_utf8(bytes).ok().and_then(signal_fn::handled);
        qjs::JS_FreeCString(ctx, text);
        let Some(signal) = signal else {
            return Ok(None);
        };
        let name = qjs::JS_NewAtomLen(ctx, signal.as_ptr().cast(), signal.len() as _);
        if name == qjs::JS_ATOM_NULL {
            return Err(());
        }
        // A property of the name is no signal, and is not read to see so.
        let found = match slot(ctx, obj, name) {
            Ok(Some((Slot::Prop { .. }, _))) => Ok(None),
            Ok(_) => find(ctx, obj, name),
            Err(()) => Err(()),
        };
        qjs::JS_FreeAtom(ctx, name);
        let Some(d) = found? else {
            return Ok(None);
        };
        qjs::JS_FreeValue(ctx, d.value);
        qjs::JS_FreeValue(ctx, d.setter);
        if !is_accessor(&d) || qjs::JS_VALUE_GET_TAG(d.getter) != qjs::JS_TAG_OBJECT {
            qjs::JS_FreeValue(ctx, d.getter);
            return Ok(None);
        }
        let signal = qjs::JS_Call(ctx, d.getter, obj, 0, std::ptr::null_mut());
        qjs::JS_FreeValue(ctx, d.getter);
        if qjs::JS_IsException(signal) {
            return Err(());
        }
        let handler = signal_fn::handler(ctx, signal);
        qjs::JS_FreeValue(ctx, signal);
        if qjs::JS_IsException(handler) {
            return Err(());
        }
        Ok((qjs::JS_VALUE_GET_TAG(handler) == qjs::JS_TAG_OBJECT).then_some(handler))
    }
}

/// What `atom`, a name that starts with a capital, is off `obj` where the
/// script that reads it has it in scope: what a type of that name attaches,
/// or in a `.qml` file the type itself. Owned, or `undefined`.
///
/// # Safety
/// As [`entry`].
unsafe fn attached(ctx: *mut qjs::JSContext, obj: qjs::JSValue, atom: qjs::JSAtom) -> qjs::JSValue {
    // SAFETY: as the caller's.
    unsafe {
        let Some(script) = reader(ctx) else {
            return qjs::JS_UNDEFINED;
        };
        let name = name(ctx, atom);
        raw_accessor(ctx, obj, |scope, host, id| {
            match host.attached_named(scope, id, &name, &script) {
                Some(made) => raw_out(scope, &scope.back(Ok(made))?),
                None => Ok(qjs::JS_UNDEFINED),
            }
        })
    }
}

/// How far up the stack [`reader`] looks for a script. QuickJS has no name
/// for a builtin's frame and none for the end of the stack, so the walk
/// cannot see where to stop by itself. A script that reads the key itself is
/// the first frame looked at, and pays for none of this.
const FRAMES: c_int = 64;

/// The file of the function that reads: the nearest one written in a
/// script, past what QuickJS has in between (`Reflect.get(item, "Keys")`,
/// or that called by other builtins).
///
/// # Safety
/// A live context.
unsafe fn reader(ctx: *mut qjs::JSContext) -> Option<String> {
    (0..FRAMES).find_map(|level| {
        // SAFETY: as the caller's; the atom is freed.
        unsafe {
            let file = qjs::JS_GetScriptOrModuleName(ctx, level);
            if file == qjs::JS_ATOM_NULL {
                return None;
            }
            let text = name(ctx, file);
            qjs::JS_FreeAtom(ctx, file);
            Some(text)
        }
    })
}

/// Frees what `d` holds.
///
/// # Safety
/// A live context, and values that are owned and not used again.
unsafe fn free(ctx: *mut qjs::JSContext, d: &qjs::JSPropertyDescriptor) {
    // SAFETY: as the caller's.
    unsafe {
        qjs::JS_FreeValue(ctx, d.value);
        qjs::JS_FreeValue(ctx, d.getter);
        qjs::JS_FreeValue(ctx, d.setter);
    }
}

fn is_accessor(d: &qjs::JSPropertyDescriptor) -> bool {
    d.flags & qjs::JS_PROP_GETSET as c_int != 0
}

unsafe fn proto_get(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
    receiver: qjs::JSValue,
) -> qjs::JSValue {
    // SAFETY: a live context; the descriptor's values are owned, and those
    // not given back are freed.
    unsafe {
        match entry(ctx, obj, atom) {
            Err(()) => qjs::JS_EXCEPTION,
            Ok(None) => {
                let start = Start::of(ctx, atom);
                if start.is_on() {
                    match handler(ctx, obj, atom) {
                        Err(()) => qjs::JS_EXCEPTION,
                        Ok(handler) => handler.unwrap_or(qjs::JS_UNDEFINED),
                    }
                } else if start.is_capital() && closed(obj, receiver) {
                    attached(ctx, obj, atom)
                } else {
                    qjs::JS_UNDEFINED
                }
            }
            Ok(Some(d)) if is_accessor(&d) => {
                qjs::JS_FreeValue(ctx, d.value);
                qjs::JS_FreeValue(ctx, d.setter);
                if qjs::JS_VALUE_GET_TAG(d.getter) != qjs::JS_TAG_OBJECT {
                    return qjs::JS_UNDEFINED;
                }
                let out = qjs::JS_Call(ctx, d.getter, receiver, 0, std::ptr::null_mut());
                qjs::JS_FreeValue(ctx, d.getter);
                out
            }
            Ok(Some(d)) => {
                qjs::JS_FreeValue(ctx, d.getter);
                qjs::JS_FreeValue(ctx, d.setter);
                d.value
            }
        }
    }
}

unsafe fn proto_set(
    ctx: *mut qjs::JSContext,
    obj: qjs::JSValue,
    atom: qjs::JSAtom,
    mut value: qjs::JSValue,
    receiver: qjs::JSValue,
    flags: c_int,
    closed: bool,
) -> c_int {
    // SAFETY: as in `proto_get`; `value` is borrowed.
    unsafe {
        match entry(ctx, obj, atom) {
            Err(()) => return -1,
            Ok(Some(d)) if is_accessor(&d) => {
                qjs::JS_FreeValue(ctx, d.value);
                qjs::JS_FreeValue(ctx, d.getter);
                if qjs::JS_VALUE_GET_TAG(d.setter) != qjs::JS_TAG_OBJECT {
                    return refuse(ctx, flags, "no setter for property");
                }
                let out = qjs::JS_Call(ctx, d.setter, receiver, 1, &raw mut value);
                qjs::JS_FreeValue(ctx, d.setter);
                if qjs::JS_IsException(out) {
                    return -1;
                }
                qjs::JS_FreeValue(ctx, out);
                return 1;
            }
            Ok(Some(d)) => {
                free(ctx, &d);
                let fixed = d.flags & qjs::JS_PROP_WRITABLE as c_int == 0;
                if closed {
                    // `valueOf` and the like are JavaScript's, not the
                    // type's. A key is the type's, and none can be written.
                    return if fixed {
                        refuse(ctx, flags, &read_only(&name(ctx, atom)))
                    } else {
                        missing(ctx, atom)
                    };
                }
                if fixed {
                    return refuse(ctx, flags, "property is read-only");
                }
            }
            Ok(None) if closed => {
                return match handler(ctx, obj, atom) {
                    Err(()) => -1,
                    Ok(None) => missing(ctx, atom),
                    // A write to a handler is one to its signal, as in Qt.
                    Ok(Some(found)) => {
                        qjs::JS_FreeValue(ctx, found);
                        let name = name(ctx, atom);
                        let signal = signal_fn::handled(&name).unwrap_or(name);
                        refuse(ctx, flags, &read_only(&signal))
                    }
                };
            }
            Ok(None) => {}
        }
        // A new entry of the receiver's own, or the one it has when it is
        // not the wrapper but an object made over it.
        if qjs::JS_VALUE_GET_TAG(receiver) != qjs::JS_TAG_OBJECT {
            return refuse(ctx, flags, "not an object");
        }
        let mut d = MaybeUninit::<qjs::JSPropertyDescriptor>::uninit();
        match qjs::JS_GetOwnProperty(ctx, d.as_mut_ptr(), receiver, atom) {
            0 => {
                let all = qjs::JS_PROP_C_W_E | qjs::JS_PROP_THROW;
                qjs::JS_DefinePropertyValue(
                    ctx,
                    receiver,
                    atom,
                    qjs::JS_DupValue(ctx, value),
                    all as c_int,
                )
            }
            got if got < 0 => -1,
            _ => {
                let d = d.assume_init();
                free(ctx, &d);
                if is_accessor(&d) || d.flags & qjs::JS_PROP_WRITABLE as c_int == 0 {
                    return refuse(ctx, flags, "property is read-only");
                }
                let keep = qjs::JS_PROP_HAS_VALUE | qjs::JS_PROP_THROW;
                qjs::JS_DefineProperty(
                    ctx,
                    receiver,
                    atom,
                    value,
                    qjs::JS_UNDEFINED,
                    qjs::JS_UNDEFINED,
                    keep as c_int,
                )
            }
        }
    }
}
