// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Date and time pickers", "Typography").
//
// The weekday names above a calendar: 11 points, semibold, in the
// secondary label colour.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.AbstractDayOfWeekRow {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    // Qt 6.11: the calendar parts do not count the background's insets.
    implicitWidth: Math.max(implicitBackgroundWidth,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: 6
    topPadding: 6
    bottomPadding: 6
    font.pixelSize: Aqua.fontSizeSmall

    delegate: Component {
        Text {
            required property string shortName

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: shortName
            font.family: control.font.family
            font.pixelSize: Aqua.fontSizeSmall
            font.weight: Font.DemiBold
            color: control.enabled ? control.look.secondaryLabel : control.look.disabledControlText
        }
    }

    contentItem: Component {
        Item {}
    }
}
