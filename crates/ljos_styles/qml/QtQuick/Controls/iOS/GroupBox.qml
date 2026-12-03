// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Lists and tables" (developer.apple.com/design/human-interface-guidelines/lists-and-tables), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A Frame card with an UPPERCASE footnote title in secondaryLabel above
// it, inset 16 (the "FONT SIZE" of the screenshot).
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.GroupBox {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitLabelWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    spacing: 6
    padding: IOSStyle.groupMargin
    // The title sits above the card and pushes the content down.
    topPadding: padding + (implicitLabelWidth > 0 ? implicitLabelHeight + spacing : 0)

    label: Component {
        Text {
            x: IOSStyle.rowInset
            width: host.width - 2 * IOSStyle.rowInset
            text: host.title
            font.family: host.font.family
            font.pixelSize: IOSStyle.footnoteSize
            font.capitalization: Font.AllUppercase
            color: IOSStyle.secondaryLabel
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
        }
    }

    background: Component {
        Rectangle {
            y: host.topPadding - host.padding
            height: host.height - y
            radius: IOSStyle.groupRadius
            color: IOSStyle.secondarySystemGroupedBackground
        }
    }
}
