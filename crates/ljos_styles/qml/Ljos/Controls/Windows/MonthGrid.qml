// Ljos.Controls.Windows (docs/research/native-styles.md): MonthGrid with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a month's days in 12px window text, the days of the months beside it muted, and today inside a 1px highlight border. The template tells a day only whether it is today, so there is no selected fill here (DECISION). Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-fonts.
import QtQuick
import QtQuick.Templates as T

T.AbstractMonthGrid {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: WindowsTheme.spacingTiny

    delegate: Component {
        Rectangle {
            id: cell
            required property var model

            color: "transparent"
            border.width: model.today ? 1 : 0
            border.color: WindowsTheme.highlight

            Text {
                anchors.fill: parent
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                text: cell.model.day
                font.pixelSize: WindowsTheme.fontSize
                color: cell.model.month === control.month ? WindowsTheme.windowText : WindowsTheme.textMuted
            }
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
