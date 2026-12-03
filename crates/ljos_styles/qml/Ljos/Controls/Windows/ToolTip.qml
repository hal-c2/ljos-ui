// Ljos.Controls.Windows (docs/research/native-styles.md): ToolTip with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a short note in a square 1px frame on the tooltip colour, fading in. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-tooltips-and-infotips.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.ToolTip {
    id: control

    x: parent ? (parent.width - implicitWidth) / 2 : 0
    y: -implicitHeight - 3

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 6
    // 4px across and 2 down inside the frame (ctrl-tooltips-and-infotips).
    padding: 2
    horizontalPadding: 4

    enter: PopupFade {}

    contentItem: Component {
        Text {
            text: control.text
            font: control.font
            wrapMode: Text.Wrap
            color: WindowsTheme.windowText
        }
    }

    background: Component {
        // A tip is flat on the window, so no shadow.
        MenuFrame {
            color: WindowsTheme.toolTip
            shadowed: false
        }
    }
}
