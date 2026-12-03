// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn
// after Apple's Human Interface Guidelines, "Buttons"
// (developer.apple.com/design/human-interface-guidelines/buttons), and the
// screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// The plate of a button: 34 points tall, radius 8. `kind` picks the
// look: "filled" (the tint, white text), "tinted" (the tint at 15 %),
// "plain" (no plate). Put it as a button's background, inside insets
// that make the target 44 points; `progress` fills it from the leading
// edge for a DelayButton.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

Item {
    id: plate

    property T.AbstractButton control
    property string kind: "tinted"
    property color tint: IOSStyle.tint
    property real cornerRadius: IOSStyle.buttonRadius
    // 0..1; the share of the plate the tint has filled.
    property real progress: 0
    readonly property bool held: control ? control.down : false
    readonly property bool usable: control ? control.enabled : true

    implicitWidth: 64
    implicitHeight: IOSStyle.buttonHeight

    function fillColor(): color {
        if (!usable)
            return kind === "plain" ? "transparent" : IOSStyle.quaternarySystemFill
        if (kind === "filled")
            return held ? IOSStyle.pressed(tint) : tint
        if (kind === "tinted")
            return IOSStyle.alpha(tint, held ? 0.28 : 0.15)
        return "transparent"
    }

    Rectangle {
        anchors.fill: parent
        radius: plate.cornerRadius
        color: plate.fillColor()
        Behavior on color {
            ColorAnimation { duration: IOSStyle.quick; easing.type: Easing.OutCubic }
        }
    }

    // The fill grows from the leading edge; the clip keeps the plate's
    // rounded corner on that side and a straight edge on the other.
    Item {
        readonly property real shown: Math.max(0, Math.min(1, plate.progress))
        width: plate.width * shown
        height: plate.height
        x: plate.control && plate.control.mirrored ? plate.width - width : 0
        clip: true
        visible: shown > 0

        Rectangle {
            x: plate.control && plate.control.mirrored ? -(plate.width - parent.width) : 0
            width: plate.width
            height: plate.height
            radius: plate.cornerRadius
            color: plate.usable ? (plate.held ? IOSStyle.pressed(plate.tint) : plate.tint)
                                : IOSStyle.tertiarySystemFill
        }
    }

    FocusRing {
        cornerRadius: plate.cornerRadius
        tint: plate.tint
        shown: plate.control ? plate.control.visualFocus : false
    }
}
