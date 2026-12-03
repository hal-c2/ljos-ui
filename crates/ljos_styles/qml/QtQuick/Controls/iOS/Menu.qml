// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Menus" (developer.apple.com/design/human-interface-guidelines/menus), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A context menu: a 250-point Platter of 44-point rows. It scales from 0.9
// and fades in; with reduced motion only the fade stays.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS
import QtQuick.Controls.iOS.impl

T.Menu {
    id: host

    T.Overlay.modal: Rectangle {
        color: IOSStyle.dimming
    }
    T.Overlay.modeless: Rectangle {
        color: "transparent"
    }

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 8
    overlap: 0
    padding: 0
    verticalPadding: 4

    delegate: MenuItem {}

    enter: Transition {
        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: IOSStyle.quick; easing.type: Easing.OutCubic }
        NumberAnimation {
            property: "scale"; from: IOSStyle.reducedMotion ? 1 : 0.9; to: 1
            duration: IOSStyle.settle; easing.type: Easing.OutCubic
        }
    }
    exit: Transition {
        NumberAnimation { property: "opacity"; to: 0; duration: IOSStyle.quick; easing.type: Easing.OutCubic }
    }

    contentItem: Component {
        ListView {
            implicitHeight: contentHeight
            model: host.contentModel
            interactive: contentHeight + host.topPadding + host.bottomPadding > host.height
            clip: true
            currentIndex: host.currentIndex
        }
    }

    background: Component {
        Platter {
            implicitWidth: IOSStyle.menuWidth
            implicitHeight: IOSStyle.rowHeight
            radius: IOSStyle.menuRadius
        }
    }
}
