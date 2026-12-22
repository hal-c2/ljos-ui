// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-toolbar.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// top app bar specs (https://m3.material.io/components/top-app-bar/specs).
//
// Qt's toolbar is the primary colour (Material.toolBarColor), which the
// partial file and the parity features keep. Raised by Material.elevation
// (a shadow below it when above 0). DECISION: 48 high as the partial had
// it, the touch target; M3's 64 is for the large app bar an app builds.
import QtQuick
import QtQuick.Controls.Material
import Ljos.Controls.Material.impl
import QtQuick.Templates as T

T.ToolBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // Qt 6.11: a bar has a padding for each side of its own, so `padding` and
    // its two halves do nothing; `leftPadding` and the others do.
    leftPadding: 0
    rightPadding: 0
    topPadding: 0
    bottomPadding: 0

    background: Component {
        Rectangle {
            implicitHeight: control.Material.touchTarget
            color: control.Material.toolBarColor

            ElevationShadow {
                z: -1
                width: parent.width
                height: parent.height
                radius: 0
                dark: control.Material.theme === Material.Dark
                elevation: control.Material.elevation
            }
        }
    }
}
