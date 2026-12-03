// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// and the page of this control) and Apple's Human Interface Guidelines
// ("Lists and tables"; "Focus and selection"). The look is the spec in impl/README.md.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.macOS.impl
import QtQuick.Templates as T

T.ItemDelegate {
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

    // A row starts at its edge: the icon, then the text.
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
