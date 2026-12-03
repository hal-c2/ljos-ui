// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// ("Lists and tables", "Outline views"), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A row with a chevron that turns down, with a spring, when expanded;
// indented by depth.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.TreeViewDelegate {
    id: host

    implicitWidth: leftPadding + implicitContentWidth + rightPadding
    implicitHeight: Math.max(implicitBackgroundHeight, implicitIndicatorHeight,
                             implicitContentHeight + topPadding + bottomPadding)

    indentation: 20
    leftMargin: IOSStyle.rowInset
    rightMargin: IOSStyle.rowInset
    spacing: 4
    topPadding: 0
    bottomPadding: 0

    leftPadding: isTreeNode ? leftMargin + depth * indentation + indicator.width + spacing
                            : leftMargin
    rightPadding: rightMargin

    highlighted: host.selected || host.current

    indicator: Component {
        DisclosureIndicator {
            x: host.leftMargin + host.depth * host.indentation
            visible: host.isTreeNode && host.hasChildren
            expanded: host.expanded
            color: host.highlighted ? host.palette.accent : IOSStyle.tertiaryLabel
            implicitWidth: 20
            MouseArea {
                anchors.fill: parent
                onClicked: host.treeView.toggleExpanded(row)
            }
        }
    }

    contentItem: Component {
        Text {
            text: model.display
            font.family: host.font.family
            font.pixelSize: IOSStyle.bodySize
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            color: host.palette.windowText
        }
    }

    background: Component {
        RowBackground {
            implicitHeight: IOSStyle.rowHeight
            highlighted: host.highlighted
            cornerRadius: 0
            separatorInset: host.leftMargin
        }
    }
}
