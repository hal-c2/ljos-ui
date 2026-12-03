//! The Windows style (`QtQuick.Controls.Windows`, `Ljos.Controls.Windows`).
//!
//! Qt documents no attached type, singleton, enum, environment variable or
//! `qtquickcontrols2.conf` key of the Windows style's own
//! (<https://doc.qt.io/qt-6/qtquickcontrols-windows.html>: it follows the
//! theme and colours set in Windows Settings and has no API to customise
//! it). So the style is QML alone, under `qml/QtQuick/Controls/Windows`
//! and `qml/Ljos/Controls/Windows`, and has no native types to register.
//! The four controls the docs say it does not have yet (BusyIndicator,
//! PageIndicator, TabBar and Tumbler) are Fusion's, as the manifest's
//! `fallback` says.

use ljos_engine::Engine;

/// Registers the style's native types: none, as above. Kept so the style
/// is registered as the others are, and has a place for any the docs
/// add.
pub(crate) fn register(_engine: &Engine) {}
