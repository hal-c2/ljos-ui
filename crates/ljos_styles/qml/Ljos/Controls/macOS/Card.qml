// Ljos.Controls.macOS (docs/DIALECT.md §4.16): a card, the HIG's box (a
// faint rounded well with a separator edge) with a little more room inside,
// the same API as Ljos.Controls' Card. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots),
// Apple's Human Interface Guidelines ("Boxes") and
// QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.Frame {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: MacOSTheme.spacing * 2

    background: Component {
        Rectangle {
            radius: Aqua.boxRadius
            color: Aqua.alpha(MacOSTheme.label, 0.05)
            border.width: 1
            border.color: MacOSTheme.separator
        }
    }
}
