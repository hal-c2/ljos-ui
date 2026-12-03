// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the ToolTip page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-tooltips-and-infotips (CLEAN_ROOM.md).
// A MenuFrame in the tooltip colour, 12-pixel text, 4 pixels of padding either
// side and 2 above and below, fading in.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Windows.impl

T.ToolTip {
    id: host

    // Above the middle of what it is about.
    x: parent ? (parent.width - implicitWidth) / 2 : 0
    y: -implicitHeight - 3

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 6
    padding: 0
    leftPadding: 4
    rightPadding: 4
    topPadding: 2
    bottomPadding: 2

    enter: PopupFade {}

    contentItem: Component {
        Text {
            text: host.text
            font: host.font
            font.pixelSize: WindowsStyle.fontSize
            wrapMode: Text.Wrap
            color: WindowsStyle.toolTipText(host.palette)
        }
    }

    background: Component {
        MenuFrame {
            control: host
            color: WindowsStyle.toolTip(host.palette)
        }
    }
}
