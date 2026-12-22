// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the MonthGrid page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-fonts (CLEAN_ROOM.md).
// The days in 12-pixel text; today has a 1-pixel highlight edge, the days of the
// months beside it are grayed.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Windows.impl

T.AbstractMonthGrid {
    id: control

    // Qt 6.11: the calendar parts do not count the background's insets.
    implicitWidth: Math.max(implicitBackgroundWidth,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: WindowsStyle.spacingSmall

    // The day, centred. DECISION: the days of the months beside it are
    // shown grayed, as Windows' month calendar shows them, not hidden as
    // in Basic.
    delegate: Component {
        Text {
            required property var model

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: model.day
            font: control.font
            font.pixelSize: WindowsStyle.fontSize
            color: model.month === control.month ? WindowsStyle.windowText(control.palette)
                                                 : WindowsStyle.grayText(control.palette)

            // Today.
            Rectangle {
                anchors.fill: parent
                visible: (model.today ?? false) === true
                color: "transparent"
                border.width: 1
                border.color: WindowsStyle.highlight(control.palette)
            }
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
