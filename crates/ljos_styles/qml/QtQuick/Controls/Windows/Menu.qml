// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the Menu page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus (CLEAN_ROOM.md).
// A menu on a square MenuFrame with 2 pixels around its items (1 of edge, 1 of
// air), fading in as Windows' menus do.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Windows.impl

T.Menu {
    id: host

    // What is under the popup while it dims it: nothing behind a menu that
    // does not take the window, a faint black behind one that does.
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

    margins: 0
    // The edge (1) and a pixel of air between it and the items.
    padding: 2
    overlap: 1

    enter: PopupFade {}

    // What an `Action` or a `Menu` declared in the menu is shown as.
    delegate: MenuItem {}

    // The items are the rows of `contentModel`; the view scrolls them
    // only when the menu is lower than they are together, which is when
    // its window is. A menu that is not open is as high as its items.
    contentItem: Component {
        ListView {
            implicitHeight: contentHeight
            model: host.contentModel
            interactive: contentHeight + host.topPadding + host.bottomPadding > host.height
            clip: true
            currentIndex: host.currentIndex

            ScrollIndicator.vertical: ScrollIndicator {}
        }
    }

    background: Component {
        MenuFrame {
            control: host
            implicitWidth: 200
            implicitHeight: WindowsStyle.menuItemHeight
        }
    }
}
