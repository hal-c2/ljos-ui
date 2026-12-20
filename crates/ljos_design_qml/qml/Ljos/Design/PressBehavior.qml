// Written by ljos_design (crates/ljos_design/src/module.rs); `ljos design export` writes it again.
import QtQuick

// A control giving under a press: `PressBehavior on scale {}` with
// `scale: pressed ? Motion.pressScale : 1`. With reduced motion
// `Motion.pressScale` is 1: nothing gives, and nothing jumps. A scale
// of the control's own is movement, and is at its end at once.
Behavior {
    id: root
    property int duration: 100
    readonly property bool reduced: Application.styleHints.accessibility !== undefined && Application.styleHints.accessibility.motionPreference === 1
    enabled: !reduced

    NumberAnimation { duration: root.duration; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.23, 1, 0.32, 1, 1, 1] }
}
