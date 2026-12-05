// The iOS style of Ljós (CLEAN_ROOM.md), a drawing of our own written from
// Apple's public Human Interface Guidelines ("Toggles"):
// UISwitch's shape, a 51 by 31 capsule whose white thumb springs to the
// end, the track filling in green as it does. With Reduce Motion the
// thumb moves without a spring and the fill only fades.
//
// With Liquid Glass on (iOS 26; docs/research/liquid-glass.md §4, §5) the
// thumb held or dragged turns to glass over the track, and is white again
// when let go.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.LiquidGlass

Item {
    id: indicator

    property T.AbstractButton control
    // What the track is filled with when on.
    property color onColor: IOSStyle.switchOn
    property color offColor: IOSStyle.systemFill
    // Liquid Glass, IOSStyle's unless the control passes its theme's.
    property bool glass: IOSStyle.glass
    property int glassLook: IOSStyle.glassLook
    readonly property bool held: control ? control.pressed : false
    readonly property bool glassy: glass && held

    implicitWidth: IOSStyle.switchWidth
    implicitHeight: IOSStyle.switchHeight
    opacity: control && !control.enabled ? 0.5 : 1

    Rectangle {
        id: track
        width: parent.width
        height: parent.height
        radius: height / 2
        color: indicator.offColor

        // The on colour grows over the off one, so it fades in rather
        // than jumping.
        Rectangle {
            width: parent.width
            height: parent.height
            radius: parent.radius
            color: indicator.onColor
            opacity: indicator.control ? indicator.control.visualPosition : 0
            Behavior on opacity {
                NumberAnimation { duration: IOSStyle.settle; easing.type: Easing.OutCubic }
            }
        }
    }

    Item {
        id: knob
        objectName: "thumb"
        readonly property real inset: (indicator.height - IOSStyle.switchThumb) / 2
        // Held down, the thumb stretches toward the middle (HIG pictures
        // a pressed switch so), unless motion is reduced.
        readonly property real stretch: indicator.control && indicator.control.pressed
                                        && !IOSStyle.reducedMotion ? 7 : 0
        x: inset + (indicator.control ? indicator.control.visualPosition : 0)
           * (indicator.width - width - inset * 2)
        y: inset
        width: IOSStyle.switchThumb + stretch
        height: IOSStyle.switchThumb

        Behavior on x {
            enabled: !IOSStyle.reducedMotion
            SpringAnimation {
                spring: IOSStyle.spring
                damping: IOSStyle.damping
                mass: IOSStyle.mass
                epsilon: IOSStyle.epsilon
            }
        }
        Behavior on width {
            enabled: !IOSStyle.reducedMotion
            NumberAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic }
        }

        SoftShadow {
            visible: !indicator.glassy
            width: parent.width
            height: parent.height
            radius: height / 2
        }
        Rectangle {
            width: parent.width
            height: parent.height
            radius: height / 2
            visible: !indicator.glassy
            color: IOSStyle.thumb
            border.width: IOSStyle.dark ? 0 : 0.5
            border.color: IOSStyle.alpha("#000000", 0.04)
        }
        Glass {
            id: thumbGlass
            width: parent.width
            height: parent.height
            // Kept while it materializes out after a release.
            visible: indicator.glass && (indicator.held || thumbGlass.presence > 0)
            shown: indicator.held
            size: LiquidGlass.small
            schemeDark: IOSStyle.dark
            highContrast: IOSStyle.highContrast
            borders: IOSStyle.glassBorders
            reducedMotion: IOSStyle.reducedMotion
            glassLook: indicator.glassLook
            interactive: true
            pressed: indicator.held
            radius: height / 2
        }
    }

    FocusRing {
        objectName: "focusRing"
        cornerRadius: indicator.height / 2
        shown: indicator.control ? indicator.control.visualFocus : false
    }
}
