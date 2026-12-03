// Ljos.Controls.macOS (docs/DIALECT.md §4.16): a pane on the window's
// background, the same API as Ljos.Controls' Pane. CLEAN_ROOM.md: written
// from https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots),
// Apple's Human Interface Guidelines ("Layout": twelve points inside a
// group; "Color": window background) and QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T

T.Pane {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: MacOSTheme.spacing + MacOSTheme.spacingSmall

    background: Component {
        Rectangle {
            color: MacOSTheme.windowBackground
        }
    }
}
