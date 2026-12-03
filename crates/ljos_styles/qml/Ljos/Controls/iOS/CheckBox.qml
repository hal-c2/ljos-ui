// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' CheckBox drawn after Apple's Human Interface Guidelines, "Toggles" (developer.apple.com/design/human-interface-guidelines/toggles).
//
// A round check, 22 points: iOS has no square check box (DECISION). The tint fills it with a white checkmark, or a dash when partly checked; unchecked it is an outline.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.CheckBox {
    // `host`, not `control`: the shared indicator parts have a `control`
    // property of their own, and `control: control` would bind to itself.
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    // A 44-point row around the indicator, as every touched thing is.
    padding: IOSTheme.spacingSmall
    verticalPadding: (IOSTheme.minimumTarget - IOSTheme.indicatorSize) / 2
    spacing: IOSTheme.spacing
    hoverEnabled: true
    opacity: enabled ? 1 : IOSTheme.disabledOpacity
    font.pixelSize: IOSTheme.fontSize

    indicator: Component {
        CheckIndicator {
            id: box
            control: host
            tint: IOSTheme.tint
            x: host.text.length > 0
               ? (host.mirrored ? host.width - width - host.rightPadding : host.leftPadding)
               : host.leftPadding + (host.availableWidth - width) / 2
            y: host.topPadding + (host.availableHeight - height) / 2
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
                color: IOSTheme.label
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                // A label inherits no mirroring from its control unless an
                // app says childrenInherit, so its side is set from the control's.
                horizontalAlignment: host.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }
    }
}
