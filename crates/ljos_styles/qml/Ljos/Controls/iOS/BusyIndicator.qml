// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md; CLEAN_ROOM.md): Ljos.Controls'
// BusyIndicator drawn after Apple's Human Interface Guidelines, "Progress
// indicators" (developer.apple.com/design/human-interface-guidelines/progress-indicators):
// the ring of spokes of an activity indicator, 20 points (37 when large),
// in systemGray, turning while `running`; with reduced motion it pulses
// instead. It fades in and out as it starts and stops, and runs no
// animation while it is not shown.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.BusyIndicator {
    id: control

    // DECISION: a "large" indicator is asked for by a size, as an app has
    // no other way to ask: one over 30 points across draws at 37.
    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: IOSTheme.spacingSmall

    contentItem: Component {
        Item {
            id: ring

            readonly property bool large: control.width > 30 + control.leftPadding + control.rightPadding
                                          && control.height > 30 + control.topPadding + control.bottomPadding
            implicitWidth: large ? 37 : IOSTheme.iconSize
            implicitHeight: large ? 37 : IOSTheme.iconSize
            opacity: control.running ? 1 : 0
            visible: opacity > 0

            Behavior on opacity {
                NumberAnimation { duration: IOSTheme.quick; easing.type: Easing.OutCubic }
            }

            ActivitySpokes {
                objectName: "glyph"
                anchors.centerIn: parent
                width: Math.min(ring.width, ring.height)
                height: width
                color: IOSTheme.systemGray
                running: ring.visible && control.visible
            }
        }
    }
}
