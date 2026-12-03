// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Date and time pickers", "Typography").
//
// The days of a month: 13 points; today's date in the accent, the days of
// the neighbouring months in the secondary label colour.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.AbstractMonthGrid {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: 6
    font.pixelSize: Aqua.fontSize

    delegate: Component {
        Text {
            required property var model

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: model.day
            font.family: control.font.family
            font.pixelSize: Aqua.fontSize
            font.weight: model.today ? Font.DemiBold : Font.Normal
            color: !control.enabled ? control.look.disabledControlText
                 : model.today ? control.look.accent
                 : model.month === control.month ? control.look.label
                 : control.look.secondaryLabel
        }
    }

    contentItem: Component {
        Item {}
    }
}
