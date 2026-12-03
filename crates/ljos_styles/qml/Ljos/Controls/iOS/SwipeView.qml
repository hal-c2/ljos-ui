// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md; CLEAN_ROOM.md): Ljos.Controls'
// SwipeView drawn after Apple's Human Interface Guidelines, "Page controls"
// (developer.apple.com/design/human-interface-guidelines/page-controls):
// one page at a time. A swipe comes to rest on a page, and the view moves to
// the current one. With reduced motion it does not slide: it is on the page
// at once, and the page fades in, so the change still shows.
import QtQuick
import QtQuick.Templates as T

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
            highlightMoveDuration: IOSTheme.reducedMotion ? 0 : IOSTheme.settle

            // A page reached without a swipe: what the slide shows is
            // shown by a fade instead.
            onCurrentIndexChanged: if (IOSTheme.reducedMotion && !moving) arrive.restart()
            NumberAnimation {
                id: arrive
                target: pages
                property: "opacity"
                from: 0
                to: 1
                duration: IOSTheme.quick
                easing.type: Easing.OutCubic
            }
        }
    }
}
