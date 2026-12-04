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
//
// With Liquid Glass on (iOS 26; docs/research/liquid-glass.md §5) a
// filled or tinted plate is a capsule of small glass instead, the filled
// one prominent in the tint, the tinted one its 15 % wash over the
// glass; a plain button stays bare, as glass is never put on content.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.LiquidGlass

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
    // Liquid Glass, IOSStyle's unless the control passes its theme's.
    property bool glass: IOSStyle.glass
    property int glassLook: IOSStyle.glassLook
    // A toolbar's item: on glass even when plain (§6).
    property bool toolbarItem: false
    // Its own glass, not its toolbar group's (a text or prominent item).
    property bool ownGlass: false
    readonly property bool glassy: glass && (kind !== "plain" || toolbarItem)
    readonly property real shapeRadius: glassy ? height / 2 : cornerRadius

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

    Glass {
        anchors.fill: parent
        visible: plate.glassy
        size: LiquidGlass.small
        schemeDark: IOSStyle.dark
        highContrast: IOSStyle.highContrast
        borders: IOSStyle.glassBorders
        reducedMotion: IOSStyle.reducedMotion
        glassLook: plate.glassLook
        prominent: plate.kind === "filled" && plate.usable
        tint: !plate.usable ? "transparent"
            : plate.kind === "filled" ? plate.tint
            : plate.kind === "tinted" ? IOSStyle.alpha(plate.tint, 0.15)
            : "transparent"
        own: plate.ownGlass
        interactive: true
        pressed: plate.held
        pressX: plate.control ? plate.control.pressX - plate.x : width / 2
        pressY: plate.control ? plate.control.pressY - plate.y : height / 2
        radius: plate.shapeRadius
    }

    Rectangle {
        anchors.fill: parent
        visible: !plate.glassy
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
            radius: plate.shapeRadius
            color: plate.usable ? (plate.held ? IOSStyle.pressed(plate.tint) : plate.tint)
                                : IOSStyle.tertiarySystemFill
        }
    }

    FocusRing {
        cornerRadius: plate.shapeRadius
        tint: plate.tint
        shown: plate.control ? plate.control.visualFocus : false
    }
}
