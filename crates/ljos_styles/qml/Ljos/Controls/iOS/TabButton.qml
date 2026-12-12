// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' TabButton drawn after Apple's Human Interface Guidelines, "Segmented controls" (developer.apple.com/design/human-interface-guidelines/segmented-controls).
//
// A segment of a UISegmentedControl (TabBar.qml draws the track and the
// raised pill under the current one). Its label is 13 points, semibold
// while current, in the label colour either way: the weight is what says
// which is current to a reader who cannot tell the colours apart. A hairline
// stands between it and an unselected neighbour. Its icon (`icon.source`,
// or its action's) is drawn in the label colour; `iconName`, one of the
// style's own icons, wins over it. The icon is drawn before the text, or
// over it, alone, or not at all as `display` says (AbstractButton.TextUnderIcon,
// IconOnly, TextOnly); a tab with only one of the two shows it whatever
// the display.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.iOS.impl

T.TabButton {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""
    readonly property color ink: control.IOSLook.scheme.label
    // A hairline after this tab: not the last, and neither it nor the one
    // after it is the current tab, whose pill needs none.
    readonly property bool separatorShown: T.TabBar.tabBar !== null
                                           && !checked
                                           && T.TabBar.index < T.TabBar.tabBar.count - 1
                                           && T.TabBar.tabBar.currentIndex !== T.TabBar.index + 1

    // No width of its own: the bar shares its width out, as a segmented
    // control's segments are equal.
    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    horizontalPadding: control.IOSLook.scheme.spacing
    verticalPadding: (contentItem && contentItem.iconOverText !== undefined
                      ? contentItem.iconOverText === true
                      : display === T.AbstractButton.TextUnderIcon) ? control.IOSLook.scheme.spacingSmall / 2 : 0
    spacing: control.IOSLook.scheme.spacingSmall
    icon.width: control.IOSLook.scheme.iconSizeSmall
    icon.height: control.IOSLook.scheme.iconSizeSmall
    hoverEnabled: true
    opacity: enabled ? 1 : control.IOSLook.scheme.disabledOpacity
    font.pixelSize: control.IOSLook.scheme.footnoteSize

    contentItem: Component {
        Item {
            id: content
            readonly property bool hasIcon: control.iconName.length > 0 || picture.implicitWidth > 0
            readonly property bool showsIcon: control.display !== T.AbstractButton.TextOnly
                                              || control.text.length === 0
            readonly property bool glyphShown: control.iconName.length > 0 && showsIcon
            readonly property bool pictureShown: control.iconName.length === 0 && showsIcon && picture.implicitWidth > 0
            readonly property bool textShown: control.text.length > 0
                                              && (control.display !== T.AbstractButton.IconOnly || !hasIcon)
            // The icon over the text, both shown, as the grid lays them out.
            readonly property bool iconOverText: (glyphShown || pictureShown) && textShown
                                                 && control.display === T.AbstractButton.TextUnderIcon
            implicitWidth: row.implicitWidth
            implicitHeight: row.implicitHeight

            // One row, or the icon over the text in one column.
            Grid {
                id: row
                anchors.centerIn: parent
                // Two only when both are shown: a grid keeps the spacing
                // after a lone part in a first column of two.
                columns: (content.glyphShown || content.pictureShown) && content.textShown && !content.iconOverText ? 2 : 1
                columnSpacing: control.spacing
                rowSpacing: control.spacing
                horizontalItemAlignment: Grid.AlignHCenter
                verticalItemAlignment: Grid.AlignVCenter
                layoutDirection: control.mirrored ? Qt.RightToLeft : Qt.LeftToRight
                // The direction is the tab's own mirroring already.
                LayoutMirroring.enabled: false

                Icon {
                    id: glyph
                    objectName: "glyph"
                    visible: content.glyphShown
                    name: control.iconName
                    size: control.IOSLook.scheme.iconSizeSmall
                    color: control.ink
                }

                IconLabel {
                    id: picture
                    objectName: "picture"
                    visible: content.pictureShown
                    color: control.ink
                }

                Text {
                    id: label
                    objectName: "label"
                    visible: content.textShown
                    // As wide as the heavier text, so a tab keeps its
                    // width as it becomes current and the strip stays put.
                    width: Math.max(implicitWidth, Math.ceil(heavy.advanceWidth))
                    horizontalAlignment: Text.AlignHCenter
                    text: control.text
                    font.family: control.font.family
                    font.pixelSize: control.font.pixelSize
                    font.weight: control.checked ? Font.DemiBold : control.font.weight
                    color: control.ink
                    elide: Text.ElideRight

                    TextMetrics {
                        id: heavy
                        font.family: control.font.family
                        font.pixelSize: control.font.pixelSize
                        font.weight: Font.DemiBold
                        text: control.text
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
            implicitWidth: control.IOSLook.scheme.controlHeight
            implicitHeight: control.IOSLook.scheme.segmentHeight - control.IOSLook.scheme.spacingSmall

            // Between two unselected segments, 1pt, the opaque separator
            // at 30 %, short of the track's height.
            Rectangle {
                objectName: "separator"
                x: control.mirrored ? 0 : parent.width - width
                y: control.IOSLook.scheme.spacingSmall
                width: 1
                height: parent.height - 2 * control.IOSLook.scheme.spacingSmall
                color: control.IOSLook.scheme.alpha(control.IOSLook.scheme.opaqueSeparator, 0.3)
                opacity: control.separatorShown ? 1 : 0
                Behavior on opacity {
                    NumberAnimation { duration: control.IOSLook.scheme.quick; easing.type: Easing.OutCubic }
                }
            }
            FocusRing {
                objectName: "focusRing"
                cornerRadius: control.IOSLook.scheme.segmentRadius - control.IOSLook.scheme.spacingSmall / 2
                tint: control.IOSLook.scheme.tint
                shown: control.visualFocus
            }
        }
    }
}
