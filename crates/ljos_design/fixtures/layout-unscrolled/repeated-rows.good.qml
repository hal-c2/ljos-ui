import QtQuick
import QtQuick.Controls

Item {
    property var names: []
    Flickable {
        width: 240; height: 160
        contentHeight: rows.height
        clip: true
        Column {
            id: rows
            width: 240
            Repeater {
                model: names
                delegate: Label { required property string modelData; text: modelData }
            }
        }
    }
}
