// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-horizontalheaderview.html: as
// long as the view it heads, as deep as its sections, its cells Material's
// header cells.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Templates as T

T.HorizontalHeaderView {
    id: control

    implicitWidth: syncView ? syncView.width : 0
    implicitHeight: contentHeight

    delegate: HorizontalHeaderViewDelegate {}
}
