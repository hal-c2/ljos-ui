// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the buttons at the foot of a
// dialog, push buttons at its trailing end twelve points apart, the one
// that accepts the dialog the default button (filled with the accent), one
// that destroys red; the same API as Ljos.Controls' DialogButtonBox.
// CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots),
// Apple's Human Interface Guidelines ("Alerts", "Sheets", "Buttons") and
// QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.DialogButtonBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: MacOSTheme.spacing + MacOSTheme.spacingSmall
    padding: Aqua.windowMargin
    alignment: Qt.AlignRight

    delegate: Button {
        primary: DialogButtonBox.buttonRole === DialogButtonBox.AcceptRole
                 || DialogButtonBox.buttonRole === DialogButtonBox.YesRole
        destructive: DialogButtonBox.buttonRole === DialogButtonBox.DestructiveRole
    }

    background: null
}
