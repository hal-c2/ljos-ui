// Ljós's dialect in Material 3 (docs/research/native-styles.md): M3's basic
// dialog. Sources: m3.material.io/components/dialogs/specs (surface
// container high, extra-large shape 28, 24 padding, headline small title,
// body medium on surface variant, width 280–560, level 3 elevation, scrim
// 32 %); the API is crates/ljos_controls/qml/Ljos/Controls/Dialog.qml's.
// It enters with a fade and a grow from 0.9 (a fade only under reduced
// motion: PopupEnter) and closes at once.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl

T.Dialog {
    id: control

    implicitWidth: Math.min(560, Math.max(280,
                            implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitHeaderWidth,
                            implicitFooterWidth))
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding
                             + (implicitHeaderHeight > 0 ? implicitHeaderHeight + spacing : 0)
                             + (implicitFooterHeight > 0 ? implicitFooterHeight + spacing : 0))

    padding: MaterialTheme.spacingExtraLarge
    // The title sits 24 from the top itself (the header); without one the
    // content does.
    topPadding: title.length > 0 ? 0 : MaterialTheme.spacingExtraLarge
    spacing: MaterialTheme.spacingLarge
    // The body is body medium on surface variant.
    font.pixelSize: MaterialTheme.bodyMedium

    enter: PopupEnter {}
    exit: null

    T.Overlay.modal: Rectangle {
        color: Qt.alpha(MaterialTheme.scrim, 0.32)
        // The scrim fades in with the surface; nothing moves, so reduced
        // motion keeps it.
        NumberAnimation on opacity { from: 0; to: 1; duration: M3.short4 }
    }
    // DECISION: M3 dims nothing behind a non-modal surface (Ljos.Controls
    // dims it a little); an empty item keeps the attached slot filled.
    T.Overlay.modeless: Item {}

    background: Component {
        PopupSurface {
            color: MaterialTheme.surfaceContainerHigh
            radius: MaterialTheme.shapeExtraLarge
            elevation: 6
        }
    }

    header: Component {
        Item {
            property alias text: label.text
            property alias font: label.font

            visible: control.title.length > 0
            implicitWidth: label.implicitWidth + MaterialTheme.spacingExtraLarge * 2
            implicitHeight: label.implicitHeight + MaterialTheme.spacingExtraLarge

            Text {
                id: label
                objectName: "title"
                x: MaterialTheme.spacingExtraLarge
                y: MaterialTheme.spacingExtraLarge
                width: parent.width - MaterialTheme.spacingExtraLarge * 2
                text: control.title
                font.pixelSize: MaterialTheme.headlineSmall
                font.weight: MaterialTheme.weightRegular
                lineHeight: 32
                lineHeightMode: Text.FixedHeight
                color: MaterialTheme.onSurface
                elide: Text.ElideRight
                horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }
    }

    // DECISION: the actions sit 24 from the sides and bottom, as M3's
    // actions row does; the DialogButtonBox of this style draws the buttons.
    footer: Component {
        DialogButtonBox {
            visible: count > 0
            leftPadding: MaterialTheme.spacingExtraLarge
            rightPadding: MaterialTheme.spacingExtraLarge
            bottomPadding: MaterialTheme.spacingExtraLarge
        }
    }
}
