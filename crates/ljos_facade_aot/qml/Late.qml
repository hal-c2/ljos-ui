import QtQuick

// `Shades` made once asked for, when the engine is set as the test wants.
Item {
    property bool wanted: false
    property var made: null
    readonly property color ink: made ? made.ink : "red"
    readonly property color inked: made ? made.inked : "red"

    onWantedChanged: made = shades.createObject()

    Component {
        id: shades
        Shades {}
    }
}
