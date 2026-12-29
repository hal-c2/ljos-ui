import QtQuick
import QtQuick as Quick
import "logic.js" as Logic
import "classic.js" as Classic

// `Logic` and `Classic` run as Rust. Nothing makes `Unmade`, whose binding has none and
// needs the JavaScript engine.
Item {
    id: root

    property int pressed: 1
    readonly property int wide: Logic.twice(pressed)

    readonly property int stepped: Classic.next(pressed) + Classic.step

    // A path like `root.pressed`, but for what it starts at.
    readonly property var names: Logic.names

    // What an object has attached, read off the object.
    Accessible.name: "Logic"
    readonly property string named: root.Accessible.name

    // A key read through the enum of `Qt` that has it.
    readonly property bool dark: 2 === Qt.ColorScheme.Dark

    signal press
    signal again
    signal align
    signal widen
    signal heighten

    onPress: pressed = Logic.twice(pressed) + 1
    onAgain: {
        let first = Logic.twice(pressed), second = first + 1;
        void first;
        pressed = second;
    }

    // Keys of a type and of `Qt`, in a loop: neither of the compiler's own
    // tiers runs one.
    onAlign: {
        let found = 0;
        for (let i = 0; i < 3; i++)
            if (i === Qt.ColorScheme.Dark)
                found = Quick.Text.AlignHCenter;
        pressed = found;
    }

    // The variable is the object: nothing is written back to `held`.
    property Item held: kept
    readonly property real keptWidth: kept.width
    readonly property real keptHeight: kept.height

    onWiden: {
        const it = held;
        it.width = 40;
    }

    // The same write in a loop, which only the Rust the build wrote runs.
    onHeighten: {
        const it = held;
        for (let i = 1; i < 4; i++)
            it.height = 10 * i;
    }

    Item {
        id: kept
    }

    component Unmade: Item {
        visible: /^a+$/.test("aaa")
    }
}
