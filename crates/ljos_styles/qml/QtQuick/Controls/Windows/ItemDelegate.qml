// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the ItemDelegate page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-list-views.
// A row 22 high with 8 pixels across; hover is the tint, the highlighted row the highlight.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.ItemDelegate {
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

    // A list row: hover tints it, the current one is the highlight. 
    background: Component {
        Rectangle {
            implicitWidth: 100
            implicitHeight: WindowsStyle.menuItemHeight
            
            color: host.highlighted ? WindowsStyle.highlight(host.palette)
                 : host.down || host.hovered ? WindowsStyle.hoverFill(host.palette)
                 : "transparent"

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
