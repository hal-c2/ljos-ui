//! Holds the enabled styles to what their manifests say the docs promise
//! (docs/research/native-styles.md, "The manifest"): every control a
//! manifest lists has a file or a stated fallback, every dialect module has
//! every name `Ljos.Controls` has, every file can be created, and every
//! attached property the docs list is on the native type. A style a Qt
//! release grows shows up here as a failing check after `styles:sync`.
//!
//! With no style feature on there is nothing to hold, so these are run with
//! `--features all` (and each style's feature alone) to mean anything.

use std::{fs, path::Path};

use ljos_engine::Engine;
use ljos_ir::Dialect;
use ljos_styles::STYLES;

/// This crate's QML, and `ljos_controls`', whose partial Material and
/// macOS styles still draw what this crate has no file of yet.
const OWN_QML: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/qml");
const CONTROLS_QML: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ljos_controls/qml");

fn engine() -> Engine {
    let engine = Engine::new();
    ljos_quick::register(&engine);
    ljos_controls::register(&engine);
    ljos_styles::register(&engine);
    engine
}

/// Whether `directory` of `root` has a file for `name`, in Qt's QML or
/// Ljós's dialect.
fn has_file(root: &str, directory: &str, name: &str) -> bool {
    let dir = Path::new(root).join(directory);
    [Dialect::Qml, Dialect::Ljos]
        .into_iter()
        .any(|dialect| dir.join(dialect.file_name(name)).is_file())
}

/// The type names of the component files directly in `directory` of
/// `root`, `.qml` and `.ljos` alike.
fn files(root: &str, directory: &str) -> Vec<String> {
    let Ok(entries) = fs::read_dir(Path::new(root).join(directory)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name();
            let (stem, _) = ljos_ir::files::split(name.to_str()?)?;
            Some(stem.to_owned())
        })
        .collect();
    names.sort();
    names
}

/// The names `Ljos.Controls` has, as its qmldir lists them.
fn ljos_controls_names() -> Vec<String> {
    let qmldir = Path::new(CONTROLS_QML).join("Ljos/Controls/qmldir");
    let text = fs::read_to_string(&qmldir).unwrap_or_else(|e| panic!("{}: {e}", qmldir.display()));
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            match words.next()? {
                "module" | "import" | "depends" | "plugin" | "classname" | "typeinfo"
                | "designersupported" | "internal" => None,
                "singleton" => words.next().map(str::to_owned),
                name => Some(name.to_owned()),
            }
        })
        .collect()
}

#[test]
fn every_manifest_control_has_a_file_or_a_fallback() {
    let engine = engine();
    let mut missing = Vec::new();
    for style in STYLES {
        for c in style.controls {
            let own = has_file(OWN_QML, style.directory, c.name)
                || has_file(CONTROLS_QML, style.directory, c.name);
            // A supported control may still be borrowed on purpose: a
            // `fallback` set by hand says the style's look is that one's.
            if c.supported && !own && c.fallback.is_empty() {
                missing.push(format!(
                    "{}.{}: the docs say the style draws it, and there is no file of it",
                    style.module, c.name
                ));
            }
            if engine.qml_type_file(style.module, c.name).is_none() {
                missing.push(format!("{}.{}: not in the module", style.module, c.name));
            }
        }
    }
    assert!(missing.is_empty(), "\n{}", missing.join("\n"));
}

#[test]
fn every_dialect_module_has_every_ljos_controls_name() {
    let engine = engine();
    let names = ljos_controls_names();
    assert!(names.iter().any(|n| n == "Button"), "{names:?}");
    let mut missing = Vec::new();
    for style in STYLES {
        for name in names.iter().map(String::as_str).chain([style.theme]) {
            if engine.qml_type_file(style.dialect_module, name).is_none() {
                missing.push(format!("{}.{name}", style.dialect_module));
            }
        }
    }
    assert!(missing.is_empty(), "missing: {missing:?}");
}

