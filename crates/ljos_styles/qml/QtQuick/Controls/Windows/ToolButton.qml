// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the ToolButton page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-toolbars.
// A flat 23x23 button: no face until the pointer is over it, it is held down or checked, as in Windows' toolbars.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.ToolButton {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 4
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
                 : host.down || host.hovered || host.checked ? WindowsStyle.buttonText(host.palette)
                 : WindowsStyle.windowText(host.palette)
        }
    }

    background: Component {
        ButtonFace {
            control: host
            flat: true
            implicitWidth: WindowsStyle.controlHeight
        }
    }
}
