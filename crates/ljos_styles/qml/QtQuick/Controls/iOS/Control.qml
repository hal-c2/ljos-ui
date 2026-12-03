// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// "Layout" (developer.apple.com/design/human-interface-guidelines/layout):
// a bare control with the padding the style's controls use.
import QtQuick
import QtQuick.Templates as T

T.Control {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // DECISION: 8 points, IOSStyle.spacing, the unit of the style.
    padding: 8
}
