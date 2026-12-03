// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Toolbars" (developer.apple.com/design/human-interface-guidelines/toolbars), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// DECISION: iOS has no menu bar; this is a toolbar-like row of plain tint
// text buttons on the page's background, 44 points tall.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS
import QtQuick.Controls.iOS.impl

T.MenuBar {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    delegate: MenuBarItem {}

    contentItem: Component {
        Row {
            spacing: host.spacing
        }
    }

    background: Component {
        Item {
            implicitHeight: IOSStyle.minimumTarget
            Rectangle {
                width: parent.width
                height: parent.height
                color: IOSStyle.secondarySystemBackground
            }
            Rectangle {
                y: parent.height - height
                width: parent.width
                height: IOSStyle.separatorWidth
                color: IOSStyle.separator
            }
        }
    }
}
