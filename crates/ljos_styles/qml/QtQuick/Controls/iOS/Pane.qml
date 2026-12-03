// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Layout" (developer.apple.com/design/human-interface-guidelines/layout), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// DECISION: a pane is a plain area in systemGroupedBackground; the card is Frame's.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.Pane {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: IOSStyle.groupMargin

    background: Component {
        Rectangle {
            color: IOSStyle.systemGroupedBackground
        }
    }
}
