// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' list row, with the same members, drawn as a row of a
// WinUI 3 list. Sources: Microsoft's public WinUI 3 list view page
// (learn.microsoft.com/windows/apps/design/controls/listview-and-gridview)
// and colour documentation: a row 32 px tall in a 4 px inset plate, none at
// rest, SubtleFillColorSecondary under the pointer, Tertiary held down,
// 12 px of padding at its sides. The row's icon (`iconName`, one of the
// style's own, wins over `icon.source`) is before its text.
// DECISION: the highlighted row and the one the keys are on have the plate
// under the pointer's, not a ring: WinUI marks list rows with the plate and
// the pill, and a row's own ring would be cut by its neighbours.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.ItemDelegate {
    id: host
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    // The plate is inset 4 px at its sides and 2 above and below, so the
    // row asks for 36 and the plate is a control's 32.
    leftInset: 4
    rightInset: 4
    topInset: 2
    bottomInset: 2
    padding: host.FluentLook.scheme.spacingSmall
    leftPadding: 16
    rightPadding: 16
    spacing: host.FluentLook.scheme.spacing
    hoverEnabled: true
    font: host.FluentLook.scheme.bodyFont

    icon.width: host.FluentLook.scheme.iconSize
    icon.height: host.FluentLook.scheme.iconSize
    icon.color: enabled ? host.FluentLook.scheme.textPrimary : host.FluentLook.scheme.textDisabled

    contentItem: Component {
        Item {
            readonly property bool glyphShown: host.iconName.length > 0
                                               && host.display !== T.AbstractButton.TextOnly
            // The glyph over the text, both shown: one block in the middle.
            readonly property bool under: glyphShown && host.text.length > 0
                                          && host.display === T.AbstractButton.TextUnderIcon
            readonly property real start: glyphShown && !under ? glyph.width + host.spacing : 0
            readonly property real textTop: under ? glyph.height + host.spacing : 0
            readonly property real stacked: textTop + label.implicitHeight
            implicitWidth: under ? Math.max(glyph.width, label.implicitWidth) : start + label.implicitWidth
            implicitHeight: under ? stacked : Math.max(label.implicitHeight, glyphShown ? glyph.height : 0)

            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: parent.under ? (parent.width - width) / 2 : host.mirrored ? parent.width - width : 0
                y: parent.under ? (parent.height - parent.stacked) / 2 : (parent.height - height) / 2
                name: host.iconName
                color: host.enabled ? host.FluentLook.scheme.textPrimary : host.FluentLook.scheme.textDisabled
            }

            // The row's own icon, or its action's, as IconLabel draws it,
            // where the style's own icon is not given.
            IconLabel {
                id: label
                objectName: "label"
                x: host.mirrored ? 0 : parent.start
                y: parent.under ? (parent.height - parent.stacked) / 2 + parent.textTop : 0
                width: parent.width - parent.start
                height: parent.under ? implicitHeight : parent.height
                spacing: host.spacing
                mirrored: host.mirrored
                display: parent.glyphShown && (host.display === T.AbstractButton.TextBesideIcon || parent.under)
                         ? T.AbstractButton.TextOnly : host.display
                alignment: host.display === T.AbstractButton.IconOnly
                           || host.display === T.AbstractButton.TextUnderIcon
                           ? Qt.AlignCenter : Qt.AlignLeft | Qt.AlignVCenter
                text: host.text
                font: host.font
                color: host.enabled ? host.FluentLook.scheme.textPrimary : host.FluentLook.scheme.textDisabled
            }
        }
    }

    background: Component {
        SubtleBackground {
            implicitWidth: 120
            implicitHeight: host.FluentLook.scheme.controlHeight
            control: host
            theme: host.FluentLook.scheme.tokens
            highlighted: host.highlighted || host.visualFocus
            showPill: false
        }
    }
}
