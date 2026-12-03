// Ljós's dialect in Material 3 (docs/research/native-styles.md): a menu's
// divider. Sources: m3.material.io/components/divider/specs (1 px,
// outline variant) and components/menus/specs (8 above and below); the API
// is crates/ljos_controls/qml/Ljos/Controls/MenuSeparator.qml's.
import QtQuick
import QtQuick.Templates as T

T.MenuSeparator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    topPadding: MaterialTheme.spacing
    bottomPadding: MaterialTheme.spacing

    contentItem: Component {
        Rectangle {
            implicitWidth: 112
            implicitHeight: 1
            color: MaterialTheme.outlineVariant
        }
    }
}
