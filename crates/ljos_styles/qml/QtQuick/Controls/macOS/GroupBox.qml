// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Boxes", "Typography").
//
// The HIG's box: the title above it in 13 point semibold, then a rounded
// well with a hairline edge holding the content, 12 points in.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.GroupBox {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitLabelWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    font.pixelSize: Aqua.fontSize
    spacing: 6
    padding: 12
    topPadding: padding + (implicitLabelWidth > 0 ? implicitLabelHeight + spacing : 0)

    label: Component {
        Text {
            x: control.leftPadding
            width: control.availableWidth
            text: control.title
            font.family: control.font.family
            font.pixelSize: Aqua.fontSize
            font.weight: Font.DemiBold
            color: control.enabled ? control.look.label : control.look.disabledControlText
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
        }
    }

    background: Component {
        Rectangle {
            y: control.topPadding - control.bottomPadding
            height: control.height - control.topPadding + control.bottomPadding
            radius: Aqua.boxRadius
            color: Aqua.alpha(control.look.label, 0.05)
            border.width: 1
            border.color: control.look.separator
        }
    }
}
