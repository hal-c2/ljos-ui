// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS check box, the API of
// Ljos.Controls' CheckBox. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Toggles", "Focus and selection"; "Color").
// A 14-point square, the accent with a check (or a dash
// when partly checked) once marked; the label never highlights.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.CheckBox {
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
        CheckMark {
            x: control.text.length > 0
               ? (control.mirrored ? control.width - width - control.rightPadding : control.leftPadding)
               : control.leftPadding + (control.availableWidth - width) / 2
            y: control.topPadding + (control.availableHeight - height) / 2
            implicitWidth: MacOSTheme.metrics.checkBox
            implicitHeight: MacOSTheme.metrics.checkBox
            look: MacOSTheme
            checkState: control.checkState
            down: control.down
            focusShown: control.visualFocus
            dimmed: !control.enabled
            radius: MacOSTheme.metrics.checkRadius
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
