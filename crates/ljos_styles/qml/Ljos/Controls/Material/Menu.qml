// Ljós's dialect in Material 3 (docs/research/native-styles.md): a menu.
// Sources: m3.material.io/components/menus/specs (surface container, extra-
// small shape 4, level 2 elevation, 8 padding above and below, width 112–
// 280); the API is crates/ljos_controls/qml/Ljos/Controls/Menu.qml's. It
// fades in and closes at once, as a popup does.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Material.impl
import Ljos.Controls.Material.impl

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

    implicitWidth: Math.min(280, Math.max(112, contentWidth + leftPadding + rightPadding,
                                          implicitBackgroundWidth + leftInset + rightInset))
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 0
    // Rows run the menu's full width; only the top and bottom are padded.
    padding: 0
    topPadding: MaterialTheme.spacing
    bottomPadding: MaterialTheme.spacing
    overlap: 1

    delegate: MenuItem {}

    enter: PopupEnter {}
    exit: null

    // DECISION: a menu dims nothing behind it (M3 menus have no scrim),
    // modal or not.
    T.Overlay.modal: Item {}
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
        PopupSurface {
            implicitWidth: 112
            implicitHeight: MaterialTheme.menuItemHeight
            color: MaterialTheme.surfaceContainer
            radius: MaterialTheme.shapeExtraSmall
            elevation: 3
        }
    }
}
