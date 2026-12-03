// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the Switch page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-check-boxes.
// Classic Windows has no switch, so this is the toggle of Windows 10: a 40x20 pill in a 1-pixel edge, a 10-pixel knob at the left when off and, on the highlight, at the right when on.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.Switch {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    padding: 0
    verticalPadding: 2
    spacing: WindowsStyle.spacingSmall
    font.pixelSize: WindowsStyle.fontSize

    indicator: Component {
        Rectangle {
            id: pill
            implicitWidth: 40
            implicitHeight: 20
            x: host.text.length > 0
               ? (host.mirrored ? host.width - width - host.rightPadding : host.leftPadding)
               : host.leftPadding + (host.availableWidth - width) / 2
            y: host.topPadding + (host.availableHeight - height) / 2
            radius: height / 2
            color: !host.enabled ? WindowsStyle.disabledFace(host.palette)
                   : host.checked ? WindowsStyle.highlight(host.palette)
                   : host.down ? WindowsStyle.buttonPressed(host.palette)
                   : WindowsStyle.field(host.palette)
            border.width: 1
            border.color: host.enabled ? WindowsStyle.windowText(host.palette)
                                          : WindowsStyle.disabledBorder(host.palette)

            Rectangle {
                id: knob
                readonly property real inset: 4
                // Follows the pointer while it is dragged, glides otherwise.
                x: inset + host.visualPosition * (pill.width - width - 2 * inset)
                y: (pill.height - height) / 2
                width: 10
                height: 10
                radius: width / 2
                color: !host.enabled ? WindowsStyle.grayText(host.palette)
                       : host.checked ? WindowsStyle.highlightedText(host.palette)
                       : WindowsStyle.windowText(host.palette)

                Behavior on x {
                    enabled: !host.down
                    NumberAnimation { duration: WindowsStyle.fade; easing.type: Easing.OutCubic }
                }
            }
        }
    }

    // The text, with room for the indicator on the side it is on. The
    // dotted rectangle of the keyboard focus goes round the text, as
    // Windows draws it, not round the whole control.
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
                x: host.mirrored ? 0 : gap
                width: parent.width - gap
                height: parent.height
                text: host.text
                font: host.font
                color: host.enabled ? WindowsStyle.windowText(host.palette)
                                       : WindowsStyle.grayText(host.palette)
                elide: Text.ElideRight
                horizontalAlignment: host.mirrored ? Text.AlignRight : Text.AlignLeft
                verticalAlignment: Text.AlignVCenter
            }

            FocusFrame {
                control: host
                visible: host.visualFocus && host.text.length > 0
                x: label.x + (host.mirrored ? label.width - label.contentWidth : 0) - 1
                y: (parent.height - label.contentHeight) / 2 - 1
                width: label.contentWidth + 2
                height: label.contentHeight + 2
            }
        }
    }
}
