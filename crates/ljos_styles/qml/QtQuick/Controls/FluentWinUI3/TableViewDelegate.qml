// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// TableViewDelegate page, and Microsoft's public WinUI 3 design
// documentation of tables and colours (learn.microsoft.com/windows/apps/
// design/controls/data-grid, …/design/style/color): 32 px rows of 14 px
// text, a selected row on SubtleFillColorSecondary.
//
// DECISION: the plate is clear at rest and alternate rows take
// SubtleFillColorTertiary; a selected or current cell takes the Secondary
// one, and the current cell also a 2 px accent frame.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

// The cell's display text.
T.TableViewDelegate {
    id: host

    readonly property var fluentTokens: Tokens.of(host.palette)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    leftPadding: 12
    rightPadding: 12
    topPadding: 0
    bottomPadding: 0
    spacing: 0
    hoverEnabled: false
    focusPolicy: Qt.NoFocus
    highlighted: host.selected || host.current

    background: Component {
        Rectangle {
            implicitHeight: 32
            border.width: host.current ? 2 : 0
            border.color: host.fluentTokens.accentDefault
            color: host.highlighted ? host.fluentTokens.subtleFillSecondary
                 : (host.tableView && host.tableView.alternatingRows && row % 2 !== 0)
                   ? host.fluentTokens.subtleFillTertiary : "transparent"
        }
    }

    contentItem: Component {
        Label {
            text: model.display ?? ""
            font.pixelSize: host.fluentTokens.bodySize
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
    }
}
