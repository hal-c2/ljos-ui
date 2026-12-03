// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS round button, the
// API of Ljos.Controls' RoundButton. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Buttons": the circular button; "Focus and
// selection"). Highlighted or checked, it is filled with the accent.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.RoundButton {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""
    readonly property color ink: !enabled ? MacOSTheme.disabledControlText
                                 : highlighted || checked ? MacOSTheme.accentText
                                 : MacOSTheme.controlText

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // The icon with 5 points round it, as the HIG's circular button has.
    padding: 5
    spacing: MacOSTheme.spacingSmall + 2
    hoverEnabled: true
    font.pixelSize: MacOSTheme.fontSize

    icon.width: MacOSTheme.iconSize
    icon.height: MacOSTheme.iconSize
    icon.color: ink

    contentItem: Component {
        Item {
            readonly property bool glyphShown: control.iconName.length > 0
                                               && control.display !== T.AbstractButton.TextOnly
            readonly property bool textShown: control.text.length > 0
                                              && (control.display !== T.AbstractButton.IconOnly || !glyphShown)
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
            implicitWidth: MacOSTheme.metrics.buttonHeight
            implicitHeight: MacOSTheme.metrics.buttonHeight
            opacity: control.enabled ? 1 : 0.5
            Bezel {
                anchors.fill: parent
                look: MacOSTheme
                // Half its height unless the app says otherwise.
                radius: control.radius > 0 ? control.radius : Math.min(width, height) / 2
                down: control.down
                filled: control.highlighted || control.checked
                focusShown: control.visualFocus
            }
        }
    }
}
