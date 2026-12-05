import QtQuick
Item {
    id: root
    width: 400; height: 300
    EdgeScene { id: scene }
    Timer {
        interval: 1500; running: true
        onTriggered: scene.grabToImage(r => { console.warn("saved " + r.saveToFile(Qt.application.arguments[2])); Qt.quit() }, Qt.size(800, 600))
    }
}
