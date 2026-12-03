// Ljos.Controls.macOS (docs/DIALECT.md §4.16): a view that scrolls what is
// put in it, with this style's overlay scrollers at its end and bottom
// edges and no ground of its own; the same API as Ljos.Controls'
// ScrollView. CLEAN_ROOM.md: written from Apple's Human Interface
// Guidelines ("Scroll views") and QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T

T.ScrollView {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)


    // Each bar shows while the other does: the pointer on one says the
    // view is being scrolled. Each reads the bar attached now, not the
    // style's, so a bar an app puts in place still brings the other.
    ScrollBar.vertical: ScrollBar {
        id: down
        parent: control
        x: control.mirrored ? 0 : control.width - width
        y: control.topPadding
        height: control.availableHeight
        active: control.T.ScrollBar.horizontal ? control.T.ScrollBar.horizontal.active : false
    }

    ScrollBar.horizontal: ScrollBar {
        id: across
        parent: control
        x: control.leftPadding
        y: control.height - height
        width: control.availableWidth
        active: control.T.ScrollBar.vertical ? control.T.ScrollBar.vertical.active : false
    }
}
