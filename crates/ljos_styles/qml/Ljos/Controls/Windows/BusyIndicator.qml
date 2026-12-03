// Ljos.Controls.Windows (docs/research/native-styles.md): BusyIndicator with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: Windows' ring of five small dots in the highlight colour chasing round a 20px circle while `running`; with reduced motion the ring pulses instead, so the wait still shows without anything turning. It fades in and out as it starts and stops, and runs no animation while it is not shown. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-progress-indicators.
import QtQuick
import QtQuick.Templates as T

T.BusyIndicator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: WindowsTheme.spacingTiny

    contentItem: Component {
        Item {
            id: ring

            implicitWidth: 20
            implicitHeight: 20
            opacity: control.running ? 1 : 0
            visible: opacity > 0

            Behavior on opacity {
                NumberAnimation { duration: WindowsTheme.fade; easing.type: Easing.OutCubic }
            }

            Item {
                id: glyph
                objectName: "glyph"
                anchors.centerIn: parent
                width: 20
                height: 20
                rotation: 0
                opacity: 1

                // The head of the chase is the first dot; the others trail
                // it, each a notch fainter.
                Repeater {
                    model: 5
                    delegate: Rectangle {
                        required property int index
                        readonly property real angle: (-90 - index * 28) * Math.PI / 180
                        width: 4
                        height: 4
                        radius: 2
                        x: glyph.width / 2 + 8 * Math.cos(angle) - width / 2
                        y: glyph.height / 2 + 8 * Math.sin(angle) - height / 2
                        color: WindowsTheme.highlight
                        opacity: 1 - index * 0.18
                    }
                }

                RotationAnimation on rotation {
                    running: ring.visible && control.visible && !WindowsTheme.reducedMotion
                    from: 0
                    to: 360
                    duration: 1600
                    loops: Animation.Infinite
                    onRunningChanged: if (!running) glyph.rotation = 0
                }
                SequentialAnimation on opacity {
                    running: ring.visible && control.visible && WindowsTheme.reducedMotion
                    loops: Animation.Infinite
                    onRunningChanged: if (!running) glyph.opacity = 1
                    NumberAnimation { to: 0.4; duration: 800; easing.type: Easing.InOutSine }
                    NumberAnimation { to: 1; duration: 800; easing.type: Easing.InOutSine }
                }
            }
        }
    }
}
