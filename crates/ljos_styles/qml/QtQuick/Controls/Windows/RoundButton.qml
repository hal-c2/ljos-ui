// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the RoundButton page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-command-buttons.
// Windows has no round button: it is the push button with a radius of half its height.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.RoundButton {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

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
            text: host.text
            font: host.font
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
            // A round face is as wide as it is high at least.
            implicitWidth: WindowsStyle.controlHeight
            radius: height / 2
        }
    }
}
