//! The FluentWinUI3 style's native types. Qt's page for the style
//! (<https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html>) documents
//! no attached properties, enumerations, environment variables or
//! configuration keys of its own; it is customised through `palette` alone,
//! and its files are plain QML. `Ljos.Controls.Fluent` draws
//! `Appearance` per item, through `FluentLook` of its `.impl` module.

use ljos_controls::look_scope::{self, Look, LookScope, LookState};
use ljos_engine::{Engine, LjosObject, LjosType, MetaRef, ObjectId, PropIndex, QtObject};

/// `FluentLook` (`Ljos.Controls.Fluent.impl`): attaches [`FluentLookScope`], the
/// scheme an item is drawn with in the Fluent look
/// (`ljos_controls::look_scope`). In the `.impl` module: the look has no
/// attached API of its own, as `Appearance` covers what an app asks of it.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "Ljos.Controls.Fluent.impl",
    name = "FluentLook",
    attached = FluentLookScope,
    uncreatable
)]
pub struct FluentLookType {}

/// What `FluentLook.` attaches: `scheme`, the `FluentScheme` the item is drawn with,
/// which the look's controls read their roles from.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "FluentLookScope")]
pub struct FluentLookScope {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(readonly, notify, object = "FluentScheme")]
    pub scheme: Option<ObjectId>,
    #[ljos(skip)]
    state: LookState,
}

/// `Appearance.accent` is the scheme's `accent`, `surface` its `solidBase` and
/// `onSurface` its `textPrimary`.
const LOOK: Look = Look {
    module: "Ljos.Controls.Fluent",
    attached_module: "Ljos.Controls.Fluent.impl",
    theme: "FluentTheme",
    scheme_key: "Ljos/Controls/Fluent/FluentScheme",
    accent: "accent",
    surface: "solidBase",
    on_surface: "textPrimary",
};

impl LookScope for FluentLookScope {
    const LOOK: &'static Look = &LOOK;
    const SCHEME_PROP: PropIndex = FluentLookScope::SCHEME.index;
    fn attacher() -> MetaRef {
        MetaRef::Static(FluentLookType::static_meta())
    }
    fn state(&self) -> &LookState {
        &self.state
    }
}
/// Registers `FluentLook`.
pub(crate) fn register(engine: &Engine) {
    look_scope::register::<FluentLookScope>(engine);
}
