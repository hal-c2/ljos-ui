// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Layout" (developer.apple.com/design/human-interface-guidelines/layout), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A page on systemGroupedBackground; its header and footer are the
// toolbars' own.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.Page {
    id: host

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
            color: IOSStyle.systemGroupedBackground
        }
    }
}
