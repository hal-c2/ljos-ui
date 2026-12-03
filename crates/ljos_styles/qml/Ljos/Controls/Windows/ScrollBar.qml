// Ljos.Controls.Windows (docs/research/native-styles.md): ScrollBar with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a 17px bar with an arrow button at each end and a thumb between them on the scroll track. It shows whenever its policy is AlwaysOn or the content overflows, and never fades; `active` and `interactive` are kept for the API but change nothing here. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-scroll-bars.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.ScrollBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // The thumb runs between the arrow buttons: 17px of room at each end
    // along the bar, none across it.
    padding: 0
    leftPadding: horizontal ? WindowsTheme.scrollBarSize : 0
    rightPadding: horizontal ? WindowsTheme.scrollBarSize : 0
    topPadding: vertical ? WindowsTheme.scrollBarSize : 0
    bottomPadding: vertical ? WindowsTheme.scrollBarSize : 0
    hoverEnabled: true
    // Classic bars are there while there is something to scroll, with no
    // fade between the notches of a wheel.
    visible: control.policy !== T.ScrollBar.AlwaysOff
             && (control.policy === T.ScrollBar.AlwaysOn || control.size < 1.0)
    // A thumb is never shorter than the bar is thick.
    minimumSize: orientation === Qt.Horizontal ? height / width : width / height

    // The thumb is inset 2px across the bar; along it, it lies against
    // the arrow buttons as the template places it.
    contentItem: Component {
        Item {
            implicitWidth: WindowsTheme.scrollBarSize
            implicitHeight: WindowsTheme.scrollBarSize

            Rectangle {
                objectName: "thumb"
                anchors.fill: parent
                anchors.leftMargin: control.horizontal ? 0 : 2
                anchors.rightMargin: control.horizontal ? 0 : 2
                anchors.topMargin: control.horizontal ? 2 : 0
                anchors.bottomMargin: control.horizontal ? 2 : 0
                color: control.pressed ? WindowsTheme.scrollThumbPressed
                       : control.hovered ? WindowsTheme.scrollThumbHover : WindowsTheme.scrollThumb
            }
        }
    }

    // The track and the two arrow buttons, which step the way the keys do
    // and go on stepping while held.
    background: Component {
        Item {
            implicitWidth: WindowsTheme.scrollBarSize
            implicitHeight: WindowsTheme.scrollBarSize

            Rectangle {
                anchors.fill: parent
                color: WindowsTheme.scrollTrack
            }

            ArrowButton {
                id: startButton
                x: 0
                y: 0
                width: WindowsTheme.scrollBarSize
                height: WindowsTheme.scrollBarSize
                direction: control.horizontal ? Qt.LeftArrow : Qt.UpArrow
                hovered: startArea.containsMouse
                pressed: startArea.pressed
                live: control.enabled

                MouseArea {
                    id: startArea
                    anchors.fill: parent
                    hoverEnabled: true
                    onPressed: {
                        control.mirrored && control.horizontal ? control.increase() : control.decrease()
                        startRepeat.interval = 400
                        startRepeat.restart()
                    }
                    onReleased: startRepeat.stop()
                    onCanceled: startRepeat.stop()
                }
                Timer {
                    id: startRepeat
                    repeat: true
                    onTriggered: {
                        interval = 50
                        control.mirrored && control.horizontal ? control.increase() : control.decrease()
                    }
                }
            }

            ArrowButton {
                id: endButton
                x: control.horizontal ? parent.width - width : 0
                y: control.horizontal ? 0 : parent.height - height
                width: WindowsTheme.scrollBarSize
                height: WindowsTheme.scrollBarSize
                direction: control.horizontal ? Qt.RightArrow : Qt.DownArrow
                hovered: endArea.containsMouse
                pressed: endArea.pressed
                live: control.enabled

                MouseArea {
                    id: endArea
                    anchors.fill: parent
                    hoverEnabled: true
                    onPressed: {
                        control.mirrored && control.horizontal ? control.decrease() : control.increase()
                        endRepeat.interval = 400
                        endRepeat.restart()
                    }
                    onReleased: endRepeat.stop()
                    onCanceled: endRepeat.stop()
                }
                Timer {
                    id: endRepeat
                    repeat: true
                    onTriggered: {
                        interval = 50
                        control.mirrored && control.horizontal ? control.decrease() : control.increase()
                    }
                }
            }
        }
    }
}
