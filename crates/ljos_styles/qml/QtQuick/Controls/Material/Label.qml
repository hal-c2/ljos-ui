// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-label.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// typography (https://m3.material.io/styles/typography/type-scale-tokens).
// The font comes from the style; a disabled label is in the hint colour
// (features/controls/material-metrics.feature).
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Templates as T

T.Label {
    id: control

    color: enabled ? control.Material.foreground : control.Material.hintTextColor
    linkColor: control.Material.accent
}
