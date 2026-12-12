// The container of a Material 3 text field, in its two styles
// (the style spec, QtQuick/Controls/Material/impl/README.md, "Metrics";
// m3.material.io/components/text-fields/specs;
// doc.qt.io/qt-6/qtquickcontrols-material.html, Material.containerStyle):
//
// - filled: a fill with only its top corners rounded and an active
//   indicator along its bottom, 1 px, 2 px in the accent while focused;
//   the state layer of the hovered field over it;
// - outlined: a 1 px outline, 2 px in the accent while focused, with a gap
//   in its top edge where the floating label sits.
//
// TextField, TextArea, ComboBox (editable or not) and SpinBox draw it. A
// drawing of our own (CLEAN_ROOM.md).
import QtQuick
import Ljos.Controls.Material.impl

Item {
    id: container

    property bool filled: true
    property bool focused: false
    property bool hovered: false
    property bool enabled: true
    property bool error: false
    property real radius: M3.shapeExtraSmall

    // Filled: the container's fill (surfaceContainerHighest).
    property color fillColor: M3.surfaceContainerHighest(false)
    // The line or outline at rest, hovered, and the focused one's.
    property color lineColor: M3.onSurfaceVariant(false)
    property color hoverLineColor: M3.onSurface(false)
    property color focusColor: M3.outline(false)
    property color errorColor: M3.error(false)
    // The state layer's ink on a filled field.
    property color ink: M3.onSurface(false)
    // Outlined: the gap in the top edge for the floating label, and the
    // colour behind the field that fills it.
    property real gapX: 0
    property real gapWidth: 0
    property color gapColor: "transparent"

    readonly property color activeColor: error ? errorColor
                                       : focused ? focusColor
                                       : hovered ? hoverLineColor
                                       : lineColor
    readonly property int lineWidth: focused ? 2 : 1

    implicitWidth: 120
    implicitHeight: 56
    opacity: enabled ? 1 : M3.disabledContentOpacity

    // Filled.
    Rectangle {
        visible: container.filled
        width: parent.width
        height: parent.height
        topLeftRadius: container.radius
        topRightRadius: container.radius
        // Disabled, onSurface at 4 % once the whole is at 38 %.
        color: container.enabled ? container.fillColor : M3.alpha(container.ink, 0.04 / M3.disabledContentOpacity)

        StateLayer {
            width: parent.width
            height: parent.height
            topLeftRadius: container.radius
            topRightRadius: container.radius
            ink: container.ink
            hovered: container.hovered && !container.focused
        }

        // The active indicator.
        Rectangle {
            y: parent.height - height
            width: parent.width
            height: container.lineWidth
            color: container.activeColor
        }
    }

    // Outlined.
    Rectangle {
        visible: !container.filled
        width: parent.width
        height: parent.height
        radius: container.radius
        color: "transparent"
        border.width: container.lineWidth
        border.color: container.activeColor

        // The gap the floating label sits in, 4 px clear on either side.
        Rectangle {
            visible: container.gapWidth > 0
            x: container.gapX - 4
            y: 0
            width: container.gapWidth + 8
            height: container.lineWidth
            color: container.gapColor
        }
    }
}
