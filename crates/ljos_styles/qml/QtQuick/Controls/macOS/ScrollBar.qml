// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick Controls
// documentation of the macOS style (https://doc.qt.io/qt-6/qtquickcontrols-macos.html,
// its light and dark screenshots), the page of ScrollBar on doc.qt.io, and Apple's
// Human Interface Guidelines ("Scroll views").
//
// The overlay scroller: a rounded knob 7 points thick, 11 while the
// pointer is on it or it is held, that shows while the view scrolls and
// fades out a second after (at once with reduced motion). A bar whose
// policy is AlwaysOn is the legacy scroller: a 15-point track with a
// separator line along its inner edge and the knob always shown.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.ScrollBar {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property bool legacy: control.policy === T.ScrollBar.AlwaysOn
    readonly property bool vertical: control.orientation === Qt.Vertical

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // 2 + 11 + 2: the room of the widest knob inside the 15-point track.
    padding: 2
    visible: control.policy !== T.ScrollBar.AlwaysOff
    // A knob is never shorter than the bar is thick.
    minimumSize: orientation === Qt.Horizontal ? height / width : width / height

    contentItem: Component {
        // The full thickness; the knob inside hugs the outer edge.
        Item {
            id: slot

            readonly property bool shown: control.legacy
                                          || ((control.active || control.hovered) && control.size < 1.0)
            readonly property bool wide: control.legacy || control.hovered || control.pressed

            implicitWidth: control.vertical ? Aqua.scrollerKnobHover : 0
            implicitHeight: control.vertical ? 0 : Aqua.scrollerKnobHover
            opacity: 0

            onShownChanged: {
                if (shown) {
                    fade.stop()
                    opacity = 1
                } else if (Aqua.reducedMotion) {
                    opacity = 0
                } else {
                    fade.restart()
                }
            }
            Component.onCompleted: if (shown) opacity = 1

            // Not interactive (touch): a thin indicator only.
            Rectangle {
                readonly property real thick: control.interactive
                    ? (slot.wide ? Aqua.scrollerKnobHover : Aqua.scrollerKnob) : 3
                x: control.vertical ? (control.mirrored ? 0 : slot.width - width) : 0
                y: control.vertical ? 0 : slot.height - height
                width: control.vertical ? thick : slot.width
                height: control.vertical ? slot.height : thick
                radius: Math.min(width, height) / 2
                color: control.look.scrollerKnob
            }

            SequentialAnimation {
                id: fade
                PauseAnimation { duration: Aqua.scrollerFadeDelay }
                NumberAnimation { target: slot; property: "opacity"; to: 0; duration: Aqua.scrollerFade }
            }
        }
    }

    background: Component {
        Rectangle {
            visible: control.legacy
            color: control.look.scrollerTrack

            // The separator line along the edge facing the content.
            Rectangle {
                x: control.vertical ? (control.mirrored ? parent.width - width : 0) : 0
                y: 0
                width: control.vertical ? 1 : parent.width
                height: control.vertical ? parent.height : 1
                color: control.look.separator
            }
        }
    }
}
