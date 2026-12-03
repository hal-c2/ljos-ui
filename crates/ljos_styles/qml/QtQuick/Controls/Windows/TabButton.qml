// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the TabButton page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-tabs.
// A classic tab: button face under a 1-pixel edge with no bottom edge when current; the current tab is 2 pixels taller and on the window colour so it joins the page.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.TabButton {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    horizontalPadding: 8
    verticalPadding: 2
    spacing: WindowsStyle.spacingSmall

    font.pixelSize: WindowsStyle.fontSize
    icon.width: WindowsStyle.iconSize
    icon.height: WindowsStyle.iconSize

    contentItem: Component {
        IconLabel {
            spacing: host.spacing
            mirrored: host.mirrored
            display: host.display
            text: host.text
            font: host.font
            color: host.enabled ? WindowsStyle.windowText(host.palette)
                                   : WindowsStyle.grayText(host.palette)
        }
    }

    background: Component {
        Item {
            implicitWidth: 60
            implicitHeight: WindowsStyle.controlHeight

            Rectangle {
                // The others sit 2 pixels lower than the current tab.
                y: host.checked ? 0 : 2
                width: parent.width
                height: parent.height - y + 1
                color: host.checked ? WindowsStyle.window(host.palette)
                     : host.down ? WindowsStyle.buttonPressed(host.palette)
                     : host.hovered ? WindowsStyle.buttonHover(host.palette)
                     : WindowsStyle.buttonFace(host.palette)
                border.width: 1
                border.color: host.enabled ? WindowsStyle.border(host.palette)
                                              : WindowsStyle.disabledBorder(host.palette)

                // The current tab has no bottom edge, so it runs into the page.
                Rectangle {
                    visible: host.checked
                    x: 1
                    y: parent.height - 1
                    width: parent.width - 2
                    height: 1
                    color: WindowsStyle.window(host.palette)
                }

                FocusFrame {
                    control: host
                    visible: host.visualFocus
                    inset: 3
                }
            }
        }
    }
}
