// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md). Sources: the style's
// page (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// TabBar page, and Microsoft's public WinUI 3 design documentation of the
// selector bar (learn.microsoft.com/windows/apps/design/controls/
// selector-bar): items 4 px apart on no plate of their own.
import QtQuick
import QtQuick.Templates as T

T.TabBar {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    spacing: 4

    // A row of the buttons that scrolls when they do not fit, and keeps
    // the current one in view.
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

    // Nothing behind the items: the page's own surface shows.
    background: Component {
        Rectangle {
            implicitHeight: 32
            color: "transparent"
        }
    }
}
