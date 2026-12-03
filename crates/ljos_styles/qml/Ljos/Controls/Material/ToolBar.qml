// Ljós's dialect in Material 3: the API of crates/ljos_controls/qml/Ljos/
// Controls/ToolBar.qml, drawn as M3's top app bar (a bottom one as a
// footer). Sources: m3.material.io/components/top-app-bar/specs (64 high,
// surface, 4 px padding, title large 22) and bottom-app-bar/specs
// (surfaceContainer).
//
// DECISION: Ljos.Controls's ToolBar has no notion of content scrolling
// under it, so it keeps one colour: surface as a header, surfaceContainer
// as a footer. M3's bars have no edge; this keeps a 1 px outlineVariant
// one (`edge`) on the side it meets the page, as Ljos.Controls's does, so
// a bar on a surface page is still told from it.
import QtQuick
import QtQuick.Templates as T

T.ToolBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: 4
    spacing: MaterialTheme.spacingSmall
    font.pixelSize: MaterialTheme.titleLarge

    background: Component {
        Rectangle {
            implicitHeight: MaterialTheme.toolBarHeight
            color: control.position === T.ToolBar.Footer ? MaterialTheme.surfaceContainer
                                                         : MaterialTheme.surface

            Rectangle {
                objectName: "edge"
                width: parent.width
                height: 1
                y: control.position === T.ToolBar.Footer ? 0 : parent.height - 1
                color: MaterialTheme.outlineVariant
            }
        }
    }
}
