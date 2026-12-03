// Written by ljos_design (crates/ljos_design/src/module.rs); `ljos design export` writes it again.
pragma Singleton
import QtQuick

// Corner radii in logical pixels: small for what sits inside something
// else, medium for a control, large for a surface, full for a pill.
// Rectangle takes at most half its shorter side, so full rounds the
// ends whatever the size. A theme sets each on its own.
QtObject {
    readonly property int small: 4
    readonly property int medium: 8
    readonly property int large: 12
    readonly property int full: 9999
}
