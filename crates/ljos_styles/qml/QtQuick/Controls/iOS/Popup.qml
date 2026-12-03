// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Popovers" (developer.apple.com/design/human-interface-guidelines/popovers), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A popup is a Platter. It fades and scales in from 0.95; with reduced
// motion only the fade stays.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.Popup {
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

    padding: 12

    enter: Transition {
        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: IOSStyle.quick; easing.type: Easing.OutCubic }
        NumberAnimation {
            property: "scale"; from: IOSStyle.reducedMotion ? 1 : 0.95; to: 1
            duration: IOSStyle.settle; easing.type: Easing.OutCubic
        }
    }
    exit: Transition {
        NumberAnimation { property: "opacity"; to: 0; duration: IOSStyle.quick; easing.type: Easing.OutCubic }
    }

    background: Component {
        Platter {
            radius: IOSStyle.popoverRadius
        }
    }
}
