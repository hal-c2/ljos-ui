// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// and the page of this control) and Apple's Human Interface Guidelines
// ("Alerts"; "Sheets"). The look is the spec in impl/README.md.
import QtQuick
import QtQuick.Controls.macOS.impl
import QtQuick.Templates as T

T.DialogButtonBox {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property var metrics: Aqua.metrics(Aqua.regular)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // Twelve between push buttons, twenty at the sides and below.
    spacing: 12
    horizontalPadding: Aqua.windowMargin
    topPadding: 0
    bottomPadding: Aqua.windowMargin
    // Buttons sit at the trailing end, the default one last.
    alignment: Qt.AlignRight

    // The accepting button is the window's default button.
    delegate: Button {
        highlighted: T.DialogButtonBox.buttonRole === T.DialogButtonBox.AcceptRole
    }

    background: Component {
        Rectangle {
            implicitHeight: control.metrics.buttonHeight + Aqua.windowMargin
            color: control.look.windowBackground
        }
    }
}
