// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' tab button, with the same members, an item of WinUI 3's
// selector bar. Sources: Microsoft's public selector-bar page
// (learn.microsoft.com/windows/apps/design/controls/selector-bar: a
// 32 px subtle item, the selected one marked by a short accent pill under
// it), the colour and typography pages, and this repository's
// Ljos.Controls TabButton. The subtle plate is
// QtQuick.Controls.FluentWinUI3.impl's SubtleBackground.
//
// The current tab's text is in the primary colour and the others in the
// secondary one; the pill is what says which is current, so the weight
// does not change as it does in Ljos.Controls' tab, and the tab keeps its
// width. DECISION: each tab draws its own pill, 16 x 3 px, growing from
// nothing as the tab becomes current (a movement, none with reduced
// motion), so a tab used outside a TabBar still shows it.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.TabButton {
    id: host
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""
    readonly property color ink: !enabled ? host.FluentLook.scheme.textDisabled
                                 : checked ? host.FluentLook.scheme.textPrimary : host.FluentLook.scheme.textSecondary

    // Its own width, so the bar does not share its width out among the
    // tabs: a tab is as wide as what it says.
    width: implicitWidth
    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    horizontalPadding: host.FluentLook.scheme.spacingLarge
    // One line is centred in the strip's height; the icon over the text is
    // taller, so the tab grows to it and keeps half a spacing above and below.
    // With only one of the two shown it is one line, whatever the display.
    // Content says whether it draws the icon over the text with
    // `iconOverText`, as the style's own does; for content a caller gives
    // that does not say, the display decides.
    verticalPadding: (contentItem && contentItem.iconOverText !== undefined
                      ? contentItem.iconOverText === true
                      : display === T.AbstractButton.TextUnderIcon) ? host.FluentLook.scheme.spacingSmall : 0
    spacing: host.FluentLook.scheme.spacing
    // The picture is made no larger than the style's icons unless the tab
    // is given its own size.
    icon.width: host.FluentLook.scheme.iconSize
    icon.height: host.FluentLook.scheme.iconSize
    hoverEnabled: true
    font: host.FluentLook.scheme.bodyFont

    contentItem: Component {
        Item {
            id: content
            readonly property bool hasIcon: host.iconName.length > 0 || picture.implicitWidth > 0
            readonly property bool showsIcon: host.display !== T.AbstractButton.TextOnly
                                              || host.text.length === 0
            // Which part is shown, from what it shows rather than from
            // `visible`: under a hidden parent nothing is visible, and the
            // tab still asks for the room it takes once shown.
            readonly property bool glyphShown: host.iconName.length > 0 && showsIcon
            readonly property bool pictureShown: host.iconName.length === 0 && showsIcon && picture.implicitWidth > 0
            readonly property bool textShown: host.text.length > 0
                                              && (host.display !== T.AbstractButton.IconOnly || !hasIcon)
            // The icon over the text, both shown, as the grid lays them out.
            readonly property bool iconOverText: (glyphShown || pictureShown) && textShown
                                                 && host.display === T.AbstractButton.TextUnderIcon
            implicitWidth: row.implicitWidth
            implicitHeight: row.implicitHeight

            // One row, or the icon over the text in one column.
            Grid {
                id: row
                anchors.centerIn: parent
                // Two only when both are shown: a grid keeps the spacing
                // after a lone part in a first column of two.
                columns: (content.glyphShown || content.pictureShown) && content.textShown && !content.iconOverText ? 2 : 1
                columnSpacing: host.spacing
                rowSpacing: host.spacing
                horizontalItemAlignment: Grid.AlignHCenter
                verticalItemAlignment: Grid.AlignVCenter
                layoutDirection: host.mirrored ? Qt.RightToLeft : Qt.LeftToRight
                // The direction is the tab's own mirroring already: the grid
                // mirrored again by what the tab passes on would undo it.
                LayoutMirroring.enabled: false

                Icon {
                    id: glyph
                    objectName: "glyph"
                    visible: content.glyphShown
                    name: host.iconName
                    size: host.FluentLook.scheme.iconSize
                    color: host.ink
                }

                // Text-less, it is the icon alone, taken from the tab or the
                // action it follows, no larger than the style's icons.
                IconLabel {
                    id: picture
                    objectName: "picture"
                    visible: content.pictureShown
                    color: host.ink
                }

                Text {
                    id: label
                    objectName: "label"
                    visible: content.textShown
                    horizontalAlignment: Text.AlignHCenter
                    text: host.text
                    font: host.font
                    color: host.ink
                    elide: Text.ElideRight
                }
            }
            // Where the picture would not be shown it loads nothing, as a
            // button's does (Button.qml says why it is not its own source).
            Binding {
                target: picture
                property: "icon.source"
                value: ""
                when: host.iconName.length > 0
                      || host.display === T.AbstractButton.TextOnly && host.text.length > 0
            }
        }
    }

    background: Component {
        SubtleBackground {
            implicitWidth: host.FluentLook.scheme.controlHeight
            implicitHeight: host.FluentLook.scheme.controlHeight
            control: host
            theme: host.FluentLook.scheme.tokens
            showPill: false

            // WinUI's selection pill, under the current tab and centred.
            Rectangle {
                objectName: "pill"
                width: host.checked ? 16 : 0
                height: 3
                x: (parent.width - width) / 2
                y: parent.height - height - 1
                radius: 1.5
                color: host.enabled ? host.FluentLook.scheme.accentDefault : host.FluentLook.scheme.accentDisabled
                visible: width > 0

                Behavior on width {
                    NumberAnimation {
                        duration: host.FluentLook.scheme.moveDuration(host.FluentLook.scheme.fastDuration)
                        easing.type: Easing.BezierSpline
                        easing.bezierCurve: host.FluentLook.scheme.decelerate
                    }
                }
            }

            FocusFrame {
                objectName: "focusRing"
                control: host
                theme: host.FluentLook.scheme.tokens
            }
        }
    }
}
