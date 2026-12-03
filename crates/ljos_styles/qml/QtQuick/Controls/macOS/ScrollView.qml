// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick Controls
// documentation of the macOS style (https://doc.qt.io/qt-6/qtquickcontrols-macos.html,
// its light and dark screenshots), the page of ScrollView on doc.qt.io, and Apple's
// Human Interface Guidelines ("Scroll views").
//
// A scroll view draws nothing of its own; its two scrollers are this
// style's overlay scrollers, laid over the content's trailing and bottom
// edges.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.ScrollView {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // Each bar shows while the other does: the pointer on one says the
    // view is being scrolled.
    ScrollBar.vertical: ScrollBar {
        id: down
        parent: control
        x: control.mirrored ? 0 : control.width - width
        y: control.topPadding
        height: control.availableHeight
        active: across.active
    }

    ScrollBar.horizontal: ScrollBar {
        id: across
        parent: control
        x: control.leftPadding
        y: control.height - height
        width: control.availableWidth
        active: down.active
    }
}
