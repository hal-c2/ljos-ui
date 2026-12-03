// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// "Buttons" (developer.apple.com/design/human-interface-guidelines/buttons),
// and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A circle plate: tinted by default, filled in the tint when
// `highlighted` or checked, no plate when `flat`; at least 44 points.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.RoundButton {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // A circle: half the shorter side, whatever the size.
    radius: Math.min(width, height) / 2
    padding: 8
    spacing: 6

    icon.width: 20
    icon.height: 20

    readonly property bool filled: highlighted || checked

    contentItem: Component {
        IconLabel {
            spacing: host.spacing
            mirrored: host.mirrored
            display: host.display
            text: host.text
            font: host.font
            color: !host.enabled ? IOSStyle.tertiaryLabel
                 : host.filled && !host.flat ? host.palette.highlightedText
                 : host.palette.buttonText
            opacity: host.flat && host.down ? IOSStyle.pressedOpacity : 1
        }
    }

    background: Component {
        ButtonPlate {
            control: host
            implicitWidth: IOSStyle.minimumTarget
            implicitHeight: IOSStyle.minimumTarget
            tint: host.palette.accent
            cornerRadius: host.radius
            kind: host.flat ? "plain" : host.filled ? "filled" : "tinted"
        }
    }
}
