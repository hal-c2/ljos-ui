// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// DayOfWeekRow page, and Microsoft's public WinUI 3 design documentation of
// the calendar view (learn.microsoft.com/windows/apps/design/controls/
// calendar-view): 12 px day names in TextFillColorSecondary over 40 px
// columns.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.AbstractDayOfWeekRow {
    id: host

    // Qt 6.11: the calendar parts do not count the background's insets.
    implicitWidth: Math.max(implicitBackgroundWidth,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: 0

    delegate: Component {
        Text {
            required property string shortName

            readonly property var theme: Tokens.of(host.palette)

            // The same 40 px as a day below it, so the names sit over them.
            width: 40
            height: 32
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: shortName
            font.family: host.font.family
            font.pixelSize: theme.captionSize
            color: host.enabled ? theme.textSecondary : theme.textDisabled
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
