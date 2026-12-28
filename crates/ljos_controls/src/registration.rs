//! The part the controls are registered in (docs/ARCHITECTURE.md §5.5,
//! docs/research/14-tree-shaking.md §3).

use ljos_engine::Part;

pub use crate::built::{Built, MADE_IN_STYLE, built, register_built};

/// `QtQuick.Templates`, `QtQuick.Controls`, every style's files and Ljós's
/// controls, then [`DESIGN`], [`STUDIO`] and [`PLATFORM_MENUS`].
pub static CONTROLS: Part =
    Part::new("controls::CONTROLS", super::register_controls).needs(&["controls::WINDOW"]);

/// What the toolkit has of the program's window and of the program itself:
/// `Window`, `WindowContainer`, `Screen` and `Application` (`App` and
/// `Qt.application`), and the palette items and windows hand down.
///
/// Every program has it, whatever its QML names: the window it is shown in
/// is one of these, and `App` is there for scripts that import nothing. It
/// is no part of [`CONTROLS`], so that a program that asks how long its
/// animations may be, or how large its screen is, does not carry the
/// controls for the answer.
pub static WINDOW: Part = Part::new("controls::WINDOW", crate::window::register_part).always();

/// The system's menus as `Qt.labs.platform` and `Ljos.Platform.Menus` have
/// them: for any window, with or without a control in it.
pub static PLATFORM_MENUS: Part =
    Part::new("controls::PLATFORM_MENUS", crate::platform_menu::register)
        .needs(&["controls::WINDOW"]);

/// Ljós's design module (`Ljos.Design`), with `Appearance`: a part of its
/// own, so a build whose QML reaches none of it neither registers nor
/// carries its files.
///
/// Its Rust makes the module's singletons by name, whichever of them the
/// QML names: `Colors` for `Appearance` and for whether the palette is the
/// dark one, and each one a theme sets.
pub static DESIGN: Part =
    Part::new("controls::DESIGN", crate::appearance::register_design).loads(&[
        "Ljos/Design/Colors",
        "Ljos/Design/Corners",
        "Ljos/Design/Materials",
        "Ljos/Design/Motion",
        "Ljos/Design/Spacing",
        "Ljos/Design/Typography",
    ]);

/// Design Studio's modules (`QtQuick.Studio.*`), as [`DESIGN`].
pub static STUDIO: Part = Part::new("controls::STUDIO", ljos_studio::register);

/// What a shaken build registers in place of [`CONTROLS`]: the same native
/// types, and of the styles' files only those its QML reaches, from the
/// packs [`register_built`] is given. It is not among the parts a build
/// chooses from; [`register_built`] registers it.
pub static BUILT: Part =
    Part::new("controls::BUILT", crate::built::register_built_part).needs(&["controls::WINDOW"]);

#[cfg(test)]
mod tests {
    use ljos_engine::Engine;

    use super::*;

    #[test]
    fn register_is_the_part_and_runs_once() {
        let engine = Engine::new();
        ljos_quick::register(&engine);
        crate::register(&engine);
        crate::register(&engine);
        let controls: Vec<&str> = engine
            .registered_parts()
            .iter()
            .map(|p| p.name)
            .filter(|n| n.starts_with("controls::"))
            .collect();
        // The window's types, Ljós's design module, Design Studio's and the
        // system's menus are parts of their own, registered by the
        // controls'.
        assert_eq!(
            controls,
            [
                CONTROLS.name,
                WINDOW.name,
                DESIGN.name,
                STUDIO.name,
                PLATFORM_MENUS.name
            ]
        );
        let button = engine
            .registered_types()
            .into_iter()
            .find(|t| t.module == "QtQuick.Controls" && t.name == "Button")
            .expect("QtQuick.Controls.Button is registered");
        assert_eq!(button.owners, [CONTROLS.name]);
    }

