// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// "Alerts" (developer.apple.com/design/human-interface-guidelines/alerts),
// and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// Buttons in a row, each a plain tint button as an alert's are; a
// hairline above the row. DECISION: the delegates are Buttons made
// flat, with the accept role (and a highlighted one) in semibold.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS
import QtQuick.Controls.iOS.impl

T.DialogButtonBox {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    spacing: 0
    padding: 0
    alignment: Qt.AlignRight

    delegate: Button {
        flat: true
        font.weight: DialogButtonBox.buttonRole === DialogButtonBox.AcceptRole
                     || highlighted ? Font.DemiBold : Font.Normal
    }

    background: Component {
        Item {
            implicitHeight: IOSStyle.minimumTarget
            Rectangle {
                width: parent.width
                height: IOSStyle.separatorWidth
                color: IOSStyle.separator
            }
        }
    }
}
