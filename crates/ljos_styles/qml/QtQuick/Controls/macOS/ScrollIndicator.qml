// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick Controls
// documentation of the macOS style (https://doc.qt.io/qt-6/qtquickcontrols-macos.html,
// its light and dark screenshots), the page of ScrollIndicator on doc.qt.io, and Apple's
// Human Interface Guidelines ("Scroll views").
//
// The knob of a scroller and nothing else: a thin rounded bar that shows
// while the content moves and fades a second after. It is never touched.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.ScrollIndicator {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property bool vertical: control.orientation === Qt.Vertical

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 2

    contentItem: Component {
        Rectangle {
            id: knob

            readonly property bool shown: control.active && control.size < 1.0

            // DECISION: 5 points thick, a little under the scroller's knob.
            implicitWidth: 5
            implicitHeight: 5
            radius: Math.min(width, height) / 2
            color: control.look.scrollerKnob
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

            SequentialAnimation {
                id: fade
                PauseAnimation { duration: Aqua.scrollerFadeDelay }
                NumberAnimation { target: knob; property: "opacity"; to: 0; duration: Aqua.scrollerFade }
            }
        }
    }
}
