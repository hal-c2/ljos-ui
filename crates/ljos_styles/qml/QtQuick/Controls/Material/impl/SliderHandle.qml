// The handle of a Material Slider and RangeSlider (CLEAN_ROOM.md), written from
// https://doc.qt.io/qt-6/qml-qtquick-controls-slider.html,
// https://doc.qt.io/qt-6/qtquickcontrols-material.html and Material 3's
// slider specs (https://m3.material.io/components/sliders/specs).
//
// A round handle of `size` (13 in the compat style, as
// features/controls/material-metrics.feature measures it), with a state
// layer circle 40 across around it while it is hovered, focused or held, and
// a bubble with the value above it while `showValue`. Its own width and
// height are the handle's, the layer and the bubble reach past them. Takes
// plain values (impl/README.md): never a `control`.
//
// Under reduced motion (Ljos.Design's Motion.reduced) nothing grows or
// moves: the layer and the bubble fade only.
import QtQuick
import Ljos.Design
import QtQuick.Controls.Material.impl

Item {
    id: handle

    property real size: 13
    property color handleColor: "#e91e63"
    // The state layer's ink: the accent.
    property color ink: handleColor
    property bool pressed: false
    property bool hovered: false
    property bool focused: false
    // The value label above the handle, with its colours.
    property bool showValue: false
    property string valueText: ""
    property color bubbleColor: handleColor
    property color bubbleTextColor: "#ffffff"
    property font valueFont

    implicitWidth: size
    implicitHeight: size

    // The layer: 40 across, hovered 8 %, focused or held 10 % (StateLayer).
    StateLayer {
        x: (handle.width - width) / 2
        y: (handle.height - height) / 2
        width: 40
        height: 40
        radius: 20
        ink: handle.ink
        hovered: handle.hovered
        focused: handle.focused
        pressed: handle.pressed
    }

    Rectangle {
        width: handle.width
        height: handle.height
        radius: width / 2
        color: handle.handleColor
        Behavior on color { ColorAnimation { duration: M3.short3 } }
    }

    // The value above it, a rounded plate with the number in it.
    Rectangle {
        id: bubble
        readonly property real gap: 8
        x: (handle.width - width) / 2
        y: -(height + gap + (40 - handle.height) / 2)
        width: Math.max(28, label.implicitWidth + 16)
        height: 28
        radius: 14
        color: handle.bubbleColor
        opacity: handle.showValue ? 1 : 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: M3.short3; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard } }

        Text {
            id: label
            anchors.centerIn: parent
            text: handle.valueText
            font: handle.valueFont
            color: handle.bubbleTextColor
        }
    }
}
