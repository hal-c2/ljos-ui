// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' page, a header and a footer laid out above and below what
// is put in it, on WinUI 3's base layer. Sources: Microsoft's public WinUI 3
// colour documentation (learn.microsoft.com/windows/apps/design/style/color:
// SolidBackgroundFillColorBase) and Ljos.Controls' own Page.qml.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.Page {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitHeaderWidth,
                            implicitFooterWidth)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding
                             + (implicitHeaderHeight > 0 ? implicitHeaderHeight + spacing : 0)
                             + (implicitFooterHeight > 0 ? implicitFooterHeight + spacing : 0))

    font: control.FluentLook.scheme.bodyFont

    background: Component {
        Rectangle {
            color: control.FluentLook.scheme.solidBase
        }
    }
}
