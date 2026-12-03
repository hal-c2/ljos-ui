// Ljos.Controls.Windows (docs/research/native-styles.md): ItemDelegate with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a 22px list row, the hovered one on the hover fill, the highlighted one in the highlight colour with its text in the highlighted text colour, a dotted focus rectangle for the keys. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-list-views.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.ItemDelegate {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""
    readonly property color ink: !enabled ? WindowsTheme.grayText
                                 : highlighted ? WindowsTheme.highlightedText : WindowsTheme.windowText

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    // 8 across; 3 down so one line of text makes the 22px row (menuItemHeight).
    padding: 3
    leftPadding: WindowsTheme.spacing + 1
    rightPadding: WindowsTheme.spacing + 1
    spacing: WindowsTheme.spacing
    hoverEnabled: true

    icon.width: WindowsTheme.iconSize
    icon.height: WindowsTheme.iconSize
    icon.color: ink

    contentItem: Component {
        Item {
            readonly property bool glyphShown: control.iconName.length > 0
                                               && control.display !== T.AbstractButton.TextOnly
            // The glyph over the text, both shown: one block in the middle.
            readonly property bool under: glyphShown && control.text.length > 0
                                          && control.display === T.AbstractButton.TextUnderIcon
            readonly property real start: glyphShown && !under ? glyph.width + control.spacing : 0
            readonly property real textTop: under ? glyph.height + control.spacing : 0
            readonly property real stacked: textTop + label.implicitHeight
            implicitWidth: under ? Math.max(glyph.width, label.implicitWidth) : start + label.implicitWidth
            implicitHeight: under ? stacked : Math.max(label.implicitHeight, glyphShown ? glyph.height : 0)

            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: parent.under ? (parent.width - width) / 2 : control.mirrored ? parent.width - width : 0
                y: parent.under ? (parent.height - parent.stacked) / 2 : (parent.height - height) / 2
                name: control.iconName
                color: control.ink
            }

            // The row's own icon, or its action's, as IconLabel draws it,
            // where the style's own icon is not given.
            IconLabel {
                id: label
                objectName: "label"
                x: control.mirrored ? 0 : parent.start
                y: parent.under ? (parent.height - parent.stacked) / 2 + parent.textTop : 0
                width: parent.width - parent.start
                height: parent.under ? implicitHeight : parent.height
                spacing: control.spacing
                mirrored: control.mirrored
                display: parent.glyphShown && (control.display === T.AbstractButton.TextBesideIcon || parent.under)
                         ? T.AbstractButton.TextOnly : control.display
                alignment: control.display === T.AbstractButton.IconOnly
                           || control.display === T.AbstractButton.TextUnderIcon
                           ? Qt.AlignCenter : Qt.AlignLeft | Qt.AlignVCenter
                text: control.text
                font: control.font
                color: control.ink
            }
        }
    }

    background: Component {
        Rectangle {
            implicitWidth: 120
            implicitHeight: WindowsTheme.menuItemHeight
            radius: WindowsTheme.radius
            color: !control.enabled ? "transparent"
                   : control.highlighted ? WindowsTheme.highlight
                   : control.down || control.hovered ? WindowsTheme.hoverFill : "transparent"
            // The keys' place is the dotted rectangle, as in a Windows list.
            FocusFrame {
                objectName: "focusRing"
                inset: 1
                border.color: control.highlighted ? WindowsTheme.highlightedText : WindowsTheme.focus
                visible: control.visualFocus
            }
        }
    }
}
