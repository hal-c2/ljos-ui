// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// "Toggles" (developer.apple.com/design/human-interface-guidelines/toggles),
// and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// UISwitch: 51 by 31, green when on, the thumb springs, in a target 44
// points tall (HIG "Accessibility": anything touched is at least 44).
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.Switch {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    padding: 6
    verticalPadding: (IOSStyle.minimumTarget - IOSStyle.switchHeight) / 2
    spacing: 10

    indicator: Component {
        SwitchIndicator {
            control: host
            x: host.text.length > 0
               ? (host.mirrored ? host.leftPadding : host.width - width - host.rightPadding)
               : host.leftPadding + (host.availableWidth - width) / 2
            y: host.topPadding + (host.availableHeight - height) / 2
        }
    }

    contentItem: Component {
        Item {
            // What an application reads off the content item of a button.
            property alias text: label.text
            property alias font: label.font
            property alias color: label.color

            implicitWidth: label.implicitWidth + label.gap
            implicitHeight: label.implicitHeight

            Text {
                id: label
                objectName: "label"
                readonly property real gap: host.indicator
                                            ? host.indicator.width + host.spacing : 0
                x: host.mirrored ? gap : 0
                width: parent.width - gap
                height: parent.height
                text: host.text
                font: host.font
                color: host.enabled ? host.palette.windowText : IOSStyle.tertiaryLabel
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
            }
        }
    }
}
