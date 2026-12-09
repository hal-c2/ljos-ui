// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// ApplicationWindow page, and Microsoft's public WinUI 3 design
// documentation of the window's backdrop (learn.microsoft.com/windows/
// apps/design/style/mica, …/design/style/color: SolidBackgroundFillColorBase).
//
// DECISION: Mica needs the desktop's wallpaper behind the window, which
// Ljós has no way to read; the window is the solid colour Mica settles on,
// SolidBackgroundFillColorBase. The text colour is the palette's
// windowText, which is what the tokens' TextFillColorPrimary is made from.
// Mica Alt's stronger tint is not offered either: a tint over nothing is
// the same solid colour, so it would only be a second name for it.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.ApplicationWindow {
    id: host

    readonly property var fluentTokens: Tokens.of(host.palette)

    color: fluentTokens.solidBase
}
