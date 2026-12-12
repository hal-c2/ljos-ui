// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md): Ljos.Controls' Dialog drawn after Apple's Human Interface Guidelines, "Alerts": 270 wide, radius 14, a centred semibold title, buttons along the bottom under hairlines; it comes in from 1.1 to 1 with a fade.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.iOS.impl as I

T.Dialog {
    id: control

    implicitWidth: Math.max(IOSTheme.alertWidth,
                            implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitHeaderWidth,
                            implicitFooterWidth)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding
                             + (implicitHeaderHeight > 0 ? implicitHeaderHeight + spacing : 0)
                             + (implicitFooterHeight > 0 ? implicitFooterHeight + spacing : 0))

    padding: IOSTheme.spacingLarge
    topPadding: IOSTheme.spacing
    spacing: 0

    enter: I.PopupEnter { fromScale: 1.1 }
    exit: null

    T.Overlay.modal: I.PopupShade {}
    T.Overlay.modeless: I.PopupShade { modal: false }

    background: Component {
        Platter {
            radius: IOSTheme.alertRadius
            color: IOSTheme.elevatedBackground
            translucency: 0.1
            // Liquid Glass follows the app's IOSTheme, not only the system.
            glass: IOSTheme.glass
            glassLook: IOSTheme.glassLook

            // The hairline above the buttons. It is drawn here, not in the
            // footer: the footer stays the DialogButtonBox itself, and an
            // item declared inside that container would become one of its
            // buttons' slots.
            Rectangle {
                readonly property bool shown: control.footer !== null && control.footer.visible
                visible: shown
                y: shown ? control.footer.y - control.topInset : 0
                width: parent.width
                height: 1
                color: IOSTheme.separator
            }
        }
    }

    header: Component {
        Item {
            property alias text: label.text
            property alias font: label.font

            visible: control.title.length > 0
            implicitWidth: label.implicitWidth + IOSTheme.spacingLarge * 2
            implicitHeight: label.implicitHeight + IOSTheme.spacingLarge + IOSTheme.spacing

            Text {
                id: label
                objectName: "title"
                x: IOSTheme.spacingLarge
                y: IOSTheme.spacingLarge
                width: parent.width - IOSTheme.spacingLarge * 2
                text: control.title
                font.pixelSize: IOSTheme.fontSize
                font.weight: Font.DemiBold
                color: IOSTheme.label
                elide: Text.ElideRight
                horizontalAlignment: Text.AlignHCenter
            }
        }
    }

    // The footer is the DialogButtonBox itself, as in Ljos.Controls, so
    // the template hands it standardButtons and its accepted/rejected.
    footer: Component {
        DialogButtonBox {
            visible: count > 0
        }
    }
}
