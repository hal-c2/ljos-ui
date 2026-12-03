// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// "Typography" (developer.apple.com/design/human-interface-guidelines/typography):
// body text in the label colour.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.Label {
    id: host

    color: host.enabled ? host.palette.windowText : IOSStyle.tertiaryLabel
}
