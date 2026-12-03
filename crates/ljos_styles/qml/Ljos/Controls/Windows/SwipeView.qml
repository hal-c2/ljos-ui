// Ljos.Controls.Windows (docs/research/native-styles.md): SwipeView with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look, which for a view of pages is Ljos.Controls' structure unchanged: one page at a time. A swipe comes to rest on a page, and the view moves to the current one. With reduced motion it does not slide: it is on the page at once, and the page fades in, so the change still shows. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout.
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
            highlightMoveDuration: WindowsTheme.reducedMotion ? 0 : Motion.movePanel

            // A page reached without a swipe: what the slide shows is
            // shown by a fade instead.
            onCurrentIndexChanged: if (WindowsTheme.reducedMotion && !moving) arrive.restart()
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
