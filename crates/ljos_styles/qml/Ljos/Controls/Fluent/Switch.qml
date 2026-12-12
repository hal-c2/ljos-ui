// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' switch, with the same members, drawn as WinUI 3's toggle
// switch. Sources: Microsoft's public toggle-switch page
// (learn.microsoft.com/windows/apps/design/controls/toggles: a 40 x 20 px
// pill whose knob grows under the pointer and stretches while held), the
// colour page and this repository's Ljos.Controls Switch. The pill and
// its knob are QtQuick.Controls.FluentWinUI3.impl's SwitchIndicator.
// DECISION: a disabled switch is drawn in WinUI's disabled colours, not
// dimmed as Ljos.Controls' is.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.Switch {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    padding: 6
    spacing: host.FluentLook.scheme.spacingLarge
    hoverEnabled: true
    font: host.FluentLook.scheme.bodyFont

    indicator: Component {
        SwitchIndicator {
            x: host.text.length > 0
               ? (host.mirrored ? host.width - width - host.rightPadding : host.leftPadding)
               : host.leftPadding + (host.availableWidth - width) / 2
            y: host.topPadding + (host.availableHeight - height) / 2
            control: host
            theme: host.FluentLook.scheme.tokens

            // Outside the pill, against the ground.
            FocusFrame {
                objectName: "focusRing"
                control: host
                theme: host.FluentLook.scheme.tokens
                radius: parent.radius
            }
        }
    }

    contentItem: Component {
        Item {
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
                x: host.mirrored ? 0 : gap
                width: parent.width - gap
                height: parent.height
                text: host.text
                font: host.font
                color: host.enabled ? host.FluentLook.scheme.textPrimary : host.FluentLook.scheme.textDisabled
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                // A label inherits no mirroring from its control unless an
                // app says childrenInherit, so its side is set from the control's.
                horizontalAlignment: host.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }
    }
}
