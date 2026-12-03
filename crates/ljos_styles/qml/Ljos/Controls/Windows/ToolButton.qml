// Ljos.Controls.Windows (docs/research/native-styles.md): ToolButton with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a flat toolbar button with no face until the pointer is over it, it is pressed or checked. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-toolbars.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import Ljos.Design
import Ljos.Controls.Windows.impl

T.ToolButton {
    id: host
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // Toolbar buttons are tighter than push buttons (cmd-toolbars).
    padding: WindowsTheme.spacingTiny
    leftPadding: WindowsTheme.spacingSmall
    rightPadding: WindowsTheme.spacingSmall
    spacing: WindowsTheme.spacingSmall
    hoverEnabled: true

    icon.width: WindowsTheme.iconSize
    icon.height: WindowsTheme.iconSize
    icon.color: enabled ? WindowsTheme.buttonText : WindowsTheme.grayText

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
                color: host.enabled ? WindowsTheme.buttonText : WindowsTheme.grayText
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
                color: host.enabled ? WindowsTheme.buttonText : WindowsTheme.grayText
            }
        }
    }

    background: Component {
        ButtonFace {
            control: host
            flat: true
            // `highlighted` shows the face as a hovered one does.
            hovered: host.enabled && (host.hovered || host.highlighted)
            Item {
                objectName: "focusRing"
                visible: host.visualFocus
            }
        }
    }
}
