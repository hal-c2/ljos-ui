// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' group box, a frame with its title above it, in WinUI's
// body strong type, so the title names the group without being part of
// it. Sources: Microsoft's public WinUI 3 typography and colour
// documentation (learn.microsoft.com/windows/apps/design/style/typography,
// …/style/color) and Ljos.Controls' own GroupBox.qml.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.GroupBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitLabelWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    font: control.FluentLook.scheme.bodyFont
    spacing: control.FluentLook.scheme.spacing
    padding: control.FluentLook.scheme.spacingLarge
    // The title sits above the frame and pushes the content down. The
    // style's own label has a line's height even with no title, so it
    // asks for room only when there is a title; a label put in its place
    // gets the room its height asks for, whatever its width.
    topPadding: padding + ((label && label.ownTitle === true ? title.length > 0
                                                             : implicitLabelHeight > 0)
                           ? implicitLabelHeight + spacing : 0)

    label: Component {
        Text {
            readonly property bool ownTitle: true
            // In from the frame's edge as the content is, so the title
            // and what it names start on one line.
            x: control.leftPadding
            width: control.availableWidth
            text: control.title
            font: control.FluentLook.scheme.bodyStrongFont
            color: control.enabled ? control.FluentLook.scheme.textPrimary : control.FluentLook.scheme.textDisabled
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
        }
    }

    background: Component {
        Rectangle {
            y: control.topPadding - control.padding
            width: control.width
            height: control.height - y
            radius: control.FluentLook.scheme.controlCornerRadius
            color: "transparent"
            border.width: 1
            border.color: control.FluentLook.scheme.cardStroke
        }
    }
}
