// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// and the page of this control) and Apple's Human Interface Guidelines
// ("Lists and tables"; "Focus and selection"). The look is the spec in impl/README.md.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.macOS.impl
import QtQuick.Templates as T

T.SwipeDelegate {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property var metrics: Aqua.metrics(Aqua.regular)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    // A row is 24 high: 4 above and below a line of 13 point text.
    horizontalPadding: 10
    verticalPadding: 4
    spacing: 8

    icon.width: metrics.iconSize
    icon.height: metrics.iconSize

    swipe.transition: Transition {
        enabled: !Aqua.reducedMotion
        SmoothedAnimation { velocity: 3; easing.type: Easing.InOutCubic }
    }

    contentItem: Component {
        IconLabel {
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            alignment: control.display === IconLabel.IconOnly
                       || control.display === IconLabel.TextUnderIcon ? Qt.AlignCenter
                                                                      : Qt.AlignLeft
            text: control.text
            font: control.font
            color: !control.enabled ? control.look.disabledControlText
                 : control.highlighted ? control.look.selectedText
                 : control.look.label
        }
    }

    // Unlike an item delegate's, the row is always drawn: it covers what
    // the swipe shows under it, so it is opaque.
    background: Component {
        Rectangle {
            implicitWidth: 100
            implicitHeight: control.metrics.buttonHeight + 3
            color: control.look.windowBackground

            Rectangle {
                width: parent.width
                height: parent.height
                visible: control.down || control.highlighted || control.hovered
                color: control.highlighted ? control.look.selectedContentBackground
                                           : control.look.quaternaryLabel
            }
        }
    }
}
