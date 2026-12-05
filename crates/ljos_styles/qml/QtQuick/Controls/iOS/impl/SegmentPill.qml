// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn
// after Apple's Human Interface Guidelines, "Segmented controls"
// (developer.apple.com/design/human-interface-guidelines/segmented-controls),
// and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// The raised pill of a segmented control's current segment. Give it the
// `target` item (the current button) and it springs to its place inside
// the track; it is not shown while there is no target.
//
// On a track of Liquid Glass (iOS 26's tab bar) it is a capsule of plain
// fill with no shadow. DECISION: not glass itself, since glass is never
// laid on glass (docs/research/liquid-glass.md §6).
import QtQuick
import QtQuick.Controls.iOS.impl

Item {
    id: pill

    // The item the pill covers, or null. Its x and y are read, so they
    // are tracked; `offsetX` and `offsetY` say where the track's
    // content starts in this item's parent.
    property Item target
    property real offsetX: 0
    property real offsetY: 0
    // The track under it is glass.
    property bool onGlass: false

    visible: target !== null
    x: (target ? target.x : 0) + offsetX + IOSStyle.segmentInset
    y: (target ? target.y : 0) + offsetY + IOSStyle.segmentInset
    width: target ? target.width - IOSStyle.segmentInset * 2 : 0
    height: target ? target.height - IOSStyle.segmentInset * 2 : 0

    // DECISION: the spring moves the position; with reduced motion the
    // pill jumps (the labels' fades remain).
    Behavior on x {
        enabled: !IOSStyle.reducedMotion && pill.visible
        SpringAnimation {
            spring: IOSStyle.spring
            damping: IOSStyle.damping
            mass: IOSStyle.mass
            epsilon: IOSStyle.epsilon
        }
    }
    Behavior on width {
        enabled: !IOSStyle.reducedMotion && pill.visible
        NumberAnimation { duration: IOSStyle.settle; easing.type: Easing.OutCubic }
    }

    SoftShadow {
        visible: !pill.onGlass
        width: parent.width
        height: parent.height
        radius: IOSStyle.segmentRadius - IOSStyle.segmentInset
        offset: 1
        spread: 2
    }
    Rectangle {
        width: parent.width
        height: parent.height
        radius: pill.onGlass ? height / 2 : IOSStyle.segmentRadius - IOSStyle.segmentInset
        color: pill.onGlass ? IOSStyle.tertiarySystemFill : IOSStyle.selectedSegment
        border.width: IOSStyle.dark || pill.onGlass ? 0 : 0.5
        border.color: IOSStyle.alpha("#000000", 0.04)
    }
}
