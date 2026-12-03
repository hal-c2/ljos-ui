// Ljos.Controls.Windows (docs/research/native-styles.md): SpinBox with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a text field with a 17px up/down arrow pair stacked at its right edge. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-spin-controls.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.SpinBox {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentItem.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             up.implicitIndicatorHeight, down.implicitIndicatorHeight)

    // The text keeps 4px from the field's edge (ctrl-text-boxes); the
    // buttons are the 17px pair inside the edge's 1px.
    padding: 0
    leftPadding: host.mirrored ? WindowsTheme.spinButtonWidth + 1 : 5
    rightPadding: host.mirrored ? 5 : WindowsTheme.spinButtonWidth + 1
    hoverEnabled: true

    // Above the buttons, so that a press on the number is the number's.
    contentItem: Component {
        TextInput {
            z: 2
            text: host.displayText
            font: host.font
            color: host.enabled ? WindowsTheme.fieldText : WindowsTheme.grayText
            selectionColor: WindowsTheme.highlight
            selectedTextColor: WindowsTheme.highlightedText
            horizontalAlignment: Qt.AlignLeft
            verticalAlignment: Qt.AlignVCenter
            readOnly: !host.editable
            validator: host.validator
            inputMethodHints: host.inputMethodHints
        }
    }

    // Each button is half the field's inside height; the box says whether
    // it can step (a reversed range, a wrapping one), which `live` shows.
    up.indicator: Component {
        ArrowButton {
            objectName: "increase"
            x: host.mirrored ? 1 : host.width - width - 1
            y: 1
            implicitWidth: WindowsTheme.spinButtonWidth
            width: WindowsTheme.spinButtonWidth
            height: Math.floor((host.height - 2) / 2)
            direction: Qt.UpArrow
            raised: true
            hovered: host.up.hovered
            pressed: host.up.pressed
            live: host.enabled && parent.enabled
        }
    }

    down.indicator: Component {
        ArrowButton {
            objectName: "decrease"
            x: host.mirrored ? 1 : host.width - width - 1
            y: host.height - height - 1
            implicitWidth: WindowsTheme.spinButtonWidth
            width: WindowsTheme.spinButtonWidth
            height: Math.floor((host.height - 2) / 2)
            direction: Qt.DownArrow
            raised: true
            hovered: host.down.hovered
            pressed: host.down.pressed
            live: host.enabled && parent.enabled
        }
    }

    background: Component {
        FieldFrame {
            implicitWidth: 120
            control: host
        }
    }
}
