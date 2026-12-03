// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' Label drawn after Apple's Human Interface Guidelines, "Typography" and "Color" (developer.apple.com/design/human-interface-guidelines/typography).
//
// Text in the label colour at body size.
import QtQuick
import QtQuick.Templates as T

T.Label {
    color: IOSTheme.label
    linkColor: IOSTheme.link
    font.pixelSize: IOSTheme.fontSize
}
