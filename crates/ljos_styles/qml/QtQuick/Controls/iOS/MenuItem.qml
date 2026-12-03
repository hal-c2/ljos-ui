// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Menus" (developer.apple.com/design/human-interface-guidelines/menus), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A 44-point row: the label at the left, a trailing icon, a Checkmark in
// the tint when checked, a Chevron for a submenu. Highlighted rows get a
// systemFill wash. DECISION: a menu with checkable items does not indent
// the rest; a checked item shows its mark at the leading edge. DECISION: a
// destructive item is one whose palette.windowText is not the default;
// there is no `destructive` property in Qt, so the item sets
// `palette.windowText` to IOSStyle.systemRed and this reads it.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.MenuItem {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             IOSStyle.rowHeight)

    leftPadding: IOSStyle.rowInset
    rightPadding: IOSStyle.rowInset
    topPadding: 0
    bottomPadding: 0
    spacing: 12

    icon.width: 22
    icon.height: 22

    indicator: Component {
        Checkmark {
            implicitWidth: 16
            implicitHeight: 16
            x: host.mirrored ? host.width - width - host.rightPadding : host.leftPadding
            y: host.topPadding + (host.availableHeight - height) / 2
            visible: host.checkable && host.checked
            color: host.palette.accent
            lineWidth: 2
        }
    }

    arrow: Component {
        Chevron {
            implicitWidth: 8
            implicitHeight: 14
            x: host.mirrored ? host.leftPadding : host.width - width - host.rightPadding
            y: host.topPadding + (host.availableHeight - height) / 2
            visible: host.subMenu !== null
            direction: host.mirrored ? "left" : "right"
            color: IOSStyle.tertiaryLabel
            lineWidth: 2
        }
    }

    contentItem: Component {
        IconLabel {
            readonly property real before: host.checkable && host.indicator
                                           ? host.indicator.width + host.spacing : 0
            readonly property real after: host.subMenu !== null && host.arrow
                                          ? host.arrow.width + host.spacing : 0
            leftPadding: host.mirrored ? after : before
            rightPadding: host.mirrored ? before : after
            spacing: host.spacing
            mirrored: host.mirrored
            display: host.display
            alignment: Qt.AlignLeft
            text: host.text
            font.family: host.font.family
            font.pixelSize: IOSStyle.bodySize
            font.weight: host.font.weight
            color: !host.enabled ? IOSStyle.tertiaryLabel : host.palette.windowText
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: IOSStyle.menuWidth
            implicitHeight: IOSStyle.rowHeight
            color: host.down ? IOSStyle.systemGray5
                 : host.highlighted ? IOSStyle.systemFill : "transparent"
        }
    }
}
