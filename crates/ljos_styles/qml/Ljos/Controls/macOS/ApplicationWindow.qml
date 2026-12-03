// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS look of
// Ljos.Controls' ApplicationWindow, the same API (crates/ljos_controls/qml/
// Ljos/Controls/ApplicationWindow.qml). CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots) and
// Apple's Human Interface Guidelines ("Color", "Dark Mode": the window's
// background) and QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T

T.ApplicationWindow {
    id: window

    color: MacOSTheme.windowBackground
}
