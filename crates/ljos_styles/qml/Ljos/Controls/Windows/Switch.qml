// Ljos.Controls.Windows (docs/research/native-styles.md): Switch with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: Windows has no classic switch, so it is the Windows 10 toggle: a 40x20 pill in a 1px text-colour edge, off a field with a small knob at the left, on the highlight with the knob at the right; the dotted focus rectangle is around the text. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-check-boxes.
import QtQuick
import QtQuick.Templates as T
import Ljos.Design
import Ljos.Controls.Windows.impl

T.Switch {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    padding: 1
    spacing: WindowsTheme.spacing
    hoverEnabled: true

    indicator: Component {
        Rectangle {
            implicitWidth: 40
            implicitHeight: 20
            x: control.text.length > 0
               ? (control.mirrored ? control.width - width - control.rightPadding : control.leftPadding)
               : control.leftPadding + (control.availableWidth - width) / 2
            y: control.topPadding + (control.availableHeight - height) / 2
            radius: height / 2
            color: !control.enabled ? WindowsTheme.disabledFace
                   : control.checked ? WindowsTheme.highlight : WindowsTheme.field
            border.width: control.checked && control.enabled ? 0 : 1
            border.color: control.enabled ? WindowsTheme.windowText : WindowsTheme.disabledBorder
            // Fades, so that with reduced motion, where the knob is at its
            // end at once, the change still shows as it happens.
            Behavior on color {
                ColorAnimation { duration: Motion.moveSmall; easing.type: Easing.OutCubic }
            }

            Rectangle {
                objectName: "thumb"
                x: 5 + control.visualPosition * (parent.width - width - 10)
                y: (parent.height - height) / 2
                width: 10
                height: width
                radius: width / 2
                color: !control.enabled ? WindowsTheme.grayText
                       : control.checked ? WindowsTheme.highlightedText : WindowsTheme.windowText

                Behavior on x {
                    NumberAnimation {
                        duration: WindowsTheme.reducedMotion ? 0 : Motion.moveSmall
                        easing.type: Easing.OutCubic
                    }
                }
            }
        }
    }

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
                color: control.enabled ? WindowsTheme.windowText : WindowsTheme.grayText
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                // A label inherits no mirroring from its control unless an
                // app says childrenInherit, so its side is set from the control's.
                horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
            }

            // Windows draws the focus rectangle around the text, not the
            // box (ctrl-check-boxes / ctrl-radio-buttons), one pixel out
            // from the text's own extent.
            FocusFrame {
                objectName: "focusRing"
                inset: -1
                visible: control.visualFocus
                x: (control.mirrored ? label.x + label.width - label.contentWidth : label.x) - 1
                y: (parent.height - label.contentHeight) / 2 - 1
                width: label.contentWidth + 2
                height: label.contentHeight + 2
            }
        }
    }
}
