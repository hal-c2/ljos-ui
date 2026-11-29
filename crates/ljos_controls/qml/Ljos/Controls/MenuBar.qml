// Ljós's own style (docs/DIALECT.md §4.16): a bar of menus on the
// surface, an edge under it. It takes the keyboard as one stop of the
// tab chain and answers the keys of WAI-ARIA's menubar pattern
// (`menubarKeys`).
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

    padding: Theme.spacingSmall
    leftPadding: Theme.spacing
    rightPadding: Theme.spacing
    spacing: Theme.spacingSmall
    font.pixelSize: Theme.fontSize

    delegate: MenuBarItem {}

    contentItem: Component {
        Row {
            spacing: control.spacing
        }
    }

    background: Component {
        Rectangle {
            implicitHeight: Theme.controlHeight + Theme.spacing
            color: Theme.surface

            Rectangle {
                objectName: "edge"
                width: parent.width
                height: 1
                y: parent.height - 1
                color: Theme.border
            }
        }
    }
}
