// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Sidebars", "Sheets", "Motion").
//
// A drawer is a panel in the window's background fixed to a window edge,
// with a hairline edge and a soft shadow. It has no rounded corners, as
// it is attached. It slides in; with reduced motion the slide is short.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.Drawer {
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

    enter: Transition {
        NumberAnimation {
            property: "position"
            to: 1.0
            duration: Aqua.reducedMotion ? Aqua.exitDuration : 250
            easing.type: Easing.OutCubic
        }
    }
    exit: Transition {
        NumberAnimation {
            property: "position"
            to: 0.0
            duration: Aqua.reducedMotion ? Aqua.exitDuration : 250
            easing.type: Easing.OutCubic
        }
    }

    background: Component {
        MenuSurface {
            look: control.look
            menu: false
            radius: 0
        }
    }
}
