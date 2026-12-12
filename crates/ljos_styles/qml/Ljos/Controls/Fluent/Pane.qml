// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' pane, with the same members, on WinUI 3's base layer.
// Sources: Microsoft's public colour page (learn.microsoft.com/windows/
// apps/design/style/color: the layer and solid background brushes) and
// this repository's Ljos.Controls Pane. A pane that fills a window is
// the window's ground, so it is the solid base colour.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.Pane {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: host.FluentLook.scheme.spacingLarge

    background: Component {
        Rectangle {
            color: host.FluentLook.scheme.solidBase
        }
    }
}
