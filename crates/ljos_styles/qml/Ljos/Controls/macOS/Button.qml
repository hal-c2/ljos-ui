// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS push button, the
// API of Ljos.Controls' Button (crates/ljos_controls/qml/Ljos/Controls/
// Button.qml) so a file moves between the modules by its import alone.
// CLEAN_ROOM.md: written from https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// (its screenshots), Apple's Human Interface Guidelines ("Buttons": push
// buttons, the default button, toolbar items; "Focus and selection";
// "Color") and QtQuick/Controls/macOS/impl/README.md.
//
// DECISION: `primary` is the default button, filled with the accent and
// its text on it; `subtle` is the borderless toolbar button, a plate only
// while hovered or held; `destructive` is red text, and filled red with
// `primary`. A checked button is filled with the accent too. `filled` keeps
// Ljos.Controls' meaning (primary or destructive), `fill` is the fill the
// state asks for and `ink` the text's colour, both in macOS's colours.
// macOS does not scale a pressed button, so there is no press scale.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl
import Ljos.Controls.macOS.impl

T.Button {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    property bool primary: false
    property bool destructive: false
    property bool subtle: false
    property bool chevron: false
    property string iconName: ""
    // SwiftUI's `.controlSize` on this one button (MacOSTheme.mini …
    // MacOSTheme.extraLarge), so a row can mix sizes; unset, the theme's.
    property int controlSize: control.MacOSLook.scheme.controlSize
    // The measures at that size, as MacOSTheme.metrics gives the theme's.
    // At the theme's own size the theme's font and icon sizes stay, which
    // an app may have set.
    readonly property bool themeSized: controlSize === control.MacOSLook.scheme.controlSize
    readonly property var metrics: themeSized ? control.MacOSLook.scheme.metrics
                                   : control.MacOSLook.scheme.glass ? Aqua.glassMetrics(controlSize)
                                   : Aqua.metrics(controlSize)
    property real iconSize: themeSized ? control.MacOSLook.scheme.iconSize : metrics.iconSize
    readonly property bool filled: primary || destructive
    // How far the glass draws its edge past the box (Aqua.glassMetrics'
    // `buttonOutset`): only while the bezel is glass, which a borderless
    // button's is not unless filled.
    readonly property real glassOutset: control.MacOSLook.scheme.glass && (!subtle || primary || checked)
                                        ? metrics.buttonOutset : 0
    readonly property color fill: destructive
                                  ? (down ? Aqua.pressed(control.MacOSLook.scheme.destructive, control.MacOSLook.scheme.dark)
                                          : control.MacOSLook.scheme.destructive)
                                  : (down ? control.MacOSLook.scheme.accentPressed : control.MacOSLook.scheme.accent)
    readonly property color ink: !enabled ? control.MacOSLook.scheme.disabledControlText
                                 : primary || checked
                                   ? (destructive ? control.MacOSLook.scheme.destructiveText : control.MacOSLook.scheme.accentText)
                                 : destructive ? control.MacOSLook.scheme.destructive
                                 : subtle ? control.MacOSLook.scheme.label : control.MacOSLook.scheme.controlText

    icon.width: iconSize
    icon.height: iconSize

    // A short label is widened to "Aa"'s width at its size
    // (Aqua.glassMetrics' `buttonLabelMinWidth`, Mac round 7); the plate's
    // own minimum stays its height, so an icon alone is not widened.
    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding,
                            text.length > 0 ? metrics.buttonLabelMinWidth : 0)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    // The measured padding is from the glass's edge, `glassOutset` past
    // the box.
    horizontalPadding: metrics.buttonPadding - glassOutset
    // The icon over the text is taller than one line: half a spacing above
    // and below. One line is centred in the plate's height.
    topPadding: (contentItem && contentItem.iconOverText !== undefined
                 ? contentItem.iconOverText === true
                 : display === T.AbstractButton.TextUnderIcon) ? control.MacOSLook.scheme.spacing / 2 : 0
    bottomPadding: (contentItem && contentItem.iconOverText !== undefined
                    ? contentItem.iconOverText === true
                    : display === T.AbstractButton.TextUnderIcon) ? control.MacOSLook.scheme.spacing / 2 : 0
    spacing: 6
    hoverEnabled: true
    font.pixelSize: themeSized ? control.MacOSLook.scheme.fontSize : metrics.fontSize

    contentItem: Component {
        Item {
            id: content
            readonly property bool hasIcon: control.iconName.length > 0 || picture.implicitWidth > 0
            // Text that draws something once its mnemonic markers are gone.
            readonly property bool hasLabel: control.text.indexOf("&&") >= 0
                                             || control.text.split("&").join("").length > 0
            readonly property bool showsIcon: hasIcon && (control.display !== T.AbstractButton.TextOnly || !hasLabel)
            readonly property bool showsText: hasLabel && (control.display !== T.AbstractButton.IconOnly || !hasIcon)
            readonly property bool under: control.display === T.AbstractButton.TextUnderIcon
            readonly property bool iconOverText: under && showsIcon && showsText
            readonly property bool glyphShown: control.iconName.length > 0 && showsIcon
            readonly property bool pictureShown: control.iconName.length === 0 && showsIcon && picture.implicitWidth > 0
            readonly property Item mark: glyphShown ? glyph : pictureShown ? picture : null
            readonly property real textWidth: showsText ? label.implicitWidth : 0
            readonly property real textHeight: showsText ? label.implicitHeight : 0
            readonly property real start: mark && !under ? mark.width + (showsText ? control.spacing : 0) : 0
            readonly property real end: control.chevron ? control.spacing + more.width : 0
            readonly property real textTop: mark && under ? mark.height + (showsText ? control.spacing : 0) : 0
            readonly property real stacked: textTop + textHeight
            implicitWidth: (under ? Math.max(mark ? mark.width : 0, textWidth) : start + textWidth) + end
            implicitHeight: under ? stacked : Math.max(textHeight, mark ? mark.height : 0)

            Icon {
                id: glyph
                objectName: "glyph"
                visible: parent.glyphShown
                x: parent.under || !parent.showsText
                   ? (control.mirrored ? parent.end : 0) + (parent.width - parent.end - width) / 2
                   : control.mirrored ? parent.width - width : 0
                y: parent.under ? (parent.height - parent.stacked) / 2 : (parent.height - height) / 2
                name: control.iconName
                size: control.iconSize
                color: control.ink
            }

            IconLabel {
                id: picture
                objectName: "picture"
                visible: parent.pictureShown
                x: parent.under || !parent.showsText
                   ? (control.mirrored ? parent.end : 0) + (parent.width - parent.end - width) / 2
                   : control.mirrored ? parent.width - width : 0
                y: parent.under ? (parent.height - parent.stacked) / 2 : (parent.height - height) / 2
                color: control.ink
            }
            // Where the picture would not be shown it loads nothing.
            Binding {
                target: picture
                property: "icon.source"
                value: ""
                when: control.iconName.length > 0
                      || control.display === T.AbstractButton.TextOnly && content.hasLabel
            }

            IconLabel {
                id: label
                objectName: "label"
                visible: parent.showsText
                x: control.mirrored ? parent.end : parent.start
                y: parent.under ? (parent.height - parent.stacked) / 2 + parent.textTop : 0
                width: parent.width - parent.start - parent.end
                height: parent.under ? parent.textHeight : parent.height
                icon.name: ""
                icon.source: ""
                text: control.text
                font: control.font
                color: control.ink
                mirrored: control.mirrored
                alignment: (parent.under || !parent.mark && !control.chevron ? Qt.AlignHCenter : Qt.AlignLeft)
                           | Qt.AlignVCenter
            }

            Icon {
                id: more
                objectName: "more"
                visible: control.chevron
                x: control.mirrored ? 0 : parent.width - width
                y: (parent.height - height) / 2
                name: "chevron-down"
                size: control.MacOSLook.scheme.iconSizeSmall
                color: control.primary || control.checked ? control.ink
                       : control.enabled ? control.MacOSLook.scheme.secondaryLabel : control.MacOSLook.scheme.disabledControlText
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: control.metrics.buttonMinWidth
            implicitHeight: control.metrics.buttonHeight
            opacity: control.enabled ? 1 : 0.5

            // The borderless button's hover plate.
            Rectangle {
                anchors.fill: parent
                radius: control.metrics.buttonRadius
                color: control.MacOSLook.scheme.quaternaryLabel
                visible: control.subtle && control.hovered && !control.down
                         && !control.primary && !control.checked
            }
            Bezel {
                anchors.fill: parent
                look: control.MacOSLook.scheme
                radius: control.metrics.buttonRadius
                down: control.down
                filled: control.primary || control.checked
                fillColor: control.destructive ? control.MacOSLook.scheme.destructive : control.MacOSLook.scheme.accent
                borderless: control.subtle
                hovered: control.hovered
                focusShown: control.visualFocus
                // Liquid Glass draws a large or extra large button as a
                // capsule, smaller ones as rounded rectangles
                // (docs/research/liquid-glass.md §5; Aqua.glassMetrics).
                capsule: control.metrics.capsule
                outset: control.glassOutset
                pressX: control.pressX
                pressY: control.pressY
            }
        }
    }
}
