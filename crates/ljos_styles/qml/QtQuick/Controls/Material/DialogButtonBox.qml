// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-dialogbuttonbox.html and
// Material 3's dialog specs (https://m3.material.io/components/dialogs/specs).
//
// Text buttons packed to the end, 8 apart, with 24 either side and below.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Templates as T

T.DialogButtonBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: 8
    leftPadding: 24
    rightPadding: 24
    topPadding: 0
    bottomPadding: 24
    alignment: Qt.AlignRight

    delegate: Button { flat: true }

    background: Component {
        Rectangle {
            color: "transparent"
        }
    }
}
