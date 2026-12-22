// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Page controls", "Motion").
//
// Pages sit side by side and slide into view; with reduced motion the
// slide is shortened, never dropped.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.SwipeView {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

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
            highlightMoveDuration: Aqua.reducedMotion ? Aqua.moveDuration : 250
        }
    }
}
