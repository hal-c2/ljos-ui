// Ljos.Controls.Windows (docs/research/native-styles.md): Control with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: nothing of its own to draw; sized by what it holds. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-fonts.
import QtQuick
import QtQuick.Templates as T

T.Control {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

}
