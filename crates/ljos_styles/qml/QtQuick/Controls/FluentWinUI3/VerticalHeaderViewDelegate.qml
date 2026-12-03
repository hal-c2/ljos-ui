// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// HeaderViewDelegate page (https://doc.qt.io/qt-6/qml-qtquick-controls-
// headerviewdelegate.html), and Microsoft's public WinUI 3 design
// documentation of tables and colours (learn.microsoft.com/windows/apps/
// design/controls/data-grid, …/design/style/color): 32 px, 14 px text in
// the section's role named by the header's textRole, on
// SolidBackgroundFillColorSecondary with 1 px DividerStrokeColorDefault
// lines between the cells.
//
// DECISION: a row's title is centred in its narrow column, where left-aligned text would crowd the divider.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.HeaderViewDelegate {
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
    hoverEnabled: false
    focusPolicy: Qt.NoFocus
    highlighted: selected

    background: Component {
        Rectangle {
            implicitWidth: 100
            implicitHeight: 32
            color: host.fluentTokens.solidSecondary

            // A selected section takes the subtle plate over it.
            Rectangle {
                anchors.fill: parent
                color: host.fluentTokens.subtleFillSecondary
                visible: host.highlighted
            }
            Rectangle {
                x: parent.width - 1
                width: 1
                height: parent.height
                color: host.fluentTokens.dividerStroke
            }
            Rectangle {
                y: parent.height - 1
                width: parent.width
                height: 1
                color: host.fluentTokens.dividerStroke
            }
        }
    }

    contentItem: Component {
        Label {
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: host.fluentTokens.bodySize
            elide: Text.ElideRight
            text: host.model[host.headerView.textRole] ?? ""
        }
    }
}
