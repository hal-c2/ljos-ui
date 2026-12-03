// The Windows style of Ljós, written from the Qt Quick Controls
// documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the GroupBox page on doc.qt.io and Microsoft's https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-group-boxes.
// A 1-pixel frame with the title on its top line, 9 pixels from the left, on the window colour so it breaks the line.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.GroupBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitLabelWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    spacing: WindowsStyle.spacingSmall
    padding: WindowsStyle.margin
    font.pixelSize: WindowsStyle.fontSize
    // The title sits on the frame's top line, so only its lower half and a
    // gap are taken from the content.
    topPadding: implicitLabelWidth > 0 ? implicitLabelHeight + spacing + padding / 2 : padding

    label: Component {
        Rectangle {
            // 9 pixels in from the frame's left edge (ctrl-group-boxes).
            x: 9
            implicitWidth: title.implicitWidth + 2 * WindowsStyle.spacingTiny
            implicitHeight: title.implicitHeight
            width: Math.min(implicitWidth, control.availableWidth - x)
            color: WindowsStyle.window(control.palette)

            Text {
                id: title
                x: WindowsStyle.spacingTiny
                width: parent.width - 2 * WindowsStyle.spacingTiny
                height: parent.height
                text: control.title
                font: control.font
                color: control.enabled ? WindowsStyle.windowText(control.palette)
                                       : WindowsStyle.grayText(control.palette)
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
            }
        }
    }

    background: Component {
        Rectangle {
            y: control.implicitLabelHeight / 2
            height: control.height - y
            color: "transparent"
            border.width: 1
            border.color: WindowsStyle.separator(control.palette)
        }
    }
}
