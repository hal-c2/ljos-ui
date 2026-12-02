// rename-qml: keep-file
//! The names from before the rename away from "QML"
//! (scripts/rename-qml.py), the same as the desktop engine keeps, for one
//! release.

pub use super::list::LjosList as QmlList;
pub use super::store::{LjosSingleton as QmlSingleton, LjosType as QmlType};
pub use super::value::LjosValue as QmlValue;
pub use ljos_macros::{QmlObject, qml_impl, qml_singleton};
