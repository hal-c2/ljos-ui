// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' menu, with the same members, drawn as WinUI 3's menu
// flyout. Sources: Microsoft's public WinUI 3 menus and flyouts pages
// (learn.microsoft.com/windows/apps/design/controls/menus, …/dialogs-and-
// flyouts/flyouts), Fluent 2's elevation guidance (fluent2.design/
// elevation): the 8 px overlay radius, the flyout fill, depth 16, 4 px of
// padding, as wide as its widest row within bounds. It comes in as a
// flyout does (FlyoutEnter), closes at once and shades as a popup does.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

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
    // menu (within the bounds below) instead of being cut short. A content
    // item of the author's own says the width it wants; the view here says
    // none.
    contentWidth: {
        let widest = contentItem ? contentItem.implicitWidth : 0
        for (let i = 0; i < count; i++) {
            const item = itemAt(i)
            if (item)
                widest = Math.max(widest, item.implicitWidth)
        }
        return widest
    }

    implicitWidth: Math.min(360, Math.max(220, contentWidth + leftPadding + rightPadding,
                                          implicitBackgroundWidth + leftInset + rightInset))
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 0
    padding: control.FluentLook.scheme.spacingSmall
    overlap: 1
    font: control.FluentLook.scheme.bodyFont

    delegate: MenuItem {}

    enter: FlyoutEnter {}
    exit: null

    T.Overlay.modal: Smoke {}
    T.Overlay.modeless: Smoke { modal: false }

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
        PopupBackground {
            acrylic: true
            implicitWidth: 220
            implicitHeight: control.FluentLook.scheme.controlHeight
            theme: control.FluentLook.scheme.tokens
            depth: 16
        }
    }
}
