// Ljós's dialect in Material 3 (Ljos.Controls.Material). Sources: the API of
// crates/ljos_controls/qml/Ljos/Controls/Page.qml; m3.material.io colour
// roles: the ground is `surface`. Header and footer are the template's.
import QtQuick
import QtQuick.Templates as T

T.Page {
    id: control

    font.pixelSize: MaterialTheme.bodyMedium

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitHeaderWidth,
                            implicitFooterWidth)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding
                             + (implicitHeaderHeight > 0 ? implicitHeaderHeight + spacing : 0)
                             + (implicitFooterHeight > 0 ? implicitFooterHeight + spacing : 0))


    background: Component {
        Rectangle {
            color: MaterialTheme.surface
        }
    }
}
