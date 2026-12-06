import QtQuick
import QtQuick.Controls.macOS
Window {
    id: win
    flags: Qt.Window | Qt.WindowDoesNotAcceptFocus
    x: 8; y: 40; width: 220; height: 60; visible: true
    Switch { id: sw; x: 10; y: 10; text: "Toggle"; checked: true }
    Timer { interval: 600; running: true; onTriggered: { console.warn("SWITCH width " + sw.width + " dpr " + win.screen.devicePixelRatio); Qt.quit() } }
}
