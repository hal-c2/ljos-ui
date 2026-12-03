// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the Popup page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus (CLEAN_ROOM.md).
// A MenuFrame in the field's colour with 11 pixels of padding.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Windows.impl

T.Popup {
    id: host

    // What is under the popup while it dims it: a faint black behind a
    // modal popup, nothing behind one that is not.
    T.Overlay.modal: Rectangle {
        color: Qt.rgba(0, 0, 0, 0.3)
    }
    T.Overlay.modeless: Rectangle {
        color: "transparent"
    }

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // DECISION: the margin Windows leaves round a dialog's content (11).
    padding: WindowsStyle.margin

    enter: PopupFade {}

    background: Component {
        MenuFrame {
            control: host
        }
    }
}
