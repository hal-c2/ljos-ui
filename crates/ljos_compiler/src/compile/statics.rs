//! What a type of Ljos.Core or Ljos.Ui has of its own, as a value: its
//! homes for what was `Qt`'s (docs/DIALECT.md §4.3.1). The checker types
//! them, and a script reads them off the type, not off what it attaches.

use ljos_front::{AnyOracle, AnyType, TypeOracle, types::Kind};

/// Each type by module and name, with the members it has of its own.
const STATICS: &[(&str, &str, &[&str])] = &[
    ("QtQml", "Locale", &["current", "named"]),
    ("QtQuick", "Font", &["of", "families"]),
    ("QtQml", "Component", &["load", "createFromText"]),
    ("Ljos.Core", "Clock", &["now"]),
    ("Ljos.Core", "Instant", &["of", "parseIso", "parseRfc2822"]),
];

/// Whether `member` is one the type `kind` has of its own.
pub(crate) fn has_static(oracle: &AnyOracle, kind: &Kind<AnyType>, member: &str) -> bool {
    let Kind::Builtin(ty) = kind else {
        return false;
    };
    STATICS.iter().any(|(uri, name, members)| {
        members.contains(&member) && oracle.module_type(uri, name).as_ref() == Some(ty)
    })
}
