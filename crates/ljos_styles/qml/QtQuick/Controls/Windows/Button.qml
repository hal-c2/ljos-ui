// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the Button page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-command-buttons.
// A square push button, 75x23 at least, text centred, padding 8 across and 2 down; the default button (Qt's `highlighted`) has a doubled highlight edge.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.Button {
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
            // A flat button is drawn on the window, not on its face.
            color: !host.enabled ? WindowsStyle.grayText(host.palette)
                 : host.flat && !host.down ? WindowsStyle.windowText(host.palette)
                 : WindowsStyle.buttonText(host.palette)
        }
    }

    background: Component {
        ButtonFace {
            control: host
            isDefault: host.highlighted
            flat: host.flat
        }
    }
}
