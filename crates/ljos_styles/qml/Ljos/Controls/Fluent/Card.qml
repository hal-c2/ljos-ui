// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' card, a group of things on the surface, drawn as WinUI's
// card: CardBackgroundFillColorDefault in a 1 px CardStrokeColorDefault
// edge, the 8 px overlay radius, 16 px of padding. Sources: Microsoft's
// public WinUI 3 documentation (learn.microsoft.com/windows/apps/design/
// style/color, …/style/rounded-corner, …/layout/spacing) and Fluent 2's
// card guidance (fluent2.design/components/web/react/card). What is put in
// it is laid out in it, inside its padding.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.Frame {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: control.FluentLook.scheme.spacingXLarge
    font: control.FluentLook.scheme.bodyFont

    background: Component {
        Rectangle {
            radius: control.FluentLook.scheme.overlayCornerRadius
            color: control.FluentLook.scheme.cardBackground
            border.width: 1
            border.color: control.FluentLook.scheme.cardStroke
        }
    }
}
