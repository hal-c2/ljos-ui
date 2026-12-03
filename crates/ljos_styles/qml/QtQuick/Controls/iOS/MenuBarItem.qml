// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Toolbars" (developer.apple.com/design/human-interface-guidelines/toolbars), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A plain tint text button; the item whose menu is open is dimmed by the
// pressed opacity, as a plain button is.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.MenuBarItem {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             IOSStyle.minimumTarget)

    horizontalPadding: 12
    verticalPadding: 0
    spacing: 6

    icon.width: 20
    icon.height: 20

    contentItem: Component {
        IconLabel {
            spacing: host.spacing
            mirrored: host.mirrored
            display: host.display
            alignment: Qt.AlignLeft
            text: host.text
            font.family: host.font.family
            font.pixelSize: IOSStyle.bodySize
            color: !host.enabled ? IOSStyle.tertiaryLabel : host.palette.accent
            opacity: host.down || host.highlighted ? IOSStyle.pressedOpacity : 1
            Behavior on opacity {
                NumberAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic }
            }
        }
    }

    background: Component {
        Item {
            implicitHeight: IOSStyle.minimumTarget
        }
    }
}
