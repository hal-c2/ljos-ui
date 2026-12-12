// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' tab bar, with the same members, a strip of tabs as WinUI
// 3's selector bar draws it: each as wide as its text, from the start of
// the strip, on no ground of their own. Sources: Microsoft's public
// selector-bar and tab-view pages (learn.microsoft.com/windows/apps/
// design/controls/selector-bar), the colour page and this repository's
// Ljos.Controls TabBar. The current tab's accent pill is TabButton.qml's.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.TabBar {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // Tabs that do not fit end at the strip's edge rather than drawing over
    // what is beside it; the padding inside keeps a tab's ring whole.
    clip: true
    spacing: host.FluentLook.scheme.spacingSmall
    horizontalPadding: host.FluentLook.scheme.spacing
    verticalPadding: host.FluentLook.scheme.spacingSmall

    // A row of the tabs that scrolls when they do not fit, and keeps the
    // current one in view.
    contentItem: Component {
        ListView {
            model: host.contentModel
            currentIndex: host.currentIndex

            spacing: host.spacing
            orientation: ListView.Horizontal
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.AutoFlickIfNeeded
            snapMode: ListView.SnapToItem

            highlightMoveDuration: 0
            highlightRangeMode: ListView.ApplyRange
            preferredHighlightBegin: 40
            preferredHighlightEnd: width - 40
        }
    }

    // Transparent: a strip on a pane takes the pane's colour.
    background: Component {
        Item {
            implicitHeight: host.FluentLook.scheme.controlHeight + 2 * host.FluentLook.scheme.spacingSmall
        }
    }
}
