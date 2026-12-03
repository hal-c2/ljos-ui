// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// and the page of this control) and Apple's Human Interface Guidelines
// ("Buttons": circular buttons; "Focus and selection"). The look is the spec in impl/README.md.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.macOS.impl
import QtQuick.Templates as T

T.RoundButton {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property var metrics: Aqua.metrics(Aqua.regular)
    readonly property bool filled: control.checked || control.highlighted

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // 21 high, or the icon with 5 round it.
    horizontalPadding: 5
    verticalPadding: 2
    spacing: 6

    icon.width: metrics.iconSize
    icon.height: metrics.iconSize

    contentItem: Component {
        IconLabel {
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            text: control.text
            font: control.font
            color: !control.enabled ? control.look.disabledControlText
                 : control.filled ? control.look.accentText
                 : control.flat && !control.down ? control.look.label
                 : control.look.controlText
        }
    }

    background: Component {
        Item {
            implicitWidth: control.metrics.buttonHeight
            implicitHeight: control.metrics.buttonHeight
            opacity: control.enabled ? 1 : 0.5

            Bezel {
                width: parent.width
                height: parent.height
                look: control.look
                radius: Math.min(width, height) / 2
                down: control.down
                filled: control.filled
                borderless: control.flat
                hovered: control.hovered
                focusShown: control.visualFocus
            }
        }
    }
}
