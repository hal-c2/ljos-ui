// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS switch, the API of
// Ljos.Controls' Switch. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Toggles", "Focus and selection"; "Color").
// A 38×22 capsule (the HIG switch): the accent when on, a well when off,
// a white knob that slides, at once under reduced motion, where the
// capsule's colour still fades so the change shows. SwitchMark times it.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.Switch {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    // As tall as its text and a small inset: a list of options stays dense.
    padding: MacOSTheme.spacingSmall
    spacing: 6
    hoverEnabled: true
    font.pixelSize: MacOSTheme.fontSize

    indicator: Component {
        SwitchMark {
            x: control.text.length > 0
               ? (control.mirrored ? control.width - width - control.rightPadding : control.leftPadding)
               : control.leftPadding + (control.availableWidth - width) / 2
            y: control.topPadding + (control.availableHeight - height) / 2
            implicitWidth: MacOSTheme.metrics.switchWidth
            implicitHeight: MacOSTheme.metrics.switchHeight
            look: MacOSTheme
            checked: control.checked
            down: control.down
            focusShown: control.visualFocus
            dimmed: !control.enabled
            mirrored: control.mirrored
            // Follows a drag of the knob, as the template reports it.
            position: control.position
        }
    }

    // The label never highlights: it is the control's text, not the mark's.
    contentItem: Component {
        Item {
            property alias text: label.text
            property alias font: label.font
            property alias color: label.color

            implicitWidth: label.implicitWidth + label.gap
            implicitHeight: label.implicitHeight

            Text {
                id: label
                objectName: "label"
                readonly property real gap: control.indicator
                                            ? control.indicator.width + control.spacing : 0
                x: control.mirrored ? 0 : gap
                width: parent.width - gap
                height: parent.height
                text: control.text
                font: control.font
                color: control.enabled ? MacOSTheme.label : MacOSTheme.disabledControlText
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                // A label inherits no mirroring from its control unless an
                // app says childrenInherit, so its side is set from the control's.
                horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }
    }
}
