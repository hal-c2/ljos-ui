// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' DelayButton drawn after Apple's Human Interface Guidelines, "Buttons" (developer.apple.com/design/human-interface-guidelines/buttons).
//
// A tinted button that acts only once it has been held for its delay.
// While it is held the tint fills the plate from its start edge as
// `progress` grows, which the template moves (with reduced motion it is
// still the time held: it says how long is left); once it has acted the
// plate is the tint. The label turns white once the tint is under most
// of it, so it is read on either ground.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.DelayButton {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    // DECISION: white from half way, where the tint covers more of the
    // label than the wash does.
    readonly property color ink: checked || progress >= 0.5 ? IOSTheme.onTint : IOSTheme.tint

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    topInset: (IOSTheme.minimumTarget - IOSTheme.controlHeight) / 2
    bottomInset: topInset
    padding: 0
    leftPadding: IOSTheme.spacingLarge - 2
    rightPadding: IOSTheme.spacingLarge - 2
    hoverEnabled: true
    opacity: enabled ? 1 : IOSTheme.disabledOpacity
    font.pixelSize: IOSTheme.fontSize
    font.weight: Font.DemiBold

    contentItem: Component {
        Text {
            objectName: "label"
            text: control.text
            font: control.font
            color: control.ink
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
            Behavior on color {
                ColorAnimation { duration: IOSTheme.quick; easing.type: Easing.OutCubic }
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: 80
            implicitHeight: IOSTheme.controlHeight

            Rectangle {
                id: plate
                width: parent.width
                height: parent.height
                radius: IOSTheme.radius
                color: control.down ? IOSTheme.pressed(IOSTheme.tintedFill) : IOSTheme.tintedFill
            }
            // The tint grows from the start edge. The clip keeps the plate's
            // rounded corner on that side and a straight edge on the other.
            Item {
                objectName: "held"
                readonly property real shown: control.checked ? 1 : Math.max(0, Math.min(1, control.progress))
                width: plate.width * shown
                height: plate.height
                x: control.mirrored ? plate.width - width : 0
                clip: true
                visible: shown > 0

                Rectangle {
                    x: control.mirrored ? -(plate.width - parent.width) : 0
                    width: plate.width
                    height: plate.height
                    radius: IOSTheme.radius
                    color: control.down ? IOSTheme.pressed(IOSTheme.tint) : IOSTheme.tint
                }
            }
            FocusRing {
                objectName: "focusRing"
                cornerRadius: IOSTheme.radius
                tint: IOSTheme.tint
                shown: control.visualFocus
            }
        }
    }
}
