// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Menus" (developer.apple.com/design/human-interface-guidelines/menus), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// DECISION: iOS menus separate groups with a thick band, not a hairline.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.MenuSeparator {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0

    contentItem: Component {
        Rectangle {
            implicitWidth: IOSStyle.menuWidth
            implicitHeight: 8
            color: IOSStyle.alpha(IOSStyle.separator, 0.5)
        }
    }
}
