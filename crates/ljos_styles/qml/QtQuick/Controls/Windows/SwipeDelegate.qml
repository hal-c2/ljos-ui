// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the SwipeDelegate page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-list-views.
// A list row as the item delegate's, always drawn: it covers what the swipe shows under it.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.SwipeDelegate {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    padding: 4
    horizontalPadding: 8
    spacing: WindowsStyle.spacingSmall
    font.pixelSize: WindowsStyle.fontSize
    icon.width: WindowsStyle.iconSize
    icon.height: WindowsStyle.iconSize

    swipe.transition: Transition { SmoothedAnimation { velocity: 3; easing.type: Easing.InOutCubic } }

    contentItem: Component {
        IconLabel {
            spacing: host.spacing
            mirrored: host.mirrored
            display: host.display
            alignment: host.display === IconLabel.IconOnly
                       || host.display === IconLabel.TextUnderIcon ? Qt.AlignCenter
                                                                      : Qt.AlignLeft
            text: host.text
            font: host.font
            color: host.highlighted ? WindowsStyle.highlightedText(host.palette)
                 : host.enabled ? WindowsStyle.fieldText(host.palette)
                 : WindowsStyle.grayText(host.palette)
        }
    }

    // Unlike an item delegate's, the row is always drawn: it covers what
    // the swipe shows under it.
    background: Component {
        Rectangle {
            implicitWidth: 100
            implicitHeight: WindowsStyle.menuItemHeight
            color: host.highlighted ? WindowsStyle.highlight(host.palette)
                 : host.down || host.hovered ? WindowsStyle.hoverFill(host.palette)
                 : WindowsStyle.field(host.palette)

            FocusFrame {
                control: host
                inset: 1
                visible: host.visualFocus
                border.color: host.highlighted ? WindowsStyle.highlightedText(host.palette)
                                                  : WindowsStyle.focus(host.palette)
            }
        }
    }
}
