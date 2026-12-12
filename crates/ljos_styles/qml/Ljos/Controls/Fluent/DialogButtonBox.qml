// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' dialog button box, the buttons at the foot of a dialog in
// the Fluent buttons: the one that accepts the dialog is WinUI's accent
// button, so the way forward is the one that stands out; one that destroys
// is filled with the critical colour. Sources: Microsoft's public WinUI 3
// dialog page (learn.microsoft.com/windows/apps/design/controls/dialogs-and-
// flyouts/dialogs: a command area with 24 px at its sides, 8 px between
// the buttons).
//
// DECISION: the buttons stay at the end of the foot, as Ljos.Controls'
// do; WinUI's equal-width buttons would change what a dialog's size
// asks for.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.DialogButtonBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: control.FluentLook.scheme.spacing
    padding: control.FluentLook.scheme.spacingXXLarge
    topPadding: control.FluentLook.scheme.spacingXLarge + 2
    bottomPadding: control.FluentLook.scheme.spacingXLarge + 2
    alignment: Qt.AlignRight

    delegate: Button {
        primary: DialogButtonBox.buttonRole === DialogButtonBox.AcceptRole
                 || DialogButtonBox.buttonRole === DialogButtonBox.YesRole
        destructive: DialogButtonBox.buttonRole === DialogButtonBox.DestructiveRole
    }

    background: null
}
