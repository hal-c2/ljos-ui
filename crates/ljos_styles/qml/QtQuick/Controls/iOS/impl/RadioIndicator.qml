// The iOS style of Ljós (CLEAN_ROOM.md), a drawing of our own written from
// Apple's public Human Interface Guidelines and the pictures
// of the light and the dark iOS style on
// https://doc.qt.io/qt-6/qtquickcontrols-ios.html: a 22-point circle,
// filled in the tint with a white dot when checked; unchecked, the
// grouped background inside a hairline in light mode and a grey fill in
// dark mode.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

Rectangle {
    id: indicator

    property T.AbstractButton control
    property color tint: IOSStyle.tint
    readonly property bool on: control ? control.checked : false
    readonly property bool held: control ? control.down : false

    implicitWidth: IOSStyle.indicatorSize
    implicitHeight: IOSStyle.indicatorSize
    radius: width / 2
    color: on ? (held ? IOSStyle.pressed(tint) : tint)
              : IOSStyle.dark ? (held ? IOSStyle.systemGray3 : IOSStyle.systemGray4)
              : (held ? IOSStyle.systemGray5 : IOSStyle.secondarySystemGroupedBackground)
    border.width: on || IOSStyle.dark ? 0 : 1
    border.color: IOSStyle.systemGray3
    opacity: control && !control.enabled ? IOSStyle.disabledOpacity + 0.15 : 1

    Behavior on color {
        ColorAnimation { duration: IOSStyle.quick }
    }

    Rectangle {
        objectName: "dot"
        anchors.centerIn: parent
        width: parent.width * 0.36
        height: width
        radius: width / 2
        color: "#ffffff"
        scale: indicator.on ? 1 : 0
        Behavior on scale {
            enabled: !IOSStyle.reducedMotion
            SpringAnimation {
                spring: IOSStyle.spring * 1.5
                damping: IOSStyle.damping
                epsilon: 0.01
            }
        }
    }

    FocusRing {
        objectName: "focusRing"
        cornerRadius: indicator.radius
        shown: indicator.control ? indicator.control.visualFocus : false
    }
}
