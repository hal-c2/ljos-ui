// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' round button, with the same members, a WinUI 3 button
// whose ends are as round as `radius` says (half its height unless told).
// Sources: Microsoft's public button page (learn.microsoft.com/windows/
// apps/design/controls/buttons), the colour page and this repository's
// Ljos.Controls RoundButton. Highlighted or checked, it is the accent
// button; the plate is QtQuick.Controls.FluentWinUI3.impl's
// ControlBackground.
// DECISION: Fluent's buttons do not shrink under a press, so the press
// scale is dropped; the fill and the text's colour say it. A checked
// button keeps its `checkedMark`, a faint ring inside the accent fill.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.RoundButton {
    id: host
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""
    readonly property bool accented: highlighted || checked
    readonly property color ink: !enabled ? (accented ? host.FluentLook.scheme.textOnAccentDisabled : host.FluentLook.scheme.textDisabled)
                                 : accented ? host.FluentLook.scheme.textOnAccentPrimary
                                 : down ? host.FluentLook.scheme.textSecondary : host.FluentLook.scheme.textPrimary

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: host.FluentLook.scheme.spacing
    spacing: host.FluentLook.scheme.spacing
    hoverEnabled: true
    font: host.FluentLook.scheme.bodyFont

    icon.width: host.FluentLook.scheme.iconSize
    icon.height: host.FluentLook.scheme.iconSize
    icon.color: ink

    contentItem: Component {
        Item {
            readonly property bool glyphShown: host.iconName.length > 0
                                               && host.display !== T.AbstractButton.TextOnly
            readonly property bool textShown: host.text.length > 0
                                              && (host.display !== T.AbstractButton.IconOnly || !glyphShown)
            // The glyph over the text, both shown: one block in the middle.
            readonly property bool under: glyphShown && textShown
                                          && host.display === T.AbstractButton.TextUnderIcon
            readonly property real start: glyphShown && !under ? glyph.width + (textShown ? host.spacing : 0) : 0
            readonly property real textTop: under ? glyph.height + host.spacing : 0
            readonly property real stacked: textTop + label.implicitHeight
            implicitWidth: under ? Math.max(glyph.width, label.implicitWidth)
                                 : start + (textShown ? label.implicitWidth : 0)
            implicitHeight: under ? stacked
                                  : Math.max(textShown ? label.implicitHeight : 0, glyphShown ? glyph.height : 0)

            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: parent.textShown && !parent.under ? (host.mirrored ? parent.width - width : 0)
                                                     : (parent.width - width) / 2
                y: parent.under ? (parent.height - parent.stacked) / 2 : (parent.height - height) / 2
                name: host.iconName
                color: host.ink
            }

            IconLabel {
                id: label
                objectName: "label"
                visible: parent.textShown || !parent.glyphShown
                x: host.mirrored ? 0 : parent.start
                y: parent.under ? (parent.height - parent.stacked) / 2 + parent.textTop : 0
                width: parent.width - parent.start
                height: parent.under ? implicitHeight : parent.height
                spacing: host.spacing
                mirrored: host.mirrored
                display: parent.glyphShown ? T.AbstractButton.TextOnly : host.display
                text: host.text
                font: host.font
                color: host.ink
            }
        }
    }

    background: Component {
        ControlBackground {
            implicitWidth: host.FluentLook.scheme.controlHeight
            implicitHeight: host.FluentLook.scheme.controlHeight
            control: host
            theme: host.FluentLook.scheme.tokens
            accent: host.accented
            radius: host.radius

            Rectangle {
                objectName: "checkedMark"
                x: 2
                y: 2
                width: parent.width - 4
                height: parent.height - 4
                radius: Math.max(0, parent.radius - 2)
                color: "transparent"
                border.width: 1
                border.color: host.FluentLook.scheme.controlStrokeOnAccentDefault
                visible: host.checked
            }

            FocusFrame {
                objectName: "focusRing"
                control: host
                theme: host.FluentLook.scheme.tokens
                radius: parent.radius
            }
        }
    }
}
