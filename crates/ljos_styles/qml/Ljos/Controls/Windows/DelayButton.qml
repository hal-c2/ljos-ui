// Ljos.Controls.Windows (docs/research/native-styles.md): DelayButton with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a push button face with a bar in the highlight filling along its foot while it is held. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-command-buttons.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.DelayButton {
    id: host
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    readonly property color ink: !enabled ? WindowsTheme.grayText
                                 : checked ? WindowsTheme.highlightedText : WindowsTheme.buttonText

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 2
    leftPadding: WindowsTheme.spacing + 1
    rightPadding: WindowsTheme.spacing + 1
    hoverEnabled: true

    contentItem: Component {
        Text {
            objectName: "label"
            text: host.text
            font: host.font
            color: host.ink
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
    }

    background: Component {
        ButtonFace {
            control: host
            implicitWidth: 80
            // Once it has acted it is the highlight, so the text's colour
            // above is the one on it; ButtonFace would tint a checked face
            // only lightly.
            color: host.checked && host.enabled ? WindowsTheme.highlight
                   : host.down ? WindowsTheme.buttonPressed
                   : host.hovered ? WindowsTheme.buttonHover : WindowsTheme.buttonFace

            Rectangle {
                objectName: "held"
                readonly property real inset: 3
                x: host.mirrored ? parent.width - inset - width : inset
                y: parent.height - height - 2
                width: host.progress * (parent.width - 2 * inset)
                height: 3
                color: WindowsTheme.highlight
                visible: !host.checked && host.progress > 0
            }
            Item {
                objectName: "focusRing"
                visible: host.visualFocus
            }
        }
    }
}
