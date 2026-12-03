// Ljós's dialect in Material 3: the API of crates/ljos_controls/qml/Ljos/
// Controls/MenuBar.qml, drawn on surfaceContainer. M3 has no menu bar of
// its own (m3.material.io/components/menus is for the menu a bar opens);
// this is its desktop use, in M3's surface and state-layer vocabulary
// (styles/color/roles, foundations/interaction/states). It takes the
// keyboard as one stop of the tab chain and answers the keys of
// WAI-ARIA's menubar pattern (`menubarKeys`).
import QtQuick
import QtQuick.Templates as T

T.MenuBar {
    id: control

    menubarKeys: true
    // Tab reaches it, as a click does.
    focusPolicy: Qt.StrongFocus

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: MaterialTheme.spacingSmall
    leftPadding: MaterialTheme.spacing
    rightPadding: MaterialTheme.spacing
    spacing: MaterialTheme.spacingSmall

    delegate: MenuBarItem {}

    contentItem: Component {
        Row {
            spacing: control.spacing
        }
    }

    background: Component {
        Rectangle {
            implicitHeight: MaterialTheme.buttonHeight + 2 * MaterialTheme.spacingSmall
            color: MaterialTheme.surfaceContainer

            Rectangle {
                objectName: "edge"
                width: parent.width
                height: 1
                y: parent.height - 1
                color: MaterialTheme.outlineVariant
            }
        }
    }
}
