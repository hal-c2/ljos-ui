// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Date and time pickers", "Typography").
//
// The week numbers beside a calendar: 11 points in the secondary label
// colour.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.AbstractWeekNumberColumn {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    // Qt 6.11: the calendar parts do not count the background's insets.
    implicitWidth: Math.max(implicitBackgroundWidth,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: 6
    leftPadding: 6
    rightPadding: 6
    font.pixelSize: Aqua.fontSizeSmall

    delegate: Component {
        Text {
            required property int weekNumber

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: weekNumber
            font.family: control.font.family
            font.pixelSize: Aqua.fontSizeSmall
            color: control.enabled ? control.look.secondaryLabel : control.look.disabledControlText
        }
    }

    contentItem: Component {
        Item {}
    }
}
