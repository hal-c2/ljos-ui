// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// WeekNumberColumn page, and Microsoft's public WinUI 3 design
// documentation of the calendar view (learn.microsoft.com/windows/apps/
// design/controls/calendar-view): 12 px numbers in TextFillColorSecondary
// beside rows as tall as a day, 40 px.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.AbstractWeekNumberColumn {
    id: host

    // Qt 6.11: the calendar parts do not count the background's insets.
    implicitWidth: Math.max(implicitBackgroundWidth,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: 0
    leftPadding: 6
    rightPadding: 6

    delegate: Component {
        Text {
            required property int weekNumber

            readonly property var theme: Tokens.of(host.palette)

            width: 28
            height: 40
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: weekNumber
            font.family: host.font.family
            font.pixelSize: theme.captionSize
            color: host.enabled ? theme.textSecondary : theme.textDisabled
        }
    }

    // The template puts the numbers in it.
    contentItem: Component {
        Item {}
    }
}
