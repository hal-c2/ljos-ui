// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-verticalheaderview.html: as
// tall as the view it heads, as wide as its sections, its cells Material's
// header cells.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Templates as T

T.VerticalHeaderView {
    id: control

    implicitWidth: contentWidth
    implicitHeight: syncView ? syncView.height : 0

    delegate: VerticalHeaderViewDelegate {}
}
