// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// "Toolbars" (developer.apple.com/design/human-interface-guidelines/toolbars),
// and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A hairline in the separator colour.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.ToolSeparator {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    horizontalPadding: vertical ? 8 : 2
    verticalPadding: vertical ? 2 : 8

    contentItem: Component {
        Rectangle {
            implicitWidth: host.vertical ? IOSStyle.separatorWidth : 30
            implicitHeight: host.vertical ? 24 : IOSStyle.separatorWidth
            color: IOSStyle.separator
        }
    }
}
