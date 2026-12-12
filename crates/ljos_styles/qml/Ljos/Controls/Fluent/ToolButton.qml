// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' tool button, with the same members, a WinUI 3 subtle
// button on a command bar: no plate until the pointer is over it or it is
// pressed, the accent when checked or highlighted. Sources: Microsoft's
// public command-bar and button pages (learn.microsoft.com/windows/apps/
// design/controls/command-bar, …/controls/buttons), the colour page and
// this repository's Ljos.Controls ToolButton. Its icon (`iconName`, one of
// the style's own, wins over `icon.source`) is drawn before its text. The
// plate is QtQuick.Controls.FluentWinUI3.impl's ControlBackground.
// DECISION: Fluent's buttons do not shrink under a press, so the press
// scale is dropped; the fill and the text's colour say it.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.ToolButton {
    id: host
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""
    readonly property bool accented: checked || highlighted
    readonly property color ink: !enabled ? (accented ? host.FluentLook.scheme.textOnAccentDisabled : host.FluentLook.scheme.textDisabled)
                                 : accented ? host.FluentLook.scheme.textOnAccentPrimary
                                 : down ? host.FluentLook.scheme.textSecondary : host.FluentLook.scheme.textPrimary

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // A square for an icon alone; a label gets a button's own side room.
    padding: host.FluentLook.scheme.spacing
    leftPadding: text.length > 0 ? 11 : host.FluentLook.scheme.spacing
    rightPadding: text.length > 0 ? 11 : host.FluentLook.scheme.spacing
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

            // The button's own icon, or its action's, as IconLabel draws
            // it, where the style's own icon is not given.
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
            subtle: !host.accented
            accent: host.accented

            FocusFrame {
                objectName: "focusRing"
                control: host
                theme: host.FluentLook.scheme.tokens
            }
        }
    }
}
