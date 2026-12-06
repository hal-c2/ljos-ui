// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// and the page of this control) and Apple's Human Interface Guidelines
// ("Lists and tables"; "Toggles": switches). The look is the spec in impl/README.md.
import QtQuick
import QtQuick.Controls.macOS.impl
import QtQuick.Templates as T

T.SwitchDelegate {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    // macOS 26's measures while Liquid Glass is on (Aqua.glassMetrics).
    readonly property var metrics: look.glass ? Aqua.glassMetrics(Aqua.regular) : Aqua.metrics(Aqua.regular)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    // A row is 24 high: 4 above and below a line of 13 point text.
    horizontalPadding: 10
    verticalPadding: 4
    spacing: 8

    // A row of a list takes no focus of its own (its view has the keyboard),
    // so it is not a stop for an assistive technology's focus either.
    Accessible.focusable: control.focusPolicy !== Qt.NoFocus

    // At the far end of the row: the right, or the left when mirrored.
    // Qt's macOS style has no Switch but this delegate is drawn.
    indicator: Component {
        SwitchMark {
            x: control.mirrored ? control.leftPadding : control.width - width - control.rightPadding
            y: control.topPadding + (control.availableHeight - height) / 2
            implicitWidth: control.metrics.switchWidth
            implicitHeight: control.metrics.switchHeight
            look: control.look
            checked: control.checked
            down: control.down
            focusShown: control.visualFocus
            dimmed: !control.enabled
            mirrored: control.mirrored
            // A drag of the template moves the knob with it.
            position: control.position
        }
    }

    // The text, short of the mark at the far end.
    contentItem: Component {
        Item {
            property alias text: label.text
            property alias font: label.font
            property alias color: label.color

            implicitWidth: label.implicitWidth + label.gap
            implicitHeight: label.implicitHeight

            Text {
                id: label
                readonly property real gap: control.indicator
                                            ? control.indicator.width + control.spacing : 0
                x: control.mirrored ? gap : 0
                width: parent.width - gap
                height: parent.height
                text: control.text
                font: control.font
                color: !control.enabled ? control.look.disabledControlText
                     : control.highlighted ? control.look.selectedText
                     : control.look.label
                elide: Text.ElideRight
                horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
                verticalAlignment: Text.AlignVCenter
            }
        }
    }

    // A row shows only while something is going on in it.
    background: Component {
        Rectangle {
            implicitWidth: 100
            implicitHeight: control.metrics.buttonHeight + 3
            visible: control.down || control.highlighted || control.hovered
            color: control.highlighted ? control.look.selectedContentBackground
                                       : control.look.quaternaryLabel
        }
    }
}
