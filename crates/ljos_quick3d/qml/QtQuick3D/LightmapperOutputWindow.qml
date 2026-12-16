import QtQuick
import QtQuick.Controls

// The window a bake shows while it runs: its stage, how far it is and the
// Lightmapper's messages, with a cancel. The bake writes `stage`,
// `progress` and `log`, and sets `running` false once it ends; a cancel,
// by the button or by closing the window, sets `cancelRequested`, which
// the bake reads (https://doc.qt.io/qt-6/quick3d-lightmap.html: "Canceling
// can be done by either hitting the cancel button or closing this window").
Window {
    id: root

    // What the bake is doing, as `Stage` names it: "Baking...", "Done".
    property string stage: ""
    // 0 to 1 of the whole bake.
    property real progress: 0
    // The Lightmapper's messages, a line each.
    property string log: ""
    property bool running: true
    property bool cancelRequested: false

    function cancel() {
        if (root.running)
            root.cancelRequested = true;
    }

    title: "Lightmapper"
    width: 480
    height: 320
    minimumWidth: 320
    minimumHeight: 200
    visible: true

    onClosing: root.cancel()

    Column {
        id: top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: 12
        spacing: 8

        Label {
            objectName: "stage"
            text: root.stage
        }
        ProgressBar {
            objectName: "progress"
            width: parent.width
            from: 0
            to: 1
            value: root.progress
        }
    }

    ScrollView {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: top.bottom
        anchors.bottom: cancelButton.top
        anchors.margins: 12

        TextArea {
            objectName: "log"
            readOnly: true
            wrapMode: TextEdit.Wrap
            text: root.log
        }
    }

    Button {
        id: cancelButton
        objectName: "cancel"
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 12
        text: "Cancel"
        enabled: root.running && !root.cancelRequested
        onClicked: root.cancel()
    }
}
