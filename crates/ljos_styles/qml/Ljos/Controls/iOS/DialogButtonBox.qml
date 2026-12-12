// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' DialogButtonBox drawn after Apple's Human Interface Guidelines, "Alerts" (developer.apple.com/design/human-interface-guidelines/alerts).
//
// The buttons at the foot of a dialog, at its end, as an alert's: plain
// buttons in the tint, the one that accepts the dialog in semibold, one
// that destroys in red.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.iOS.impl

T.DialogButtonBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: control.IOSLook.scheme.spacingSmall
    padding: control.IOSLook.scheme.spacing
    alignment: Qt.AlignRight

    delegate: Button {
        subtle: true
        destructive: DialogButtonBox.buttonRole === DialogButtonBox.DestructiveRole
        font.weight: DialogButtonBox.buttonRole === DialogButtonBox.AcceptRole
                     || DialogButtonBox.buttonRole === DialogButtonBox.YesRole
                     ? Font.DemiBold : Font.Normal
    }

    background: null
}
