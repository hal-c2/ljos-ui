// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Menus", "Motion").
//
// A menu is a rounded panel with a hairline edge and a soft shadow, 5
// points of room above and below its rows; it fades in and out.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.Menu {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    T.Overlay.modal: Rectangle {
        color: Qt.rgba(0, 0, 0, control.look.dark ? 0.4 : 0.2)
    }
    T.Overlay.modeless: Rectangle {
        color: "transparent"
    }

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 0
    overlap: 1
    verticalPadding: Aqua.menuInset

    enter: PopupFade {}
    exit: PopupFadeOut {}

    delegate: MenuItem {}

    contentItem: Component {
        ListView {
            implicitHeight: contentHeight
            model: control.contentModel
            interactive: contentHeight + control.topPadding + control.bottomPadding > control.height
            clip: true
            currentIndex: control.currentIndex

            ScrollIndicator.vertical: ScrollIndicator {}
        }
    }

    background: Component {
        MenuSurface {
            implicitWidth: 200
            implicitHeight: 2 * Aqua.menuInset + Aqua.menuItemHeight
            look: control.look
            radius: Aqua.menuRadius
        }
    }
}
