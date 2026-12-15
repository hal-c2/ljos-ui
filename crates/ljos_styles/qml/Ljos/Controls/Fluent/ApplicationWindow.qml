// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' application window, drawn as WinUI 3 draws an app's
// ground. Sources: Microsoft's public WinUI 3 colour documentation
// (learn.microsoft.com/windows/apps/design/style/color: the base layer, a
// solid ground under everything) and Ljos.Controls' own ApplicationWindow.qml.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.ApplicationWindow {
    id: window

    color: window.FluentLook.scheme.solidBase
    font: window.FluentLook.scheme.bodyFont
}
