// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' frame, a thin edge with the control radius around a
// group, on whatever ground it lies on. A group that is raised from the
// ground as well is a Card. Sources: Microsoft's public WinUI 3
// documentation (learn.microsoft.com/windows/apps/design/style/color:
// the divider and card strokes, …/style/rounded-corner).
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

    padding: control.FluentLook.scheme.spacingLarge
    font: control.FluentLook.scheme.bodyFont

    background: Component {
        Rectangle {
            radius: control.FluentLook.scheme.controlCornerRadius
            color: "transparent"
            border.width: 1
            border.color: control.FluentLook.scheme.cardStroke
        }
    }
}
