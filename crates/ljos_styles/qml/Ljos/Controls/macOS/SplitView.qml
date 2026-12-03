// Ljos.Controls.macOS (docs/DIALECT.md §4.16): panes split by a one-point
// separator line on a 9-point grab area that is a window splitter to the
// keyboard and to a screen reader, the same API as Ljos.Controls'
// SplitView. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots),
// Apple's Human Interface Guidelines ("Split views", "Focus and
// selection") and QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl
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
            // 9 to take hold of; only the line between is drawn.
            implicitWidth: control.orientation === Qt.Horizontal ? 9 : control.width
            implicitHeight: control.orientation === Qt.Horizontal ? control.height : 9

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
                // Lit, darker: a pane that folds at once under reduced
                // motion still shows it by this fade.
                color: handle.lit ? MacOSTheme.tertiaryLabel : MacOSTheme.separator
                Behavior on color {
                    ColorAnimation { duration: Motion.moveSmall; easing.type: Easing.OutCubic }
                }
            }
            FocusRing {
                objectName: "focusRing"
                shapeRadius: 0
                ringColor: MacOSTheme.keyboardFocusIndicator
                shown: handle.activeFocus
            }
        }
    }
}
