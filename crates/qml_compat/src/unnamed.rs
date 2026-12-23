//! The types Ljós implements under a Qt module and gives no name of its
//! own, each with the reason: what a file of Ljós's API writes instead, or
//! whose the type is. `ljos migrate` keeps a file that names one, and says
//! the reason.
//!
//! A type is here for a reason that lasts. One that Ljós's API has only not
//! named yet is not: it gets its name in the `Ljos.*` module its Qt module
//! lowers to (`crate::modules`), which `tests::unnamed` asks of every type
//! Ljós has.

use qt_types::Type;

/// A Qt type with no name in Ljós's API.
pub(crate) struct Unnamed {
    pub module: &'static str,
    pub name: &'static str,
    /// Read after "it has no name in Ljós's API: ".
    pub why: &'static str,
}

pub(crate) const TYPES: &[Unnamed] = &[
    Unnamed {
        module: "QtQml",
        name: "WorkerScript",
        why: WORKER,
    },
    // With a name, a file that reads `Positioner.index` in a component of its
    // own would be lowered, and read -1 in the `Row` of `Ljos.Layout` that
    // holds it, which is no positioner.
    Unnamed {
        module: "QtQuick",
        name: "Positioner",
        why: "only Qt's positioners tell an item its place among them, and a delegate has \
              its `index`",
    },
    // It cannot be created, and every gesture is a type of its own.
    Unnamed {
        module: "QtQuick",
        name: "PointerHandler",
        why: "it is what Qt's handlers are built on, and a file names the gesture it means \
              (`Tap`, `Drag`) or `Controller`",
    },
    Unnamed {
        module: "QtQuick",
        name: "GridMesh",
        why: "a `ShaderItem`'s `grid` takes its place (`grid: size(4, 2)`)",
    },
    Unnamed {
        module: "QtQuick.Layouts",
        name: "LayoutItemProxy",
        why: "a `Box` whose `direction` is bound takes the place of the layouts it shows an \
              item in, which a person merges",
    },
];

const WORKER: &str = "a `Worker` takes its place, whose module answers with what its `onMessage` \
                      returns, so the script is ported by hand";

/// The Qt modules Ljós's API names nothing of, though Ljós has types there,
/// with the reason. One with a `.*` is every module under it too.
pub(crate) const MODULES: &[(&str, &str)] = &[
    ("QtQml.WorkerScript", WORKER),
    // DECISION: a file Design Studio exported is one it opens again, and it
    // reads QML alone.
    (
        "QtQuick.Studio.*",
        "Qt Design Studio writes the files that import it and opens them again, so they stay \
         `.qml`",
    ),
    (
        "QtQuick3D.Particles3D.impl",
        "it is what the particles of `QtQuick3D.Particles3D` are built from, which a file names \
         instead",
    ),
];

/// Why Ljós's API has no name for `ty`, which Qt calls `name`. A type of
/// another module that shares the name is not it.
pub(crate) fn why(name: &str, ty: &'static Type) -> Option<&'static str> {
    TYPES
        .iter()
        .find(|unnamed| {
            unnamed.name == name
                && qt_types::module(unnamed.module)
                    .and_then(|module| module.type_named(name))
                    .is_some_and(|qt_s| std::ptr::eq(qt_s, ty))
        })
        .map(|unnamed| unnamed.why)
}

/// Why Ljós's API names nothing of the Qt module `uri`.
pub(crate) fn why_module(uri: &str) -> Option<&'static str> {
    MODULES
        .iter()
        .find(|(module, _)| covers(module, uri))
        .map(|(_, why)| *why)
}

/// Whether `module`, as [`MODULES`] writes it, is `uri`.
pub(crate) fn covers(module: &str, uri: &str) -> bool {
    match module.strip_suffix(".*") {
        Some(family) => uri
            .strip_prefix(family)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.')),
        None => module == uri,
    }
}
