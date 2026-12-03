// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// MenuItem page, and Microsoft's public WinUI 3 design documentation of
// menu flyouts (learn.microsoft.com/windows/apps/design/controls/menus): a
// 32 px row whose plate is inset 4 px, 12 px of padding before the text, a
// check mark where the item is checked and a chevron where it opens a
// menu.
// DECISION: a checked item shows the check mark; Qt's MenuItem does not
// say whether it belongs to an exclusive group, so there is no radio dot.
import QtQuick
import QtQuick.Shapes
import QtQuick.Controls.impl
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.MenuItem {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    leftInset: 4
    rightInset: 4
    leftPadding: 16
    rightPadding: 16
    topPadding: 5
    bottomPadding: 6
    spacing: 8

    icon.width: 16
    icon.height: 16

    indicator: Component {
        Item {
            id: mark
            readonly property var theme: Tokens.of(host.palette)
            implicitWidth: 16
            implicitHeight: 16
            x: host.mirrored ? host.width - width - host.rightPadding : host.leftPadding
            y: host.topPadding + (host.availableHeight - height) / 2
            visible: host.checked

            Shape {
                width: 16
                height: 16
                ShapePath {
                    strokeColor: host.enabled ? mark.theme.textPrimary : mark.theme.textDisabled
                    strokeWidth: 1.5
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    joinStyle: ShapePath.RoundJoin
                    PathSvg { path: "M 3.5 8.5 L 6.5 11.5 L 12.5 4.5" }
                }
            }
        }
    }

    // Only an item that opens a menu points at it.
    arrow: Component {
        Chevron {
            readonly property var theme: Tokens.of(host.palette)
            x: host.mirrored ? host.leftPadding : host.width - width - host.rightPadding
            y: host.topPadding + (host.availableHeight - height) / 2
            size: 12
            direction: host.mirrored ? Qt.LeftArrow : Qt.RightArrow
            color: host.enabled ? theme.textSecondary : theme.textDisabled
            visible: host.subMenu !== null
        }
    }

    // The icon and the text, with room for the check mark on one side and
    // for the chevron on the other.
    contentItem: Component {
        IconLabel {
            readonly property var theme: Tokens.of(host.palette)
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
            icon: host.icon
            text: host.text
            font: host.font
            color: host.enabled ? theme.textPrimary : theme.textDisabled
        }
    }

    background: Component {
        SubtleBackground {
            implicitWidth: 96
            implicitHeight: 32
            control: host
            highlighted: host.highlighted

            FocusFrame {
                control: host
                theme: parent.theme
                margin: 0
            }
        }
    }
}
