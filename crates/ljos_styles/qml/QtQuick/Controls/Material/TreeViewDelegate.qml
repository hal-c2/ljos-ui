// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-treeviewdelegate.html and
// Material 3's https://m3.material.io/components/lists/specs. An
// ItemDelegate-like row (48 tall, the same tints, 16 at the edges), the
// levels indented 16 each, an expand chevron before the text that turns
// 90 degrees when the row is expanded (at once under reduced motion).
import QtQuick
import QtQuick.Shapes
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import Ljos.Design
import QtQuick.Templates as T

T.TreeViewDelegate {
    id: control

    implicitWidth: leftPadding + implicitContentWidth + rightPadding
    implicitHeight: Math.max(implicitBackgroundHeight, implicitIndicatorHeight,
                             implicitContentHeight + topPadding + bottomPadding)

    indentation: 16
    leftMargin: 16
    rightMargin: 16
    spacing: 8
    topPadding: 0
    bottomPadding: 0

    hoverEnabled: true

    // The text starts after the levels above the row and the chevron.
    leftPadding: isTreeNode ? leftMargin + depth * indentation + indicator.width + spacing
                            : leftMargin
    rightPadding: rightMargin

    highlighted: control.selected || control.current

    // A row with rows under it: a chevron that expands and collapses it.
    indicator: Component {
        Item {
            implicitWidth: 24
            implicitHeight: 24
            x: control.leftMargin + control.depth * control.indentation
            y: (control.height - height) / 2
            visible: control.isTreeNode && control.hasChildren

            Shape {
                anchors.fill: parent
                rotation: control.expanded ? 90 : 0
                Behavior on rotation {
                    enabled: !Motion.reduced
                    NumberAnimation {
                        duration: M3.short3
                        easing.type: Easing.BezierSpline
                        easing.bezierCurve: M3.standard
                    }
                }
                ShapePath {
                    strokeColor: control.Material.secondaryTextColor
                    strokeWidth: 2
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    joinStyle: ShapePath.RoundJoin
                    PathSvg { path: "M 9 7 L 14 12 L 9 17" }
                }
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
            font: control.font
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            color: control.enabled ? control.Material.foreground : control.Material.hintTextColor
        }
    }

    background: Component {
        Rectangle {
            readonly property bool dark: control.Material.theme === Material.Dark
            implicitHeight: control.Material.delegateHeight
            color: control.highlighted ? (dark ? "#1effffff" : "#1e000000") : "transparent"

            StateLayer {
                anchors.fill: parent
                ink: M3.onSurface(parent.dark)
                hovered: control.hovered
                focused: control.visualFocus
            }
        }
    }
}
