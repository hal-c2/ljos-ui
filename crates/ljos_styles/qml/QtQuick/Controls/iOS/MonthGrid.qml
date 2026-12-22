// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// ("Pickers": date pickers), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// Day numbers at 20pt; today in the tint, semibold. DECISION: the
// template has no selection API, so no selected-day circle is drawn.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.AbstractMonthGrid {
    id: host

    // Qt 6.11: the calendar parts do not count the background's insets.
    implicitWidth: Math.max(implicitBackgroundWidth,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: 6

    // The day, centred, of the month shown only.
    delegate: Component {
        Text {
            required property var model

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            opacity: model.month === host.month ? 1 : 0
            text: model.day
            font.family: host.font.family
            font.pixelSize: IOSStyle.title3Size
            font.weight: model.today ? Font.DemiBold : Font.Normal
            color: model.today ? host.palette.accent : host.palette.windowText
        }
    }

    // The template puts the days in it.
    contentItem: Component {
        Item {}
    }
}
