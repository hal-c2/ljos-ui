// Ljos.Controls.macOS (docs/DIALECT.md §4.16): a control of an app's own,
// plain, the same API as Ljos.Controls' Control. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and
// QtQuick/Controls/macOS/impl/README.md ("Control plain").
import QtQuick
import QtQuick.Templates as T

T.Control {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

}
