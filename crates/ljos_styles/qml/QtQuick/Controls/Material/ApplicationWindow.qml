// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-applicationwindow.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// surface role (https://m3.material.io/styles/color/roles).
// The window is the theme's background; the partial file's colour is kept.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Templates as T

T.ApplicationWindow {
    id: window

    color: window.Material.background
}
