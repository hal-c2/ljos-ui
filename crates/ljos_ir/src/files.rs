//! What a component file's name says (docs/DIALECT.md §4.23): `.ljos` is a
//! file of Ljós's API, `.qml` one of Qt's QML, and the name without either
//! is the file's type and its key in a project.
//!
//! Here, and not in a parser crate, because the engine names a file by its
//! URL and links no parser.

use alloc::{format, string::String};

use serde::{Deserialize, Serialize};

/// The extension of a file of Qt's QML, without its dot.
pub const QML: &str = "qml";
/// The extension of a file of Ljós's API, without its dot.
pub const LJOS: &str = "ljos";

/// Which API a component file is written in, as its extension says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Dialect {
    /// `.qml`: Qt's QML, run as written or lowered.
    #[default]
    Qml,
    /// `.ljos`: Ljós's API, whatever the file imports.
    Ljos,
}

impl Dialect {
    /// The extension, without its dot.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Qml => QML,
            Self::Ljos => LJOS,
        }
    }

    /// The dialect a file name's extension says, if it is a component file.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        split(name).map(|(_, dialect)| dialect)
    }

    /// `stem` with this dialect's extension: `Page` → `Page.ljos`.
    #[must_use]
    pub fn file_name(self, stem: &str) -> String {
        format!("{stem}.{}", self.extension())
    }
}

/// A component file's name without its extension, and what the extension
/// says: `parts/Gauge.ljos` → (`parts/Gauge`, Ljós). None for any other
/// file, a bare `.ljos` (the project's generated directory) among them.
#[must_use]
pub fn split(name: &str) -> Option<(&str, Dialect)> {
    let (stem, dialect) = if let Some(stem) = name.strip_suffix(".ljos") {
        (stem, Dialect::Ljos)
    } else {
        (name.strip_suffix(".qml")?, Dialect::Qml)
    };
    // `.qml` or `dir/.ljos` names no type.
    if stem.is_empty() || stem.ends_with('/') || stem.ends_with('\\') {
        return None;
    }
    Some((stem, dialect))
}

/// Whether `name` is a component file, `.qml` or `.ljos`.
#[must_use]
pub fn is_component_file(name: &str) -> bool {
    split(name).is_some()
}

/// `name` without a component file's extension, or `name` itself.
#[must_use]
pub fn stem(name: &str) -> &str {
    split(name).map_or(name, |(stem, _)| stem)
}

/// Whether a path's extension, as [`std::path::Path::extension`] gives it,
/// is a component file's.
#[must_use]
pub fn is_component_extension(extension: &str) -> bool {
    extension == QML || extension == LJOS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extension_says_the_dialect() {
        assert_eq!(split("Button.ljos"), Some(("Button", Dialect::Ljos)));
        assert_eq!(split("a/Form.ui.qml"), Some(("a/Form.ui", Dialect::Qml)));
        assert_eq!(split("calc.js"), None);
        assert_eq!(split(".ljos"), None);
        assert_eq!(split("app/.ljos"), None);
        assert_eq!(stem("Page.ljos"), "Page");
        assert_eq!(stem("Page"), "Page");
        assert_eq!(Dialect::Ljos.file_name("Page"), "Page.ljos");
    }
}
