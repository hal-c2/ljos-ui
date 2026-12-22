// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-splitview.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// divider (https://m3.material.io/components/divider/specs).
//
// The handle is a 1 px line of the theme's divider colour in 8 px of
// grabbing room; hovered, the line is the accent at 0.38, held at 0.6.
// DECISION: the line keeps its 1 px; only its colour shows the state.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Templates as T

T.SplitView {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    handle: Component {
        Item {
            implicitWidth: control.orientation === Qt.Horizontal ? 8 : control.width
            implicitHeight: control.orientation === Qt.Horizontal ? control.height : 8

            Rectangle {
                readonly property bool across: control.orientation === Qt.Horizontal
                x: across ? (parent.width - width) / 2 : 0
                y: across ? 0 : (parent.height - height) / 2
                width: across ? 1 : parent.width
                height: across ? parent.height : 1
                color: T.SplitHandle.pressed ? Qt.alpha(control.Material.accent, 0.6)
                     : T.SplitHandle.hovered ? Qt.alpha(control.Material.accent, 0.38)
                     : control.Material.dividerColor
                Behavior on color { ColorAnimation { duration: 100 } }
            }
        }
    }
}
