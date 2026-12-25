//! The wasm32 side. `__private` is what the macros name and nothing else
//! should.

pub mod accessible;
mod effect;
mod event;
mod geometry;
pub mod item;
mod list;
mod model;
mod paint;
mod store;
mod text;
mod value;
// rename-qml: keep-start
#[doc(hidden)]
pub mod deprecated;
#[doc(hidden)]
pub use deprecated::*;
// rename-qml: keep-end

pub use effect::NodeId;
pub use list::{ListAppend, ListHooks, ListInsert, ListRemove, LjosList};
pub use model::{ItemModel, ModelChange, ModelListener, ModelListeners, RowKey};
pub use store::{
    Atom, ConvertError, Cx, ENGINE, Engine, EngineError, LjosSingleton, LjosType, ModuleDef,
    ObjectId, Prop, PropIndex, SignalIndex, SingletonScope, Version, WebBase,
};
pub use value::{LjosValue, Value};

pub use ljos_macros::{LjosObject, ljos_impl, ljos_singleton};
pub use ljos_render::{kurbo, peniko};
pub use wasm_bindgen;

/// A handle on the page's one engine.
pub fn engine() -> Engine {
    Engine
}

/// The web's `QtObject`: a face's slots are its properties.
#[derive(Clone, Copy, Debug, Default)]
pub struct QtObject;

impl QtObject {
    pub const OBJECT_NAME: Prop<String> = Prop::slot("objectName", 0);
}

/// What `use ljos::prelude::*` is on the web. What is the desktop's alone is
/// not here, so its use is rustc's "not found" where it is written (A22).
pub mod prelude {
    pub use super::item::Item;
    pub use super::{
        Atom, ConvertError, Cx, Engine, EngineError, ItemModel, LjosList, LjosObject, LjosType,
        LjosValue, ModelChange, ModelListener, ModelListeners, ObjectId, Prop, PropIndex, QtObject,
        RowKey, SignalIndex, Value, Version, ljos_impl, ljos_singleton,
    };
    // rename-qml: keep-start
    #[doc(hidden)]
    pub use super::deprecated::*;
    // rename-qml: keep-end
}

/// `ljos::module!`: a module's types by their names. The engine's registry
/// has no counterpart: what a page imports comes from the generated modules.
#[macro_export]
macro_rules! module {
    ($uri:literal $version:literal => [$($ty:ty),* $(,)?]) => {
        $crate::ModuleDef::new(
            $uri,
            stringify!($version),
            &[$(<$ty as $crate::LjosType>::NAME),*],
        )
    };
}

#[doc(hidden)]
pub mod __private {
    pub use super::store::{
        Call, DefaultOf, NoDefault, WebFields, WriteFn, bind, by_id, emit, enums_to_js, free,
        hooks_of, listen, make, self_id, tell,
    };
    pub use js_sys;
    pub use wasm_bindgen::JsValue;
    pub use wasm_bindgen::prelude::wasm_bindgen;

    /// What an exposed method's return is to QML, as the engine's
    /// `__private::Returns` has it: the macro cannot tell an alias of
    /// `Result` from a value by its tokens, the compiler can.
    #[diagnostic::on_unimplemented(
        message = "an exposed method returns a value QML takes (`LjosValue`), `()`, or a `Result` of one whose error converts into `EngineError`; `{Self}` is none of them"
    )]
    pub trait Returns {
        /// The value QML is given.
        type Value: super::LjosValue;
        fn returned(self) -> Result<Self::Value, super::EngineError>;
    }

    impl<T: super::LjosValue> Returns for T {
        type Value = T;
        fn returned(self) -> Result<T, super::EngineError> {
            Ok(self)
        }
    }

    impl<T: super::LjosValue, E: Into<super::EngineError>> Returns for Result<T, E> {
        type Value = T;
        fn returned(self) -> Result<T, super::EngineError> {
            self.map_err(Into::into)
        }
    }

    /// The length of a metadata line put together from `parts`, some of
    /// which only the compiler knows (a return's `LjosValue::KIND_JSON`).
    pub const fn line_len(parts: &[&str]) -> usize {
        let mut len = 0;
        let mut i = 0;
        while i < parts.len() {
            len += parts[i].len();
            i += 1;
        }
        len
    }

    /// `parts` joined, as the static the linker gathers into the section.
    pub const fn line_bytes<const N: usize>(parts: &[&str]) -> [u8; N] {
        let mut out = [0; N];
        let mut at = 0;
        let mut i = 0;
        while i < parts.len() {
            let part = parts[i].as_bytes();
            let mut j = 0;
            while j < part.len() {
                out[at] = part[j];
                at += 1;
                j += 1;
            }
            i += 1;
        }
        assert!(at == N, "the line is as long as its parts");
        out
    }
}
