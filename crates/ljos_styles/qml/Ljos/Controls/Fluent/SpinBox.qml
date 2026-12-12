// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' spin box, with the same members, drawn as WinUI 3's number
// box with its inline spin buttons. Sources: Microsoft's public number-box
// page (learn.microsoft.com/windows/apps/design/controls/number-box), the
// text-box page and the colour page, and this repository's Ljos.Controls
// SpinBox. The plate is QtQuick.Controls.FluentWinUI3.impl's
// TextFieldBackground, 32 px tall; the buttons are two subtle 24 px
// squares side by side at its end, with the chevrons of impl's Chevron.
// DECISION: the buttons carry up and down chevrons, as the number box's,
// where Ljos.Controls' carry a plus and a minus at the two ends; the
// number is at the start, as in a text box.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.SpinBox {
    id: host

    readonly property real buttonSize: 24
    // Both buttons and a margin of 4 at the end.
    readonly property real buttons: 2 * buttonSize + 4

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentItem.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             up.implicitIndicatorHeight, down.implicitIndicatorHeight)

    padding: 0
    topPadding: 5
    bottomPadding: 6
    leftPadding: host.mirrored ? buttons : 10
    rightPadding: host.mirrored ? 10 : buttons
    hoverEnabled: true
    font: host.FluentLook.scheme.bodyFont

    // Above the buttons, so that a press on the number is the number's.
    contentItem: Component {
        TextInput {
            z: 2
            text: host.displayText
            font: host.font
            color: host.enabled ? host.FluentLook.scheme.textPrimary : host.FluentLook.scheme.textDisabled
            selectionColor: host.FluentLook.scheme.accentDefault
            selectedTextColor: host.FluentLook.scheme.textOnAccentPrimary
            horizontalAlignment: Qt.AlignLeft
            verticalAlignment: Qt.AlignVCenter
            readOnly: !host.editable
            validator: host.validator
            inputMethodHints: host.inputMethodHints
        }
    }

    // The up button is the first of the pair, the down one the last, at the
    // end of the field.
    up.indicator: Component {
        Rectangle {
            x: host.mirrored ? host.buttons - 2 * width - 2 : host.width - host.buttons + 2
            y: (host.height - height) / 2
            implicitWidth: host.buttonSize
            implicitHeight: host.buttonSize
            radius: host.FluentLook.scheme.controlCornerRadius
            color: !enabled ? "transparent"
                 : host.up.pressed ? host.FluentLook.scheme.subtleFillTertiary
                 : host.up.hovered ? host.FluentLook.scheme.subtleFillSecondary : "transparent"
            Behavior on color {
                ColorAnimation { duration: host.FluentLook.scheme.fasterDuration }
            }

            Chevron {
                objectName: "increase"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                direction: Qt.UpArrow
                // The box says whether this button can step (a reversed
                // range, a wrapping one); the chevron shows that.
                color: parent.enabled ? host.FluentLook.scheme.textSecondary : host.FluentLook.scheme.textDisabled
            }
        }
    }

    down.indicator: Component {
        Rectangle {
            x: host.mirrored ? host.buttons - width - 2 : host.width - width - 2
            y: (host.height - height) / 2
            implicitWidth: host.buttonSize
            implicitHeight: host.buttonSize
            radius: host.FluentLook.scheme.controlCornerRadius
            color: !enabled ? "transparent"
                 : host.down.pressed ? host.FluentLook.scheme.subtleFillTertiary
                 : host.down.hovered ? host.FluentLook.scheme.subtleFillSecondary : "transparent"
            Behavior on color {
                ColorAnimation { duration: host.FluentLook.scheme.fasterDuration }
            }

            Chevron {
                objectName: "decrease"
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                direction: Qt.DownArrow
                color: parent.enabled ? host.FluentLook.scheme.textSecondary : host.FluentLook.scheme.textDisabled
            }
        }
    }

    background: Component {
        TextFieldBackground {
            implicitWidth: 140
            control: host
            theme: host.FluentLook.scheme.tokens
        }
    }
}
