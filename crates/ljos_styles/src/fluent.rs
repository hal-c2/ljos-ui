//! The FluentWinUI3 style's native types: none. Qt's page for the style
//! (<https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html>) documents
//! no attached properties, enumerations, environment variables or
//! configuration keys of its own; it is customised through `palette` alone,
//! and its files and `Ljos.Controls.Fluent` are plain QML. The function is
//! here so that `lib.rs` registers every style alike.

/// Registers the FluentWinUI3 style's native types, of which it has none.
pub(crate) fn register(_engine: &ljos_engine::Engine) {}
