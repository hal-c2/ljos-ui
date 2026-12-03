// Ljós's dialect in Material 3 (docs/research/native-styles.md): a popup
// on the overlay surface. Sources: m3.material.io/components/menus/specs
// (surface container, extra-small shape, level 2 elevation) and
// styles/motion/easing-and-duration; the API is crates/ljos_controls/qml/
// Ljos/Controls/Popup.qml's. It fades in and closes at once, as there.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl

T.Popup {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: MaterialTheme.spacingSmall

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
            radius: MaterialTheme.shapeExtraSmall
            elevation: 3
        }
    }
}
