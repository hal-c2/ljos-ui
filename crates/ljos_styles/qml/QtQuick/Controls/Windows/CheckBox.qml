// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the CheckBox page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-check-boxes.
// A 13-pixel box 5 pixels from the text, the row 17 high; the focus rectangle is round the text.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.CheckBox {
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

    // Beside the text, or in the middle when there is none.
    indicator: Component {
        CheckIndicator {
            control: host
            checkState: host.checkState
            x: host.text.length > 0
               ? (host.mirrored ? host.width - width - host.rightPadding : host.leftPadding)
               : host.leftPadding + (host.availableWidth - width) / 2
            y: host.topPadding + (host.availableHeight - height) / 2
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
