//! `ljos::accessible` on the web: what a type says of itself, asked by its
//! face (`ljosAccessible`) as long as the author has not said it. A runtime
//! that is older than the hook's bit does not ask.

use std::any::TypeId;
use std::cell::RefCell;

use js_sys::Array;
use wasm_bindgen::prelude::*;

pub use crate::pure::Role;

use super::store::{self, ENGINE, Engine, LjosType, ObjectId, tracking, type_of};

/// What items of a type say of themselves, as natively.
#[derive(Clone, Copy, Debug)]
pub struct AccessibleDefaults {
    pub role: Role,
    /// Empty says nothing. Tracked, as is `description`.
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

thread_local! {
    // A list, as a module registers few and every module's wasm has the
    // lookup: a hash map would be most of it.
    static REGISTERED: RefCell<Vec<(TypeId, AccessibleDefaults)>> =
        const { RefCell::new(Vec::new()) };
}

/// Gives items of type `T` their `Accessible` defaults, as natively.
pub fn register_accessible_defaults<T: LjosType>(_: &Engine, defaults: AccessibleDefaults) {
    let ty = TypeId::of::<T>();
    REGISTERED.with_borrow_mut(|r| match r.iter_mut().find(|(of, _)| *of == ty) {
        Some((_, known)) => *known = defaults,
        None => r.push((ty, defaults)),
    });
}

fn defaults_of(id: ObjectId) -> Option<AccessibleDefaults> {
    let ty = type_of(id)?;
    REGISTERED.with_borrow(|r| Some(r.iter().find(|(of, _)| *of == ty)?.1))
}

pub(super) fn has_defaults(id: ObjectId) -> bool {
    defaults_of(id).is_some()
}

/// `[role, name, description]`, or nothing. Tracked by what asks.
#[wasm_bindgen(js_name = ljosAccessible)]
pub fn js_accessible(id: u32) -> Option<Array> {
    let id = store::by_id(id);
    let AccessibleDefaults {
        role,
        name,
        description,
    } = defaults_of(id)?;
    let (name, description) = tracking(|| (name(&ENGINE, id), description(&ENGINE, id)));
    Some(Array::of3(
        &role.qt_value().into(),
        &name.into(),
        &description.into(),
    ))
}
