// Ljos.Controls.Windows (docs/research/native-styles.md): SplitView with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: panes split by a 5px splitter bar on the window colour with a 1px separator line down its middle, in the highlight while it is hovered, held or folded up; it is a window splitter to the keyboard and to a screen reader. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout.
import QtQuick
import QtQuick.Templates as T
import Ljos.Design
import Ljos.Controls.Windows.impl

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
            // 5px to take hold of (vis-layout's gap between groups).
            implicitWidth: control.orientation === Qt.Horizontal ? 5 : control.width
            implicitHeight: control.orientation === Qt.Horizontal ? control.height : 5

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

            // A pane that folds at once under reduced motion still shows it
            // by this fade.
            Rectangle {
                objectName: "bar"
                anchors.fill: parent
                color: handle.lit ? WindowsTheme.highlight : WindowsTheme.window
                Behavior on color {
                    ColorAnimation { duration: Motion.moveSmall; easing.type: Easing.OutCubic }
                }
            }
            Rectangle {
                objectName: "line"
                anchors.centerIn: parent
                width: control.orientation === Qt.Horizontal ? 1 : parent.width
                height: control.orientation === Qt.Horizontal ? parent.height : 1
                color: handle.lit ? WindowsTheme.highlightPressed : WindowsTheme.separator
            }
            FocusFrame {
                objectName: "focusRing"
                inset: 0
                visible: handle.activeFocus
            }
        }
    }
}
