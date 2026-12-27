//! What a component file's name says (docs/DIALECT.md §4.23): `.ljos` is a
//! file of Ljós's API, `.qml` one of Qt's QML, and the name without either
//! is the file's type and its key in a project.
//!
//! Here, and not in a parser crate, because the engine names a file by its
//! URL and links no parser.
//!
//! Which file of a name a run reads is decided here too, for every way
//! there is of reading files. Files come in *layers*: a directory, or a set
//! of texts. Within one, `Name.ljos` is read and `Name.qml` is left out,
//! which the run says ([`gives_way_to`], [`Dialect::READ_ORDER`],
//! [`read_in_place`]). A `Name.ljos` that is there and cannot be read (it
//! is not UTF-8, say, or is a link, which would lead out of the layer:
//! [`LINK`]) has the name all the same: that is said, and `Name.qml` is
//! not read for it ([`give_way`], [`left_for`]).
//! Between two layers, the one on top has the name whichever
//! extension its file has ([`lay_over`]), as a user's file over the
//! application's: what is under it is no clash, and is read again once the
//! file on top is gone.

use alloc::{collections::BTreeMap, format, string::String, vec::Vec};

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
    /// The order one layer's files of a name are looked for in: the first
    /// there is is the one read.
    pub const READ_ORDER: [Self; 2] = [Self::Ljos, Self::Qml];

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

/// `Badge` of `ui/Badge.qml`, of the key `ui/Badge` and of the form
/// `ui/Badge.ui.qml`: the name the component of a file is used by. It is the
/// class name too, except for a form, whose class name keeps `.ui`.
#[must_use]
pub fn component_name(file: &str) -> &str {
    let name = stem(file);
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    without_form(name)
}

/// `Badge` of `Badge.ui`, the class name of the component in the form
/// `Badge.ui.qml`; any other name as it is.
#[must_use]
pub fn without_form(class: &str) -> &str {
    class
        .strip_suffix(".ui")
        .filter(|name| !name.is_empty())
        .unwrap_or(class)
}

/// Whether a path's extension, as [`std::path::Path::extension`] gives it,
/// is a component file's.
#[must_use]
pub fn is_component_extension(extension: &str) -> bool {
    extension == QML || extension == LJOS
}

/// The file of its own layer that is read in the place of the file `name`,
/// where `has` says whether the layer has a file: `Card.ljos` for
/// `Card.qml`. None for a file that is read.
#[must_use]
pub fn gives_way_to(name: &str, has: impl Fn(&str) -> bool) -> Option<String> {
    let (stem, dialect) = split(name)?;
    Dialect::READ_ORDER
        .into_iter()
        .take_while(|first| *first != dialect)
        .map(|first| first.file_name(stem))
        .find(|first| has(first))
}

/// Why a file is left out for `read`, the file of its layer that is read:
/// a file's name, or its path.
#[must_use]
pub fn read_in_place(read: &str) -> String {
    let name = read.rsplit(['/', '\\']).next().unwrap_or(read);
    format!("`{name}` is read in its place")
}

/// As [`read_in_place`], where the file `read` is there and cannot be
/// read: it has the name all the same.
#[must_use]
pub fn unread_in_place(read: &str) -> String {
    let name = read.rsplit(['/', '\\']).next().unwrap_or(read);
    format!("`{name}` has its name, and cannot be read")
}

/// Why a file that is a link is not read: what it leads to may be outside
/// the directory its layer is.
pub const LINK: &str = "a link, which the compile does not follow";

/// As [`unread_in_place`], where the file `read` is a link.
#[must_use]
pub fn link_in_place(read: &str) -> String {
    let name = read.rsplit(['/', '\\']).next().unwrap_or(read);
    format!("`{name}` has its name, and is a link, which is not followed")
}

/// Why a file is left out for `first`, the file of its layer that has its
/// name, where `unread` is why `first` was not read, if it was not.
#[must_use]
pub fn left_for(first: &str, unread: Option<&str>) -> String {
    match unread {
        None => read_in_place(first),
        Some(LINK) => link_in_place(first),
        Some(_) => unread_in_place(first),
    }
}

