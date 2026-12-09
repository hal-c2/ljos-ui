// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// and the page of DelayButton) and Apple's Human Interface Guidelines
// ("Buttons", "Focus and selection").
//
// Qt's macOS style has no DelayButton and borrows Fusion's; Ljós draws it
// as `Ljos.Controls.macOS`' does: a push button whose accent fill grows
// from the start with `progress` while it is held (with reduced motion it
// still is the time held); once it has acted (`checked`) it is filled
// whole, as a default button is. The text over the growing fill switches
// to `accentText` as the fill passes the middle.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.DelayButton {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    // macOS 26's measures while Liquid Glass is on (Aqua.glassMetrics).
    readonly property var metrics: look.glass ? Aqua.glassMetrics(Aqua.regular) : Aqua.metrics(Aqua.regular)
    readonly property color ink: !enabled ? look.disabledControlText
                                 : checked || progress > 0.5 ? look.accentText
                                 : look.controlText

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    horizontalPadding: metrics.buttonPadding
    font.pixelSize: metrics.fontSize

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
            implicitHeight: control.metrics.buttonHeight
            opacity: control.enabled ? 1 : 0.5

            Bezel {
                anchors.fill: parent
                look: control.look
                radius: control.metrics.buttonRadius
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
                    radius: control.metrics.buttonRadius
                    color: control.look.accent
                }
            }
        }
    }
}
