// Ljos.Controls.Windows (docs/research/native-styles.md): ScrollView with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a view that scrolls what is put in it, with this style's 17px classic bars at its end and bottom edges. It has no ground of its own: it takes the one it lies on. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-scroll-bars.
import QtQuick
import QtQuick.Templates as T

T.ScrollView {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)


    // Each bar reads the other's `active`, as Ljos.Controls' do, so a bar an
    // app puts in place still brings the other. The vertical bar stops
    // short of the horizontal one, which leaves the square corner classic
    // scroll bars have (ctrl-scroll-bars).
    ScrollBar.vertical: ScrollBar {
        id: down
        parent: control
        x: control.mirrored ? 0 : control.width - width
        y: control.topPadding
        height: control.availableHeight - (across.visible ? across.height : 0)
        active: control.T.ScrollBar.horizontal ? control.T.ScrollBar.horizontal.active : false
    }

    ScrollBar.horizontal: ScrollBar {
        id: across
        parent: control
        x: control.leftPadding
        y: control.height - height
        width: control.availableWidth - (down.visible ? down.width : 0)
        active: control.T.ScrollBar.vertical ? control.T.ScrollBar.vertical.active : false
    }
}
