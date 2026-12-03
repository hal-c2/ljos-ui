// Ljós's dialect in Material 3 (docs/research/native-styles.md): M3's plain
// tooltip. Sources: m3.material.io/components/tooltips/specs (inverse
// surface, inverse on surface, body small 12, height 24, 8 / 4 padding,
// extra-small shape) and styles/motion/easing-and-duration (fade in 150 ms);
// the API is crates/ljos_controls/qml/Ljos/Controls/ToolTip.qml's. It fades
// in, which reduced motion keeps (no movement), and closes at once.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl

T.ToolTip {
    id: control

    x: parent ? (parent.width - implicitWidth) / 2 : 0
    y: -implicitHeight - 3

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 6
    topPadding: MaterialTheme.spacingSmall
    bottomPadding: MaterialTheme.spacingSmall
    leftPadding: MaterialTheme.spacing
    rightPadding: MaterialTheme.spacing
    font.pixelSize: MaterialTheme.bodySmall

    enter: Transition {
        NumberAnimation {
            property: "opacity"; from: 0; to: 1; duration: M3.short3
            easing.type: Easing.BezierSpline; easing.bezierCurve: M3.standard
        }
    }
    exit: null

    contentItem: Component {
        Text {
            text: control.text
            font: control.font
            wrapMode: Text.Wrap
            color: MaterialTheme.inverseOnSurface
            verticalAlignment: Text.AlignVCenter
        }
    }

    background: Component {
        Rectangle {
            implicitHeight: 24
            radius: MaterialTheme.shapeExtraSmall
            color: MaterialTheme.inverseSurface
        }
    }
}
