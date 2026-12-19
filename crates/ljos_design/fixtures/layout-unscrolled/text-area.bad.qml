// expect: layout-unscrolled at 9
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

ColumnLayout {
    TextArea {
        Layout.fillWidth: true
        Layout.preferredHeight: 120
        Accessible.name: qsTr("Notes")
    }
}
