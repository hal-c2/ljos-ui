// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// ("Lists and tables"): the chevron at the end of a row that opens more,
// in tertiaryLabel, or the one of a tree row that turns down when open.
// The turn is a spring; with reduced motion it only fades.
import QtQuick
import QtQuick.Controls.iOS.impl

Item {
    id: disclosure

    property bool expanded: false
    property color color: IOSStyle.tertiaryLabel

    implicitWidth: 20
    implicitHeight: IOSStyle.rowHeight

    Chevron {
        id: chevron
        anchors.centerIn: parent
        direction: "right"
        color: disclosure.color
        lineWidth: 2
        rotation: disclosure.expanded ? 90 : 0
        // Reduced motion: no turn is animated; the chevron fades as it changes.
        opacity: 1
        Behavior on rotation {
            enabled: !IOSStyle.reducedMotion
            SpringAnimation {
                spring: IOSStyle.spring
                damping: IOSStyle.damping
                mass: IOSStyle.mass
                epsilon: IOSStyle.epsilon
            }
        }
    }

    // DECISION: with reduced motion the turn snaps, but a crossfade through a
    // dip in opacity marks the change (never nothing at all).
    SequentialAnimation {
        id: fade
        NumberAnimation { target: chevron; property: "opacity"; to: 0.3; duration: IOSStyle.quick / 2; easing.type: Easing.OutCubic }
        NumberAnimation { target: chevron; property: "opacity"; to: 1; duration: IOSStyle.quick / 2; easing.type: Easing.OutCubic }
    }
    onExpandedChanged: if (IOSStyle.reducedMotion) fade.restart()
}
