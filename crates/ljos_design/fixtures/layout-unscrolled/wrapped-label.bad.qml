// expect: layout-unscrolled at 9
import QtQuick
import QtQuick.Controls

Item {
    id: root
    property string message
    Label {
        width: 240; height: 40
        wrapMode: Text.Wrap
        text: root.message
    }
}
