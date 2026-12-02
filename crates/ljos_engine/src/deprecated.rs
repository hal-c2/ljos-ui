// rename-qml: keep-file
//! The names the engine's API had before the rename away from "QML"
//! (scripts/rename-qml.py). They stay for one release so crates that depend
//! on Ljós build while they move to the new names, and then go.
//!
//! A trait cannot be aliased with `pub type`, and `#[deprecated]` on a
//! `pub use` is not reported, so only the aliases of types warn.
#![allow(deprecated)]

use crate::Engine;
use crate::error::EngineError;
use crate::registry::Version;

pub use crate::LjosList as QmlList;
// The trait by its module path: `crate::LjosObject` also names the derive,
// whose old name comes from ljos_macros below.
pub use crate::object::{LjosObject as QmlObject, LjosType as QmlType};
pub use crate::{
    LjosImplInfo as QmlImplInfo, LjosListModel as QmlListModel, LjosSingleton as QmlSingleton,
    LjosValue as QmlValue,
};
pub use ljos_macros::{QmlObject, qml_impl, qml_singleton};

/// Renamed to [`ComponentText`](crate::ComponentText).
#[deprecated(note = "renamed to ComponentText")]
pub type QmlText<'a> = crate::ComponentText<'a>;

/// Renamed to [`ComponentTextError`](crate::ComponentTextError).
#[deprecated(note = "renamed to ComponentTextError")]
pub type QmlTextError = crate::ComponentTextError;

/// Renamed to [`ComponentTextCompiler`](crate::ComponentTextCompiler).
#[deprecated(note = "renamed to ComponentTextCompiler")]
pub type QmlTextCompiler = crate::ComponentTextCompiler;

impl Engine {
    /// Renamed to [`Engine::register_file_type`].
    #[deprecated(note = "renamed to register_file_type")]
    #[doc(hidden)]
    pub fn register_qml_type(
        &self,
        uri: &str,
        version: Version,
        key: &str,
    ) -> Result<(), EngineError> {
        self.register_file_type(uri, version, key)
    }

    /// Renamed to [`Engine::set_component_text_compiler`].
    #[deprecated(note = "renamed to set_component_text_compiler")]
    #[doc(hidden)]
    pub fn set_qml_text_compiler(&self, compiler: Option<crate::ComponentTextCompiler>) {
        self.set_component_text_compiler(compiler)
    }
}
