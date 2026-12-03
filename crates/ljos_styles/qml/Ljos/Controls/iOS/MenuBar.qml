// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' MenuBar after Apple's Human Interface Guidelines, "Menus". DECISION: iOS has no menu bar, so it is a row of plain tint text buttons on the grouped background with a hairline under it. It keeps the keyboard behaviour of Ljos.Controls' (`menubarKeys`).
import QtQuick
import QtQuick.Templates as T

T.MenuBar {
    id: control

    menubarKeys: true
    focusPolicy: Qt.StrongFocus

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: IOSTheme.spacingSmall
    leftPadding: IOSTheme.spacing
    rightPadding: IOSTheme.spacing
    spacing: IOSTheme.spacingSmall

    delegate: MenuBarItem {}

    contentItem: Component {
        Row {
            spacing: control.spacing
        }
    }

    background: Component {
        Rectangle {
            implicitHeight: IOSTheme.rowHeight
            color: IOSTheme.systemGroupedBackground

            Rectangle {
                objectName: "edge"
                width: parent.width
                height: 1
                y: parent.height - 1
                color: IOSTheme.separator
            }
        }
    }
}
