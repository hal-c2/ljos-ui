// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' swipe view, with the same members, one page at a time. A
// swipe comes to rest on a page, and the view moves to the current one.
// Sources: Microsoft's public flip-view page (learn.microsoft.com/windows/
// apps/design/controls/flipview), Fluent 2's motion guidance (the normal
// duration for a page, the fast one for a fade) and this repository's
// Ljos.Controls SwipeView. With reduced motion it does not slide: it is on
// the page at once, and the page fades in, so the change still shows.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.SwipeView {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    contentItem: Component {
        ListView {
            id: pages
            model: host.contentModel
            interactive: host.interactive
            currentIndex: host.currentIndex
            focus: host.focus

            spacing: host.spacing
            orientation: host.orientation
            snapMode: ListView.SnapOneItem
            boundsBehavior: Flickable.StopAtBounds

            highlightRangeMode: ListView.StrictlyEnforceRange
            preferredHighlightBegin: 0
            preferredHighlightEnd: 0
            highlightMoveDuration: host.FluentLook.scheme.moveDuration(host.FluentLook.scheme.normalDuration)

            // A page reached without a swipe: what the slide shows is
            // shown by a fade instead.
            onCurrentIndexChanged: if (host.FluentLook.scheme.reducedMotion && !moving) arrive.restart()
            NumberAnimation {
                id: arrive
                target: pages
                property: "opacity"
                from: 0
                to: 1
                duration: host.FluentLook.scheme.fastDuration
                easing.type: Easing.BezierSpline
                easing.bezierCurve: host.FluentLook.scheme.decelerate
            }
        }
    }
}
