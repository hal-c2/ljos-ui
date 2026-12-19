import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

ColumnLayout {
    ScrollView {
        Layout.fillWidth: true
        Layout.preferredHeight: 120
        TextArea {
            Accessible.name: qsTr("Notes")
        }
    }
}
