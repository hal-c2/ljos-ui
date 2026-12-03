// Ljos.Controls.macOS (docs/DIALECT.md §4.16): text in the label colour at
// the control size's font, the same API as Ljos.Controls' Label.
// CLEAN_ROOM.md: written from Apple's Human Interface Guidelines
// ("Typography": 13 points for control text; "Color": label colours) and
// QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T

T.Label {
    color: MacOSTheme.label
    linkColor: MacOSTheme.link
    font.pixelSize: MacOSTheme.fontSize
}
