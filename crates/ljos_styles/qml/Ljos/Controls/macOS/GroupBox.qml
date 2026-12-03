// Ljos.Controls.macOS (docs/DIALECT.md §4.16): a group box, the HIG's box
// with its title above it, 13 points semibold, the same API as
// Ljos.Controls' GroupBox. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots),
// Apple's Human Interface Guidelines ("Boxes") and
// QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.GroupBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitLabelWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    spacing: MacOSTheme.spacing
    padding: MacOSTheme.spacing + MacOSTheme.spacingSmall
    // The title sits above the box and pushes the content down. The
    // style's own label has a line's height even with no title, so it
    // asks for room only when there is a title; a label put in its place
    // gets the room its height asks for, whatever its width.
    topPadding: padding + ((label && label.ownTitle === true ? title.length > 0
                                                             : implicitLabelHeight > 0)
                           ? implicitLabelHeight + spacing : 0)

    label: Component {
        Text {
            readonly property bool ownTitle: true
            // In from the box's edge as the content is, so the title
            // and what it names start on one line.
            x: control.leftPadding
            width: control.availableWidth
            text: control.title
            font.family: control.font.family
            font.pixelSize: MacOSTheme.fontSize
            font.weight: Font.DemiBold
            color: MacOSTheme.label
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
        }
    }

    background: Component {
        Rectangle {
            y: control.topPadding - control.padding
            width: control.width
            height: control.height - y
            radius: Aqua.boxRadius
            color: Aqua.alpha(MacOSTheme.label, 0.05)
            border.width: 1
            border.color: MacOSTheme.separator
        }
    }
}