    /// What a program with no control still has: a build that keeps a part
    /// for one of these alone would carry every control for it.
    #[test]
    fn the_window_part_owns_what_a_program_with_no_control_reads() {
        let engine = Engine::new();
        ljos_quick::register(&engine);
        crate::register(&engine);
        let types = engine.registered_types();
        for (module, name) in [
            ("QtQuick", "Window"),
            ("QtQuick.Window", "Window"),
            ("QtQuick", "WindowContainer"),
            ("QtQuick", "CloseEvent"),
            ("QtQuick", "Application"),
            ("QtQuick", "Screen"),
            ("Ljos.Ui", "Window"),
            ("Ljos.Ui", "Application"),
            ("Ljos.Ui", "Screen"),
        ] {
            let ty = types
                .iter()
                .find(|t| t.module == module && t.name == name)
                .unwrap_or_else(|| panic!("{module}.{name} is registered"));
            assert!(
                ty.owners.contains(&WINDOW.name) && !ty.owners.contains(&CONTROLS.name),
                "{module}.{name}: {:?}",
                ty.owners
            );
        }
        let menu = types
            .iter()
            .find(|t| t.module == "Ljos.Platform.Menus" && t.name == "Menu")
            .expect("Ljos.Platform.Menus.Menu is registered");
        assert_eq!(menu.owners, [PLATFORM_MENUS.name]);
    }

    /// Each style but Basic imports Basic, as Qt's qmldir of it does, so a
    /// table of the types gives the style Basic's controls from whichever
    /// table describes Basic.
    #[test]
    fn a_style_imports_basic() {
        let engine = Engine::new();
        ljos_quick::register(&engine);
        crate::register(&engine);
        for uri in crate::CONTROLS {
            let imports = engine.imports_of(uri);
            if matches!(uri, "QtQuick.Controls" | "QtQuick.Controls.Basic") {
                assert!(imports.is_empty(), "{uri}: {imports:?}");
            } else {
                assert_eq!(imports, ["QtQuick.Controls.Basic"], "{uri}");
            }
        }
    }

    #[test]
    fn a_built_registration_has_only_the_files_of_its_pack() {
        let full = crate::style::embedded_pack();
        let keep = |key: &str| key == "QtQuick/Controls/Basic/Button";
        let files: Vec<(&str, &[u8])> = crate::style::pack_entries(full)
            .into_iter()
            .filter(|(key, _)| keep(key))
            .collect();
        assert_eq!(files.len(), 1, "Basic's Button is in the pack");
        let pack: &'static [u8] = Box::leak(crate::style::write_pack(files).into_boxed_slice());
        let engine = Engine::new();
        ljos_quick::register(&engine);
        register_built(
            &engine,
            Built {
                style: "Basic",
                styles: &["Basic"],
                pack,
                styles_pack: &[],
            },
        );
        let parts: Vec<&str> = engine
            .registered_parts()
            .iter()
            .map(|p| p.name)
            .filter(|n| n.starts_with("controls::"))
            .collect();
        assert_eq!(parts, [BUILT.name, WINDOW.name]);
        let types = engine.registered_types();
        let of = |module: &str, name: &str| {
            types
                .iter()
                .find(|t| t.module == module && t.name == name)
                .and_then(|t| t.file.clone())
        };
        assert_eq!(
            of("QtQuick.Controls", "Button").as_deref(),
            Some("QtQuick/Controls/Basic/Button")
        );
        assert_eq!(of("QtQuick.Controls", "Slider"), None);
        // A style the build has no file of draws with Basic's, as one
        // that has no file of a control does.
        assert_eq!(
            of("QtQuick.Controls.Fusion", "Button").as_deref(),
            Some("QtQuick/Controls/Basic/Button")
        );
        // The templates are there whatever the pack has.
        assert!(
            types
                .iter()
                .any(|t| t.module == "QtQuick.Templates" && t.name == "ComboBox")
        );
        // A build that leaves the rest out is not a build script that
        // failed: nothing is warned of.
        let log: Vec<String> = engine.take_log().iter().map(|e| e.line()).collect();
        assert!(!log.iter().any(|l| l.contains("has no types")), "{log:?}");
    }
}
