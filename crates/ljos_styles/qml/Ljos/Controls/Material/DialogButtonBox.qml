// Ljós's dialect in Material 3: the API of crates/ljos_controls/qml/Ljos/
// Controls/DialogButtonBox.qml, drawn as M3's dialog actions. Sources:
// m3.material.io/components/dialogs/specs (actions are text buttons at the
// end, 8 apart, 24 from the dialog's sides and foot).
//
// DECISION: every button is a text button (Button's `subtle`), the accept
// role too, as M3 dialogs have it; a destructive role keeps Button's
// filled error so that it still says it destroys.
import QtQuick
import QtQuick.Templates as T

T.DialogButtonBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: MaterialTheme.spacing
    padding: MaterialTheme.spacingExtraLarge
    // The dialog's own padding keeps the gap above the actions.
    topPadding: 0
    alignment: Qt.AlignRight

    delegate: Button {
        subtle: DialogButtonBox.buttonRole !== DialogButtonBox.DestructiveRole
        destructive: DialogButtonBox.buttonRole === DialogButtonBox.DestructiveRole
    }

    background: null
}
