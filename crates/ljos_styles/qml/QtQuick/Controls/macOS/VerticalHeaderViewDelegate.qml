// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Lists and tables", "Typography").
//
// A header cell: the control background, a hairline after it and below
// it, its title 11 points semibold in the secondary label colour.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.HeaderViewDelegate {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 8
    verticalPadding: 4
    hoverEnabled: false
    focusPolicy: Qt.NoFocus
    highlighted: selected

    background: Component {
        Rectangle {
            implicitHeight: 22
            color: control.look.controlBackground

            Rectangle {
                x: parent.width - 1
                width: 1
                height: parent.height
                color: control.look.separator
            }
            Rectangle {
                y: parent.height - 1
                width: parent.width
                height: 1
                color: control.look.separator
            }
        }
    }

    contentItem: Component {
        Text {
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
            font.family: control.font.family
            font.pixelSize: Aqua.fontSizeSmall
            font.weight: Font.DemiBold
            color: control.highlighted ? control.look.label : control.look.secondaryLabel
            text: control.model[control.headerView.textRole] ?? ""
        }
    }
}
