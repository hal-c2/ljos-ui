//! What a crate of further styles builds on: `ljos_styles` packs its QML
//! as this crate's build script does, adds it as component libraries and
//! registers its modules with the same loop as [`crate::register`]'s, so
//! the pieces that loop uses are here, and nothing more.
//!
//! Its files may have the keys of this crate's own (Material's, macOS's):
//! it adds its libraries with
//! [`Engine::add_component_library_over`](ljos_engine::Engine::add_component_library_over),
//! so its files are the ones found, and registering a type again replaces
//! it, so its registrations are the ones a file gets.

use std::cell::RefCell;
use std::collections::HashMap;

use ljos_engine::{Engine, LjosType, MetaObject};

pub use crate::ljos::{DRAWN, TEMPLATES};
pub use crate::ljos_style::{DIRECTORY as LJOS_DIRECTORY, MODULE as LJOS_MODULE};
pub use crate::style::{
    BASIC, FUSION, MACOS, MATERIAL, STYLES_URL_PREFIX, StyleLibrary, UNIVERSAL, embedded_pack,
    pack_entries, write_pack,
};
use crate::{AbstractButton, Action, ButtonGroup, Calendar, CalendarModel, ContextMenu, Overlay};

/// The types every `QtQuick.Controls.<Style>` module has that no style
/// draws: they are the templates themselves.
pub const LOOKLESS: &[fn() -> &'static MetaObject] = &[
    AbstractButton::static_meta,
    Action::static_meta,
    ButtonGroup::static_meta,
    Overlay::static_meta,
    Calendar::static_meta,
    CalendarModel::static_meta,
    ContextMenu::static_meta,
];

/// The modules a crate the program may be built without brings, with the
/// feature of the `ljos` crate that brings each. `QtQuick.Controls.Material`
/// and `.macOS` are not here: this crate has them in part.
const OPT_IN: &[(&str, &str)] = &[
    ("QtQuick.Controls.iOS", "styles-ios"),
    ("QtQuick.Controls.Windows", "styles-windows"),
    ("QtQuick.Controls.FluentWinUI3", "styles-fluentwinui3"),
    ("Ljos.Controls.iOS", "styles-ios"),
    ("Ljos.Controls.macOS", "styles-macos"),
    ("Ljos.Controls.Material", "styles-material"),
    ("Ljos.Controls.Windows", "styles-windows"),
    ("Ljos.Controls.Fluent", "styles-fluentwinui3"),
];

/// Tells the engine which feature brings each module of [`OPT_IN`], so a
/// program built without it says so where it says the module is not
/// installed, as for any opt-in module.
pub(crate) fn register_hints(engine: &Engine) {
    for (uri, feature) in OPT_IN {
        engine.register_module_hint(
            uri,
            &format!(
                "it is one of the styles of the ljos_styles crate, which the `{feature}` \
                 feature of the ljos crate brings (`styles` brings them all)"
            ),
        );
    }
}

/// The type names of each directory of this crate's pack.
#[derive(Default)]
pub(crate) struct StyleNames(pub(crate) RefCell<HashMap<String, Vec<String>>>);

/// The type names this crate's pack has files for in `directory`
/// (`QtQuick/Controls/Basic`), sorted; empty before [`crate::register`].
pub fn style_names(engine: &Engine, directory: &str) -> Vec<String> {
    engine
        .extension::<StyleNames>()
        .0
        .borrow()
        .get(directory)
        .cloned()
        .unwrap_or_default()
}

/// Notes that the library file `key` is one of the style in `directory`,
/// for the font a control of it starts from: Material's and Universal's
/// have their own, any other the application's.
pub fn remember(engine: &Engine, key: &str, directory: &str) {
    crate::style_font::remember(engine, key, directory);
}

/// Notes that the library file `key` is one of a dialect module whose
/// font sizes are those of the singleton `singleton` of `module`, as
/// `Ljos.Controls`' are its `Theme`'s (`fontSize`, `fontSizeSmall`).
pub fn remember_themed(engine: &Engine, key: &str, module: &'static str, singleton: &'static str) {
    crate::style_font::remember_themed(engine, key, module, singleton);
}

/// Logs `what` as a warning of the controls' category.
pub fn warn(engine: &Engine, what: impl Into<String>) {
    crate::util::warn(engine, what);
}
