// How a Material 3 popup comes in (m3.material.io/styles/motion/
// easing-and-duration/applying-easing-and-duration: an entering element
// uses emphasized decelerate, medium durations): a fade with a slight
// grow from 0.9. Under reduced motion it only fades (Ljos.Design Motion).
// Ljós's own drawing. There is no exit transition: as in Ljos.Controls, a
// popup goes at once, since a fade out could swallow the next open.
import QtQuick
import Ljos.Design
import QtQuick.Controls.Material.impl

Transition {
    NumberAnimation {
        property: "opacity"; from: 0; to: 1; duration: M3.short4
        easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedDecelerate
    }
    NumberAnimation {
        property: "scale"; from: Motion.reduced ? 1 : 0.9; to: 1
        duration: Motion.reduced ? 0 : M3.medium2
        easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedDecelerate
    }
}
