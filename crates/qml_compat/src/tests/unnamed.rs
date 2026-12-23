//! Every type Ljós implements under a Qt module has a name in Ljós's API
//! that the pass writes for it, or a written reason to have none
//! ([`crate::unnamed`]), so a file is never kept only because nobody named
//! a type.

use qt_types::{Module, Type};

use super::*;
use crate::{
    modules::{self, Ljos, Qt},
    unnamed::{self, MODULES, TYPES},
};

/// The Qt modules Ljós has types in: its own table's.
fn built_in() -> Vec<&'static Module> {
    let own: Vec<&str> = qt_types::own_text()
        .lines()
        .filter_map(|line| line.strip_prefix("module "))
        .filter(|uri| uri.starts_with("Qt"))
        .collect();
    assert!(own.contains(&"QtQuick"), "{own:?}");
    own.into_iter()
        .map(|uri| qt_types::module(uri).unwrap_or_else(|| panic!("{uri} is not described")))
        .collect()
}

/// The types of `module` Ljós implements, by their names. A value type
/// (`color`) is in Ljós's API as it is, which its lower-case name says.
fn types_of(module: &Module) -> Vec<(&'static str, &'static Type)> {
    let native = qt_types::native_types(module.uri).unwrap_or_default();
    let written = qt_types::written_types(module.uri).unwrap_or_default();
    native
        .into_iter()
        .chain(written)
        .filter_map(|name| Some((name, module.type_named(name)?)))
        .filter(|(_, ty)| ty.is_built)
        .collect()
}

/// The Ljós module the pass writes for `name` of the Qt module `uri`, and
/// whether it has it. None for a module the pass does not lower.
fn lowered_to(uri: &str, name: &str, ty: &'static Type) -> Option<(Ljos, bool)> {
    let row = modules::row(uri)?;
    let described = |uri: &str| qt_types::module(uri).unwrap_or_else(|| panic!("no {uri}"));
    // Those of a module that is looked up among `QtQuick`'s are found as
    // `QtQuick`'s are, which every file has.
    let quick = [Qt::Quick, Qt::Qml, Qt::Models, Qt::Window];
    let qt = if !quick.contains(&row.qt) {
        row.qt
    } else if described("QtQml").has(ty) {
        Qt::Qml
    } else if described("QtQuick").has(ty) {
        Qt::Quick
    } else {
        row.qt
    };
    Some(modules::lowered(qt, name, Ljos::Controls, |ljos| {
        qt_types::module(ljos.uri())
    }))
}

#[test]
fn every_type_ljos_has_of_qt_s_has_a_name_in_ljos_api_or_a_reason() {
    let mut without = Vec::new();
    for module in built_in() {
        let uri = module.uri;
        // A style is built from these, and a test is run as it is written:
        // a file imports them by Qt's name (docs/DIALECT.md §4.23).
        if modules::as_written(uri).is_some() || uri == "QtTest" {
            continue;
        }
        if unnamed::why_module(uri).is_some() {
            continue;
        }
        for (name, ty) in types_of(module) {
            match lowered_to(uri, name, ty) {
                Some((_, true)) => {}
                _ if unnamed::why(name, ty).is_some() => {}
                Some((ljos, false)) => without.push(format!(
                    "`{name}` of {uri}: register it in {} too, beside where {uri} gets it",
                    ljos.uri()
                )),
                None => without.push(format!(
                    "`{name}` of {uri}: give {uri} a row in crates/qml_compat/src/modules.rs, \
                     with the Ljós module that has its types"
                )),
            }
        }
    }
    assert!(
        without.is_empty(),
        "Ljós implements these types and its API has no name for them, so `ljos migrate` keeps \
         every file that uses one:\n  {}\nThen write crates/qt_types/src/ljos.txt again \
         (LJOS_OWN_TYPES=write cargo test -p ljos_cli --test it -- own_types::). Where a file of \
         Ljós's API is to write something else, say what in crates/qml_compat/src/unnamed.rs.",
        without.join("\n  ")
    );
}

/// A reason goes when what it is about does: the type has a name, or Ljós
/// has it no more.
#[test]
fn every_reason_is_of_a_type_ljos_has_and_does_not_name() {
    for entry in TYPES {
        let (uri, name) = (entry.module, entry.name);
        let ty = qt_types::module(uri)
            .and_then(|module| module.type_named(name))
            .filter(|ty| ty.is_built)
            .unwrap_or_else(|| panic!("Ljós has no `{name}` of {uri}: take it off TYPES"));
        assert!(
            !lowered_to(uri, name, ty).is_some_and(|(_, has)| has),
            "`{name}` of {uri} has a name in Ljós's API: take it off TYPES"
        );
    }
    let built = built_in();
    for (module, _) in MODULES {
        let of = built.iter().filter(|m| unnamed::covers(module, m.uri));
        let types: usize = of.map(|m| types_of(m).len()).sum();
        assert!(
            types > 0,
            "Ljós has no type in {module}: take it off MODULES"
        );
        assert!(
            !modules::ROWS
                .iter()
                .any(|row| unnamed::covers(module, row.uri)),
            "{module} is lowered: take it off MODULES"
        );
    }
}

/// A file kept for good says so, and what to write instead: not that the
/// type is to come.
#[test]
fn a_file_kept_for_a_type_with_no_name_says_why() {
    for (source, name) in [
        (
            "import QtQuick\nItem { WorkerScript { } }\n",
            "WorkerScript",
        ),
        (
            "import QtQuick\nItem { property var mesh: GridMesh { } }\n",
            "GridMesh",
        ),
        (
            "import QtQuick\nItem { property PointerHandler by }\n",
            "PointerHandler",
        ),
        (
            "import QtQuick\nimport QtQuick.Layouts\nItem { LayoutItemProxy { } }\n",
            "LayoutItemProxy",
        ),
    ] {
        let why = TYPES.iter().find(|t| t.name == name).expect(name).why;
        assert_eq!(
            cause_of(source),
            Cause::Unnamed {
                name: name.into(),
                why
            },
            "{source}"
        );
        assert_eq!(
            kept_for(source),
            format!("`{name}` has no name in Ljós's API: {why}")
        );
    }
}

/// A module Ljós's API names nothing of says why as well, those under a
/// family's name among them; one Ljós has nothing for is not lowered yet.
#[test]
fn a_file_kept_for_a_module_with_no_name_says_why() {
    for uri in [
        "QtQml.WorkerScript",
        "QtQuick.Studio.Components",
        "QtQuick.Studio.DesignEffects",
        "QtQuick3D.Particles3D.impl",
    ] {
        let why = unnamed::why_module(uri).expect(uri);
        let source = format!("import QtQuick\nimport {uri}\nItem {{ }}\n");
        assert_eq!(
            cause_of(&source),
            Cause::ModuleUnnamed {
                uri: uri.into(),
                why
            }
        );
        assert_eq!(
            kept_for(&source),
            format!("it imports `{uri}`, which has no name in Ljós's API: {why}")
        );
    }
    for uri in ["QtQuick.StudioKit", "QtQuick3D.Particles3D", "QtCharts"] {
        assert_eq!(unnamed::why_module(uri), None, "{uri}");
    }
}
