// expect: layout-unscrolled at 8
import QtQuick
import QtQuick.Controls

Item {
    property var names: []
    Column {
        width: 240; height: 160
        Repeater {
            model: names
            delegate: Label { required property string modelData; text: modelData }
        }
    }
}
