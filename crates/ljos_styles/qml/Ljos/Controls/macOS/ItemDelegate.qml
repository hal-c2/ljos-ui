// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS list row, the API
// of Ljos.Controls' ItemDelegate. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Lists and tables", "Focus and selection").
//
// DECISION: a row 24 high with 10 points at each side; a highlighted row
// is `selectedContentBackground` with `selectedText`, a row under the
// pointer or held `quaternaryLabel`. The keys' row has an accent edge
// inside, so it is not told by its fill alone.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.ItemDelegate {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property string iconName: ""
    readonly property color ink: !enabled ? MacOSTheme.disabledControlText
                                 : highlighted ? MacOSTheme.selectedText : MacOSTheme.label
    readonly property color iconInk: !enabled ? MacOSTheme.disabledControlText
                                     : highlighted ? MacOSTheme.selectedText : MacOSTheme.secondaryLabel

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    padding: 0
    leftPadding: 10
    rightPadding: 10
    spacing: MacOSTheme.spacing
    hoverEnabled: true
    font.pixelSize: MacOSTheme.fontSize

    icon.width: MacOSTheme.iconSize
    icon.height: MacOSTheme.iconSize
    icon.color: iconInk

    contentItem: Component {
        Item {
            readonly property bool glyphShown: control.iconName.length > 0
                                               && control.display !== T.AbstractButton.TextOnly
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
                color: control.iconInk
            }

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
            implicitHeight: 24
            radius: MacOSTheme.menuItemRadius
            color: control.highlighted ? MacOSTheme.selectedContentBackground
                   : control.down || control.hovered ? MacOSTheme.quaternaryLabel
                   : "transparent"

            FocusRing {
                shapeRadius: MacOSTheme.menuItemRadius
                ringColor: MacOSTheme.keyboardFocusIndicator
                shown: control.visualFocus
            }
        }
    }
}
