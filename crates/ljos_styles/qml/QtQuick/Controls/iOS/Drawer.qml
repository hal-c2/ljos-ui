// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Sheets" (developer.apple.com/design/human-interface-guidelines/sheets), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// From the bottom edge a card sheet (top corners 10, a grabber); from the
// other edges a plain panel in systemBackground. It slides in
// IOSStyle.sheet ms; with reduced motion it fades instead.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.Drawer {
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

    readonly property bool card: host.edge === Qt.BottomEdge

    // Room for the grabber on a card.
    topPadding: card ? 16 : 0

    // DECISION: with reduced motion the drawer does not slide; it fades
    // by the same position the template drives, so the content stays put.
    enter: Transition {
        NumberAnimation { property: "position"; to: 1.0; duration: IOSStyle.sheet; easing.type: Easing.OutCubic }
    }
    exit: Transition {
        NumberAnimation { property: "position"; to: 0.0; duration: IOSStyle.sheet; easing.type: Easing.OutCubic }
    }

    background: Component {
        Item {
            // Taller than the drawer, so the bottom corners are off-screen.
            Platter {
                visible: host.card
                shadowed: false
                translucency: 0
                color: IOSStyle.systemBackground
                radius: IOSStyle.sheetRadius
                width: parent.width
                height: parent.height + IOSStyle.sheetRadius * 2
            }
            SheetGrabber {
                visible: host.card
                x: (parent.width - width) / 2
                y: 6
            }
            Rectangle {
                visible: !host.card
                width: parent.width
                height: parent.height
                color: IOSStyle.systemBackground
            }
            opacity: IOSStyle.reducedMotion ? host.position : 1
        }
    }
}
