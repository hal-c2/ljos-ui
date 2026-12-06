// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation (https://doc.qt.io/qt-6/qtquickcontrols-macos.html
// and the page of BusyIndicator) and Apple's Human Interface Guidelines
// ("Progress indicators": the indeterminate spinner).
//
// Qt's macOS style has no BusyIndicator and borrows Fusion's; Ljós draws
// it as `Ljos.Controls.macOS`' does: a `Spinner` of 12 spokes while
// `running`, which pulses with reduced motion and runs no animation while
// not shown.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.BusyIndicator {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    // macOS 26's measures while Liquid Glass is on (Aqua.glassMetrics).
    readonly property var metrics: look.glass ? Aqua.glassMetrics(Aqua.regular) : Aqua.metrics(Aqua.regular)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: Aqua.spacingSmall

    contentItem: Component {
        Spinner {
            look: control.look
            running: control.running
            size: control.metrics.spinner
        }
    }
}
