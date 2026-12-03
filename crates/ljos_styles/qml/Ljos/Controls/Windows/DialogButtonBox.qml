// Ljos.Controls.Windows (docs/research/native-styles.md): DialogButtonBox with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: command buttons at the right, 7px apart, in 11px margins; this module's Buttons, the accepting one as the default button. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout.
import QtQuick
import QtQuick.Templates as T

T.DialogButtonBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // vis-layout: 11px dialog margins, 7px between command buttons.
    spacing: WindowsTheme.spacing
    padding: WindowsTheme.margin
    alignment: Qt.AlignRight

    delegate: Button {
        primary: DialogButtonBox.buttonRole === DialogButtonBox.AcceptRole
                 || DialogButtonBox.buttonRole === DialogButtonBox.YesRole
        destructive: DialogButtonBox.buttonRole === DialogButtonBox.DestructiveRole
    }

    background: null
}
