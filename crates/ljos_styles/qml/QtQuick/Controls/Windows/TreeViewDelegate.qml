// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the TreeViewDelegate page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-tree-views (CLEAN_ROOM.md).
// A row 22 pixels high; an expandable row has a solid arrow, pointing right
// collapsed and down expanded; the row under the pointer has the hover fill,
// a selected or current one the highlight and its text.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.Windows.impl

T.TreeViewDelegate {
    id: host

    implicitWidth: leftPadding + implicitContentWidth + rightPadding
    implicitHeight: Math.max(implicitBackgroundHeight, implicitIndicatorHeight,
                             implicitContentHeight + topPadding + bottomPadding,
                             WindowsStyle.menuItemHeight)

    indentation: 19
    leftMargin: 8
    rightMargin: 8
    spacing: WindowsStyle.spacingSmall
    topPadding: 0
    bottomPadding: 0
    // DECISION: hover is on, as the hover fill is part of the look.
    hoverEnabled: true

    // The text starts after the levels above the row and the indicator.
    leftPadding: isTreeNode ? leftMargin + depth * indentation + indicator.width + spacing
                            : leftMargin
    rightPadding: rightMargin

    highlighted: host.selected || host.current

    // A row with rows under it: an arrow that expands and collapses it.
    indicator: Component {
        Item {
            implicitWidth: 16
            implicitHeight: WindowsStyle.menuItemHeight
            x: host.leftMargin + host.depth * host.indentation
            visible: host.isTreeNode && host.hasChildren

            Arrow {
                anchors.centerIn: parent
                control: host
                direction: host.expanded ? Qt.DownArrow
                                            : (host.mirrored ? Qt.LeftArrow : Qt.RightArrow)
                color: host.highlighted ? WindowsStyle.highlightedText(host.palette)
                                           : WindowsStyle.glyph(host.palette)
            }

            MouseArea {
                anchors.fill: parent
                onClicked: host.treeView.toggleExpanded(row)
            }
        }
    }

    contentItem: Component {
        Label {
            text: model.display
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: WindowsStyle.fontSize
            color: host.highlighted ? WindowsStyle.highlightedText(host.palette)
                                       : WindowsStyle.fieldText(host.palette)
        }
    }

    background: Component {
        Rectangle {
            color: host.highlighted ? WindowsStyle.highlight(host.palette)
                 : host.hovered ? WindowsStyle.hoverFill(host.palette)
                 : (host.treeView && host.treeView.alternatingRows && row % 2 !== 0)
                   ? WindowsStyle.mix(WindowsStyle.field(host.palette), WindowsStyle.window(host.palette), 0.5)
                   : WindowsStyle.field(host.palette)
        }
    }
}
