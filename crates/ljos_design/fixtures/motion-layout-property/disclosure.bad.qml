// expect: motion-layout-property at 11
import QtQuick

Column {
    width: 200
    property bool open: false
    Rectangle {
        width: parent.width
        height: parent.open ? 120 : 0
        Behavior on height {
            NumberAnimation {
                duration: 200
                easing.type: Easing.OutCubic
            }
        }
    }
}
