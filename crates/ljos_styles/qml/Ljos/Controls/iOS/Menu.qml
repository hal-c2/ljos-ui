// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' Menu drawn after Apple's Human Interface Guidelines, "Menus": a Platter of radius 13, IOSTheme.menuWidth wide (wider where a row needs), coming in from 0.9 to 1 with a fade.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.iOS.impl as I
import Ljos.Controls.iOS.impl

T.Menu {
    id: control

    // Whether any row shows an icon (its own, its row's or its action's).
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

    implicitWidth: Math.min(360, Math.max(control.IOSLook.scheme.menuWidth, contentWidth + leftPadding + rightPadding,
                                          implicitBackgroundWidth + leftInset + rightInset))
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 0
    padding: control.IOSLook.scheme.spacingSmall
    overlap: 1

    delegate: MenuItem {}

    enter: I.PopupEnter { fromScale: 0.9 }
    exit: null

    T.Overlay.modal: I.PopupShade {}
    T.Overlay.modeless: I.PopupShade { modal: false }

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
        Platter {
            implicitWidth: control.IOSLook.scheme.menuWidth
            implicitHeight: control.IOSLook.scheme.rowHeight
            radius: control.IOSLook.scheme.radiusMenu
            color: control.IOSLook.scheme.elevatedBackground
            // Liquid Glass follows the app's IOSTheme, not only the system.
            glass: control.IOSLook.scheme.glass
            glassLook: control.IOSLook.scheme.glassLook
        }
    }
}
