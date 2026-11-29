// Ljós's own style (docs/DIALECT.md §4.16): panes split by a hairline in
// the border colour, on a handle wide enough to take hold of, that is a
// window splitter to the keyboard and to a screen reader.
import QtQuick
import QtQuick.Templates as T
import Ljos.Design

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
            // 8 to take hold of; only the line between is drawn.
            implicitWidth: control.orientation === Qt.Horizontal ? 8 : control.width
            implicitHeight: control.orientation === Qt.Horizontal ? control.height : 8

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
                anchors.centerIn: parent
                width: control.orientation === Qt.Horizontal ? 1 : parent.width
                height: control.orientation === Qt.Horizontal ? parent.height : 1
                // Lit, the accent: a pane that folds at once under reduced
                // motion still shows it by this fade.
                color: handle.lit ? Theme.accent : Theme.border
                Behavior on color {
                    ColorAnimation { duration: Motion.moveSmall; easing.type: Easing.OutCubic }
                }
            }
            Rectangle {
                objectName: "focusRing"
                anchors.fill: parent
                radius: Theme.radiusSmall
                color: "transparent"
                border.width: 2
                border.color: Theme.focus
                visible: handle.activeFocus
            }
        }
    }
}
