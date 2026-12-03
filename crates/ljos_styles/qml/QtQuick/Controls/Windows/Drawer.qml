// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the Drawer page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus (CLEAN_ROOM.md).
// A MenuFrame in the window's colour; its edge on the side that meets the
// window is clipped by the window, the one that faces in is the line.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Windows.impl

T.Drawer {
    id: host

    // What is under the popup while it dims it: a faint black behind a
    // modal drawer, nothing behind one that is not.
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

    // The line along the side that faces the window is not content.
    topPadding: host.edge === Qt.BottomEdge ? 1 : 0
    leftPadding: host.edge === Qt.RightEdge ? 1 : 0
    rightPadding: host.edge === Qt.LeftEdge ? 1 : 0
    bottomPadding: host.edge === Qt.TopEdge ? 1 : 0

    enter: Transition {
        NumberAnimation { property: "position"; to: 1.0; duration: 300; easing.type: Easing.OutCubic }
    }
    exit: Transition {
        NumberAnimation { property: "position"; to: 0.0; duration: 300; easing.type: Easing.OutCubic }
    }

    // DECISION: no shadow, a drawer is flush with the window.
    background: Component {
        MenuFrame {
            control: host
            color: WindowsStyle.window(host.palette)
            shadowed: false
        }
    }
}
