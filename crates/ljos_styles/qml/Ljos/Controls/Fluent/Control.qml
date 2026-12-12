// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' control of an app's own, sized by what it holds, in
// Fluent's body type. Sources: Microsoft's public WinUI 3 typography
// documentation (learn.microsoft.com/windows/apps/design/style/typography)
// and Ljos.Controls' own Control.qml.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.Control {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    font: control.FluentLook.scheme.bodyFont
}
