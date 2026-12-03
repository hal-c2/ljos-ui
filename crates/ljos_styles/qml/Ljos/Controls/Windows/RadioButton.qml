// Ljos.Controls.Windows (docs/research/native-styles.md): RadioButton with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a 13px circle on the field colour with a dot when chosen, 5px to the text, and the dotted focus rectangle around the text. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-radio-buttons.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.RadioButton {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    padding: 1
    spacing: WindowsTheme.spacingSmall
    hoverEnabled: true

    indicator: Component {
        RadioIndicator {
            control: host
            x: host.text.length > 0
               ? (host.mirrored ? host.width - width - host.rightPadding : host.leftPadding)
               : host.leftPadding + (host.availableWidth - width) / 2
            y: host.topPadding + (host.availableHeight - height) / 2
            // The circle draws its own dot; this keeps the name it is found by.
            Item {
                objectName: "dot"
                visible: host.checked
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
