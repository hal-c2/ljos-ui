//! `Ljos.Controls`: the controls of Ljós's API in Ljós's own style
//! (docs/DIALECT.md §4.16).
//!
//! The style is written in QML under `qml/Ljos/Controls`, drawn with the
//! roles of its `Theme` singleton, which derives them as
//! [`ljos_design::roles`] does. Basic's look stays in `Ljos.Controls.Basic`
//! ([`crate::ljos`]), which is what a file lowered from Qt imports.
//! The controls this style has no look of its own for yet are Basic's
//! files under the same names, so a file can move from one module to the
//! other by its import alone.

use ljos_engine::{Engine, LjosType, MetaRef, Version};
use ljos_platform::{ColorDialog, FileDialog, FolderDialog, FontDialog, MessageDialog};

use crate::ljos::DRAWN;
use crate::style::BASIC;
use crate::util;

/// The module's name, as a file imports it.
pub const MODULE: &str = "Ljos.Controls";

/// The style's directory in the component library.
pub const DIRECTORY: &str = "Ljos/Controls";

/// The module of the parts the style's controls share, such as the
/// surface a popup and a menu are drawn on, and its directory.
const PARTS_MODULE: &str = "Ljos.Controls.impl";
pub const PARTS: &str = "Ljos/Controls/impl";

/// `built` says the files are a shaken build's, which has none of the
/// style's when its QML does not import the module: no warning then.
pub(crate) fn register(
    engine: &Engine,
    own: &[String],
    parts: &[String],
    basic: &[String],
    built: bool,
) {
    let version = Version::new(1, 0);
    crate::ljos::register_templates(engine, MODULE, version);
    // The same dialogs as `Ljos.Controls.Basic`: the system draws them.
    for meta in [
        FileDialog::static_meta(),
        FolderDialog::static_meta(),
        ColorDialog::static_meta(),
        FontDialog::static_meta(),
        MessageDialog::static_meta(),
    ] {
        engine.register_type(MODULE, version, MetaRef::Static(meta));
    }
    if own.is_empty() && !built {
        util::warn(
            engine,
            format!(
                "{MODULE} has no types: its style was not compiled when ljos_controls was \
                 built (its build script says why)"
            ),
        );
    }
    // What the style has no look of its own for yet is Basic's, so the
    // module has every control `Ljos.Controls.Basic` has.
    let borrowed = DRAWN
        .iter()
        .filter(|n| !own.iter().any(|o| o == *n) && basic.iter().any(|b| b == *n))
        .map(|n| format!("{BASIC}/{n}"));
    for key in own.iter().map(|n| format!("{DIRECTORY}/{n}")) {
        match engine.register_file_type(MODULE, version, &key) {
            // The style's font is its own, under what an author sets.
            Ok(()) => crate::style_font::remember(engine, &key, DIRECTORY),
            Err(err) => util::warn(engine, format!("{MODULE}: {err}")),
        }
    }
    for key in borrowed {
        if let Err(err) = engine.register_file_type(MODULE, version, &key) {
            util::warn(engine, format!("{MODULE}: {err}"));
        }
    }
    for name in parts {
        let key = format!("{PARTS}/{name}");
        if let Err(err) = engine.register_file_type(PARTS_MODULE, version, &key) {
            util::warn(engine, format!("{PARTS_MODULE}: {err}"));
        }
    }
}
