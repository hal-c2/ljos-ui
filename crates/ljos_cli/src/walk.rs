//! The one walk of a tree of files that every command takes, so that `ljos
//! fmt .`, `ljos check .`, `ljos shaders .` and `ljos i18n extract .` see
//! one set of files.

use std::path::Path;

pub use ljos_compiler::files_below;

/// Whether `path` is a component file: `.qml`, or `.ljos` (docs/DIALECT.md
/// §4.23).
pub fn is_qml(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(ljos_ir::files::is_component_extension)
}
