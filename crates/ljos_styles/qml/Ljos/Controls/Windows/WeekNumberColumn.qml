// Ljos.Controls.Windows (docs/research/native-styles.md): WeekNumberColumn with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: the weeks' numbers beside a month in 12px text, muted as the days' names over it are. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-fonts.
import QtQuick
import QtQuick.Templates as T

T.AbstractWeekNumberColumn {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: WindowsTheme.spacingTiny
    leftPadding: WindowsTheme.spacingSmall
    rightPadding: WindowsTheme.spacingSmall

    delegate: Component {
        Text {
            required property int weekNumber

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: weekNumber
            font.pixelSize: WindowsTheme.fontSize
            color: WindowsTheme.textMuted
        }
    }

    // The template puts the numbers in it.
    contentItem: Component {
        Item {}
    }
}
