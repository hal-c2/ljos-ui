// Ljós's dialect in Material 3 (docs/research/native-styles.md): a popover,
// drawn as M3's rich tooltip / menu surface. Sources:
// m3.material.io/components/tooltips/specs (rich: surface container, medium
// shape 12, level 2 elevation, 16 padding); the API and placing are
// crates/ljos_controls/qml/Ljos/Controls/Popover.qml's and impl/
// PopoverBase.qml's (reused, not copied). It fades in, closes at once.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl
import Ljos.Controls.impl as LI

LI.PopoverBase {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    gap: MaterialTheme.spacingSmall
    margins: MaterialTheme.spacing
    // DECISION: M3's rich tooltip pads 16, so the popover does (Ljos.Controls: 4).
    padding: MaterialTheme.spacingLarge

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
            color: MaterialTheme.surfaceContainer
            radius: MaterialTheme.shapeMedium
            elevation: 3
        }
    }
}
