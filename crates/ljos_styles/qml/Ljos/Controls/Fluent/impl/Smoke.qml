// Ljós's dialect in the Fluent look (docs/research/native-styles.md): what
// lies under a modal dialog or popup. Sources: Fluent 2's colour tokens
// (SmokeFillColorDefault, fluent2.design/color) and WinUI 3's dialog page
// (learn.microsoft.com/windows/apps/design/controls/dialogs-and-flyouts/
// dialogs), which dims the app behind a dialog with it. A modeless one
// dims nothing.
import QtQuick
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

Rectangle {
    id: control
    property bool modal: true

    color: modal ? control.FluentLook.scheme.smokeFill : "transparent"
}
