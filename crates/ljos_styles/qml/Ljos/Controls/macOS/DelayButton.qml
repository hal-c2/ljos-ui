// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS delay button, the
// API of Ljos.Controls' DelayButton. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Buttons", "Focus and selection").
//
// DECISION: a push button whose accent fill grows from the start with
// `progress` while it is held (the template moves it, and with reduced
// motion it still is the time held); once it has acted (`checked`) it is
// filled whole, as a default button is. The text over the growing fill
// switches to `accentText` as the fill passes the middle.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.DelayButton {
    id: control
    // WAI-ARIA's button pattern: Return and Enter press it as Space does.
    pressesOnEnter: true

    readonly property color ink: !enabled ? MacOSTheme.disabledControlText
                                 : checked || progress > 0.5 ? MacOSTheme.accentText
                                 : MacOSTheme.controlText

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    horizontalPadding: MacOSTheme.metrics.buttonPadding
    hoverEnabled: true
    font.pixelSize: MacOSTheme.fontSize

    contentItem: Component {
        Text {
            objectName: "label"
            text: control.text
            font: control.font
            color: control.ink
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
    }

    background: Component {
        Item {
            id: plate
            implicitWidth: 80
            implicitHeight: MacOSTheme.metrics.buttonHeight
            opacity: control.enabled ? 1 : 0.5

            Bezel {
                anchors.fill: parent
                look: MacOSTheme
                radius: MacOSTheme.metrics.buttonRadius
                down: control.down
                filled: control.checked
                focusShown: control.visualFocus
            }
            // The fill that grows, inside the plate's rounded corners.
            Item {
                objectName: "held"
                x: control.mirrored ? parent.width - width : 0
                width: control.progress * parent.width
                height: parent.height
                clip: true
                visible: !control.checked && control.progress > 0
                Rectangle {
                    x: control.mirrored ? parent.width - plate.width : 0
                    width: plate.width
                    height: plate.height
                    radius: MacOSTheme.metrics.buttonRadius
                    color: MacOSTheme.accent
                }
            }
        }
    }
}
