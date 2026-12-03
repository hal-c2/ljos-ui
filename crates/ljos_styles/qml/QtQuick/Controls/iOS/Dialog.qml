// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Alerts" (developer.apple.com/design/human-interface-guidelines/alerts), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// An alert: a 270-point Platter, a centred semibold title, the buttons of
// the footer along the bottom. It scales from 1.1 to 1 and fades in; with
// reduced motion only the fade stays.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS
import QtQuick.Controls.iOS.impl

T.Dialog {
    id: host

    T.Overlay.modal: Rectangle {
        color: IOSStyle.dimming
    }
    T.Overlay.modeless: Rectangle {
        color: "transparent"
    }

    // DECISION: the 270-point alert width is the floor, not a fixed width.
    implicitWidth: Math.max(IOSStyle.alertWidth,
                            implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitHeaderWidth,
                            implicitFooterWidth)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding
                            + (implicitHeaderHeight > 0 ? implicitHeaderHeight + spacing : 0)
                            + (implicitFooterHeight > 0 ? implicitFooterHeight + spacing : 0))

    padding: 16
    topPadding: 8
    bottomPadding: 16

    enter: Transition {
        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: IOSStyle.quick; easing.type: Easing.OutCubic }
        NumberAnimation {
            property: "scale"; from: IOSStyle.reducedMotion ? 1 : 1.1; to: 1
            duration: IOSStyle.settle; easing.type: Easing.OutCubic
        }
    }
    exit: Transition {
        NumberAnimation { property: "opacity"; to: 0; duration: IOSStyle.quick; easing.type: Easing.OutCubic }
    }

    background: Component {
        Platter {
            radius: IOSStyle.alertRadius
        }
    }

    // Text has no padding in Ljós yet (Basic's Dialog says the same), so
    // the title sits in an item that has the label's `text` and `font`.
    header: Component {
        Item {
            property alias text: title.text
            property alias font: title.font

            visible: host.title.length > 0
            implicitWidth: title.implicitWidth + 32
            implicitHeight: title.implicitHeight + 20

            Text {
                id: title
                x: 16
                y: 20
                width: parent.width - 32
                text: host.title
                font.family: host.font.family
                font.pixelSize: IOSStyle.headlineSize
                font.weight: Font.DemiBold
                color: host.palette.windowText
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                elide: Text.ElideRight
            }
        }
    }

    footer: Component {
        DialogButtonBox {
            visible: count > 0
        }
    }
}
