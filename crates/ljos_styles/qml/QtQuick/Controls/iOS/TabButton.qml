// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// "Segmented controls" (developer.apple.com/design/human-interface-guidelines/segmented-controls),
// and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// One segment of the control: a 13-point label, semibold when current.
// The pill is the bar's; the button's own background is only the
// 1-point hairline at its trailing edge, left out beside the current
// segment as UISegmentedControl does.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.TabButton {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 6
    horizontalPadding: 12
    spacing: 4

    font.pixelSize: IOSStyle.footnoteSize
    icon.width: 16
    icon.height: 16

    contentItem: Component {
        IconLabel {
            spacing: host.spacing
            mirrored: host.mirrored
            display: host.display
            text: host.text
            font.family: host.font.family
            font.pixelSize: host.font.pixelSize
            font.weight: host.checked ? Font.DemiBold : host.font.weight
            color: !host.enabled ? IOSStyle.tertiaryLabel : host.palette.windowText
            opacity: host.down && !host.checked ? IOSStyle.pressedOpacity : 1
            Behavior on opacity {
                NumberAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic }
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: 60
            implicitHeight: IOSStyle.segmentHeight

            Rectangle {
                readonly property int bar: host.TabBar.tabBar ? host.TabBar.tabBar.currentIndex : -1
                readonly property int total: host.TabBar.tabBar ? host.TabBar.tabBar.count : 0
                readonly property int at: host.TabBar.index
                x: parent.width - width
                y: (parent.height - height) / 2
                width: IOSStyle.separatorWidth
                height: parent.height - 12
                color: IOSStyle.alpha(IOSStyle.opaqueSeparator, 0.3)
                visible: at >= 0 && at < total - 1 && bar !== at && bar !== at + 1
            }
            FocusRing {
                cornerRadius: IOSStyle.segmentRadius - IOSStyle.segmentInset
                shown: host.visualFocus
                tint: host.palette.accent
            }
        }
    }
}
