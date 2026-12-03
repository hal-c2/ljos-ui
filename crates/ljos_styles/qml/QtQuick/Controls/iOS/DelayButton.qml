// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// "Buttons" (developer.apple.com/design/human-interface-guidelines/buttons),
// and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A tinted button whose plate fills with the tint, from the leading
// edge, as `progress` grows; text turns white once it is full.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.DelayButton {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    topInset: (IOSStyle.minimumTarget - IOSStyle.buttonHeight) / 2
    bottomInset: topInset
    padding: 6
    horizontalPadding: 14

    contentItem: Component {
        Text {
            text: host.text
            font.family: host.font.family
            font.pixelSize: host.font.pixelSize
            font.weight: host.checked ? Font.DemiBold : host.font.weight
            // Text on a part-filled plate stays tint; white when all of it is.
            color: !host.enabled ? IOSStyle.tertiaryLabel
                 : host.checked ? host.palette.highlightedText
                 : host.palette.buttonText
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
    }

    background: Component {
        ButtonPlate {
            control: host
            tint: host.palette.accent
            kind: "tinted"
            progress: host.progress
        }
    }
}
