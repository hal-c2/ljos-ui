// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the CheckDelegate page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-check-boxes.
// A list row with a 13-pixel check box at its far end.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.CheckDelegate {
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

    // A row of a list takes no focus of its own (its view has the keyboard),
    // so it is not a stop for an assistive technology's focus either,
    // whatever its role says.
    Accessible.focusable: host.focusPolicy !== Qt.NoFocus

    // At the far end of the row: the right, or the left when mirrored.
    indicator: Component {
        CheckIndicator {
            control: host
            checkState: host.checkState
            x: host.mirrored ? host.leftPadding : host.width - width - host.rightPadding
            y: host.topPadding + (host.availableHeight - height) / 2
        }
    }

    // The text, short of the indicator.
    contentItem: Component {
        Item {
            // What an application reads off the content item of a button.
            property alias text: label.text
            property alias font: label.font
            property alias color: label.color

            implicitWidth: label.implicitWidth + label.gap
            implicitHeight: label.implicitHeight

            Text {
                id: label
                readonly property real gap: host.indicator
                                            ? host.indicator.width + host.spacing : 0
                x: host.mirrored ? gap : 0
                width: parent.width - gap
                height: parent.height
                text: host.text
                font: host.font
                color: host.highlighted ? WindowsStyle.highlightedText(host.palette)
                 : host.enabled ? WindowsStyle.fieldText(host.palette)
                 : WindowsStyle.grayText(host.palette)
                elide: Text.ElideRight
                horizontalAlignment: host.mirrored ? Text.AlignRight : Text.AlignLeft
                verticalAlignment: Text.AlignVCenter
            }
        }
    }

    // A list row: hover tints it, the current one is the highlight. 
    background: Component {
        Rectangle {
            implicitWidth: 100
            implicitHeight: WindowsStyle.menuItemHeight
            visible: host.down || host.hovered || host.highlighted || host.visualFocus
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
