// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's DoubleSpinBox
// page, and Microsoft's public WinUI 3 design documentation of the number
// box (learn.microsoft.com/windows/apps/design/controls/number-box) and
// text boxes (…/controls/text-box): a text box's 32 px plate with the
// number at its start and two small spin buttons at its end, one beside the
// other.
//
// DECISION: the buttons are 24 px squares with the 4 px radius, subtle
// (no plate until the pointer is over them), each holding a 12 px chevron,
// and a button that can go no further draws its chevron disabled.
// DECISION: the number is left-aligned, as WinUI's is, and the keyboard's
// accent underline is the plate's, not a frame of its own.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.DoubleSpinBox {
    id: host

    readonly property var fluentTokens: Tokens.of(host.palette)
    // What the two buttons and their 4 px margin take from the number's room.
    readonly property real buttonsWidth: (up.indicator ? up.indicator.width : 0)
                                         + (down.indicator ? down.indicator.width : 0) + 4

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentItem.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             up.implicitIndicatorHeight, down.implicitIndicatorHeight)

    // The number keeps clear of the buttons, which are both at one side.
    leftPadding: 10 + (host.mirrored ? buttonsWidth : 0)
    rightPadding: 6 + (host.mirrored ? 0 : buttonsWidth)
    topPadding: 5
    bottomPadding: 6

    // Above the buttons, so that a press on the number is the number's.
    contentItem: Component {
        TextInput {
            z: 2
            text: host.displayText

            font: host.font
            color: host.enabled ? host.fluentTokens.textPrimary : host.fluentTokens.textDisabled
            selectionColor: host.fluentTokens.accentDefault
            selectedTextColor: host.fluentTokens.textOnAccentPrimary
            horizontalAlignment: Qt.AlignLeft
            verticalAlignment: Qt.AlignVCenter

            readOnly: !host.editable
            validator: host.validator
            inputMethodHints: host.inputMethodHints
        }
    }

    // The pair reads up then down from the start of the line.
    up.indicator: Component {
        Rectangle {
            readonly property var theme: Tokens.of(host.palette)
            readonly property bool usable: host.enabled && host.value < host.to

            x: host.mirrored ? 4 + width : host.width - 4 - 2 * width
            y: (host.height - height) / 2
            implicitWidth: 24
            implicitHeight: 24
            radius: theme.controlCornerRadius
            color: !usable ? "transparent"
                 : host.up.pressed ? theme.subtleFillTertiary
                 : host.up.hovered ? theme.subtleFillSecondary : "transparent"

            Behavior on color {
                ColorAnimation { duration: theme.fasterDuration }
            }

            Chevron {
                anchors.centerIn: parent
                direction: Qt.UpArrow
                color: parent.usable ? parent.theme.textSecondary : parent.theme.textDisabled
            }
        }
    }

    down.indicator: Component {
        Rectangle {
            readonly property var theme: Tokens.of(host.palette)
            readonly property bool usable: host.enabled && host.value > host.from

            x: host.mirrored ? 4 : host.width - 4 - width
            y: (host.height - height) / 2
            implicitWidth: 24
            implicitHeight: 24
            radius: theme.controlCornerRadius
            color: !usable ? "transparent"
                 : host.down.pressed ? theme.subtleFillTertiary
                 : host.down.hovered ? theme.subtleFillSecondary : "transparent"

            Behavior on color {
                ColorAnimation { duration: theme.fasterDuration }
            }

            Chevron {
                anchors.centerIn: parent
                direction: Qt.DownArrow
                color: parent.usable ? parent.theme.textSecondary : parent.theme.textDisabled
            }
        }
    }

    background: Component {
        TextFieldBackground {
            implicitWidth: 140
            control: host
        }
    }
}
