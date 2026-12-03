// Ljós's dialect in Material 3 (Ljos.Controls.Material). Sources: the API of
// crates/ljos_controls/qml/Ljos/Controls/SwipeView.qml; m3.material.io motion
// (styles/motion/easing-and-duration): pages move on the standard curve.
// With reduced motion it does not slide: it is on the page at once and the
// page fades in.
import QtQuick
import QtQuick.Templates as T
import Ljos.Design

T.SwipeView {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)


    contentItem: Component {
        ListView {
            id: pages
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
            highlightMoveDuration: Motion.reduced ? 0 : Motion.movePanel

            onCurrentIndexChanged: if (Motion.reduced && !moving) arrive.restart()
            NumberAnimation {
                id: arrive
                target: pages
                property: "opacity"
                from: 0
                to: 1
                duration: Motion.enterSmall
                easing.type: Easing.OutCubic
            }
        }
    }
}
