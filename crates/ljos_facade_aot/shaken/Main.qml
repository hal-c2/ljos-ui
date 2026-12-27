import QtQuick
import "logic.js" as Logic

// `Logic` runs as Rust. Nothing makes `Unmade`, whose binding has none and
// needs the JavaScript engine.
Item {
    id: root

    property int pressed: 1
    readonly property int wide: Logic.twice(pressed)

    signal press

    onPress: pressed = Logic.twice(pressed) + 1

    component Unmade: Item {
        visible: /^a+$/.test("aaa")
    }
}
