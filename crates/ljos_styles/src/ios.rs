//! The iOS style's native types.
//!
//! <https://doc.qt.io/qt-6/qtquickcontrols-ios.html> gives the iOS style no
//! attached type, enum, environment variable or `qtquickcontrols2.conf`
//! key of its own: it is chosen as any style is, and changed only through
//! the palette's text roles. What it draws with is QML
//! (`qml/QtQuick/Controls/iOS/impl/IOSStyle.qml`, and `IOSScheme` in
//! `qml/Ljos/Controls/iOS`). `Ljos.Controls.iOS` draws `Appearance` per
//! item, through `IOSLook` of its `.impl` module.

use ljos_controls::look_scope::{self, Look, LookScope, LookState};
use ljos_engine::{Engine, LjosObject, LjosType, MetaRef, ObjectId, PropIndex, QtObject};

/// `IOSLook` (`Ljos.Controls.iOS.impl`): attaches [`IOSLookScope`], the
/// scheme an item is drawn with in the iOS look
/// (`ljos_controls::look_scope`). In the `.impl` module: the look has no
/// attached API of its own, as `Appearance` covers what an app asks of it.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "Ljos.Controls.iOS.impl",
    name = "IOSLook",
    attached = IOSLookScope,
    uncreatable
)]
pub struct IOSLookType {}

/// What `IOSLook.` attaches: `scheme`, the `IOSScheme` the item is drawn with,
/// which the look's controls read their roles from.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "IOSLookScope")]
pub struct IOSLookScope {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(readonly, notify, object = "IOSScheme")]
    pub scheme: Option<ObjectId>,
    #[ljos(skip)]
    state: LookState,
}

/// `Appearance.accent` is the scheme's `tint`, `surface` its `systemGroupedBackground` and
/// `onSurface` its `label`.
const LOOK: Look = Look {
    module: "Ljos.Controls.iOS",
    attached_module: "Ljos.Controls.iOS.impl",
    theme: "IOSTheme",
    scheme_key: "Ljos/Controls/iOS/IOSScheme",
    accent: "tint",
    surface: "systemGroupedBackground",
    on_surface: "label",
};

impl LookScope for IOSLookScope {
    const LOOK: &'static Look = &LOOK;
    const SCHEME_PROP: PropIndex = IOSLookScope::SCHEME.index;
    fn attacher() -> MetaRef {
        MetaRef::Static(IOSLookType::static_meta())
    }
    fn state(&self) -> &LookState {
        &self.state
    }
}
/// Registers `IOSLook`.
pub(crate) fn register(engine: &Engine) {
    look_scope::register::<IOSLookScope>(engine);
}
