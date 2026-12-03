// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// "Buttons" (developer.apple.com/design/human-interface-guidelines/buttons),
// and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A 34-point plate in a 44-point target: tinted by default, filled in
// the tint when `highlighted` or checked, plain tint text when `flat`.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.Button {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // The plate is 34 tall inside the 44-point target.
    topInset: (IOSStyle.minimumTarget - IOSStyle.buttonHeight) / 2
    bottomInset: topInset
    padding: 6
    horizontalPadding: 14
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
            font.family: host.font.family
            font.pixelSize: host.font.pixelSize
            font.weight: host.filled && !host.flat ? Font.DemiBold : host.font.weight
            color: !host.enabled ? IOSStyle.tertiaryLabel
                 : host.filled && !host.flat ? host.palette.highlightedText
                 : host.palette.buttonText
            // A plain button dims its text instead of its plate.
            opacity: host.flat && host.down ? IOSStyle.pressedOpacity : 1
            Behavior on opacity {
                NumberAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic }
            }
        }
    }

    background: Component {
        ButtonPlate {
            control: host
            tint: host.palette.accent
            kind: host.flat ? "plain" : host.filled ? "filled" : "tinted"
        }
    }
}