#[test]
fn every_dialect_module_draws_every_ljos_controls_name_itself() {
    // Borrowing is how a style starts; this names what it still borrows.
    let names = ljos_controls_names();
    let mut borrowed = Vec::new();
    for style in STYLES {
        // `Theme` is borrowed by design: the style's roles are `<Name>Theme`.
        for name in names.iter().filter(|n| *n != "Theme") {
            if !has_file(OWN_QML, style.dialect_directory, name) {
                borrowed.push(format!("{}.{name}", style.dialect_module));
            }
        }
    }
    assert!(borrowed.is_empty(), "still borrowed: {borrowed:?}");
}

#[test]
fn every_style_file_can_be_created() {
    let mut failed = Vec::new();
    for style in STYLES {
        for directory in [style.directory, style.dialect_directory] {
            for name in files(OWN_QML, directory) {
                // A singleton is made by the module, not by a file of an
                // application.
                if name == style.theme {
                    continue;
                }
                let engine = engine();
                let key = format!("{directory}/{name}");
                match engine.create_from_url(&key, None, Vec::new()) {
                    Ok(root) if engine.is_alive(root) => {}
                    Ok(_) => failed.push(format!("{key}: not alive")),
                    // A delegate's required properties are given by the view
                    // that creates it; made alone, it has none to take.
                    Err(error) if only_required_properties(&error.to_string()) => {}
                    Err(error) => failed.push(format!("{key}: {error}")),
                }
            }
        }
    }
    assert!(failed.is_empty(), "\n{}", failed.join("\n"));
}

fn only_required_properties(error: &str) -> bool {
    let mut lines = error
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .peekable();
    lines.peek().is_some()
        && lines.all(|l| l.contains("Required property") && l.contains("was not initialized"))
}

#[test]
fn every_attached_property_is_on_the_native_type() {
    let engine = engine();
    let mut missing = Vec::new();
    for style in STYLES {
        for a in style.attached {
            let Some(meta) = engine.lookup_type(style.module, a.name) else {
                missing.push(format!("{}.{}: no native type", style.module, a.name));
                continue;
            };
            let attached = meta.attached.map(|f| f());
            for p in a.properties {
                let on_type = meta.property_index(p.name).is_some()
                    || attached
                        .as_ref()
                        .is_some_and(|m| m.property_index(p.name).is_some());
                if !on_type {
                    let behaviour = if p.hand { "hand" } else { "data" };
                    missing.push(format!(
                        "{}.{} ({behaviour}, {})",
                        a.name, p.name, style.style
                    ));
                }
            }
        }
    }
    assert!(
        missing.is_empty(),
        "not yet on the native types: {missing:?}"
    );
}

#[test]
fn a_style_is_registered_only_when_enabled() {
    let engine = engine();
    for (module, enabled) in [
        ("QtQuick.Controls.iOS", cfg!(feature = "ios")),
        ("QtQuick.Controls.Windows", cfg!(feature = "windows")),
        (
            "QtQuick.Controls.FluentWinUI3",
            cfg!(feature = "fluentwinui3"),
        ),
        ("Ljos.Controls.iOS", cfg!(feature = "ios")),
        ("Ljos.Controls.macOS", cfg!(feature = "macos")),
        ("Ljos.Controls.Material", cfg!(feature = "material")),
        ("Ljos.Controls.Windows", cfg!(feature = "windows")),
        ("Ljos.Controls.Fluent", cfg!(feature = "fluentwinui3")),
    ] {
        assert_eq!(engine.has_module(module), enabled, "{module}");
    }
    assert_eq!(
        ljos_styles::style_names().count(),
        STYLES.len(),
        "one style per enabled feature"
    );
}

/// A style stands on its fallback style as Qt's qmldir of it imports that
/// style, so what reads the types' table gives the style what the table
/// that describes its fallback has, not only the files Ljós has of it.
#[test]
fn a_style_imports_its_fallback_style() {
    let engine = engine();
    for style in STYLES {
        assert_eq!(
            engine.imports_of(style.module),
            [format!("QtQuick.Controls.{}", style.fallback_style)],
            "{}",
            style.module
        );
    }
}
