// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' icon, the same names drawn from the same Lucide paths
// (ISC licence, see Ljos.Controls' Icon.qml), at Fluent's 16 px icon size
// in Fluent's primary text colour. Sources: WinUI 3's icon guidance
// (learn.microsoft.com/windows/apps/design/style/icons: 16 px in
// controls) and this repository's Ljos.Controls Icon.
//
// DECISION: Fluent's own glyphs (Segoe Fluent Icons) are a font Microsoft
// licenses for Windows only, so the dialect keeps Lucide's line icons,
// whose 1.5 px-like strokes sit close to Fluent's regular weight.
import QtQuick
import Ljos.Controls as Base
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

Base.Icon {
    id: control
    size: control.FluentLook.scheme.iconSize
    color: control.FluentLook.scheme.textPrimary
}
