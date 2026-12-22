// The Windows style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots
// and the SplitView page on doc.qt.io. A splitter bar is 5 pixels across
// on the window's colour with a 1-pixel line down its middle; under the
// pointer or held, the line takes the highlight.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.SplitView {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // DECISION: only the line is lit, not the whole 5-pixel bar, which
    // would be a loud blue stripe for a pointer merely passing over it.
    handle: Component {
        Rectangle {
            implicitWidth: control.orientation === Qt.Horizontal ? 5 : control.width
            implicitHeight: control.orientation === Qt.Horizontal ? control.height : 5
            color: WindowsStyle.window(control.palette)

            Rectangle {
                x: control.orientation === Qt.Horizontal ? Math.floor((parent.width - 1) / 2) : 0
                y: control.orientation === Qt.Horizontal ? 0 : Math.floor((parent.height - 1) / 2)
                width: control.orientation === Qt.Horizontal ? 1 : parent.width
                height: control.orientation === Qt.Horizontal ? parent.height : 1
                color: T.SplitHandle.pressed ? WindowsStyle.highlightPressed(control.palette)
                       : T.SplitHandle.hovered ? WindowsStyle.highlight(control.palette)
                       : WindowsStyle.separator(control.palette)
            }
        }
    }
}
