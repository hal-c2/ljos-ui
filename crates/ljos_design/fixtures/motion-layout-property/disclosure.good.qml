import QtQuick

Column {
    width: 200
    property bool open: false
    Rectangle {
        width: parent.width
        height: 32
        TapHandler {
            onTapped: parent.parent.open = !parent.parent.open
        }
    }
    Item {
        width: parent.width
        height: parent.open ? body.height : 0
        clip: true
        Behavior on height {
            NumberAnimation {
                duration: 200
                easing.type: Easing.OutCubic
            }
        }
        Rectangle {
            id: body
            width: parent.width
            height: 120
        }
    }
    Rectangle {
        width: parent.width
        height: 32
    }
}
