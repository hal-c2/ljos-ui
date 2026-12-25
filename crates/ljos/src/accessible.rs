//! What a type of the application's own is to an assistive technology when
//! its author says nothing: its role, and a name and a description worked
//! out from what it shows.
//!
//! ```
//! use ljos::accessible::{self, AccessibleDefaults, Role};
//! use ljos::item;
//! use ljos::prelude::*;
//!
//! #[derive(Debug, Default, LjosObject)]
//! #[ljos(module = "Example", name = "Meter", extends = Item)]
//! pub struct Meter {
//!     #[ljos(base)]
//!     item: Item,
//!     #[ljos(notify)]
//!     label: Atom,
//! }
//!
//! pub fn register(engine: &Engine) {
//!     engine.register_module(ljos::module!("Example" 1.0 => [Meter]));
//!     accessible::register_accessible_defaults::<Meter>(engine, AccessibleDefaults {
//!         name: |e, meter| item::prop(e, meter, Meter::LABEL).to_string(),
//!         ..AccessibleDefaults::new(Role::Graphic)
//!     });
//! }
//! # register(&ljos::engine());
//! ```
//!
//! What the author writes (`Accessible.name: "Speed"`) is told in place of
//! the default.

use std::any::TypeId;
use std::cell::RefCell;
use std::collections::HashMap;

use ljos_engine::{
    Atom, Engine, EngineError, LjosType, MetaObject, MetaRef, ObjectId, Provenance, Value,
};
use ljos_quick::{Accessible, AccessibleAttached};

pub use ljos_quick::Role;

/// What items of a type say of themselves, for
/// [`register_accessible_defaults`].
#[derive(Clone, Copy, Debug)]
pub struct AccessibleDefaults {
    pub role: Role,
    /// Empty says nothing. Tracked: it is asked again when something it
    /// read changes. So is `description`.
    pub name: fn(&Engine, ObjectId) -> String,
    pub description: fn(&Engine, ObjectId) -> String,
}

impl AccessibleDefaults {
    /// A role with no name and no description.
    pub fn new(role: Role) -> Self {
        fn nothing(_: &Engine, _: ObjectId) -> String {
            String::new()
        }
        Self {
            role,
            name: nothing,
            description: nothing,
        }
    }
}

#[derive(Default)]
struct Registered(RefCell<HashMap<TypeId, (&'static MetaObject, AccessibleDefaults)>>);

/// Gives items of type `T`, and of the types derived from it, their
/// `Accessible` defaults. Nothing is asked of an item before an assistive
/// technology listens or QML reads its `Accessible`. A later registration
/// for `T` wins; one for a derived type is told in place of its base's.
pub fn register_accessible_defaults<T: LjosType>(engine: &Engine, defaults: AccessibleDefaults) {
    let registered = engine.extension::<Registered>();
    let before = registered
        .0
        .borrow_mut()
        .insert(TypeId::of::<T>(), (T::static_meta(), defaults));
    if before.is_none() {
        ljos_quick::register_accessible_defaults(
            engine,
            MetaRef::Static(T::static_meta()),
            give::<T>,
        );
    }
}

fn give<T: LjosType>(engine: &Engine, item: ObjectId) -> Result<(), EngineError> {
    let registered = engine.extension::<Registered>();
    let known = {
        let types = registered.0.borrow();
        let own: &MetaObject = T::static_meta();
        // The most derived type speaks alone: a name bound for its base
        // would stay, as `bind_default` binds only what is not bound yet.
        let derived = types.values().any(|(meta, _)| {
            !std::ptr::eq(*meta, own) && meta.inherits(own) && engine.inherits(item, meta)
        });
        types.get(&TypeId::of::<T>()).filter(|_| !derived).copied()
    };
    let Some((
        _,
        AccessibleDefaults {
            role,
            name,
            description,
        },
    )) = known
    else {
        return Ok(());
    };
    let accessible = MetaRef::Static(Accessible::static_meta());
    let att = engine.attached_object(item, &accessible)?;
    let at = AccessibleAttached::ROLE.index;
    // A base type's default is not the author's.
    if matches!(
        engine.provenance(att, at),
        Some(Provenance::Default | Provenance::Animated | Provenance::Host) | None
    ) {
        engine.write_derived(att, at, Value::Int(role.qt_value()))?;
    }
    engine.bind_default(att, AccessibleAttached::NAME.index, move |e| {
        Value::String(Atom::from(name(e, item)))
    })?;
    engine.bind_default(att, AccessibleAttached::DESCRIPTION.index, move |e| {
        Value::String(Atom::from(description(e, item)))
    })
}
