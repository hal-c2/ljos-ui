// Ljós's dialect in Material 3 (Ljos.Controls.Material). Sources: the API of
// crates/ljos_controls/qml/Ljos/Controls/SplitView.qml; m3.material.io divider
// (1 px outline variant) and the drag handle of m3.material.io/components/
// sheets/specs (a 4 x 48 pill, onSurfaceVariant, outline while pressed).
// DECISION: the handle pill is drawn over the divider while hovered, pressed
// or folded; under reduced motion it only fades (it never moves or grows).
import QtQuick
import QtQuick.Templates as T
import Ljos.Design
import Ljos.Controls.Material.impl

T.SplitView {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    windowSplitter: true
    collapseDuration: Motion.collapsePanel
    hoverEnabled: true

    handle: Component {
        Item {
            id: handle
            // 8 to take hold of; the line and the pill are drawn.
            implicitWidth: control.orientation === Qt.Horizontal ? 8 : control.width
            implicitHeight: control.orientation === Qt.Horizontal ? control.height : 8

            readonly property real value: T.SplitHandle.value
            readonly property real minimumValue: T.SplitHandle.minimumValue
            readonly property real maximumValue: T.SplitHandle.maximumValue
            readonly property real stepSize: T.SplitHandle.stepSize
            readonly property bool lit: T.SplitHandle.pressed || T.SplitHandle.hovered
                                        || T.SplitHandle.collapsed
            Accessible.name: qsTr("Resize")

            Rectangle {
                objectName: "line"
                anchors.centerIn: parent
                width: control.orientation === Qt.Horizontal ? 1 : parent.width
                height: control.orientation === Qt.Horizontal ? parent.height : 1
                color: MaterialTheme.outlineVariant
            }
            Rectangle {
                objectName: "pill"
                anchors.centerIn: parent
                width: control.orientation === Qt.Horizontal ? 4 : 48
                height: control.orientation === Qt.Horizontal ? 48 : 4
                radius: 2
                color: T.SplitHandle.pressed ? MaterialTheme.outline : MaterialTheme.onSurfaceVariant
                opacity: handle.lit ? 1 : 0
                visible: opacity > 0
                Behavior on opacity {
                    NumberAnimation { duration: Motion.moveSmall; easing.type: Easing.OutCubic }
                }
                Behavior on color {
                    ColorAnimation { duration: Motion.moveSmall; easing.type: Easing.OutCubic }
                }
            }
            FocusRing {
                target: handle
                targetRadius: 0
                shown: handle.activeFocus
            }
        }
    }
}
