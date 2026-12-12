// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' dialog, drawn as WinUI 3's content dialog. Sources:
// Microsoft's public WinUI 3 dialog page (learn.microsoft.com/windows/apps/
// design/controls/dialogs-and-flyouts/dialogs), Fluent 2's elevation and
// colour tokens (fluent2.design/elevation): the 8 px overlay radius on the
// base layer's solid colour, the deepest shadow, 24 px of padding, the title
// in the subtitle type (20, semibold), a command area on the secondary solid
// colour behind the buttons, and smoke over the app behind a modal one.
// It comes in as a flyout does and goes at once, as Ljos.Controls' popups.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.Dialog {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitHeaderWidth,
                            implicitFooterWidth)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding
                             + (implicitHeaderHeight > 0 ? implicitHeaderHeight + spacing : 0)
                             + (implicitFooterHeight > 0 ? implicitFooterHeight + spacing : 0))

    font: control.FluentLook.scheme.bodyFont
    padding: control.FluentLook.scheme.spacingXXLarge
    // The title's own room above it is in the header; a little more
    // between the title and what is under it.
    topPadding: control.FluentLook.scheme.spacingLarge

    enter: FlyoutEnter {}
    exit: null

    T.Overlay.modal: Smoke {}
    T.Overlay.modeless: Smoke { modal: false }

    background: Component {
        PopupBackground {
            theme: control.FluentLook.scheme.tokens
            depth: 64
            color: control.FluentLook.scheme.solidBase
        }
    }

    header: Component {
        Item {
            property alias text: label.text
            property alias font: label.font

            visible: control.title.length > 0
            implicitWidth: label.implicitWidth + control.FluentLook.scheme.spacingXXLarge * 2
            implicitHeight: label.implicitHeight + control.FluentLook.scheme.spacingXXLarge

            Text {
                id: label
                objectName: "title"
                x: control.FluentLook.scheme.spacingXXLarge
                y: control.FluentLook.scheme.spacingXXLarge
                width: parent.width - control.FluentLook.scheme.spacingXXLarge * 2
                text: control.title
                font: control.FluentLook.scheme.subtitleFont
                color: control.FluentLook.scheme.textPrimary
                elide: Text.ElideRight
                horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }
    }

    footer: Component {
        DialogButtonBox {
            visible: count > 0

            // The command area: a second solid colour behind the buttons,
            // rounded at the dialog's bottom corners only, inside its edge.
            background: Component {
                Item {
                    Rectangle {
                        x: 1
                        y: 0
                        width: parent.width - 2
                        height: parent.height - 1
                        radius: control.FluentLook.scheme.overlayCornerRadius - 1
                        color: control.FluentLook.scheme.solidSecondary
                    }
                    // Squares the top edge off.
                    Rectangle {
                        x: 1
                        y: 0
                        width: parent.width - 2
                        height: control.FluentLook.scheme.overlayCornerRadius
                        color: control.FluentLook.scheme.solidSecondary
                    }
                    Rectangle {
                        x: 1
                        y: 0
                        width: parent.width - 2
                        height: 1
                        color: control.FluentLook.scheme.dividerStroke
                    }
                }
            }
        }
    }
}
