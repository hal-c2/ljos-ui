// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' Control drawn after Apple's Human Interface Guidelines, "Typography" (developer.apple.com/design/human-interface-guidelines/typography).
//
// A control of an app's own, sized by what it holds and taking the iOS
// body type.
import QtQuick
import QtQuick.Templates as T

T.Control {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    font.pixelSize: IOSTheme.fontSize
}
