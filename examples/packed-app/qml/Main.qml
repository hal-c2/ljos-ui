import QtQuick

// What the program runs when its build was given no directory of its own.
Window {
    width: 320; height: 200
    visible: true
    title: "Packed application"
    Text {
        anchors.centerIn: parent
        text: "Built with no QML of its own:\nmise run bundle DIR builds DIR's"
        horizontalAlignment: Text.AlignHCenter
    }
}
