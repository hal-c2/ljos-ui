// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' ApplicationWindow drawn after Apple's Human Interface Guidelines, "Color" and "Typography": the grouped background and the 17pt body type.
import QtQuick
import QtQuick.Templates as T

T.ApplicationWindow {
    id: window

    color: IOSTheme.systemGroupedBackground
    font.pixelSize: IOSTheme.fontSize
}
