// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// "Toolbars" (developer.apple.com/design/human-interface-guidelines/toolbars),
// and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A bar button: plain tint text or icon in a 44-point target, no plate;
// held down it dims, checked it shows a faint tint plate.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.ToolButton {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 6
    horizontalPadding: 10
    spacing: 6

    icon.width: 22
    icon.height: 22

    contentItem: Component {
        IconLabel {
            spacing: host.spacing
            mirrored: host.mirrored
            display: host.display
            text: host.text
            font: host.font
            color: host.enabled ? host.palette.buttonText : IOSStyle.tertiaryLabel
            opacity: host.down ? IOSStyle.pressedOpacity : 1
            Behavior on opacity {
                NumberAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic }
            }
        }
    }

    background: Component {
        ButtonPlate {
            control: host
            implicitWidth: IOSStyle.minimumTarget
            implicitHeight: IOSStyle.minimumTarget
            tint: host.palette.accent
            // DECISION: only a checked/highlighted tool button gets a plate.
            kind: host.checked || host.highlighted ? "tinted" : "plain"
            // DECISION: with Liquid Glass on, a toolbar item is always on
            // glass (docs/research/liquid-glass.md §6): icon items share
            // their toolbar's, an item with text or a highlighted one has
            // its own.
            toolbarItem: true
            ownGlass: host.highlighted
                      || (host.display !== T.AbstractButton.IconOnly && host.text.length > 0)
        }
    }
}
