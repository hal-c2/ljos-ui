// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-selectionrectangle.html and
// Material 3's https://m3.material.io/foundations/interaction/selection
// (text selection handles): a handle is a disc 16 across in the accent on
// each of the selection's two corners.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Templates as T

T.SelectionRectangle {
    id: control

    topLeftHandle: Component {
        Rectangle {
            width: 16
            height: 16
            radius: 8
            color: control.Material.accent
        }
    }

    bottomRightHandle: Component {
        Rectangle {
            width: 16
            height: 16
            radius: 8
            color: control.Material.accent
        }
    }
}
