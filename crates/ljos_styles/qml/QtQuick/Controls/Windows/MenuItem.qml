// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the MenuItem page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus (CLEAN_ROOM.md).
// A row 22 pixels high: a 28-pixel gutter for the tick or the icon, the text,
// the shortcut right-aligned in the muted colour, an arrow for a submenu.
// The item under the pointer or the keys is filled with the hover colour.
import QtQuick
import QtQuick.Shapes
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.Windows.impl

T.MenuItem {
    id: host

    // The room before the text for the tick or the icon.
    readonly property int gutter: 28

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding,
                             WindowsStyle.menuItemHeight)

    padding: 0
    topPadding: 0
    bottomPadding: 0
    leftPadding: host.mirrored ? WindowsStyle.margin + WindowsStyle.spacingTiny : gutter
    rightPadding: host.mirrored ? gutter : WindowsStyle.margin + WindowsStyle.spacingTiny
    spacing: WindowsStyle.spacingSmall

    icon.width: WindowsStyle.iconSize
    icon.height: WindowsStyle.iconSize

    font.pixelSize: WindowsStyle.fontSize

    // Only a checked item shows a tick; the gutter is there for all.
    // DECISION: a bare tick drawn as CheckIndicator's mark is, not its box:
    // Windows' menus have no box around it.
    indicator: Component {
        Item {
            implicitWidth: host.gutter
            implicitHeight: WindowsStyle.menuItemHeight
            x: host.mirrored ? host.width - width : 0
            y: (host.height - height) / 2
            visible: host.checked

            Shape {
                x: (parent.width - 13) / 2
                y: (parent.height - 13) / 2
                width: 13
                height: 13
                ShapePath {
                    strokeColor: host.enabled ? WindowsStyle.windowText(host.palette)
                                                 : WindowsStyle.grayText(host.palette)
                    strokeWidth: 1.5
                    fillColor: "transparent"
                    capStyle: ShapePath.FlatCap
                    joinStyle: ShapePath.MiterJoin
                    PathSvg { path: "M 3 6.5 L 5.5 9 L 10 3.5" }
                }
            }
        }
    }

    // Only an item that opens a menu points at it.
    arrow: Component {
        Arrow {
            control: host
            direction: host.mirrored ? Qt.LeftArrow : Qt.RightArrow
            color: host.enabled ? WindowsStyle.windowText(host.palette)
                                   : WindowsStyle.grayText(host.palette)
            x: host.mirrored ? WindowsStyle.spacingSmall : host.width - width - WindowsStyle.spacingSmall
            y: (host.height - height) / 2
            visible: host.subMenu !== null
        }
    }

    // The icon and the text, the shortcut at the other end from the gutter.
    contentItem: Component {
        Item {
            readonly property string shortcutText: host.action && host.action.shortcut
                                                   ? String(host.action.shortcut) : ""
            implicitWidth: label.implicitWidth
                           + (shortcut.text.length > 0 ? WindowsStyle.margin + shortcut.implicitWidth : 0)
            implicitHeight: label.implicitHeight

            IconLabel {
                id: label
                width: parent.width
                height: parent.height
                spacing: host.spacing
                mirrored: host.mirrored
                display: host.display
                alignment: Qt.AlignLeft
                icon: host.icon
                text: host.text
                font: host.font
                color: host.enabled ? WindowsStyle.windowText(host.palette)
                                       : WindowsStyle.grayText(host.palette)
            }

            Text {
                id: shortcut
                x: host.mirrored ? 0 : parent.width - width
                height: parent.height
                verticalAlignment: Text.AlignVCenter
                text: host.subMenu === null ? parent.shortcutText : ""
                font: host.font
                color: host.enabled ? WindowsStyle.textMuted(host.palette)
                                       : WindowsStyle.grayText(host.palette)
            }
        }
    }

    // A line of the menu, inside the menu's own padding.
    background: Component {
        Rectangle {
            implicitWidth: 200
            implicitHeight: WindowsStyle.menuItemHeight
            color: host.enabled && (host.down || host.highlighted)
                   ? WindowsStyle.hoverFill(host.palette) : "transparent"
        }
    }
}
