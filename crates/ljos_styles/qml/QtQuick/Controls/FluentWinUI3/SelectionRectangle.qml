// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// SelectionRectangle page, and Microsoft's public WinUI 3 design
// documentation of colours (learn.microsoft.com/windows/apps/design/style/
// color: ControlSolidFillColorDefault, ControlStrokeColorDefault).
//
// DECISION: a handle is a 12 px circle, the size of a slider's inner dot,
// where Basic's is 28; there is no touch target around it.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.SelectionRectangle {
    id: host

    topLeftHandle: Component {
        Rectangle {
            readonly property var theme: Tokens.of(host.palette)

            width: 12
            height: 12
            radius: 6
            color: theme.controlSolidFill
            border.width: 1
            border.color: theme.controlStroke
        }
    }

    bottomRightHandle: Component {
        Rectangle {
            readonly property var theme: Tokens.of(host.palette)

            width: 12
            height: 12
            radius: 6
            color: theme.controlSolidFill
            border.width: 1
            border.color: theme.controlStroke
        }
    }
}
