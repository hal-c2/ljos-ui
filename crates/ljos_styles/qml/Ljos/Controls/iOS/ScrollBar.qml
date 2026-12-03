// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md; CLEAN_ROOM.md): Ljos.Controls'
// ScrollBar drawn after Apple's Human Interface Guidelines, "Scroll views"
// (developer.apple.com/design/human-interface-guidelines/scroll-views): a
// thin thumb of the label colour at 35 %, 3 points across (6 while held or
// hovered), inset 3 points from the edge, that shows while the view is
// scrolled and fades after. The fade is a state of `active`, which the
// template times out itself, so no timer runs here. A fade moves nothing,
// so reduced motion keeps it.
import QtQuick
import QtQuick.Templates as T

T.ScrollBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 3
    hoverEnabled: true
    visible: control.policy !== T.ScrollBar.AlwaysOff
    // A handle is never shorter than the bar is thick.
    minimumSize: orientation === Qt.Horizontal ? height / width : width / height

    contentItem: Component {
        Rectangle {
            id: handle

            readonly property bool shown: control.policy === T.ScrollBar.AlwaysOn
                                          || control.pressed || control.hovered
                                          || (control.active && control.size < 1.0)
            readonly property real thick: control.pressed || control.hovered ? 6 : 3

            implicitWidth: control.horizontal ? 0 : thick
            implicitHeight: control.horizontal ? thick : 0
            radius: Math.min(width, height) / 2
            color: IOSTheme.alpha(IOSTheme.label, 0.35)
            opacity: shown ? 1 : 0

            Behavior on opacity {
                NumberAnimation { duration: IOSTheme.settle; easing.type: Easing.OutCubic }
            }
            Behavior on implicitWidth {
                enabled: !control.horizontal
                NumberAnimation { duration: IOSTheme.quick; easing.type: Easing.OutCubic }
            }
            Behavior on implicitHeight {
                enabled: control.horizontal
                NumberAnimation { duration: IOSTheme.quick; easing.type: Easing.OutCubic }
            }
        }
    }

    // iOS draws no track.
    background: null
}
