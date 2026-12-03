// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Outline views", "Lists and tables",
// "Focus and selection").
//
// A row of an outline: 24 points high like a table's, a disclosure
// triangle before the title of a node with children, pointing right when
// closed and down when open.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.TreeViewDelegate {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property bool emphasized: control.treeView ? control.treeView.activeFocus : true
    readonly property bool filled: control.selected
    readonly property color textColor: !control.enabled ? control.look.disabledControlText
                                     : !control.filled ? control.look.label
                                     : control.emphasized ? control.look.selectedText
                                     : control.look.label

    implicitWidth: leftPadding + implicitContentWidth + rightPadding
    implicitHeight: Math.max(implicitBackgroundHeight, implicitIndicatorHeight,
                             implicitContentHeight + topPadding + bottomPadding)

    indentation: 16
    leftMargin: 5
    rightMargin: 5
    spacing: 5
    topPadding: 0
    bottomPadding: 0

    leftPadding: isTreeNode ? leftMargin + depth * indentation + indicator.width + spacing
                            : leftMargin
    rightPadding: rightMargin

    highlighted: control.selected || control.current

    indicator: Component {
        Item {
            implicitWidth: 16
            implicitHeight: Aqua.menuItemHeight + 2
            x: control.leftMargin + control.depth * control.indentation
            visible: control.isTreeNode && control.hasChildren

            Glyph {
                anchors.centerIn: parent
                name: control.expanded ? "disclosure-open" : "disclosure"
                size: 13
                color: control.filled && control.emphasized ? control.look.selectedText
                                                            : control.look.secondaryLabel
            }
            MouseArea {
                anchors.fill: parent
                onClicked: control.treeView.toggleExpanded(row)
            }
        }
    }

    contentItem: Component {
        Text {
            text: model.display
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            font.family: control.font.family
            font.pixelSize: Aqua.fontSize
            color: control.textColor
        }
    }

    background: Component {
        Rectangle {
            implicitHeight: 24
            color: control.filled
                   ? (control.emphasized ? control.look.selectedContentBackground
                                         : control.look.unemphasizedSelectedContentBackground)
                 : control.current ? control.look.quaternaryLabel
                 : (control.treeView && control.treeView.alternatingRows && row % 2 !== 0)
                   ? control.look.alternatingContentBackground : control.look.controlBackground
        }
    }
}
