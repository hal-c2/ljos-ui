// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-swipeview.html and
// https://doc.qt.io/qt-6/qtquickcontrols-material.html.
// Plain, as Basic's: a ListView that comes to rest on one page.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Templates as T
import Ljos.Design

T.SwipeView {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // One page at a time: a swipe comes to rest on a page, and the view
    // goes to the current one.
    contentItem: Component {
        ListView {
            model: control.contentModel
            interactive: control.interactive
            currentIndex: control.currentIndex
            focus: control.focus

            spacing: control.spacing
            orientation: control.orientation
            snapMode: ListView.SnapOneItem
            boundsBehavior: Flickable.StopAtBounds

            highlightRangeMode: ListView.StrictlyEnforceRange
            preferredHighlightBegin: 0
            preferredHighlightEnd: 0
            highlightMoveDuration: Motion.reduced ? 0 : 250
        }
    }
}
