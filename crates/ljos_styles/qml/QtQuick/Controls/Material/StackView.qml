// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-stackview.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// shared axis transition (https://m3.material.io/styles/motion/transitions/transition-patterns).
//
// A page that is pushed slides 30 px in along x as it fades in (300 ms,
// emphasized decelerate) while the one under it slides 30 px out and fades
// (200 ms, emphasized accelerate); popping goes the other way, a replace
// is a push. Under reduced motion nothing slides: the pages only fade.
// Each exit ends with the page's opacity and place put back, so a page
// shown again without a transition (Immediate) is not left clear.
import QtQuick
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Design

T.StackView {
    id: control

    readonly property real __dir: control.mirrored ? -1 : 1
    readonly property real __shift: Motion.reduced ? 0 : 30

    pushEnter: Transition {
        ParallelAnimation {
            NumberAnimation {
                property: "x"; from: control.__dir * control.__shift; to: 0
                duration: M3.medium2
                easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedDecelerate
            }
            NumberAnimation {
                property: "opacity"; from: 0; to: 1; duration: M3.medium2
                easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedDecelerate
            }
        }
    }
    pushExit: Transition {
        SequentialAnimation {
            ParallelAnimation {
                NumberAnimation {
                    property: "x"; from: 0; to: -control.__dir * control.__shift
                    duration: M3.short4
                    easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedAccelerate
                }
                NumberAnimation {
                    property: "opacity"; from: 1; to: 0; duration: M3.short4
                    easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedAccelerate
                }
            }
            PropertyAction { property: "x"; value: 0 }
            PropertyAction { property: "opacity"; value: 1 }
        }
    }
    popEnter: Transition {
        ParallelAnimation {
            NumberAnimation {
                property: "x"; from: -control.__dir * control.__shift; to: 0
                duration: M3.medium2
                easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedDecelerate
            }
            NumberAnimation {
                property: "opacity"; from: 0; to: 1; duration: M3.medium2
                easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedDecelerate
            }
        }
    }
    popExit: Transition {
        SequentialAnimation {
            ParallelAnimation {
                NumberAnimation {
                    property: "x"; from: 0; to: control.__dir * control.__shift
                    duration: M3.short4
                    easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedAccelerate
                }
                NumberAnimation {
                    property: "opacity"; from: 1; to: 0; duration: M3.short4
                    easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedAccelerate
                }
            }
            PropertyAction { property: "x"; value: 0 }
            PropertyAction { property: "opacity"; value: 1 }
        }
    }
    replaceEnter: Transition {
        ParallelAnimation {
            NumberAnimation {
                property: "x"; from: control.__dir * control.__shift; to: 0
                duration: M3.medium2
                easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedDecelerate
            }
            NumberAnimation {
                property: "opacity"; from: 0; to: 1; duration: M3.medium2
                easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedDecelerate
            }
        }
    }
    replaceExit: Transition {
        SequentialAnimation {
            ParallelAnimation {
                NumberAnimation {
                    property: "x"; from: 0; to: -control.__dir * control.__shift
                    duration: M3.short4
                    easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedAccelerate
                }
                NumberAnimation {
                    property: "opacity"; from: 1; to: 0; duration: M3.short4
                    easing.type: Easing.BezierSpline; easing.bezierCurve: M3.emphasizedAccelerate
                }
            }
            PropertyAction { property: "x"; value: 0 }
            PropertyAction { property: "opacity"; value: 1 }
        }
    }
}
