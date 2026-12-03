// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Lists and tables" (developer.apple.com/design/human-interface-guidelines/lists-and-tables), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// The inset-grouped card: secondarySystemGroupedBackground, radius 10, no border.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.Frame {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: IOSStyle.groupMargin

    background: Component {
        Rectangle {
            radius: IOSStyle.groupRadius
            color: IOSStyle.secondarySystemGroupedBackground
        }
    }
}
