// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// and the page of Switch) and Apple's Human Interface Guidelines
// ("Toggles", "Focus and selection"). The look is the spec in impl/README.md.
//
// Qt's macOS style has no Switch and borrows Fusion's; Ljós draws it as
// `Ljos.Controls.macOS`' Switch does, so a file moves between the two
// modules by its import alone: the label first and the switch after it,
// 8 points on with Liquid Glass, the switch at the end of a control wider
// than the pair; mirrored, the two swap.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.Switch {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    // macOS 26's measures while Liquid Glass is on (Aqua.glassMetrics).
    readonly property var metrics: look.glass ? Aqua.glassMetrics(Aqua.regular) : Aqua.metrics(Aqua.regular)

    // The device pixels the control's width is rounded up to with Liquid
    // Glass on: the screen's. An off-screen picture that stands for another
    // screen sets it.
    property real pixelRatio: Screen.devicePixelRatio || 1
    // A Mac's labelled Toggle takes its text's width rounded up to whole
    // device pixels, so the switch after it starts on one: "Toggle" is laid
    // out 40.75 wide, yet macOS 27 draws its switch from 30 + 41 + 8 = 79
    // (PR #942, round 6). The thousandth keeps a width already on a pixel
    // from rounding up a whole one through a float's last digit.
    readonly property real fitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                                              implicitContentWidth + leftPadding + rightPadding)
    implicitWidth: look.glass ? Math.ceil(fitWidth * pixelRatio - 0.001) / pixelRatio : fitWidth
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    // As tall as its text and a small inset; with Liquid Glass on, no
    // inset: Apple's Toggle draws from where it is put.
    padding: look.glass ? 0 : Aqua.spacingSmall
    spacing: look.glass ? Aqua.spacing : 6
    font.pixelSize: metrics.fontSize

    indicator: Component {
        SwitchMark {
            x: control.text.length > 0
               ? (control.mirrored ? control.leftPadding : control.width - width - control.rightPadding)
               : control.leftPadding + (control.availableWidth - width) / 2
            y: control.topPadding + (control.availableHeight - height) / 2
            implicitWidth: control.metrics.switchWidth
            implicitHeight: control.metrics.switchHeight
            look: control.look
            checked: control.checked
            down: control.down
            focusShown: control.visualFocus
            dimmed: !control.enabled
            mirrored: control.mirrored
            // Follows a drag of the knob, as the template reports it.
            position: control.position
        }
    }

    // The label never highlights: it is the control's text, not the mark's.
    contentItem: Component {
        Item {
            property alias text: label.text
            property alias font: label.font
            property alias color: label.color

            implicitWidth: label.implicitWidth + label.gap
            implicitHeight: label.implicitHeight

            Text {
                id: label
                objectName: "label"
                readonly property real gap: control.indicator
                                            ? control.indicator.width + control.spacing : 0
                x: control.mirrored ? gap : 0
                width: parent.width - gap
                height: parent.height
                text: control.text
                font: control.font
                color: control.enabled ? control.look.label : control.look.disabledControlText
                elide: Text.ElideRight
                horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
                verticalAlignment: Text.AlignVCenter
            }
        }
    }
}
