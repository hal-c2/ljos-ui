// Ljós's dialect in Material 3: the API of crates/ljos_controls/qml/Ljos/
// Controls/RoundButton.qml, drawn as M3's floating action button and icon
// button. Sources: m3.material.io/components/floating-action-button/specs
// (56 high, large shape 16, elevation level 3, icon 24; extended: 16 start,
// 20 end), components/icon-buttons/specs (40, full), state layers.
//
// DECISION: a round button with text, or highlighted, is a FAB (radius
// shapeLarge, 56 high, elevation 3, primaryContainer when highlighted,
// else secondaryContainer); one without either is a filled tonal icon
// button, 40 round (primary/onPrimary once checked). Its `radius` keeps
// the template's meaning: half the height unless the app sets it.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Controls.Material.impl

T.RoundButton {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""
    readonly property bool fab: highlighted || text.length > 0
    readonly property color fill: highlighted ? MaterialTheme.primaryContainer
                                  : fab ? MaterialTheme.secondaryContainer
                                  : checked ? MaterialTheme.primary
                                  : MaterialTheme.secondaryContainer
    readonly property color roleInk: highlighted ? MaterialTheme.onPrimaryContainer
                                     : fab ? MaterialTheme.onSecondaryContainer
                                     : checked ? MaterialTheme.onPrimary
                                     : MaterialTheme.onSecondaryContainer
    readonly property color ink: enabled ? roleInk
                                 : MaterialTheme.alpha(MaterialTheme.onSurface, MaterialTheme.disabledContentOpacity)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    radius: fab ? MaterialTheme.shapeLarge : Math.min(width, height) / 2
    // 16 round a FAB's icon, 20 after its text; 8 round an icon button's.
    leftPadding: fab ? 16 : (MaterialTheme.iconButtonSize - MaterialTheme.iconSize) / 2
    rightPadding: fab ? (text.length > 0 ? 20 : 16) : leftPadding
    topPadding: 0
    bottomPadding: 0
    spacing: MaterialTheme.spacing
    hoverEnabled: true
    font.pixelSize: MaterialTheme.labelLarge
    font.weight: MaterialTheme.weightMedium

    icon.width: MaterialTheme.iconSize
    icon.height: MaterialTheme.iconSize
    icon.color: ink

    contentItem: Component {
        Item {
            readonly property bool glyphShown: control.iconName.length > 0
                                               && control.display !== T.AbstractButton.TextOnly
            readonly property bool textShown: control.text.length > 0
                                              && (control.display !== T.AbstractButton.IconOnly || !glyphShown)
            // The glyph over the text, both shown: one block in the middle.
            readonly property bool under: glyphShown && textShown
                                          && control.display === T.AbstractButton.TextUnderIcon
            readonly property real start: glyphShown && !under ? glyph.width + (textShown ? control.spacing : 0) : 0
            readonly property real textTop: under ? glyph.height + control.spacing : 0
            readonly property real stacked: textTop + label.implicitHeight
            implicitWidth: under ? Math.max(glyph.width, label.implicitWidth)
                                 : start + (textShown ? label.implicitWidth : 0)
            implicitHeight: under ? stacked
                                  : Math.max(textShown ? label.implicitHeight : 0, glyphShown ? glyph.height : 0)

            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: parent.textShown && !parent.under ? (control.mirrored ? parent.width - width : 0)
                                                     : (parent.width - width) / 2
                y: parent.under ? (parent.height - parent.stacked) / 2 : (parent.height - height) / 2
                name: control.iconName
                size: MaterialTheme.iconSize
                color: control.ink
            }

            IconLabel {
                id: label
                objectName: "label"
                visible: parent.textShown || !parent.glyphShown
                x: control.mirrored ? 0 : parent.start
                y: parent.under ? (parent.height - parent.stacked) / 2 + parent.textTop : 0
                width: parent.width - parent.start
                height: parent.under ? implicitHeight : parent.height
                spacing: control.spacing
                mirrored: control.mirrored
                display: parent.glyphShown ? T.AbstractButton.TextOnly : control.display
                text: control.text
                font: control.font
                color: control.ink
            }
        }
    }

    background: Component {
        Item {
            id: bg
            implicitWidth: control.fab ? 56 : MaterialTheme.iconButtonSize
            implicitHeight: control.fab ? 56 : MaterialTheme.iconButtonSize

            // A FAB: level 3 at rest, a step more hovered (m3 fab/specs).
            ElevationShadow {
                width: bg.width
                height: bg.height
                elevation: !control.fab || !control.enabled ? 0 : control.hovered && !control.down ? 4 : 3
                radius: surface.radius
                dark: MaterialTheme.dark
            }
            Rectangle {
                id: surface
                width: bg.width
                height: bg.height
                radius: control.radius
                color: control.enabled ? control.fill
                       : MaterialTheme.alpha(MaterialTheme.onSurface, MaterialTheme.disabledContainerOpacity)
                Behavior on color {
                    ColorAnimation { duration: M3.short3; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
                }
            }
            StateLayer {
                width: bg.width
                height: bg.height
                radius: surface.radius
                ink: control.roleInk
                hovered: control.hovered && control.enabled
                focused: control.visualFocus
                pressed: control.down
            }
            Ripple {
                width: bg.width
                height: bg.height
                clipRadius: surface.radius
                ink: control.roleInk
                pressed: control.down
                pressX: control.pressX
                pressY: control.pressY
            }
            FocusRing {
                target: surface
                targetRadius: surface.radius
                shown: control.visualFocus
            }
        }
    }
}
