// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' split view, with the same members, panes split by a
// hairline on a handle wide enough to take hold of, that is a window
// splitter to the keyboard and to a screen reader. Sources: Microsoft's
// public design pages (learn.microsoft.com/windows/apps/design/style/
// color: the divider stroke and the strong fill; …/input/guidelines-for-
// visualfocus) and this repository's Ljos.Controls SplitView; WinUI has no
// splitter of its own.
// DECISION: the hairline is the divider stroke, and a 4 x 24 px grip pill
// in ControlStrongFill shows on it while it is hovered, held or the pane
// folded up, as WinUI's resize grips (the grid splitter, the navigation
// view's pane edge) show theirs.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.SplitView {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    windowSplitter: true
    collapseDuration: host.FluentLook.scheme.moveDuration(host.FluentLook.scheme.normalDuration)
    hoverEnabled: true

    handle: Component {
        Item {
            id: handle
            // 8 to take hold of; only the line between is drawn.
            implicitWidth: host.orientation === Qt.Horizontal ? 8 : host.width
            implicitHeight: host.orientation === Qt.Horizontal ? host.height : 8

            // What a screen reader reads of a splitter, as a slider's handle
            // tells it: where it is, as a share of the view.
            readonly property real value: T.SplitHandle.value
            readonly property real minimumValue: T.SplitHandle.minimumValue
            readonly property real maximumValue: T.SplitHandle.maximumValue
            readonly property real stepSize: T.SplitHandle.stepSize
            // Held, hovered or folded up.
            readonly property bool lit: T.SplitHandle.pressed || T.SplitHandle.hovered
                                        || T.SplitHandle.collapsed
            // What FocusFrame reads: the keys are on it.
            readonly property bool visualFocus: activeFocus
            Accessible.name: qsTr("Resize")

            Rectangle {
                objectName: "line"
                anchors.centerIn: parent
                width: host.orientation === Qt.Horizontal ? 1 : parent.width
                height: host.orientation === Qt.Horizontal ? parent.height : 1
                color: host.FluentLook.scheme.dividerStroke
            }
            Rectangle {
                objectName: "grip"
                anchors.centerIn: parent
                width: host.orientation === Qt.Horizontal ? 4 : 24
                height: host.orientation === Qt.Horizontal ? 24 : 4
                radius: 2
                color: host.FluentLook.scheme.controlStrongFill
                // A fade moves nothing, so reduced motion keeps it.
                opacity: handle.lit ? 1 : 0
                Behavior on opacity {
                    NumberAnimation {
                        duration: host.FluentLook.scheme.fasterDuration
                        easing.type: Easing.BezierSpline
                        easing.bezierCurve: host.FluentLook.scheme.decelerate
                    }
                }
            }
            FocusFrame {
                objectName: "focusRing"
                control: handle
                theme: host.FluentLook.scheme.tokens
                radius: 2
                margin: 0
            }
        }
    }
}
