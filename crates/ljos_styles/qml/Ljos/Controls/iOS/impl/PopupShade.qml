// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): what is under an iOS popup, the dimming of Apple's Human Interface Guidelines ("Sheets", "Alerts"): the style's dimming behind a modal popup, a lighter wash behind one that only dims.
import QtQuick
import Ljos.Controls.iOS

Rectangle {
    property bool modal: true

    color: modal ? IOSTheme.dimming : IOSTheme.alpha(IOSTheme.dimming, 0.2)
}
