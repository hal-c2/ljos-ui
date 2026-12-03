//! The iOS style's native types: none.
//!
//! <https://doc.qt.io/qt-6/qtquickcontrols-ios.html> gives the iOS style no
//! attached type, enum, environment variable or `qtquickcontrols2.conf`
//! key of its own: it is chosen as any style is, and changed only through
//! the palette's text roles. Everything it draws with is QML
//! (`qml/QtQuick/Controls/iOS/impl/IOSStyle.qml`, and `IOSTheme` in
//! `qml/Ljos/Controls/iOS`), so registering the style is registering its
//! modules, which `lib.rs` does for every enabled style.

use ljos_engine::Engine;

/// Registers the iOS style's native types, of which it has none.
pub(crate) fn register(_engine: &Engine) {}
