// The Windows style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the DoubleSpinBox page on doc.qt.io and Microsoft's spin control guidelines
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-spin-controls).
// A text box with the number left-aligned and, at its right, an up-down
// pair of 17-pixel buttons, one above the other, each half the height.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.DoubleSpinBox {
    // Not `control`: inside a part's component that names the part's
    // own property, which the Windows parts have.
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentItem.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             up.implicitIndicatorHeight, down.implicitIndicatorHeight)

    // Segoe UI 9 pt at 96 dpi; the family is the platform's.
    font.pixelSize: WindowsStyle.fontSize

    // Both steps are in a strip at one side, inside the 1-pixel edge.
    padding: 1
    leftPadding: padding + 3 + (host.mirrored ? WindowsStyle.spinButtonWidth : 0)
    rightPadding: padding + 3 + (host.mirrored ? 0 : WindowsStyle.spinButtonWidth)

    // Above the buttons, so that a press on the number is the number's.
    contentItem: Component {
        TextInput {
            z: 2
            text: host.displayText

            font: host.font
            color: host.enabled ? WindowsStyle.fieldText(host.palette) : WindowsStyle.grayText(host.palette)
            selectionColor: WindowsStyle.highlight(host.palette)
            selectedTextColor: WindowsStyle.highlightedText(host.palette)
            horizontalAlignment: Qt.AlignLeft
            verticalAlignment: Qt.AlignVCenter

            readOnly: !host.editable
            validator: host.validator
            inputMethodHints: host.inputMethodHints

            // The box speaks for its number: one thing with a value, a name
            // and steps, and not a nameless field inside it.
            Accessible.ignored: true
        }
    }

    up.indicator: Component {
        ArrowButton {
            x: host.mirrored ? 1 : host.width - width - 1
            y: 1
            width: WindowsStyle.spinButtonWidth
            height: Math.floor((host.height - 2) / 2)
            implicitWidth: WindowsStyle.spinButtonWidth
            implicitHeight: 11
            control: host
            direction: Qt.UpArrow
            raised: true
            hovered: host.up.hovered
            pressed: host.up.pressed
            live: host.enabled
        }
    }

    down.indicator: Component {
        ArrowButton {
            x: host.mirrored ? 1 : host.width - width - 1
            y: host.height - 1 - height
            width: WindowsStyle.spinButtonWidth
            height: Math.floor((host.height - 2) / 2)
            implicitWidth: WindowsStyle.spinButtonWidth
            implicitHeight: 11
            control: host
            direction: Qt.DownArrow
            raised: true
            hovered: host.down.hovered
            pressed: host.down.pressed
            live: host.enabled
        }
    }

    background: Component {
        FieldFrame {
            implicitWidth: 80
            control: host
        }
    }
}
