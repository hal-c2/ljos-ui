// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the DelayButton page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-command-buttons.
// A push button whose face fills from its leading edge with the highlight as `progress` grows.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.DelayButton {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    horizontalPadding: 8
    verticalPadding: 2

    font.pixelSize: WindowsStyle.fontSize

    contentItem: Component {
        Text {
            text: host.text
            font: host.font
            color: host.enabled ? WindowsStyle.buttonText(host.palette) : WindowsStyle.grayText(host.palette)
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
    }

    background: Component {
        ButtonFace {
            control: host

            // Half see-through, so the text stays readable over the fill
            // (Basic's fill is opaque; Windows has no delay button to copy).
            Rectangle {
                x: host.mirrored ? parent.width - width - 1 : 1
                y: 1
                width: host.progress * (parent.width - 2)
                height: parent.height - 2
                color: WindowsStyle.highlight(host.palette)
                opacity: 0.45
                visible: host.enabled
            }
        }
    }
}
