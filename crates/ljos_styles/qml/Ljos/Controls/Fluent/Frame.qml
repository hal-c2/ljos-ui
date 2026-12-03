// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' frame, a thin edge with the control radius around a
// group, on whatever ground it lies on. A group that is raised from the
// ground as well is a Card. Sources: Microsoft's public WinUI 3
// documentation (learn.microsoft.com/windows/apps/design/style/color:
// the divider and card strokes, …/style/rounded-corner).
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent

T.Frame {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: FluentTheme.spacingLarge
    font: FluentTheme.bodyFont

    background: Component {
        Rectangle {
            radius: FluentTheme.controlCornerRadius
            color: "transparent"
            border.width: 1
            border.color: FluentTheme.cardStroke
        }
    }
}
