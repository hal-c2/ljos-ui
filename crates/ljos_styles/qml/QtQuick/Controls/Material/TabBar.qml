// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-tabbar.html and Material 3's
// tabs specs (https://m3.material.io/components/tabs/specs).
//
// DECISION: the bar is the surface colour (Material.background; Qt paints
// it in the toolbar colour only when its position says so, which a
// TabBar's `position` does not) with a 1 px divider along the bottom edge,
// 48 high. The tabs butt against one another.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Templates as T

T.TabBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    spacing: 1

    // A row of the buttons that scrolls when they do not fit, and keeps
    // the current one in view.
    contentItem: Component {
        ListView {
            model: control.contentModel
            currentIndex: control.currentIndex

            spacing: control.spacing
            orientation: ListView.Horizontal
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.AutoFlickIfNeeded
            snapMode: ListView.SnapToItem

            highlightMoveDuration: 0
            highlightRangeMode: ListView.ApplyRange
            preferredHighlightBegin: 48
            preferredHighlightEnd: width - 48
        }
    }

    background: Component {
        Rectangle {
            implicitHeight: 48
            color: control.Material.backgroundColor

            Rectangle {
                y: parent.height - 1
                width: parent.width
                height: 1
                color: control.Material.dividerColor
            }
        }
    }
}
