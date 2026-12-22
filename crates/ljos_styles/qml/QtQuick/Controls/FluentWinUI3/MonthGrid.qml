// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// MonthGrid page, and Microsoft's public WinUI 3 design documentation of
// the calendar view (learn.microsoft.com/windows/apps/design/controls/
// calendar-view): 40 px day cells with 14 px numbers, today on a circle
// in the accent with TextOnAccentFillColorPrimary text.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.AbstractMonthGrid {
    id: host

    // Qt 6.11: the calendar parts do not count the background's insets.
    implicitWidth: Math.max(implicitBackgroundWidth,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: 0

    // The day, centred, of the month shown only: the days of the months
    // beside it are there to be counted, not read.
    delegate: Component {
        Item {
            id: cell

            required property var model

            readonly property var theme: Tokens.of(host.palette)
            // DECISION: today's circle is the cell less 4 px, so that two
            // days side by side do not touch.
            readonly property real disc: Math.min(width, height) - 4

            width: 40
            height: 40
            opacity: model.month === host.month ? 1 : 0

            Rectangle {
                anchors.centerIn: parent
                width: cell.disc
                height: cell.disc
                radius: width / 2
                color: host.enabled ? cell.theme.accentDefault : cell.theme.accentDisabled
                visible: cell.model.today === true
            }

            Text {
                anchors.fill: parent
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                text: cell.model.day
                font.family: host.font.family
                font.pixelSize: cell.theme.bodySize
                color: !host.enabled ? cell.theme.textDisabled
                     : cell.model.today === true ? cell.theme.textOnAccentPrimary
                     : cell.theme.textPrimary
            }
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
