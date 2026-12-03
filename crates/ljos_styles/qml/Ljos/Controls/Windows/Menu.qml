// Ljos.Controls.Windows (docs/research/native-styles.md): Menu with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a square menu frame with 2px of padding round its rows, as wide as its widest row within bounds, fading in, closing at once and shading as a popup does (Popup.qml, with the same parts). Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.Menu {
    id: control

    // Whether any row shows an icon, so the others keep its column: one of
    // the style's own, or the row's or its action's picture (`icon`
    // reads the action's where the row follows one). A row shown as its
    // text shows none, unless it has no text that draws (a lone "&" is a
    // mnemonic's marker, and is not drawn).
    readonly property bool hasIcons: {
        for (let i = 0; i < count; i++) {
            const item = itemAt(i)
            if (!item)
                continue
            if (item.display === T.AbstractButton.TextOnly && item.text
                    && (item.text.indexOf("&&") >= 0 || item.text.split("&").join("").length > 0))
                continue
            if (item.iconName !== undefined && item.iconName.length > 0)
                return true
            if (item.icon !== undefined && ("" + item.icon.source).length > 0)
                return true
        }
        return false
    }

    // The widest row's own width, so a long label or shortcut widens the
    // menu (within the bounds below) instead of being cut short.
    contentWidth: {
        let widest = 0
        for (let i = 0; i < count; i++) {
            const item = itemAt(i)
            if (item)
                widest = Math.max(widest, item.implicitWidth)
        }
        return widest
    }

    implicitWidth: Math.min(360, Math.max(150, contentWidth + leftPadding + rightPadding,
                                          implicitBackgroundWidth + leftInset + rightInset))
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 0
    padding: 2
    overlap: 1

    delegate: MenuItem {}

    enter: PopupFade {}
    exit: null

    T.Overlay.modal: Rectangle {
        color: WindowsTheme.scrim
    }
    T.Overlay.modeless: Item {}

    contentItem: Component {
        ListView {
            implicitHeight: contentHeight
            model: control.contentModel
            interactive: contentHeight + control.topPadding + control.bottomPadding > control.height
            clip: true
            currentIndex: control.currentIndex
        }
    }

    background: Component {
        MenuFrame {
            implicitWidth: 150
            implicitHeight: WindowsTheme.menuItemHeight
        }
    }
}
