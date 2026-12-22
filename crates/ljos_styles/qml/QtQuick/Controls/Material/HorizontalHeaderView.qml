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
    // A view of no size makes no section, and so would never have one.
    implicitHeight: Math.max(1, contentHeight)

    delegate: HorizontalHeaderViewDelegate {}
}
