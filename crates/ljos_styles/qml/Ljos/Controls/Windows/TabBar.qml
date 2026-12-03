// Ljos.Controls.Windows (docs/research/native-styles.md): TabBar with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a row of tabs on the window colour with a 1px border line under them. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-tabs.
import QtQuick
import QtQuick.Templates as T

T.TabBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    // Tabs that do not fit end at the strip's edge rather than drawing over
    // what is beside it; the padding inside keeps a tab's ring whole.
    clip: true
    spacing: 0
    horizontalPadding: WindowsTheme.spacingSmall
    // Room above for the current tab's two extra pixels.
    topPadding: 3
    bottomPadding: 0

    // A row of the tabs that scrolls when they do not fit, and keeps the
    // current one in view.
    contentItem: Component {
        ListView {
            model: control.contentModel
            currentIndex: control.currentIndex

            spacing: control.spacing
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

    // The window colour with the 1px line the tabs sit on; the current
    // tab covers its own stretch of it.
    background: Component {
        Rectangle {
            implicitHeight: WindowsTheme.controlHeight + 3
            color: WindowsTheme.window
            Rectangle {
                objectName: "baseline"
                y: parent.height - 1
                width: parent.width
                height: 1
                color: WindowsTheme.border
            }
        }
    }
}
