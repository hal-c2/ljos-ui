// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-toolseparator.html and Material
// 3's divider specs (https://m3.material.io/components/divider/specs).
//
// A 1 px line in the divider colour, 24 long, with room each side.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Templates as T

T.ToolSeparator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    horizontalPadding: vertical ? 11.5 : 8
    verticalPadding: vertical ? 8 : 11.5

    contentItem: Component {
        Rectangle {
            implicitWidth: control.vertical ? 1 : 24
            implicitHeight: control.vertical ? 24 : 1
            color: control.Material.dividerColor
        }
    }
}