/// Takes out of the layer `files` what gives way to `unread`, a file of the
/// layer that is there and cannot be read: whether there was anything.
pub fn give_way<T>(files: &mut BTreeMap<String, T>, unread: &str) -> bool {
    let Some((stem, dialect)) = split(unread) else {
        return false;
    };
    let mut gave = false;
    for later in Dialect::READ_ORDER
        .into_iter()
        .skip_while(|first| *first != dialect)
        .skip(1)
    {
        gave |= files.remove(&later.file_name(stem)).is_some();
    }
    gave
}

/// Lays the files `over` over `under`, both by name: each replaces the file
/// of its name, and a component file the one of the other extension too.
/// Both files of a name in `over` are kept, for its reader to choose from
/// and to say so.
pub fn lay_over<T>(under: &mut BTreeMap<String, T>, over: impl IntoIterator<Item = (String, T)>) {
    let over: Vec<(String, T)> = over.into_iter().collect();
    for (name, _) in &over {
        if let Some((stem, _)) = split(name) {
            for dialect in Dialect::READ_ORDER {
                under.remove(&dialect.file_name(stem));
            }
        }
    }
    under.extend(over);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_qml_file_gives_way_to_the_ljos_file_beside_it() {
        let has = |name: &str| ["a/Card.ljos", "a/Card.qml", "Pad.qml"].contains(&name);
        assert_eq!(
            gives_way_to("a/Card.qml", has).as_deref(),
            Some("a/Card.ljos")
        );
        assert_eq!(gives_way_to("a/Card.ljos", has), None);
        assert_eq!(gives_way_to("Pad.qml", has), None);
        assert_eq!(gives_way_to("a/Card.js", has), None);
        assert_eq!(
            read_in_place("a/Card.ljos"),
            "`Card.ljos` is read in its place"
        );
    }

    #[test]
    fn a_ljos_file_that_cannot_be_read_has_its_name_all_the_same() {
        let mut files: BTreeMap<String, u8> = ["a/Card.qml", "Card.qml", "Pad.ljos"]
            .map(|n| (String::from(n), 0))
            .into();
        assert!(give_way(&mut files, "a/Card.ljos"));
        assert!(!give_way(&mut files, "Pad.qml"));
        assert!(!give_way(&mut files, "Card.js"));
        let kept: Vec<&str> = files.keys().map(String::as_str).collect();
        assert_eq!(kept, ["Card.qml", "Pad.ljos"]);
        assert_eq!(
            unread_in_place("a/Card.ljos"),
            "`Card.ljos` has its name, and cannot be read"
        );
    }

    #[test]
    fn a_file_is_said_to_be_left_out_for_what_became_of_the_one_with_its_name() {
        let left = |unread| left_for("a/Card.ljos", unread);
        assert_eq!(left(None), read_in_place("Card.ljos"));
        assert_eq!(left(Some("not UTF-8")), unread_in_place("Card.ljos"));
        assert_eq!(
            left(Some(LINK)),
            "`Card.ljos` has its name, and is a link, which is not followed"
        );
    }

    #[test]
    fn the_layer_on_top_has_the_name_whichever_extension_its_file_has() {
        let files = |names: &[&str]| -> BTreeMap<String, u8> {
            names.iter().map(|n| (String::from(*n), 0)).collect()
        };
        let mut under = files(&["Card.qml", "Pad.ljos", "a/Card.qml", "calc.js"]);
        lay_over(
            &mut under,
            ["Card.ljos", "Pad.qml", "Pad.ljos", "calc.js"].map(|n| (String::from(n), 1)),
        );
        let kept: Vec<(&str, u8)> = under.iter().map(|(n, v)| (n.as_str(), *v)).collect();
        assert_eq!(
            kept,
            [
                ("Card.ljos", 1),
                ("Pad.ljos", 1),
                ("Pad.qml", 1),
                ("a/Card.qml", 0),
                ("calc.js", 1),
            ]
        );
    }

    #[test]
    fn a_component_is_named_after_its_file() {
        for file in [
            "Form.qml",
            "Form.ljos",
            "Form.ui.qml",
            "a/Form.ui.ljos",
            "a\\Form.ui.qml",
            "a/Form.ui",
            "Form",
        ] {
            assert_eq!(component_name(file), "Form", "{file}");
        }
        assert_eq!(component_name("a.ui/Form.qml"), "Form");
        assert_eq!(component_name("calc.js"), "calc.js");
        assert_eq!(component_name(".ui"), ".ui");
    }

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
