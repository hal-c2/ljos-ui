// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS progress bar, the
// API of Ljos.Controls' ProgressBar. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Progress indicators", "Motion"). A ProgressTrack:
// a 6-point well filled with the accent from the start. Not knowing how
// far, a bar sweeps back and forth; with reduced motion it pulses instead.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.ProgressBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    contentItem: Component {
        ProgressTrack {
            implicitWidth: 200
            look: MacOSTheme
            position: control.position
            indeterminate: control.indeterminate
            mirrored: control.mirrored
            thickness: MacOSTheme.metrics.progressTrack
            running: control.visible
            dimmed: !control.enabled
        }
    }
}
