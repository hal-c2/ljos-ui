// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Menus").
//
// A menu row is 22 points high. The row under the pointer or the keyboard
// is a plate in the accent, inset 5 points from the menu's edges, with
// its text in the accent's text colour. A checked item shows a check mark
// in a column before the text; a submenu shows a chevron at the end.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.MenuItem {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property bool lit: control.highlighted || control.down
    readonly property color textColor: !control.enabled ? control.look.disabledControlText
                                     : control.lit ? control.look.accentText
                                     : control.look.label

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    padding: 0
    leftPadding: Aqua.menuInset + 8
    rightPadding: Aqua.menuInset + 8
    spacing: 6
    font.pixelSize: Aqua.fontSize

    icon.width: 16
    icon.height: 16

    indicator: Component {
        Item {
            implicitWidth: 18
            implicitHeight: Aqua.menuItemHeight
            x: control.mirrored ? control.width - width - control.rightPadding : control.leftPadding
            y: control.topPadding + (control.availableHeight - height) / 2
            visible: control.checked

            Glyph {
                anchors.centerIn: parent
                name: "check"
                size: 13
                color: control.textColor
            }
        }
    }

    arrow: Component {
        Item {
            implicitWidth: 13
            implicitHeight: Aqua.menuItemHeight
            x: control.mirrored ? control.leftPadding
                                : control.width - width - control.rightPadding
            y: control.topPadding + (control.availableHeight - height) / 2
            visible: control.subMenu !== null

            Glyph {
                anchors.centerIn: parent
                name: control.mirrored ? "chevron-left" : "chevron-right"
                size: 13
                color: control.lit ? control.look.accentText : control.look.secondaryLabel
            }
        }
    }

    contentItem: Component {
        IconLabel {
            readonly property real before: control.checkable && control.indicator
                                           ? control.indicator.width + control.spacing : 0
            readonly property real after: control.subMenu !== null && control.arrow
                                          ? control.arrow.width + control.spacing : 0
            leftPadding: control.mirrored ? after : before
            rightPadding: control.mirrored ? before : after
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            alignment: Qt.AlignLeft
            text: control.text
            font: control.font
            color: control.textColor
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: 200
            implicitHeight: Aqua.menuItemHeight
            x: Aqua.menuInset
            width: control.width - 2 * Aqua.menuInset
            height: control.height
            radius: Aqua.menuItemRadius
            color: !control.enabled || !control.lit ? "transparent"
                 : control.down ? control.look.accentPressed : control.look.accent
        }
    }
}
