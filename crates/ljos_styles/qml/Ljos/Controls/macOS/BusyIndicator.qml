// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS spinning progress
// indicator, the API of Ljos.Controls' BusyIndicator. CLEAN_ROOM.md:
// written from https://doc.qt.io/qt-6/qtquickcontrols-macos.html and
// Apple's Human Interface Guidelines ("Progress indicators": the
// indeterminate spinner). A `Spinner` of 12 spokes while `running`; with
// reduced motion it pulses, and it runs no animation while not shown.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.BusyIndicator {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: MacOSTheme.spacingSmall

    contentItem: Component {
        Spinner {
            look: MacOSTheme
            running: control.running
            size: MacOSTheme.metrics.spinner
        }
    }
}
