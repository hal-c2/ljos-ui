// The Material style of Ljós (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-groupbox.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// outlined card (https://m3.material.io/components/cards/specs).
//
// The Frame's outline with the title above it, in the foreground colour
// at the title medium weight (16 px, 500). The title takes the room above
// the frame, as Basic's does.
// DECISION: the title is the foreground colour, not the accent.
import QtQuick
import QtQuick.Controls.Material
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T

T.GroupBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitLabelWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    spacing: 8
    padding: 12
    // The title sits above the frame and pushes the content down.
    topPadding: padding + (implicitLabelWidth > 0 ? implicitLabelHeight + spacing : 0)

    label: Component {
        Text {
            x: control.leftPadding
            width: control.availableWidth
            text: control.title
            font.family: control.font.family
            font.pixelSize: 16
            font.weight: Font.Medium
            color: control.enabled ? control.Material.foreground : control.Material.hintTextColor
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
        }
    }

    background: Component {
        Rectangle {
            y: control.topPadding - control.bottomPadding
            height: control.height - control.topPadding + control.bottomPadding
            radius: M3.radiusOr(control.Material.roundedScale, M3.shapeExtraSmall, height)
            color: "transparent"
            border.width: 1
            border.color: control.Material.frameColor
        }
    }
}
