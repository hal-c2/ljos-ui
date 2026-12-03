// Ljos.Controls.Windows (docs/research/native-styles.md): CheckBox with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a 13px square box on the field colour with a tick, 5px to the text, and the dotted focus rectangle around the text. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-check-boxes.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.CheckBox {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    // A row is as tall as its text (17px, vis-layout), so a list of
    // options stays dense.
    padding: 1
    spacing: WindowsTheme.spacingSmall
    hoverEnabled: true

    indicator: Component {
        CheckIndicator {
            control: host
            checkState: host.checkState
            x: host.text.length > 0
               ? (host.mirrored ? host.width - width - host.rightPadding : host.leftPadding)
               : host.leftPadding + (host.availableWidth - width) / 2
            y: host.topPadding + (host.availableHeight - height) / 2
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
                readonly property real gap: host.indicator
                                            ? host.indicator.width + host.spacing : 0
                x: host.mirrored ? 0 : gap
                width: parent.width - gap
                height: parent.height
                text: host.text
                font: host.font
                color: host.enabled ? WindowsTheme.windowText : WindowsTheme.grayText
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                // A label inherits no mirroring from its control unless an
                // app says childrenInherit, so its side is set from the control's.
                horizontalAlignment: host.mirrored ? Text.AlignRight : Text.AlignLeft
            }

            // Windows draws the focus rectangle around the text, not the
            // box (ctrl-check-boxes / ctrl-radio-buttons), one pixel out
            // from the text's own extent.
            FocusFrame {
                objectName: "focusRing"
                inset: -1
                visible: host.visualFocus
                x: (host.mirrored ? label.x + label.width - label.contentWidth : label.x) - 1
                y: (parent.height - label.contentHeight) / 2 - 1
                width: label.contentWidth + 2
                height: label.contentHeight + 2
            }
        }
    }
}
