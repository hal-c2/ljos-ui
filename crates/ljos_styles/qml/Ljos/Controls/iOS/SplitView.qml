// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md; CLEAN_ROOM.md): Ljos.Controls'
// SplitView drawn after Apple's Human Interface Guidelines, "Split views"
// (developer.apple.com/design/human-interface-guidelines/split-views):
// panes split by a 1-point separator on a handle of 44 points to take hold
// of, that is a window splitter to the keyboard and to a screen reader.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.SplitView {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    windowSplitter: true
    collapseDuration: IOSTheme.reducedMotion ? 0 : IOSTheme.settle
    hoverEnabled: true

    handle: Component {
        Item {
            id: handle
            // 44 to take hold of (HIG "Accessibility"); only the line
            // between is drawn. It overlaps the panes, as the template
            // lets a handle's extent be larger than its layout slot.
            // DECISION: the layout slot is 1 point, the target 44 around it.
            implicitWidth: control.orientation === Qt.Horizontal ? 1 : control.width
            implicitHeight: control.orientation === Qt.Horizontal ? control.height : 1

            // What a screen reader reads of a splitter, as a slider's handle
            // tells it: where it is, as a share of the view.
            readonly property real value: T.SplitHandle.value
            readonly property real minimumValue: T.SplitHandle.minimumValue
            readonly property real maximumValue: T.SplitHandle.maximumValue
            readonly property real stepSize: T.SplitHandle.stepSize
            // Held, hovered or folded up.
            readonly property bool lit: T.SplitHandle.pressed || T.SplitHandle.hovered
                                        || T.SplitHandle.collapsed
            Accessible.name: qsTr("Resize")

            Rectangle {
                objectName: "line"
                anchors.fill: parent
                color: handle.lit ? IOSTheme.tint : IOSTheme.opaqueSeparator
                Behavior on color {
                    ColorAnimation { duration: IOSTheme.quick; easing.type: Easing.OutCubic }
                }
            }
            Item {
                objectName: "target"
                anchors.centerIn: parent
                width: control.orientation === Qt.Horizontal ? IOSTheme.minimumTarget : parent.width
                height: control.orientation === Qt.Horizontal ? parent.height : IOSTheme.minimumTarget
            }
            FocusRing {
                objectName: "focusRing"
                gap: 2
                cornerRadius: 0
                shown: handle.activeFocus
                tint: IOSTheme.tint
            }
        }
    }
}
