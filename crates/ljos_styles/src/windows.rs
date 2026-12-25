//! The Windows style (`QtQuick.Controls.Windows`, `Ljos.Controls.Windows`).
//!
//! Qt documents no attached type, singleton, enum, environment variable or
//! `qtquickcontrols2.conf` key of the Windows style's own
//! (<https://doc.qt.io/qt-6/qtquickcontrols-windows.html>: it follows the
//! theme and colours set in Windows Settings and has no API to customise
//! it). So the style is QML, under `qml/QtQuick/Controls/Windows` and
//! `qml/Ljos/Controls/Windows`, but for `WindowsLook` of
//! `Ljos.Controls.Windows.impl`, through which Ljós's look draws
//! `Appearance` per item. The four controls the docs say it does not have
//! yet (BusyIndicator, PageIndicator, TabBar and Tumbler) are Fusion's, as
//! the manifest's `fallback` says.

use ljos_controls::look_scope::{self, Look, LookScope, LookState};
use ljos_engine::{Engine, LjosObject, LjosType, MetaRef, ObjectId, PropIndex, QtObject};

/// `WindowsLook` (`Ljos.Controls.Windows.impl`): attaches [`WindowsLookScope`], the
/// scheme an item is drawn with in the Windows look
/// (`ljos_controls::look_scope`). In the `.impl` module: the look has no
/// attached API of its own, as `Appearance` covers what an app asks of it.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "Ljos.Controls.Windows.impl",
    name = "WindowsLook",
    attached = WindowsLookScope,
    uncreatable
)]
pub struct WindowsLookType {}

/// What `WindowsLook.` attaches: `scheme`, the `WindowsScheme` the item is drawn with,
/// which the look's controls read their roles from.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "WindowsLookScope")]
pub struct WindowsLookScope {
    #[ljos(base)]
    pub object: QtObject,
    #[ljos(readonly, notify, object = "WindowsScheme")]
    pub scheme: Option<ObjectId>,
    #[ljos(skip)]
    state: LookState,
}

/// `Appearance.accent` is the scheme's `highlight`, `surface` its `window` and
/// `onSurface` its `windowText`.
const LOOK: Look = Look {
    module: "Ljos.Controls.Windows",
    attached_module: "Ljos.Controls.Windows.impl",
    theme: "WindowsTheme",
    scheme_key: "Ljos/Controls/Windows/WindowsScheme",
    accent: "highlight",
    surface: "window",
    on_surface: "windowText",
};

impl LookScope for WindowsLookScope {
    const LOOK: &'static Look = &LOOK;
    const SCHEME_PROP: PropIndex = WindowsLookScope::SCHEME.index;
    fn attacher() -> MetaRef {
        MetaRef::Static(WindowsLookType::static_meta())
    }
    fn state(&self) -> &LookState {
        &self.state
    }
}
/// Registers `WindowsLook`.
pub(crate) fn register(engine: &Engine) {
    look_scope::register::<WindowsLookScope>(engine);
}
