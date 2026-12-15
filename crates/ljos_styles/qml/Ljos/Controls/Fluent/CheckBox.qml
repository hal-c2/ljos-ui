// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' check box, with the same members, drawn as WinUI 3 draws
// it. Sources: Microsoft's public WinUI 3 check box page
// (learn.microsoft.com/windows/apps/design/controls/checkbox) and colour
// documentation: a 20 px box, filled with the accent and marked when
// checked, 8 px from its text, in a row as tall as a control, 32 px.
// DECISION: a disabled check box is drawn in Fluent's disabled colours, not
// dimmed as Ljos.Controls' is.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.CheckBox {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    // A row as tall as a control, the box centred in it.
    padding: 6
    spacing: host.FluentLook.scheme.spacing
    hoverEnabled: true
    font: host.FluentLook.scheme.bodyFont

    indicator: Component {
        CheckIndicator {
            x: host.text.length > 0
               ? (host.mirrored ? host.width - width - host.rightPadding : host.leftPadding)
               : host.leftPadding + (host.availableWidth - width) / 2
            y: host.topPadding + (host.availableHeight - height) / 2
            control: host
            theme: host.FluentLook.scheme.tokens
            checkState: host.checkState

            FocusFrame {
                objectName: "focusRing"
                control: host
                theme: host.FluentLook.scheme.tokens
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
