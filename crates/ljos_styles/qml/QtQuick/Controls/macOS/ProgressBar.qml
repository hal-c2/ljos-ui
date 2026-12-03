// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick Controls
// documentation of the macOS style (https://doc.qt.io/qt-6/qtquickcontrols-macos.html,
// its light and dark screenshots), the page of ProgressBar on doc.qt.io, and Apple's
// Human Interface Guidelines ("Progress indicators").
//
// A 6-point rounded well filled with the accent from its start to the
// progress; indeterminate, a short segment sweeps along it (reduced
// motion: it pulses). DECISION: the whole bar is the background, drawn by
// ProgressTrack; there is no content item.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.ProgressBar {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property var metrics: Aqua.metrics(Aqua.regular)

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    background: Component {
        ProgressTrack {
            implicitWidth: 160
            implicitHeight: control.metrics.progressTrack
            look: control.look
            position: control.position
            indeterminate: control.indeterminate
            mirrored: control.mirrored
            thickness: control.metrics.progressTrack
            running: control.visible
            dimmed: !control.enabled
        }
    }
}
