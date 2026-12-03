// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Motion", "Accessibility": reduce
// motion).
//
// A page slides in over the one it covers, in the time a popup takes to
// fade in. With reduced motion nothing slides: the pages cross-fade.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.StackView {
    id: control

    readonly property real shift: (control.mirrored ? -1 : 1) * control.width

    pushEnter: Transition {
        ParallelAnimation {
            NumberAnimation {
                property: "x"
                from: Aqua.reducedMotion ? 0 : control.shift
                to: 0
                duration: Aqua.enterDuration
                easing.type: Easing.OutCubic
            }
            NumberAnimation {
                property: "opacity"
                from: Aqua.reducedMotion ? 0 : 1
                to: 1
                duration: Aqua.enterDuration
            }
        }
    }
    pushExit: Transition {
        ParallelAnimation {
            NumberAnimation {
                property: "x"
                from: 0
                to: Aqua.reducedMotion ? 0 : -control.shift
                duration: Aqua.enterDuration
                easing.type: Easing.OutCubic
            }
            NumberAnimation {
                property: "opacity"
                from: 1
                to: Aqua.reducedMotion ? 0 : 1
                duration: Aqua.enterDuration
            }
        }
    }
    popEnter: Transition {
        ParallelAnimation {
            NumberAnimation {
                property: "x"
                from: Aqua.reducedMotion ? 0 : -control.shift
                to: 0
                duration: Aqua.enterDuration
                easing.type: Easing.OutCubic
            }
            NumberAnimation {
                property: "opacity"
                from: Aqua.reducedMotion ? 0 : 1
                to: 1
                duration: Aqua.enterDuration
            }
        }
    }
    popExit: Transition {
        ParallelAnimation {
            NumberAnimation {
                property: "x"
                from: 0
                to: Aqua.reducedMotion ? 0 : control.shift
                duration: Aqua.enterDuration
                easing.type: Easing.OutCubic
            }
            NumberAnimation {
                property: "opacity"
                from: 1
                to: Aqua.reducedMotion ? 0 : 1
                duration: Aqua.enterDuration
            }
        }
    }
    replaceEnter: Transition {
        ParallelAnimation {
            NumberAnimation {
                property: "x"
                from: Aqua.reducedMotion ? 0 : control.shift
                to: 0
                duration: Aqua.enterDuration
                easing.type: Easing.OutCubic
            }
            NumberAnimation {
                property: "opacity"
                from: Aqua.reducedMotion ? 0 : 1
                to: 1
                duration: Aqua.enterDuration
            }
        }
    }
    replaceExit: Transition {
        ParallelAnimation {
            NumberAnimation {
                property: "x"
                from: 0
                to: Aqua.reducedMotion ? 0 : -control.shift
                duration: Aqua.enterDuration
                easing.type: Easing.OutCubic
            }
            NumberAnimation {
                property: "opacity"
                from: 1
                to: Aqua.reducedMotion ? 0 : 1
                duration: Aqua.enterDuration
            }
        }
    }
}
