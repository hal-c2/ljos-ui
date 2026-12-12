// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' month grid, drawn as WinUI 3's calendar view draws its
// days: 40 px cells, the month's days in the primary text colour, the days
// of the months beside it dimmer, and today on an accent circle with the
// text on accent over it. Sources: Microsoft's public WinUI 3 calendar view
// page (learn.microsoft.com/windows/apps/design/controls/calendar-view)
// and colour documentation.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.AbstractMonthGrid {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    font: control.FluentLook.scheme.bodyFont
    // The cells touch, as they do under the day names.
    spacing: 0

    delegate: Component {
        Item {
            id: cell
            required property var model

            implicitWidth: 40
            implicitHeight: 40

            Rectangle {
                objectName: "today"
                anchors.centerIn: parent
                width: 32
                height: 32
                radius: width / 2
                color: control.FluentLook.scheme.accentDefault
                visible: cell.model.today
            }

            Text {
                anchors.fill: parent
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                text: cell.model.day
                // Mixing `font:` with `font.bold:` is refused, so the font is
                // built whole.
                font: Qt.font({ family: control.FluentLook.scheme.fontFamily, pixelSize: control.FluentLook.scheme.bodySize,
                                weight: cell.model.today ? Font.DemiBold : Font.Normal })
                color: cell.model.today ? control.FluentLook.scheme.textOnAccentPrimary
                     : cell.model.month === control.month ? control.FluentLook.scheme.textPrimary
                     : control.FluentLook.scheme.textTertiary
            }
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
