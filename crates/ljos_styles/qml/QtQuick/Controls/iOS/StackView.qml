// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Navigation bars" (developer.apple.com/design/human-interface-guidelines/navigation-bars), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html. Shape from our own Basic style.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

// UINavigationController's push and pop. The page that arrives slides in
// from the edge; the one it covers moves a third of the width and dims.
// With Reduce Motion the pages only cross-fade.
T.StackView {
    id: host

    readonly property real side: host.mirrored ? -1 : 1
    readonly property real behind: IOSStyle.reducedMotion ? 0 : -host.width / 3 * side
    readonly property real dimmed: IOSStyle.reducedMotion ? 0 : 0.7

    pushEnter: Transition {
        ParallelAnimation {
            NumberAnimation { property: "x"; from: IOSStyle.reducedMotion ? 0 : host.side * host.width; to: 0; duration: IOSStyle.sheet; easing.type: Easing.OutCubic }
            NumberAnimation { property: "opacity"; from: IOSStyle.reducedMotion ? 0 : 1; to: 1; duration: IOSStyle.sheet; easing.type: Easing.OutCubic }
        }
    }
    pushExit: Transition {
        ParallelAnimation {
            NumberAnimation { property: "x"; from: 0; to: host.behind; duration: IOSStyle.sheet; easing.type: Easing.OutCubic }
            NumberAnimation { property: "opacity"; from: 1; to: host.dimmed; duration: IOSStyle.sheet; easing.type: Easing.OutCubic }
        }
    }
    popEnter: Transition {
        ParallelAnimation {
            NumberAnimation { property: "x"; from: host.behind; to: 0; duration: IOSStyle.sheet; easing.type: Easing.OutCubic }
            NumberAnimation { property: "opacity"; from: host.dimmed; to: 1; duration: IOSStyle.sheet; easing.type: Easing.OutCubic }
        }
    }
    popExit: Transition {
        ParallelAnimation {
            NumberAnimation { property: "x"; from: 0; to: IOSStyle.reducedMotion ? 0 : host.side * host.width; duration: IOSStyle.sheet; easing.type: Easing.OutCubic }
            NumberAnimation { property: "opacity"; from: 1; to: IOSStyle.reducedMotion ? 0 : 1; duration: IOSStyle.sheet; easing.type: Easing.OutCubic }
        }
    }
    replaceEnter: pushEnter
    replaceExit: pushExit
}
