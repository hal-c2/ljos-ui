// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' label, in WinUI 3's body type and primary text colour.
// Sources: Microsoft's public WinUI 3 typography and colour documentation
// (learn.microsoft.com/windows/apps/design/style/typography, …/color:
// TextFillColorPrimary, TextFillColorDisabled, the accent's text shade for
// a link) and Ljos.Controls' own Label.qml.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent

T.Label {
    font: FluentTheme.bodyFont
    color: enabled ? FluentTheme.textPrimary : FluentTheme.textDisabled
    linkColor: FluentTheme.accentTextPrimary
}
