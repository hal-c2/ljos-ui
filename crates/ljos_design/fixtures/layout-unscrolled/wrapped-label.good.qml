import QtQuick
import QtQuick.Controls

Item {
    id: root
    property string message
    Label {
        width: 240; height: 40
        wrapMode: Text.Wrap
        maximumLineCount: 2
        elide: Text.ElideRight
        text: root.message
    }
}
