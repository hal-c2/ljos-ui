// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the overlay scroller, the
// same API as Ljos.Controls' ScrollBar. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots),
// Apple's Human Interface Guidelines ("Scroll views") and
// QtQuick/Controls/macOS/impl/README.md.
//
// A thin knob over the content, 7 points, 11 while the pointer is on it or
// it is held; it shows while the view scrolls and fades `scrollerFadeDelay`
// after, over `scrollerFade`. A fade moves nothing, so reduced motion keeps
// it. Under the pointer the scroller's track shows too. With `policy:
// AlwaysOn` it is the legacy scroller: a 15-point track with a separator
// line on its inner edge, always there.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl
import Ljos.Design

T.ScrollBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // 2 + 11 + 2 = the legacy track's 15.
    padding: 2
    hoverEnabled: true
    visible: control.policy !== T.ScrollBar.AlwaysOff
    // A knob is never shorter than the bar is thick.
    minimumSize: orientation === Qt.Horizontal ? height / width : width / height

    contentItem: Component {
        Item {
            id: handle

            readonly property bool legacy: control.policy === T.ScrollBar.AlwaysOn
            readonly property bool vertical: control.orientation === Qt.Vertical
            readonly property bool shown: legacy
                                          || ((control.active || control.hovered || control.pressed)
                                              && control.size < 1.0)

            implicitWidth: Aqua.scrollerKnobHover
            implicitHeight: Aqua.scrollerKnobHover
            opacity: 0

            onShownChanged: {
                if (shown) {
                    fade.stop()
                    opacity = 1
                } else {
                    fade.restart()
                }
            }
            Component.onCompleted: if (shown) opacity = 1

            Rectangle {
                id: knob
                property real thickness: handle.legacy ? 9
                                       : control.interactive && (control.pressed || control.hovered)
                                         ? Aqua.scrollerKnobHover : Aqua.scrollerKnob
                Behavior on thickness {
                    NumberAnimation {
                        duration: Motion.reduced ? 0 : Motion.moveSmallFrequent
                        easing.type: Easing.OutCubic
                    }
                }

                width: handle.vertical ? thickness : parent.width
                height: handle.vertical ? parent.height : thickness
                // On the edge it scrolls along; the legacy knob is centred
                // in its track.
                x: handle.vertical ? (handle.legacy ? (parent.width - width) / 2
                                                    : parent.width - width) : 0
                y: handle.vertical ? 0 : (handle.legacy ? (parent.height - height) / 2
                                                        : parent.height - height)
                radius: Math.min(width, height) / 2
                color: MacOSTheme.scrollerKnob
            }

            SequentialAnimation {
                id: fade
                PauseAnimation { duration: Aqua.scrollerFadeDelay }
                NumberAnimation {
                    target: handle
                    property: "opacity"
                    to: 0
                    duration: Aqua.scrollerFade
                    easing.type: Easing.OutCubic
                }
            }
        }
    }

    // The track: always with the legacy scroller, else only while the
    // pointer is on an interactive bar.
    background: Component {
        Rectangle {
            readonly property bool vertical: control.orientation === Qt.Vertical
            color: MacOSTheme.scrollerTrack
            visible: control.policy === T.ScrollBar.AlwaysOn
                     || (control.interactive && (control.hovered || control.pressed)
                         && control.size < 1.0)

            Rectangle {
                objectName: "edge"
                x: 0
                y: 0
                width: parent.vertical ? 1 : parent.width
                height: parent.vertical ? parent.height : 1
                color: MacOSTheme.separator
            }
        }
    }
}
