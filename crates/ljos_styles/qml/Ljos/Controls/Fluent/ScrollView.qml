// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' scroll view, with the same members, scrolling what is put
// in it with the Fluent scroll bars (ScrollBar.qml) at its end and bottom
// edges. Sources: Microsoft's public scroll-view page (learn.microsoft.com/
// windows/apps/design/controls/scroll-controls) and this repository's
// Ljos.Controls ScrollView. It has no ground of its own: it takes the one
// it lies on.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent

T.ScrollView {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // Each bar shows while the other does: the pointer on one says the
    // view is being scrolled. Each reads the bar attached now, not the
    // style's, so a bar an app puts in place still brings the other.
    ScrollBar.vertical: ScrollBar {
        id: down
        parent: host
        x: host.mirrored ? 0 : host.width - width
        y: host.topPadding
        height: host.availableHeight
        active: host.T.ScrollBar.horizontal ? host.T.ScrollBar.horizontal.active : false
    }

    ScrollBar.horizontal: ScrollBar {
        id: across
        parent: host
        x: host.leftPadding
        y: host.height - height
        width: host.availableWidth
        active: host.T.ScrollBar.vertical ? host.T.ScrollBar.vertical.active : false
    }
}
