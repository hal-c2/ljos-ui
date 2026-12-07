// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): how an iOS popup comes in, after Apple's Human Interface Guidelines, "Motion" and "Alerts": a fade with a scale toward its rest size. With reduced motion it keeps the fade and drops the scale.
import QtQuick
import Ljos.Controls.iOS

Transition {
    // The scale it starts from: a menu from 0.9, an alert from 1.1.
    property real fromScale: 0.9
    property int duration: IOSTheme.settle

    NumberAnimation {
        property: "opacity"
        from: 0
        to: 1
        duration: IOSTheme.quick
        easing.type: Easing.OutCubic
    }
    NumberAnimation {
        property: "scale"
        from: IOSTheme.reducedMotion ? 1 : fromScale
        to: 1
        duration: IOSTheme.reducedMotion ? 0 : duration
        easing.type: Easing.OutCubic
    }
}
