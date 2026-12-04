// Ljós's dialect in Material 3: the API of crates/ljos_controls/qml/Ljos/
// Controls/TabButton.qml, drawn as an M3 primary tab. Sources:
// m3.material.io/components/tabs/specs (48 high, 64 with icon over text,
// label large, active label primary, inactive onSurfaceVariant, state
// layers over the whole tab), foundations/interaction/states.
//
// The active indicator is the TabBar's (TabBar.qml, one that moves); this
// tab says how wide its content is with `markWidth` in its content item.
// DECISION: a tab is as wide as its content plus 16 at each side, but not
// under 90 (M3's scrollable tabs), from the start of the strip.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.Material.impl
import QtQuick.Templates as T
import Ljos.Controls.Material.impl

T.TabButton {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""
    readonly property color roleInk: checked ? MaterialTheme.primary : MaterialTheme.onSurfaceVariant
    readonly property color ink: enabled ? roleInk
                                 : MaterialTheme.alpha(MaterialTheme.onSurface, MaterialTheme.disabledContentOpacity)

    // Its own width, so the bar does not share its width out among the tabs.
    width: implicitWidth
    implicitWidth: Math.max(90, implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    horizontalPadding: 16
    // One line is centred in the strip's height; the icon over the text is
    // taller, so the tab keeps 8 above and below it (64 in all).
    verticalPadding: (contentItem && contentItem.iconOverText !== undefined
                      ? contentItem.iconOverText === true
                      : display === T.AbstractButton.TextUnderIcon) ? 8 : 0
    spacing: 2
    icon.width: MaterialTheme.iconSize
    icon.height: MaterialTheme.iconSize
    hoverEnabled: true
    font.pixelSize: MaterialTheme.labelLarge
    font.weight: MaterialTheme.weightMedium

    contentItem: Component {
        Item {
            id: content
            readonly property bool hasIcon: control.iconName.length > 0 || picture.implicitWidth > 0
            readonly property bool showsIcon: control.display !== T.AbstractButton.TextOnly
                                              || control.text.length === 0
            // Which part is shown, from what it shows rather than from
            // `visible`: under a hidden parent nothing is visible.
            readonly property bool glyphShown: control.iconName.length > 0 && showsIcon
            readonly property bool pictureShown: control.iconName.length === 0 && showsIcon && picture.implicitWidth > 0
            readonly property bool textShown: control.text.length > 0
                                              && (control.display !== T.AbstractButton.IconOnly || !hasIcon)
            // The icon over the text, both shown, as `row` lays them out.
            readonly property bool iconOverText: (glyphShown || pictureShown) && textShown
                                                 && control.display === T.AbstractButton.TextUnderIcon
            // How wide what the tab says is, for the bar's indicator.
            readonly property real markWidth: row.implicitWidth
            implicitWidth: row.implicitWidth
            implicitHeight: row.implicitHeight

            // One row, or the icon over the text in one column, each part
            // placed as a grid of them would: centred across the line it
            // is in, and in a row from the far edge when the tab is
            // mirrored. Placed by hand, the room it takes is the parts'
            // and the spacing between them, with no grid's count of cells
            // to keep in step with what is shown.
            Item {
                id: row
                anchors.centerIn: parent
                readonly property bool iconIn: content.glyphShown || content.pictureShown
                readonly property real iconWidth: content.glyphShown ? glyph.width : picture.width
                readonly property real iconHeight: content.glyphShown ? glyph.height : picture.height
                readonly property bool beside: iconIn && content.textShown && !content.iconOverText
                implicitWidth: beside ? iconWidth + control.spacing + label.width
                               : Math.max(iconIn ? iconWidth : 0, content.textShown ? label.width : 0)
                implicitHeight: content.iconOverText ? iconHeight + control.spacing + label.height
                                : Math.max(iconIn ? iconHeight : 0, content.textShown ? label.height : 0)

                Icon {
                    id: glyph
                    objectName: "glyph"
                    x: row.beside ? (control.mirrored ? row.width - width : 0) : (row.width - width) / 2
                    y: content.iconOverText ? 0 : (row.height - height) / 2
                    visible: content.glyphShown
                    name: control.iconName
                    size: MaterialTheme.iconSize
                    color: control.ink
                }

                // Text-less, it is the icon alone, taken from the tab or the
                // action it follows.
                IconLabel {
                    id: picture
                    objectName: "picture"
                    x: row.beside ? (control.mirrored ? row.width - width : 0) : (row.width - width) / 2
                    y: content.iconOverText ? 0 : (row.height - height) / 2
                    visible: content.pictureShown
                    color: control.ink
                }

                Text {
                    id: label
                    objectName: "label"
                    x: row.beside ? (control.mirrored ? 0 : row.width - width) : (row.width - width) / 2
                    y: content.iconOverText ? row.height - height : (row.height - height) / 2
                    visible: content.textShown
                    horizontalAlignment: Text.AlignHCenter
                    text: control.text
                    font: control.font
                    color: control.ink
                    elide: Text.ElideRight
                    Behavior on color {
                        ColorAnimation { duration: M3.short3; easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard }
                    }
                }
            }
            // Where the picture would not be shown it loads nothing.
            Binding {
                target: picture
                property: "icon.source"
                value: ""
                when: control.iconName.length > 0
                      || control.display === T.AbstractButton.TextOnly && control.text.length > 0
            }
        }
    }

    background: Component {
        Item {
            id: bg
            implicitWidth: 90
            // 48, and 16 more where the icon is over the text (64).
            implicitHeight: MaterialTheme.tabHeight
                            + (control.contentItem && control.contentItem.iconOverText === true ? 16 : 0)

            // The tab itself has no fill; the layers light it whole. This
            // item is inside the tab by the ring's width, so the ring (drawn
            // outside its target) lands on the tab's own edge.
            Item {
                id: shape
                x: MaterialTheme.focusRingOffset + MaterialTheme.focusRingWidth
                y: x
                width: bg.width - 2 * x
                height: bg.height - 2 * x
            }
            StateLayer {
                width: bg.width
                height: bg.height
                ink: control.checked ? MaterialTheme.primary : MaterialTheme.onSurface
                hovered: control.hovered && control.enabled
                focused: control.visualFocus
                pressed: control.down
            }
            Ripple {
                width: bg.width
                height: bg.height
                ink: control.checked ? MaterialTheme.primary : MaterialTheme.onSurface
                pressed: control.down
                pressX: control.pressX
                pressY: control.pressY
            }
            // Inside the tab, as the strip clips what is outside it.
            FocusRing {
                target: shape
                shown: control.visualFocus
            }
        }
    }
}
