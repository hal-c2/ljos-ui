// Ljos.Controls.macOS (docs/DIALECT.md §4.16): a menu on the macOS menu
// material, five points of inset all round, as wide as its widest row within
// bounds, that fades in and out; the same API as Ljos.Controls' Menu
// (`hasIcons` included). CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots),
// Apple's Human Interface Guidelines ("Menus", "Materials") and
// QtQuick/Controls/macOS/impl/README.md.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl
import Ljos.Controls.macOS.impl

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

    implicitWidth: Math.min(360, Math.max(180, contentWidth + leftPadding + rightPadding,
                                          implicitBackgroundWidth + leftInset + rightInset))
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 0
    // The rows' highlight is inset from the menu's edge by this.
    padding: Aqua.menuInset
    overlap: 1

    delegate: MenuItem {}

    enter: PopupEnter {}
    exit: PopupExit {}

    T.Overlay.modal: Rectangle {
        color: Qt.rgba(0, 0, 0, MacOSTheme.dark ? 0.4 : 0.2)
    }
    T.Overlay.modeless: Rectangle {
        color: "transparent"
    }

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
        MenuSurface {
            look: MacOSTheme
            implicitWidth: 180
            implicitHeight: Aqua.menuItemHeight
        }
    }
}
