// Ljos.Controls.Windows (docs/research/native-styles.md): DayOfWeekRow with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: the days' short names over a month in 12px text, muted beside the days themselves. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-fonts.
import QtQuick
import QtQuick.Templates as T

T.AbstractDayOfWeekRow {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: WindowsTheme.spacingTiny
    topPadding: WindowsTheme.spacingTiny
    bottomPadding: WindowsTheme.spacingTiny

    delegate: Component {
        Text {
            required property string shortName

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: shortName
            font.pixelSize: WindowsTheme.fontSize
            color: WindowsTheme.textMuted
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
