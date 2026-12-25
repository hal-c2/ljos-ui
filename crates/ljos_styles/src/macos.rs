//! The macOS look's native types of Ljós's API. Qt's attached macOS types
//! are `ljos_controls`'. `Ljos.Controls.macOS` draws `Appearance` per
//! item, through `MacOSLook` of its `.impl` module.

use ljos_controls::look_scope::{self, Look, LookScope, LookState};
use ljos_engine::{Engine, LjosObject, LjosType, MetaRef, ObjectId, PropIndex, QtObject};

/// `MacOSLook` (`Ljos.Controls.macOS.impl`): attaches [`MacOSLookScope`], the
/// scheme an item is drawn with in the macOS look
/// (`ljos_controls::look_scope`). In the `.impl` module: the look has no
/// attached API of its own, as `Appearance` covers what an app asks of it.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "Ljos.Controls.macOS.impl",
    name = "MacOSLook",
    attached = MacOSLookScope,
    uncreatable
)]
pub struct MacOSLookType {}

/// What `MacOSLook.` attaches: `scheme`, the `MacOSScheme` the item is drawn with,
/// which the look's controls read their roles from.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "MacOSLookScope")]
pub struct MacOSLookScope {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(readonly, notify, object = "MacOSScheme")]
    pub scheme: Option<ObjectId>,
    #[ljos(skip)]
    state: LookState,
}

/// `Appearance.accent` is the scheme's `accent`, `surface` its `windowBackground` and
/// `onSurface` its `label`.
const LOOK: Look = Look {
    module: "Ljos.Controls.macOS",
    attached_module: "Ljos.Controls.macOS.impl",
    theme: "MacOSTheme",
    scheme_key: "Ljos/Controls/macOS/MacOSScheme",
    accent: "accent",
    surface: "windowBackground",
    on_surface: "label",
};

impl LookScope for MacOSLookScope {
    const LOOK: &'static Look = &LOOK;
    const SCHEME_PROP: PropIndex = MacOSLookScope::SCHEME.index;
    fn attacher() -> MetaRef {
        MetaRef::Static(MacOSLookType::static_meta())
    }
    fn state(&self) -> &LookState {
        &self.state
    }
}
/// Registers `MacOSLook`.
pub(crate) fn register(engine: &Engine) {
    look_scope::register::<MacOSLookScope>(engine);
}
