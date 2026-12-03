// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the WeekNumberColumn page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-fonts (CLEAN_ROOM.md).
// The week numbers in 12-pixel text in the muted colour.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Windows.impl

T.AbstractWeekNumberColumn {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: WindowsStyle.spacingSmall
    leftPadding: WindowsStyle.spacingSmall
    rightPadding: WindowsStyle.spacingSmall

    delegate: Component {
        Text {
            required property int weekNumber

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: weekNumber
            font: control.font
            font.pixelSize: WindowsStyle.fontSize
            color: WindowsStyle.textMuted(control.palette)
        }
    }

    // The template puts the numbers in it.
    contentItem: Component {
        Item {}
    }
}
