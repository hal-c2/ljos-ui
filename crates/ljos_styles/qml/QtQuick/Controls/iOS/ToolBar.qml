// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// "Toolbars" (developer.apple.com/design/human-interface-guidelines/toolbars),
// and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A bar in secondarySystemBackground with a hairline at the edge that
// meets the content (the bottom of a header, the top of a footer).
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.ToolBar {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    background: Component {
        Rectangle {
            implicitHeight: IOSStyle.minimumTarget
            color: IOSStyle.secondarySystemBackground

            Rectangle {
                width: parent.width
                height: IOSStyle.separatorWidth
                y: host.position === T.ToolBar.Footer ? 0 : parent.height - height
                color: IOSStyle.separator
            }
        }
    }
}
