// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's Menu
// page, and Microsoft's public WinUI 3 design documentation of menu
// flyouts (learn.microsoft.com/windows/apps/design/controls/menus,
// .../style/rounded-corner, fluent2.design/elevation): a flyout surface
// with the 8 px overlay radius, 4 px of padding around its items and the
// depth-16 shadow.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.Menu {
    id: host

    // A menu light-dismisses; it does not dim what is under it.
    T.Overlay.modal: Rectangle {
        color: "transparent"
    }
    T.Overlay.modeless: Rectangle {
        color: "transparent"
    }

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 0
    padding: 4

    // What an `Action` or a `Menu` declared in the menu is shown as.
    delegate: MenuItem {}

    // The items are the rows of `contentModel`; the view scrolls them
    // only when the menu is lower than they are together, which is when
    // its window is.
    contentItem: Component {
        ListView {
            implicitHeight: contentHeight
            model: host.contentModel
            interactive: contentHeight + host.topPadding + host.bottomPadding > host.height
            clip: true
            currentIndex: host.currentIndex

            ScrollIndicator.vertical: ScrollIndicator {}
        }
    }

    background: Component {
        PopupBackground {
            acrylic: true
            implicitWidth: 96
            implicitHeight: 40
            theme: Tokens.of(host.palette)
            depth: 16
        }
    }
}
